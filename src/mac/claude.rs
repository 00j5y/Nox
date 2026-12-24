//! Claude Code beside the camera: the hook, its private channel and the icon
//! of the installed app. Off until the user turns it on.
use super::*;
use nox::{activity::NoticeKind, hooks, patch, relay};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::*;
use std::os::{fd::AsRawFd, unix::ffi::OsStrExt, unix::net::UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A hook that lasts holds the assistant back.
const LIMIT: Duration = Duration::from_millis(150);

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
/// `Nox --hook claude`: no window, no word, always a success. What it prints
/// would reach the assistant, and a failure would block the prompt.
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
    if std::env::args_os().nth(2).is_some_and(|a| a == "claude")
        && let Some(folder) = folder()
    {
        let words = || autoreleasepool(|_| settings::on("ClaudePrompt"));
        let path = relay::socket(&folder);
        relay::tell(std::io::stdin(), words, path, same_user, LIMIT)
    }
    std::process::exit(0)
}

thread_local! {
    static ICON: RefCell<Option<CFRetained<CGImage>>> = const { RefCell::new(None) };
}
/// The icon of the installed app, read on this Mac and never kept elsewhere.
pub(super) fn picture() -> Option<CFRetained<CGImage>> {
    ICON.with_borrow(Clone::clone)
}
fn icon() -> Option<CFRetained<CGImage>> {
    let space = NSWorkspace::sharedWorkspace();
    let app = space
        .URLForApplicationWithBundleIdentifier(ns_string!("com.anthropic.claudefordesktop"))?;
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
    Said(&'static str),
}
impl Talk {
    pub(super) fn note(self) -> &'static str {
        match self {
            Talk::Rest => "Claude Code tells Nox when a task starts and ends. All on this Mac.",
            Talk::Ask => {
                "Nox first copies this file to \
                 ~/Library/Application Support/Nox/claude-settings-backup.json. \
                 Update Claude Code to 2.1.335 or later before: an older one shows a warning, \
                 or ignores the whole file."
            }
            Talk::Said(text) => text,
        }
    }
}
/// A place in the folder of the user.
fn home(path: &str) -> Option<PathBuf> {
    let home = std::env::home_dir().filter(|h| h.is_absolute())?;
    Some(home.join(path))
}
/// The user settings of Claude Code. A place set in a terminal is not known here.
fn file() -> Option<PathBuf> {
    home(".claude/settings.json")
}
/// What they held before the last change. Far from them: that folder can be
/// shared, and they can hold secrets.
fn copy() -> Option<PathBuf> {
    home("Library/Application Support/Nox/claude-settings-backup.json")
}
/// Where this copy of Nox is, unless macOS runs it from a place it will forget.
fn app() -> Option<String> {
    let path = std::env::current_exe().ok()?.into_os_string();
    let path = path.into_string().ok()?;
    (path.starts_with('/') && !path.contains("/AppTranslocation/")).then_some(path)
}
/// What to say, and whether there is something to disconnect.
/// Reads the file only while the settings are open. Shows none of it.
pub(super) fn state() -> (&'static str, bool) {
    let text = file().and_then(|file| patch::read(&file, user()).ok());
    let text = text.as_deref().unwrap_or_default();
    let ready = || app().is_some_and(|app| hooks::connected(text, &app) == Ok(true));
    if settings::on("ClaudeCode") {
        let said = if ready() {
            "Connected"
        } else {
            "Its hooks are missing. Disconnect, then connect."
        };
        (said, true)
    } else if hooks::left(text) == Ok(true) {
        ("Off. Its hooks are still in the file.", true)
    } else {
        ("Shows its icon while it works", false)
    }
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
fn change(edit: impl FnOnce(&str) -> Result<String, hooks::Refusal>) -> Talk {
    let (Some(file), Some(copy)) = (file(), copy()) else {
        return Talk::Said(hooks::Refusal::Access.text());
    };
    match patch::change(&file, &copy, user(), keep, edit) {
        Ok(()) => Talk::Rest,
        Err(why) => Talk::Said(why.text()),
    }
}

/// Gives every event of the socket in `folder` to the display.
pub(super) fn listen(folder: &Path) -> std::io::Result<relay::Host> {
    let each = |event| {
        // One at a time: a crowd waits outside instead of piling up here.
        dispatch2::DispatchQueue::main().exec_sync(|| {
            controller::with_owner(|d| {
                if d.ivars().claude.borrow().is_some() {
                    d.ivars().deck.borrow_mut().agent(event, controller::now());
                    d.schedule(0.03)
                }
            })
        })
    };
    relay::Host::open(folder, user(), same_user, each)
}

impl Delegate {
    /// Opens or closes the channel as the settings say.
    pub(super) fn claude(&self) {
        let data = self.ivars();
        data.claude.take();
        self.silence();
        data.deck.borrow_mut().agents.clear();
        data.deck
            .borrow_mut()
            .agents
            .show_words(settings::on("ClaudePrompt"));
        if settings::on("ClaudeCode")
            && let Some(folder) = folder()
        {
            ICON.set(icon());
            data.claude.replace(listen(&folder).ok());
        }
        controller::repaint()
    }
    pub(super) fn claude_connect(&self) -> Talk {
        let Some(app) = app() else {
            return Talk::Said("Move Nox to the Applications folder, open it again, then connect.");
        };
        let said = change(|text| hooks::connect(text, &app));
        if said == Talk::Rest {
            self.claude_switch(true)
        }
        said
    }
    /// Stops at once, even when the file cannot be changed.
    pub(super) fn claude_disconnect(&self) -> Talk {
        self.claude_switch(false);
        change(hooks::disconnect)
    }
    fn claude_switch(&self, on: bool) {
        NSUserDefaults::standardUserDefaults().setBool_forKey(on, ns_string!("ClaudeCode"));
        self.claude()
    }
    /// Removes an end that is on screen.
    fn silence(&self) {
        let mut deck = self.ivars().deck.borrow_mut();
        let ours = |b: &nox::activity::Banner| b.kind == NoticeKind::Agent;
        if deck.banner.as_ref().is_some_and(ours) {
            deck.banner = None
        }
    }
    /// The session locks, even when Nox shows no padlock.
    pub(super) fn claude_veil(&self) {
        self.silence();
        self.ivars().deck.borrow_mut().agents.veil(true);
        self.pump()
    }
}
