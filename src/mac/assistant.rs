//! Coding assistants beside the camera: their hook, its private channel and the
//! icon of the installed app. Each is off until the user turns it on.
use super::*;
use nox::assistant::{Assistant, Origin, Source};
use nox::hooks::{self, Link, Refusal};
use nox::{activity::NoticeKind, patch, relay};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::*;
use std::os::{fd::AsRawFd, unix::ffi::OsStrExt, unix::net::UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A folder macOS keeps for this user alone, outside of what it cleans.
pub(super) fn folder() -> Option<PathBuf> {
    let mut path = [0u8; libc::PATH_MAX as usize];
    // SAFETY: the buffer is writable for the length given.
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_DIR,
            path.as_mut_ptr().cast(),
            path.len(),
        )
    };
    // The size counts the final zero.
    let path = path.get(..size.checked_sub(1)?)?;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(path)).join("local.nox"))
}
pub(super) fn user() -> u32 {
    // SAFETY: always succeeds and touches no memory.
    unsafe { libc::geteuid() }
}
fn same_user(stream: &UnixStream) -> bool {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: an open socket and two valid places for the answer.
    unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == user() }
}
/// `Nox --hook` and one assistant: no window, no word, always a success. What it
/// prints would reach the assistant, and a failure would block the prompt.
pub(super) fn hook() -> ! {
    std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    // SAFETY: standard descriptors, before any other thread exists.
    unsafe {
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY);
        if null >= 0 {
            libc::dup2(null, 1);
            libc::dup2(null, 2);
        }
    }
    let word = std::env::args_os().nth(2);
    if let Some(who) = word.and_then(|w| Assistant::of(w.to_str()?))
        && let Some(folder) = folder()
    {
        let words = move || autoreleasepool(|_| settings::on(who.facts().prompt));
        let path = relay::socket(&folder);
        // A hook that lasts holds the assistant back.
        let limit = Duration::from_millis(who.facts().limit);
        let source = Source::marked(who, |name| std::env::var_os(name));
        relay::tell(source, std::io::stdin(), words, path, same_user, limit)
    }
    std::process::exit(0)
}

type Icon = Option<CFRetained<CGImage>>;
thread_local! {
    static ICONS: RefCell<[Icon; Assistant::ALL.len()]> =
        const { RefCell::new([const { None }; Assistant::ALL.len()]) };
    /// Those of the apps that run them, once looked for.
    static HOSTS: RefCell<[Option<Icon>; Origin::ALL.len()]> =
        const { RefCell::new([const { None }; Origin::ALL.len()]) };
}
/// The icon of the installed app, read on this Mac and never kept elsewhere.
pub(super) fn picture(source: Source) -> Icon {
    let Some(from) = source.from else {
        return ICONS.with_borrow(|all| all[source.who as usize].clone());
    };
    // Looked for with the first task of that app: most people never have one.
    let known = HOSTS.with_borrow(|all| all[from as usize].clone());
    known.unwrap_or_else(|| {
        let found = icon(from.facts().apps);
        HOSTS.with_borrow_mut(|all| all[from as usize] = Some(found.clone()));
        found
    })
}
fn icon(apps: &[&str]) -> Icon {
    let space = NSWorkspace::sharedWorkspace();
    let find = |id: &&str| space.URLForApplicationWithBundleIdentifier(&NSString::from_str(id));
    let app = apps.iter().find_map(find)?;
    let image = space.iconForFile(&*app.path()?);
    const SIDE: usize = 128;
    let colors = CGColorSpace::new_device_rgb()?;
    let canvas = |pixels: &mut [u8; SIDE * SIDE * 4]| {
        // SAFETY: SIDE rows of SIDE * 4 bytes, which outlive each context below.
        unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                SIDE,
                SIDE,
                8,
                SIDE * 4,
                Some(&colors),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
    };
    let mut pixels = Box::new([0; SIDE * SIDE * 4]);
    let all = surface::frame(0., 0., SIDE as f64, SIDE as f64);
    let mut wanted = all;
    // SAFETY: a valid rectangle, only read and written during the call.
    let bitmap = unsafe { image.CGImageForProposedRect_context_hints(&mut wanted, None, None) }?;
    CGContext::draw_image(Some(&*canvas(&mut pixels)?), all, Some(&bitmap));
    let (x, y, side) = nox::stage::solid(&*pixels, SIDE)?;
    // On black, like the notch, so that the neutral sign never shows through.
    for p in pixels.as_chunks_mut::<4>().0 {
        p[3] = 255
    }
    // The image owns a copy of the pixels.
    let image = CGBitmapContextCreateImage(Some(&*canvas(&mut pixels)?));
    let body = surface::frame(x as f64, y as f64, side as f64, side as f64);
    CGImage::with_image_in_rect(image.as_deref(), body)
}

