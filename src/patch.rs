//! Changes a file that belongs to the user: all of it or nothing, with its
//! rights, and never over what another program has just written.
use crate::hooks::Refusal;
use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// Far more than any real settings file.
const SIZE: u64 = 1 << 20;
/// A file that does not exist yet reads as this.
const NEW: &str = "{}\n";

/// Copies what the standard library does not know about, such as access lists.
pub type Keep = fn(&File, &File) -> io::Result<()>;

/// The text of the file, or of a new one when there is none.
pub fn read(path: &Path, user: u32) -> Result<String, Refusal> {
    match Found::open(path, user)? {
        Some(found) => found.text(),
        None => Ok(NEW.into()),
    }
}
/// Reads the file, asks for its new text and puts it in place in one step.
/// The same text writes nothing.
pub fn change(
    path: &Path,
    user: u32,
    keep: Keep,
    edit: impl FnOnce(&str) -> Result<String, Refusal>,
) -> Result<(), Refusal> {
    let found = Found::open(path, user)?;
    let old = found.as_ref().map_or(Ok(NEW.into()), Found::text)?;
    let new = edit(&old)?;
    if new == old {
        return Ok(());
    }
    if new.len() as u64 > SIZE {
        return Err(Refusal::Size);
    }
    match found {
        Some(found) => found.replace(&new, user, keep),
        None => create(path, &new),
    }
}

struct Found {
    /// The real file, behind any link.
    path: PathBuf,
    file: File,
    meta: fs::Metadata,
    bytes: Vec<u8>,
}
impl Found {
    fn open(path: &Path, user: u32) -> Result<Option<Self>, Refusal> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Refusal::Access),
            Ok(_) => {}
        }
        let found = || {
            let path = fs::canonicalize(path)?;
            // Before opening it: a pipe would wait for ever.
            if !fs::symlink_metadata(&path)?.is_file() {
                return Err(ErrorKind::InvalidInput.into());
            }
            let mut file = File::open(&path)?;
            let meta = file.metadata()?;
            let mut bytes = Vec::new();
            Read::by_ref(&mut file)
                .take(SIZE + 1)
                .read_to_end(&mut bytes)?;
            Ok(Self {
                path,
                file,
                meta,
                bytes,
            })
        };
        let found: io::Result<Self> = found();
        let found = found.map_err(|_| Refusal::Access)?;
        if !found.meta.is_file() || found.meta.uid() != user {
            return Err(Refusal::Access);
        }
        if found.bytes.len() as u64 > SIZE {
            return Err(Refusal::Size);
        }
        Ok(Some(found))
    }
    fn text(&self) -> Result<String, Refusal> {
        String::from_utf8(self.bytes.clone()).map_err(|_| Refusal::Format)
    }
    fn replace(&self, new: &str, user: u32, keep: Keep) -> Result<(), Refusal> {
        // Read only was a choice. A second name would keep the old text.
        if self.meta.mode() & 0o200 == 0 || self.meta.nlink() != 1 {
            return Err(Refusal::Access);
        }
        let draft = || {
            let draft = Draft::new(&self.path, new)?;
            if draft.file.metadata()?.gid() != self.meta.gid() {
                std::os::unix::fs::fchown(&draft.file, None, Some(self.meta.gid()))?
            }
            keep(&self.file, &draft.file)?;
            let mode = Permissions::from_mode(self.meta.mode() & 0o7777);
            draft.file.set_permissions(mode)?;
            draft.file.sync_all()?;
            Ok(draft)
        };
        let draft: io::Result<Draft> = draft();
        let draft = draft.map_err(|_| Refusal::Access)?;
        // Just before the swap: is it still the file that was read?
        let now = Self::open(&self.path, user)?.ok_or(Refusal::Changed)?;
        let same = |m: &fs::Metadata| (m.dev(), m.ino(), m.mode());
        if now.path != self.path || same(&now.meta) != same(&self.meta) || now.bytes != self.bytes {
            return Err(Refusal::Changed);
        }
        fs::rename(&draft.path, &self.path).map_err(|_| Refusal::Access)?;
        settle(&self.path);
        Ok(())
    }
}
fn create(path: &Path, new: &str) -> Result<(), Refusal> {
    let folder = path.parent().ok_or(Refusal::Access)?;
    if let Err(e) = DirBuilder::new().mode(0o700).create(folder)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(Refusal::Access);
    }
    let draft = Draft::new(path, new).map_err(|_| Refusal::Access)?;
    draft.file.sync_all().map_err(|_| Refusal::Access)?;
    // Unlike a rename, a link never takes the place of a file that just came.
    fs::hard_link(&draft.path, path).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => Refusal::Changed,
        _ => Refusal::Access,
    })?;
    drop(draft);
    settle(path);
    Ok(())
}
/// The new name reaches the disk. The file is right even if this fails.
fn settle(path: &Path) {
    if let Some(folder) = path.parent().and_then(|f| File::open(f).ok()) {
        let _ = folder.sync_all();
    }
}
/// The next text, readable by the user alone, removed if it is not used.
struct Draft {
    path: PathBuf,
    file: File,
}
impl Draft {
    fn new(target: &Path, text: &str) -> io::Result<Self> {
        let time = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let name = format!(".nox-{}-{}", std::process::id(), time.as_nanos());
        let path = target.with_file_name(name);
        let mut options = OpenOptions::new();
        let options = options.write(true).create_new(true).mode(0o600);
        let file = options.open(&path)?;
        let mut draft = Self { path, file };
        draft.file.write_all(text.as_bytes())?;
        Ok(draft)
    }
}
impl Drop for Draft {
    fn drop(&mut self) {
        // After a rename the name is free, and nothing happens.
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{connect, disconnect};
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU32, Ordering};
    const APP: &str = "/Applications/Nox.app/Contents/MacOS/Nox";
    const TEXT: &str = "{\n  \"env\": {\"TOKEN\": \"invented\"}\n}\n";

