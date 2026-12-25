//! Changes a file that belongs to the user: all of it or nothing, with its
//! rights, never over what another program has just written, and only once a
//! copy of what it held is safe.
use crate::{hooks::Refusal, relay};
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
/// The bytes it had go to `copy` first, in a folder only Nox uses. The same
/// text writes nothing, a refusal neither, and the last copy stays. The folder
/// of a new file is only made with `make`.
pub fn change(
    path: &Path,
    copy: &Path,
    user: u32,
    make: bool,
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
        Some(found) => found.replace(&new, copy, user, keep),
        None => create(path, &new, make),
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
    /// The next copy, complete and on the disk, still under another name.
    fn save(&self, copy: &Path, user: u32) -> io::Result<Draft> {
        relay::own(copy.parent().ok_or(ErrorKind::InvalidInput)?, user)?;
        match fs::symlink_metadata(copy) {
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            old => {
                let old = old?;
                let itself = (old.dev(), old.ino()) == (self.meta.dev(), self.meta.ino());
                if !old.is_file() || old.uid() != user || itself {
                    return Err(ErrorKind::AlreadyExists.into());
                }
            }
        }
        let draft = Draft::new(copy, &self.bytes)?;
        draft.file.sync_all()?;
        Ok(draft)
    }
    fn replace(&self, new: &str, copy: &Path, user: u32, keep: Keep) -> Result<(), Refusal> {
        // Read only was a choice. A second name would keep the old text.
        if self.meta.mode() & 0o200 == 0 || self.meta.nlink() != 1 {
            return Err(Refusal::Access);
        }
        let draft = || {
            let draft = Draft::new(&self.path, new.as_bytes())?;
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
        let kept = self.save(copy, user).map_err(|_| Refusal::Copy)?;
        // Just before the swap: is it still the file that was read?
        let now = Self::open(&self.path, user)?.ok_or(Refusal::Changed)?;
        let same = |m: &fs::Metadata| (m.dev(), m.ino(), m.mode());
        if now.path != self.path || same(&now.meta) != same(&self.meta) || now.bytes != self.bytes {
            return Err(Refusal::Changed);
        }
        fs::rename(&kept.path, copy).map_err(|_| Refusal::Copy)?;
        fs::rename(&draft.path, &self.path).map_err(|_| Refusal::Access)?;
        settle(copy);
        settle(&self.path);
        Ok(())
    }
}
fn create(path: &Path, new: &str, make: bool) -> Result<(), Refusal> {
    let folder = path.parent().ok_or(Refusal::Access)?;
    if !make && !folder.exists() {
        return Err(Refusal::Folder);
    }
    if let Err(e) = DirBuilder::new().mode(0o700).create(folder)
        && e.kind() != ErrorKind::AlreadyExists
    {
        return Err(Refusal::Access);
    }
    let draft = Draft::new(path, new.as_bytes()).map_err(|_| Refusal::Access)?;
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
    fn new(target: &Path, bytes: &[u8]) -> io::Result<Self> {
        let time = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let name = format!(".nox-{}-{}", std::process::id(), time.as_nanos());
        let path = target.with_file_name(name);
        let mut options = OpenOptions::new();
        let options = options.write(true).create_new(true).mode(0o600);
        let file = options.open(&path)?;
        let mut draft = Self { path, file };
        draft.file.write_all(bytes)?;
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
    use crate::assistant::Assistant::{self, Claude, Codex};
    use crate::hooks::{connect, disconnect};
    use std::os::unix::fs::symlink;
    use std::sync::OnceLock;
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
            fs::create_dir(path.join("user")).unwrap();
            Self(path.join("user"))
        }
        /// Beside the folder of the user, like the real one.
        fn copy(&self) -> PathBuf {
            self.0.with_file_name("Nox").join("copy.json")
        }
        /// What the copy holds. Never with a draft beside it.
        fn copied(&self) -> Option<String> {
            let copy = self.copy();
            if let Ok(list) = fs::read_dir(copy.parent().unwrap()) {
                assert_eq!(list.count(), usize::from(copy.exists()));
            }
            fs::read_to_string(copy).ok()
        }
        fn on(&self, path: &Path) -> Result<(), Refusal> {
            let keep: Keep = |_, _| Ok(());
            change(path, &self.copy(), me(), true, keep, |text| {
                connect(Claude, text, APP)
            })
        }
        fn off(&self, path: &Path) -> Result<(), Refusal> {
            change(
                path,
                &self.copy(),
                me(),
                true,
                |_, _| Ok(()),
                |t| disconnect(Claude, t),
            )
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
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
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

    #[test]
    fn a_file_keeps_its_rights_and_comes_back_whole() {
        for rights in [0o600, 0o644, 0o640, 0o700] {
            let (home, path) = Home::with(TEXT, rights);
            home.on(&path).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            assert_eq!(text, connect(Claude, TEXT, APP).unwrap());
            assert_eq!(home.copied().as_deref(), Some(TEXT));
            assert_eq!(mode(&path), rights);
            let before = fs::metadata(&path).unwrap().ino();
            home.on(&path).unwrap();
            assert_eq!(
                fs::metadata(&path).unwrap().ino(),
                before,
                "nothing to write"
            );
            assert_eq!(home.copied().as_deref(), Some(TEXT), "nothing to copy");
            home.off(&path).unwrap();
            assert_eq!(home.copied(), Some(text));
            assert_eq!(fs::read_to_string(&path).unwrap(), TEXT);
            assert_eq!(mode(&path), rights);
            assert_eq!(home.names(), ["settings.json"]);
        }
    }
    #[test]
    fn a_missing_file_is_created_for_the_user_alone() {
        let home = Home::new();
        let path = home.at("claude/settings.json");
        home.off(&path).unwrap();
        assert!(home.names().is_empty(), "disconnecting creates nothing");
        assert_eq!(read(&path, me()).as_deref(), Ok(NEW));
        home.on(&path).unwrap();
        assert_eq!(home.copied(), None, "there was nothing to copy");
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&home.at("claude")), 0o700);
        assert_eq!(fs::read_dir(home.at("claude")).unwrap().count(), 1);
        assert_eq!(fs::metadata(&path).unwrap().nlink(), 1);
        home.off(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), NEW);
        // Two levels are missing: that is no home of Claude Code.
        assert_eq!(home.on(&home.at("a/b/settings.json")), Err(Refusal::Access));
    }
    /// With what each assistant says of its own folder, at its real place.
    #[test]
    fn only_the_folder_of_claude_code_can_be_made() {
        for who in Assistant::ALL {
            let home = Home::new();
            let path = home.at(who.facts().file);
            let folder = path.parent().unwrap();
            // All that is above it is there: Nox could make this one.
            fs::create_dir_all(folder.parent().unwrap()).unwrap();
            let make = who.facts().make;
            let keep: Keep = |_, _| Ok(());
            let done = change(&path, &home.copy(), me(), make, keep, |text| {
                connect(who, text, APP)
            });
            if who == Claude {
                assert_eq!((done, path.exists()), (Ok(()), true));
            } else {
                let name = who.facts().name;
                assert_eq!(done, Err(Refusal::Folder), "{name}");
                assert!(!folder.exists() && !home.copy().exists(), "{name}");
            }
        }
    }
    #[test]
    fn a_folder_that_is_not_for_nox_is_never_made() {
        let home = Home::new();
        let path = home.at("codex/hooks.json");
        let go = |edit: fn(&str) -> Result<String, Refusal>| {
            change(&path, &home.copy(), me(), false, |_, _| Ok(()), edit)
        };
        let on = |text: &str| connect(Codex, text, APP);
        assert_eq!(go(on), Err(Refusal::Folder));
        assert_eq!(go(|text| disconnect(Codex, text)), Ok(()));
        assert!(home.names().is_empty(), "nothing was made");
        // The assistant ran once: its folder is there, the file can come.
        fs::create_dir(home.at("codex")).unwrap();
        assert_eq!(go(on), Ok(()));
        assert_eq!(fs::read_to_string(&path).unwrap(), on(NEW).unwrap());
        assert_eq!(mode(&path), 0o600);
    }
    /// Two folders of Antigravity: neither is made, whichever is missing.
    #[test]
    fn a_folder_inside_a_missing_one_is_never_made() {
        use crate::assistant::Assistant::Antigravity;
        let home = Home::new();
        let path = home.at("gemini/config/hooks.json");
        let go = |edit: fn(&str) -> Result<String, Refusal>| {
            change(&path, &home.copy(), me(), false, |_, _| Ok(()), edit)
        };
        let on = |text: &str| connect(Antigravity, text, APP);
        let off = |text: &str| disconnect(Antigravity, text);
        assert_eq!((go(on), go(off)), (Err(Refusal::Folder), Ok(())));
        assert!(home.names().is_empty(), "nothing was made");
        fs::create_dir(home.at("gemini")).unwrap();
        assert_eq!((go(on), go(off)), (Err(Refusal::Folder), Ok(())));
        assert_eq!(home.names(), ["gemini"]);
        assert_eq!(fs::read_dir(home.at("gemini")).unwrap().count(), 0);
        fs::create_dir(home.at("gemini/config")).unwrap();
        assert_eq!(go(on), Ok(()));
        assert_eq!(fs::read_to_string(&path).unwrap(), on(NEW).unwrap());
        assert_eq!(mode(&path), 0o600);
        // An entry from someone else: not a byte, and no copy of it either.
        let theirs = "{\"nox\": {\"Stop\": []}}\n";
        fs::write(&path, theirs).unwrap();
        let _ = fs::remove_file(home.copy());
        assert_eq!((go(on), go(off)), (Err(Refusal::Taken), Ok(())));
        assert_eq!(fs::read_to_string(&path).unwrap(), theirs);
        assert!(!home.copy().exists());
    }
    #[test]
    fn a_link_stays_a_link() {
        let (home, real) = Home::with(TEXT, 0o600);
        fs::create_dir(home.at("claude")).unwrap();
        let path = home.at("claude/settings.json");
        symlink("../settings.json", &path).unwrap();
        home.on(&path).unwrap();
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        assert_eq!(
            fs::read_to_string(&real).unwrap(),
            connect(Claude, TEXT, APP).unwrap()
        );
        assert_eq!(fs::read_dir(home.at("claude")).unwrap().count(), 1);
        home.off(&path).unwrap();
        assert_eq!(fs::read_to_string(&real).unwrap(), TEXT);
        // A link to nothing: the choice of the user is unclear.
        fs::remove_file(&real).unwrap();
        assert_eq!(home.on(&path), Err(Refusal::Access));
        assert!(!real.exists());
    }
    #[test]
    fn what_is_not_a_plain_file_of_the_user_is_refused() {
        let (home, path) = Home::with(TEXT, 0o600);
        let refused = |path: &Path, why| {
            assert_eq!(home.on(path), Err(why));
            assert_eq!(home.names(), ["settings.json"]);
            assert_eq!(home.copied(), None);
        };
        assert_eq!(
            change(
                &path,
                &home.copy(),
                me() + 1,
                true,
                |_, _| Ok(()),
                |t| connect(Claude, t, APP)
            ),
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
        assert_eq!(home.on(&home.0), Err(Refusal::Access), "a folder");
        fs::hard_link(&path, home.at("twin")).unwrap();
        assert_eq!(home.on(&path), Err(Refusal::Access), "a second name");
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
                &home.copy(),
                me(),
                true,
                |_, _| Ok(()),
                |text| {
                    meanwhile();
                    connect(Claude, text, APP)
                },
            );
            assert_eq!(result, Err(Refusal::Changed));
            assert_eq!(fs::read_to_string(&path).ok().as_deref(), left);
            assert_eq!(home.copied(), None);
        }
        // The same for a file that appears.
        let result = change(
            &path,
            &home.copy(),
            me(),
            true,
            |_, _| Ok(()),
            |text| {
                write();
                connect(Claude, text, APP)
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
        let result = change(&path, &home.copy(), me(), true, fail, |text| {
            connect(Claude, text, APP)
        });
        assert_eq!(result, Err(Refusal::Access));
        assert_eq!(fs::read_to_string(&path).unwrap(), TEXT);
        assert_eq!(home.names(), ["settings.json"]);
    }
    #[test]
    fn one_copy_for_the_user_alone_whatever_the_rights() {
        for rights in [0o600, 0o666, 0o777] {
            let (home, path) = Home::with(TEXT, rights);
            home.on(&path).unwrap();
            let folder = home.0.with_file_name("Nox");
            assert_eq!((mode(&home.copy()), mode(&folder)), (0o600, 0o700));
            // An older copy with other rights, in an open folder.
            fs::write(home.copy(), "older and longer than the next one".repeat(99)).unwrap();
            fs::set_permissions(home.copy(), Permissions::from_mode(0o444)).unwrap();
            fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            home.off(&path).unwrap();
            assert_eq!(home.copied(), Some(text));
            assert_eq!((mode(&home.copy()), mode(&folder)), (0o600, 0o700));
        }
    }
    #[test]
    fn a_copy_has_the_exact_bytes() {
        let odd = "\r\n{\t\"é\\u0000\":\"\u{7f}\u{2028}\"\r}\n\n ";
        for text in [odd, "", " \n"] {
            let (home, path) = Home::with(text, 0o644);
            home.on(&path).unwrap();
            assert_eq!(home.copied().as_deref(), Some(text));
        }
    }
    #[test]
    fn the_copy_is_in_place_before_the_file_changes() {
        static FOLDER: OnceLock<PathBuf> = OnceLock::new();
        let (home, path) = Home::with(TEXT, 0o600);
        FOLDER.set(home.0.clone()).unwrap();
        // The next text goes away, so the last step fails: the copy came first.
        let lose: Keep = |_, _| {
            let list = fs::read_dir(FOLDER.get().unwrap())?;
            let mut all = list.map(|f| f.unwrap().path());
            fs::remove_file(all.find(|p| !p.ends_with("settings.json")).unwrap())
        };
        let result = change(&path, &home.copy(), me(), true, lose, |text| {
            connect(Claude, text, APP)
        });
        assert_eq!(result, Err(Refusal::Access));
        assert_eq!(home.copied().as_deref(), Some(TEXT));
        assert_eq!(fs::read_to_string(&path).unwrap(), TEXT);
        assert_eq!(home.names(), ["settings.json"]);
    }
    #[test]
    fn a_refusal_keeps_the_last_copy() {
        let (home, path) = Home::with(TEXT, 0o600);
        home.on(&path).unwrap();
        fs::write(&path, "{ // mine\n}").unwrap();
        assert_eq!(home.on(&path), Err(Refusal::Format));
        fs::remove_file(&path).unwrap();
        home.on(&path).unwrap();
        assert_eq!(home.copied().as_deref(), Some(TEXT));
    }
    #[test]
    fn without_a_copy_nothing_is_written() {
        let (home, path) = Home::with(TEXT, 0o644);
        let (copy, folder) = (home.copy(), home.0.with_file_name("Nox"));
        let other = home.0.with_file_name("other");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("copy.json"), "mine").unwrap();
        let clear = || {
            let _ = fs::remove_file(&folder);
            let _ = fs::remove_dir_all(&folder);
        };
        type Obstacle<'a> = (&'a str, &'a dyn Fn());
        let obstacles: [Obstacle; 6] = [
            ("a file as folder", &|| fs::write(&folder, "").unwrap()),
            ("a link as folder", &|| symlink(&other, &folder).unwrap()),
            ("a link as copy", &|| {
                fs::create_dir(&folder).unwrap();
                symlink(other.join("copy.json"), &copy).unwrap()
            }),
            ("a link to nothing", &|| {
                fs::create_dir(&folder).unwrap();
                symlink("nothing", &copy).unwrap()
            }),
            ("a folder as copy", &|| fs::create_dir_all(&copy).unwrap()),
            ("a parent that is closed", &|| {
                let closed = Permissions::from_mode(0o500);
                fs::set_permissions(home.0.parent().unwrap(), closed).unwrap()
            }),
        ];
        for (name, obstacle) in obstacles {
            clear();
            obstacle();
            let before = fs::metadata(&path).unwrap();
            let result = home.on(&path);
            let open = Permissions::from_mode(0o700);
            fs::set_permissions(home.0.parent().unwrap(), open).unwrap();
            assert_eq!(result, Err(Refusal::Copy), "{name}");
            let after = fs::metadata(&path).unwrap();
            assert_eq!(
                (before.ino(), before.mtime_nsec(), before.mode()),
                (after.ino(), after.mtime_nsec(), after.mode())
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), TEXT, "{name}");
            assert_eq!(home.names(), ["settings.json"], "{name}");
            let kept = fs::read_to_string(other.join("copy.json"));
            assert_eq!(kept.unwrap(), "mine", "{name}");
            assert_eq!(fs::read_dir(&other).unwrap().count(), 1, "{name}");
        }
        // A folder that is missing two levels up is not made.
        clear();
        let result = change(
            &path,
            &folder.join("more/copy.json"),
            me(),
            true,
            |_, _| Ok(()),
            |text| connect(Claude, text, APP),
        );
        assert_eq!(result, Err(Refusal::Copy));
        // The settings are the copy itself: it would replace what it protects.
        fs::create_dir(&folder).unwrap();
        fs::rename(&path, &copy).unwrap();
        symlink(&copy, &path).unwrap();
        assert_eq!(home.on(&path), Err(Refusal::Copy));
        assert_eq!(home.copied().as_deref(), Some(TEXT));
    }
}