/// What the settings window has to say about the connection.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Talk {
    #[default]
    Rest,
    /// Shows what will change and waits for a second click.
    Ask,
    /// The file changed meanwhile: the same click may work now.
    Again,
    /// Nox does not write there: the user can add the lines.
    Paste(Refusal),
    Copied,
    /// The user listens too early.
    Absent,
    /// No longer listens, but the lines stay.
    Stuck(Refusal),
    Said(&'static str),
}
impl Talk {
    pub(super) fn note(self, who: Assistant) -> String {
        let file = who.facts().file;
        let text = match self {
            Talk::Rest => return rest(),
            Talk::Ask if who == Assistant::Codex => {
                "Needs Codex 0.150 or later. Nox copies this file to ~/Library/Application \
                 Support/Nox/codex-hooks-backup.json and adds its hooks. You must then approve \
                 them in Codex: /hooks in the terminal, Settings > Hooks in the app."
            }
            Talk::Ask if who == Assistant::Antigravity => {
                "Nox copies this file to ~/Library/Application Support/Nox/\
                 antigravity-hooks-backup.json and adds one entry named \"nox\". The app, the \
                 terminal and the editors all read it. In the terminal, use 1.5.22 or later."
            }
            Talk::Ask => {
                "First update Claude Code to 2.1.335 or later: an older one shows a warning, or \
                 ignores the whole file. Nox then copies this file to ~/Library/\
                 Application Support/Nox/claude-settings-backup.json and adds its hooks."
            }
            Talk::Again => Refusal::Changed.text(),
            Talk::Paste(why) => {
                return format!(
                    "{} You can still copy the lines, add them to the file yourself, \
                     then choose Listen.",
                    why.text()
                );
            }
            Talk::Copied => {
                let merge = match who {
                    Assistant::Claude => "If it already has \"hooks\", add the five events inside.",
                    Assistant::Codex => "If it already has \"hooks\", add the four events inside.",
                    Assistant::Antigravity => "If it already has entries, add \"nox\" beside them.",
                };
                return format!(
                    "Copied. Add these lines to ~/{file} and save it. {merge} \
                     Then choose Listen."
                );
            }
            Talk::Absent => {
                return format!(
                    "The lines are not in ~/{file} yet, or not all of them. \
                     Add them, save the file, then choose Listen."
                );
            }
            Talk::Stuck(why) => {
                return format!(
                    "{} Nox no longer listens. If its lines are in \
                     ~/{file}, remove them by hand.",
                    why.text()
                );
            }
            Talk::Said(text) => text,
        };
        text.into()
    }
}
/// The note when nothing is going on.
pub(super) fn rest() -> String {
    // Nox never knows whether the user approved them.
    let text = if state(Assistant::Codex) == Link::On {
        "Codex shows nothing here until you review and approve its hooks: /hooks in the \
         terminal, Settings > Hooks in the app."
    } else {
        "Claude Code, Codex and Antigravity tell Nox when a task starts and ends. All on \
         this Mac."
    };
    text.into()
}
/// A place in the folder of the user.
fn home(path: &str) -> Option<PathBuf> {
    let home = std::env::home_dir().filter(|h| h.is_absolute())?;
    Some(home.join(path))
}
/// The file of this assistant. A place set in a terminal is not known here.
fn file(who: Assistant) -> Option<PathBuf> {
    home(who.facts().file)
}
/// What it held before the last change. Far from it: that folder can be
/// shared, and the file can hold secrets.
fn copy(who: Assistant) -> Option<PathBuf> {
    Some(home("Library/Application Support/Nox")?.join(who.facts().copy))
}
const MOVE: &str = "Move Nox to the Applications folder, open it again, then connect.";
/// Where this copy of Nox is, unless macOS runs it from a place it will forget.
fn app() -> Option<String> {
    let path = std::env::current_exe().ok()?.into_os_string();
    let path = path.into_string().ok()?;
    (path.starts_with('/') && !path.contains("/AppTranslocation/")).then_some(path)
}
/// Where things stand if Nox listens, or if it does not.
/// Reads the file only while the settings are open. Shows none of it.
fn link(who: Assistant, on: bool) -> Link {
    let text = file(who).ok_or(Refusal::Access);
    let text = text.and_then(|file| patch::read(&file, user()));
    Link::of(
        who,
        on,
        text.as_deref().map_err(|why| *why),
        app().as_deref(),
    )
}
#[cfg(feature = "gallery")]
thread_local! {
    /// For checks and pictures: every assistant looks off, its file stays closed.
    pub(super) static UNREAD: Cell<bool> = const { Cell::new(false) };
}
pub(super) fn state(who: Assistant) -> Link {
    #[cfg(feature = "gallery")]
    if UNREAD.get() {
        return Link::Out;
    }
    link(who, settings::on(who.facts().on))
}
/// Access lists and extended attributes stay with the file.
pub(super) fn keep(old: &std::fs::File, new: &std::fs::File) -> std::io::Result<()> {
    let what = libc::COPYFILE_ACL | libc::COPYFILE_XATTR;
    // SAFETY: two open files, and no state to share.
    let done =
        unsafe { libc::fcopyfile(old.as_raw_fd(), new.as_raw_fd(), std::ptr::null_mut(), what) };
    if done == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
fn change(
    who: Assistant,
    edit: impl FnOnce(&str) -> Result<String, Refusal>,
) -> Result<(), Refusal> {
    let file = file(who).ok_or(Refusal::Access)?;
    let copy = copy(who).ok_or(Refusal::Copy)?;
    patch::change(&file, &copy, user(), who.facts().make, keep, edit)
}

/// Gives every event of the socket in `folder` to the display.
pub(super) fn listen(folder: &Path) -> std::io::Result<relay::Host> {
    let each = |event| {
        // One at a time: a crowd waits outside instead of piling up here.
        dispatch2::DispatchQueue::main().exec_sync(|| {
            controller::with_owner(|d| {
                if d.ivars().hooks.borrow().is_some() {
                    d.ivars().deck.borrow_mut().agent(event, controller::now());
                    d.schedule(0.03)
                }
            })
        })
    };
    relay::Host::open(folder, user(), same_user, each)
}

impl Delegate {
    /// Follows one assistant as the settings say. The others go on: they share
    /// the channel, open while at least one is on.
    pub(super) fn attend(&self, who: Assistant) {
        let data = self.ivars();
        let on = settings::on(who.facts().on);
        if on {
            ICONS.with_borrow_mut(|all| all[who as usize] = icon(who.facts().apps))
        }
        {
            let mut deck = data.deck.borrow_mut();
            deck.follow(who, on);
            deck.agents
                .show_words(who, settings::on(who.facts().prompt));
        }
        let mut all = Assistant::ALL.iter();
        if !all.any(|who| settings::on(who.facts().on)) {
            data.hooks.take();
        } else if data.hooks.borrow().is_none()
            && let Some(folder) = folder()
        {
            data.hooks.replace(listen(&folder).ok());
        }
        controller::repaint()
    }
    pub(super) fn connect(&self, who: Assistant) -> Talk {
        let Some(app) = app() else {
            return Talk::Said(MOVE);
        };
        match change(who, |text| hooks::connect(who, text, &app)) {
            Ok(()) => {
                self.switch(who, true);
                Talk::Rest
            }
            Err(Refusal::Changed) => Talk::Again,
            // No file to add the lines to, or something else to do in it first.
            Err(why @ (Refusal::Folder | Refusal::Taken | Refusal::Off)) => Talk::Said(why.text()),
            Err(why) => Talk::Paste(why),
        }
    }
    /// Only our own lines, never a word of the file. They stay on this Mac.
    pub(super) fn copy_lines(&self, who: Assistant) -> Talk {
        let Some(lines) = app().and_then(|app| hooks::lines(who, &app).ok()) else {
            return Talk::Said(MOVE);
        };
        let board = NSPasteboard::generalPasteboard();
        board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
        // SAFETY: a constant of the system framework.
        let text = unsafe { NSPasteboardTypeString };
        if board.setString_forType(&NSString::from_str(&lines), text) {
            Talk::Copied
        } else {
            Talk::Said("Could not copy. The clipboard may be empty.")
        }
    }
    /// The lines were added by hand: writes nothing in the file.
    pub(super) fn listen(&self, who: Assistant) -> Talk {
        if link(who, true) == Link::Missing {
            return Talk::Absent;
        }
        self.switch(who, true);
        Talk::Rest
    }
    /// Stops at once, even when the file cannot be changed.
    pub(super) fn disconnect(&self, who: Assistant) -> Talk {
        self.switch(who, false);
        match change(who, |text| hooks::disconnect(who, text)) {
            Ok(()) => Talk::Rest,
            Err(Refusal::Changed) => Talk::Said(Refusal::Changed.text()),
            Err(why) => Talk::Stuck(why),
        }
    }
    fn switch(&self, who: Assistant, on: bool) {
        let key = NSString::from_str(who.facts().on);
        NSUserDefaults::standardUserDefaults().setBool_forKey(on, &key);
        self.attend(who)
    }
    /// The session locks, even when Nox shows no padlock.
    pub(super) fn veil(&self) {
        {
            let mut deck = self.ivars().deck.borrow_mut();
            // An end that is on screen goes too.
            let end = |b: &nox::activity::Banner| matches!(b.kind, NoticeKind::Agent(_));
            if deck.banner.as_ref().is_some_and(end) {
                deck.banner = None
            }
            deck.agents.veil(true);
        }
        self.pump()
    }
}