    struct Home(PathBuf);
    impl Home {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "nox-patch-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = std::env::temp_dir().join(name);
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn at(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
        fn with(text: &str, mode: u32) -> (Self, PathBuf) {
            let home = Self::new();
            let path = home.at("settings.json");
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, Permissions::from_mode(mode)).unwrap();
            (home, path)
        }
        /// Names in the folder: no draft may stay behind.
        fn names(&self) -> Vec<String> {
            let list = fs::read_dir(&self.0).unwrap();
            let mut all: Vec<_> = list
                .map(|f| f.unwrap().file_name().into_string().unwrap())
                .collect();
            all.sort();
            all
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn me() -> u32 {
        fs::metadata("/proc/self")
            .or_else(|_| fs::metadata(std::env::temp_dir()))
            .unwrap()
            .uid()
    }
    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o7777
    }
    fn on(path: &Path) -> Result<(), Refusal> {
        change(path, me(), |_, _| Ok(()), |text| connect(text, APP))
    }
    fn off(path: &Path) -> Result<(), Refusal> {
        change(path, me(), |_, _| Ok(()), disconnect)
    }

    #[test]
    fn a_file_keeps_its_rights_and_comes_back_whole() {
        for rights in [0o600, 0o644, 0o640, 0o700] {
            let (home, path) = Home::with(TEXT, rights);
            on(&path).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            assert_eq!(text, connect(TEXT, APP).unwrap());
            assert_eq!(mode(&path), rights);
            let before = fs::metadata(&path).unwrap().ino();
            on(&path).unwrap();
            assert_eq!(
                fs::metadata(&path).unwrap().ino(),
                before,
                "nothing to write"
            );
            off(&path).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), TEXT);
            assert_eq!(mode(&path), rights);
            assert_eq!(home.names(), ["settings.json"]);
        }
    }
    #[test]
    fn a_missing_file_is_created_for_the_user_alone() {
        let home = Home::new();
        let path = home.at("claude/settings.json");
        off(&path).unwrap();
        assert!(home.names().is_empty(), "disconnecting creates nothing");
        assert_eq!(read(&path, me()).as_deref(), Ok(NEW));
        on(&path).unwrap();
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&home.at("claude")), 0o700);
        assert_eq!(fs::read_dir(home.at("claude")).unwrap().count(), 1);
        assert_eq!(fs::metadata(&path).unwrap().nlink(), 1);
        off(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), NEW);
        // Two levels are missing: that is no home of Claude Code.
        assert_eq!(on(&home.at("a/b/settings.json")), Err(Refusal::Access));
    }
    #[test]
    fn a_link_stays_a_link() {
        let (home, real) = Home::with(TEXT, 0o600);
        fs::create_dir(home.at("claude")).unwrap();
        let path = home.at("claude/settings.json");
        symlink("../settings.json", &path).unwrap();
        on(&path).unwrap();
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert_eq!(
            fs::read_to_string(&real).unwrap(),
            connect(TEXT, APP).unwrap()
        );
        assert_eq!(fs::read_dir(home.at("claude")).unwrap().count(), 1);
        off(&path).unwrap();
        assert_eq!(fs::read_to_string(&real).unwrap(), TEXT);
        // A link to nothing: the choice of the user is unclear.
        fs::remove_file(&real).unwrap();
        assert_eq!(on(&path), Err(Refusal::Access));
        assert!(!real.exists());
    }
    #[test]
    fn what_is_not_a_plain_file_of_the_user_is_refused() {
        let (home, path) = Home::with(TEXT, 0o600);
        let refused = |path: &Path, why| {
            assert_eq!(on(path), Err(why));
            assert_eq!(home.names(), ["settings.json"]);
        };
        assert_eq!(
            change(&path, me() + 1, |_, _| Ok(()), |t| connect(t, APP)),
            Err(Refusal::Access)
        );
        fs::set_permissions(&path, Permissions::from_mode(0o400)).unwrap();
        refused(&path, Refusal::Access);
        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        fs::write(&path, vec![b' '; SIZE as usize + 1]).unwrap();
        refused(&path, Refusal::Size);
        // Room to read it, not to add anything.
        fs::write(&path, vec![b' '; SIZE as usize]).unwrap();
        refused(&path, Refusal::Size);
        fs::write(&path, b"{\"a\":\"\xff\"}").unwrap();
        refused(&path, Refusal::Format);
        fs::write(&path, "{ // mine\n}").unwrap();
        refused(&path, Refusal::Format);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ // mine\n}");
        fs::write(&path, TEXT).unwrap();
        assert_eq!(on(&home.0), Err(Refusal::Access), "a folder");
        fs::hard_link(&path, home.at("twin")).unwrap();
        assert_eq!(on(&path), Err(Refusal::Access), "a second name");
        fs::remove_file(home.at("twin")).unwrap();
        fs::remove_file(&path).unwrap();
        // A pipe must not hold the app.
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        refused(&path, Refusal::Access);
    }
    #[test]
    fn another_program_always_wins() {
        let news = "{\"model\":\"opus\"}";
        let (home, path) = Home::with(TEXT, 0o600);
        type Meanwhile<'a> = &'a dyn Fn();
        let write: Meanwhile = &|| fs::write(&path, news).unwrap();
        let swap: Meanwhile = &|| {
            fs::write(home.at("next"), TEXT).unwrap();
            fs::rename(home.at("next"), &path).unwrap()
        };
        let remove: Meanwhile = &|| fs::remove_file(&path).unwrap();
        for (meanwhile, left) in [(write, Some(news)), (swap, Some(TEXT)), (remove, None)] {
            fs::write(&path, TEXT).unwrap();
            let result = change(
                &path,
                me(),
                |_, _| Ok(()),
                |text| {
                    meanwhile();
                    connect(text, APP)
                },
            );
            assert_eq!(result, Err(Refusal::Changed));
            assert_eq!(fs::read_to_string(&path).ok().as_deref(), left);
        }
        // The same for a file that appears.
        let result = change(
            &path,
            me(),
            |_, _| Ok(()),
            |text| {
                write();
                connect(text, APP)
            },
        );
        assert_eq!(result, Err(Refusal::Changed));
        assert_eq!(fs::read_to_string(&path).unwrap(), news);
        assert_eq!(home.names(), ["settings.json"]);
    }
    #[test]
    fn a_failure_on_the_way_leaves_the_file_alone() {
        let (home, path) = Home::with(TEXT, 0o600);
        let fail: Keep = |_, _| Err(ErrorKind::Other.into());
        let result = change(&path, me(), fail, |text| connect(text, APP));
        assert_eq!(result, Err(Refusal::Access));
        assert_eq!(fs::read_to_string(&path).unwrap(), TEXT);
        assert_eq!(home.names(), ["settings.json"]);
    }
}
