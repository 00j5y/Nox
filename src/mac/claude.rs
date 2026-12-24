//! Claude Code beside the camera: the hook, its private channel and the icon
//! of the installed app. Off until the user turns it on.
use super::*;
use nox::{activity::NoticeKind, relay};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::*;
use std::os::{fd::AsRawFd, unix::ffi::OsStrExt, unix::net::UnixStream};
use std::path::PathBuf;
use std::time::Duration;

/// A hook that lasts holds the assistant back.
const LIMIT: Duration = Duration::from_millis(150);

/// A folder macOS keeps for this user alone, outside of what it cleans.
fn folder() -> Option<PathBuf> {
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
fn user() -> u32 {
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
            let host = relay::Host::open(&folder, user(), same_user, each);
            data.claude.replace(host.ok());
        }
        controller::repaint()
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
