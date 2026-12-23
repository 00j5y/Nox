//! One private system space that stays visible above the lock screen.
//! macOS offers no public way to do this. Every symbol is looked up at run time
//! and nothing happens if a single one is missing: the padlock then only plays
//! when the session opens. Nox never reads anything through this path.
use super::*;
use objc2_core_foundation::{CFArray, CFNumber, CFRetained};
use std::ffi::{CStr, c_int, c_void};

type Main = unsafe extern "C" fn() -> c_int;
type Create = unsafe extern "C" fn(c_int, c_int, c_int) -> c_int;
type Level = unsafe extern "C" fn(c_int, c_int, c_int) -> c_int;
type Show = unsafe extern "C" fn(c_int, *const c_void) -> c_int;
type Move = unsafe extern "C" fn(c_int, c_int, *const c_void, c_int) -> c_int;

struct Space {
    link: c_int,
    id: c_int,
    add: Move,
}
const PATH: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/Versions/A/SkyLight";
/// Above the lock screen, below system alerts.
const ABOVE_LOCK: c_int = 400;

fn list(value: c_int) -> CFRetained<CFArray<CFNumber>> {
    CFArray::from_retained_objects(&[CFNumber::new_i32(value)])
}
fn open() -> Option<Space> {
    // SAFETY: a system library that stays loaded for the life of the process.
    let library = unsafe { libc::dlopen(PATH.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if library.is_null() {
        return None;
    }
    let find = |name: &CStr| {
        // SAFETY: live handle and a terminated name.
        let symbol = unsafe { libc::dlsym(library, name.as_ptr()) };
        (!symbol.is_null()).then_some(symbol)
    };
    let (main, create, level, show, add) = (
        find(c"SLSMainConnectionID")?,
        find(c"SLSSpaceCreate")?,
        find(c"SLSSpaceSetAbsoluteLevel")?,
        find(c"SLSShowSpaces")?,
        find(c"SLSSpaceAddWindowsAndRemoveFromSpaces")?,
    );
    // SAFETY: C functions with these integer and CFArray parameters. All five
    // exist, so the calls follow the same order as the system frameworks.
    unsafe {
        let main: Main = std::mem::transmute(main);
        let create: Create = std::mem::transmute(create);
        let level: Level = std::mem::transmute(level);
        let show: Show = std::mem::transmute(show);
        let link = main();
        let id = create(link, 1, 0);
        if link == 0 || id == 0 || level(link, id, ABOVE_LOCK) != 0 {
            return None;
        }
        let spaces = list(id);
        if show(link, CFRetained::as_ptr(&spaces).as_ptr().cast()) != 0 {
            return None;
        }
        Some(Space {
            link,
            id,
            add: std::mem::transmute::<*mut c_void, Move>(add),
        })
    }
}
/// Moves a Nox window above the lock screen. Returns whether macOS accepted it.
pub(super) fn raise(panel: &NSPanel) -> bool {
    thread_local! {
        static SPACE: OnceCell<Option<Space>> = const { OnceCell::new() };
    }
    let Ok(number) = c_int::try_from(panel.windowNumber()) else {
        return false;
    };
    SPACE.with(|space| {
        let Some(space) = space.get_or_init(open) else {
            return false;
        };
        let windows = list(number);
        // SAFETY: signature checked above, the array lives across the call.
        let status = unsafe {
            (space.add)(
                space.link,
                space.id,
                CFRetained::as_ptr(&windows).as_ptr().cast(),
                7,
            )
        };
        number > 0 && status == 0
    })
}
