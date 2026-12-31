//! Native, lazy settings. All controls share the delegate's main-thread lifetime.
use super::assistant::{self, Talk};
use super::ui::{self, Ink, rect};
use super::*;
use nox::hooks::Link;
use nox::screens::LONGEST;
use objc2_core_foundation::{CFRetained, CFUUID};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::ptr::NonNull;
// Display numbers are only used while attached, never persisted across launches.
pub(super) fn screen_id(screen: &NSScreen) -> Option<u32> {
    let id = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?;
    Some(id.downcast_ref::<NSNumber>()?.unsignedIntValue()).filter(|v| *v != 0)
}
/// The id macOS keeps for a screen, whatever its number.
fn lasting_id(number: u32) -> Option<u128> {
    // Public in <ColorSync/ColorSyncDevice.h> since macOS 10.13.
    #[link(name = "ColorSync", kind = "framework")]
    unsafe extern "C" {
        fn CGDisplayCreateUUIDFromDisplayID(display: u32) -> Option<NonNull<CFUUID>>;
    }
    // SAFETY: takes any number, gives null for an unknown screen. The Create
    // rule leaves us the only reference, which CFRetained releases.
    let id = unsafe { CFRetained::from_raw(CGDisplayCreateUUIDFromDisplayID(number)?) };
    // SAFETY: CFUUIDBytes is sixteen bytes in C layout.
    let bytes: [u8; 16] = unsafe { std::mem::transmute(id.uuid_bytes()) };
    Some(u128::from_be_bytes(bytes)).filter(|id| *id != 0)
}
pub(super) fn attached(mtm: MainThreadMarker) -> Vec<Display> {
    let numbers = NSScreen::screens(mtm)
        .into_iter()
        .filter_map(|s| screen_id(&s));
    let display = |number| Display {
        number,
        id: lasting_id(number),
    };
    numbers.map(display).collect()
}
pub(super) fn screens_off() -> Off {
    let list = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("ScreensOff"));
    list.filter(|s| s.len_utf16() <= LONGEST)
        .map_or_else(Off::default, |s| Off::read(&s.to_string()))
}
pub(super) fn keep_off(list: &str) {
    let defaults = NSUserDefaults::standardUserDefaults();
    if list.is_empty() {
        return defaults.removeObjectForKey(ns_string!("ScreensOff"));
    }
    // SAFETY: a property-list string.
    unsafe { defaults.setObject_forKey(Some(&NSString::from_str(list)), ns_string!("ScreensOff")) }
}
struct Pane {
    name: &'static str,
    icon: (&'static str, &'static str),
    excerpt: &'static str,
}
const fn pane(
    name: &'static str,
    symbol: &'static str,
    color: &'static str,
    excerpt: &'static str,
) -> Pane {
    Pane {
        name,
        icon: (symbol, color),
        excerpt,
    }
}
const PANES: [Pane; 15] = [
    pane(
        "General",
        "gearshape.fill",
        ui::GRAY,
        "Hover to open. Click a tab to change cards.",
    ),
    pane(
        "Appearance",
        "paintbrush.fill",
        ui::BLUE,
        "The camera area stays clear on every screen.",
    ),
    pane(
        "Animations",
        "sparkles",
        ui::VIOLET,
        "The Reduce Motion setting of macOS always wins.",
    ),
    pane(
        "Media",
        "music.note",
        ui::PINK,
        "Nox follows the player you choose each time it opens.",
    ),
    pane(
        "Live Activities",
        "timer",
        ui::ORANGE,
        "Meetings come first in their last five minutes.",
    ),
    pane(
        "Assistants",
        "terminal.fill",
        ui::VIOLET,
        "Each one stays off until you connect it.",
    ),
    pane(
        "System Alerts",
        "bell.badge.fill",
        ui::RED,
        "Short news appears beside the camera.",
    ),
    pane(
        "File Shelf",
        "tray.full.fill",
        ui::TEAL,
        "Drag files onto the notch. Originals stay in place.",
    ),
    pane(
        "Clipboard",
        "doc.on.clipboard.fill",
        ui::INDIGO,
        "Off at launch. Only Capture reads the clipboard.",
    ),
    pane(
        "Calendar",
        "calendar",
        ui::RED,
        "Connect from the calendar window to allow access.",
    ),
    pane(
        "Displays",
        "display.2",
        ui::BLUE,
        "Choose the screens that show Nox.",
    ),
    pane(
        "Performance",
        "speedometer",
        ui::TEAL,
        "Figures are only read while their card is open.",
    ),
    pane(
        "Privacy",
        "hand.raised.fill",
        ui::BLUE,
        "No telemetry, no account. Online lyrics only if you turn them on.",
    ),
    pane(
        "Shortcuts",
        "command",
        ui::GRAY,
        "These keys work inside the Nox menu.",
    ),
    pane(
        "About",
        "moon.stars.fill",
        ui::VIOLET,
        "Less memory. More magic.",
    ),
];
struct Choice {
    pane: usize,
    key: &'static str,
    title: &'static str,
    detail: &'static str,
}
impl Choice {
    /// Keys that start with these words store the opposite of the switch, so
    /// that the best default is an absent key.
    fn inverted(&self) -> bool {
        ["No", "Skip", "Hide", "Quiet"]
            .iter()
            .any(|p| self.key.starts_with(p))
    }
}
const fn choice(
    pane: usize,
    key: &'static str,
    title: &'static str,
    detail: &'static str,
) -> Choice {
    Choice {
        pane,
        key,
        title,
        detail,
    }
}
/// Places in `PANES`, from the one that connects the assistants.
const ASSISTANTS: usize = 5;
const ALERTS: usize = 6;
const SHELF: usize = 7;
const CLIPBOARD: usize = 8;
const CALENDAR: usize = 9;
pub(super) const DISPLAYS: usize = 10;
const PERFORMANCE: usize = 11;
const PRIVACY: usize = 12;
const SHORTCUTS: usize = 13;
const ABOUT: usize = 14;
/// Rows under those buttons, not panes of their own: one for each assistant.
const CLAUDE: usize = PANES.len() + Assistant::Claude as usize;
const CODEX: usize = PANES.len() + Assistant::Codex as usize;
const ANTIGRAVITY: usize = PANES.len() + Assistant::Antigravity as usize;
const OPTIONS: &[Choice] = &[
    choice(0, "Login", "Open at login", "Nox starts with your Mac"),
    choice(
        0,
        "SkipIntro",
        "Welcome animation",
        "A short greeting when Nox starts",
    ),
    choice(
        0,
        "Instant",
        "Open without delay",
        "Skip the short wait before the notch opens",
    ),
    choice(
        0,
        "NoTouch",
        "Trackpad feedback",
        "A light tap when the notch opens",
    ),
    choice(
        1,
        "NoBadge",
        "Content beside the camera",
        "Music, timers and meetings at a glance",
    ),
    choice(
        1,
        "NoBubbles",
        "Side bubbles",
        "Up to two more activities beside the notch",
    ),
    choice(
        1,
        "Wide",
        "Wider cards",
        "426 points when the screen has room",
    ),
    choice(
        1,
        "Tall",
        "Taller virtual notch",
        "30 points, for screens without a camera",
    ),
    choice(
        1,
        "NoGlass",
        "Clear glass",
        "The desktop shows through an open notch",
    ),
    choice(2, "Fast", "Faster spring", "Shorter, firmer movements"),
    choice(2, "Still", "Reduce motion", "Cards appear without movement"),
    choice(
        3,
        "NoArtwork",
        "Album artwork",
        "Read from Apple Music, kept in memory only",
    ),
    choice(
        3,
        "Online",
        "Lyrics and Spotify covers",
        "Sends title, artist and length to lrclib.net",
    ),
    choice(
        3,
        "NoDesk",
        "Lyrics on the desktop",
        "Click the note of the music card to show them",
    ),
    choice(
        4,
        "MusicFirst",
        "Music before timers",
        "When both run at the same time",
    ),
    choice(
        4,
        "Quiet",
        "Alert at the end of a session",
        "The notch opens for a few seconds",
    ),
    choice(
        4,
        "LocalEvents",
        "Progress from other apps",
        "Accept reports sent on this Mac",
    ),
    choice(
        CLAUDE,
        "ClaudePrompt",
        "Show the prompt",
        "Its first words, in memory only, never while locked",
    ),
    choice(
        CODEX,
        "CodexPrompt",
        "Show the prompt",
        "Its first words, in memory only, never while locked",
    ),
    choice(
        ANTIGRAVITY,
        "AntigravityPrompt",
        "Show the prompt",
        "Its first words, in memory only, never while locked",
    ),
    choice(
        ALERTS,
        "NoLock",
        "Padlock",
        "Closes with your Mac, opens when you unlock it",
    ),
    choice(
        ALERTS,
        "LockPlayer",
        "Player on the lock screen",
        "Shows the current track while your Mac is locked",
    ),
    choice(
        ALERTS,
        "NoBluetooth",
        "AirPods and headphones",
        "Battery levels when they connect",
    ),
    choice(
        ALERTS,
        "NoPower",
        "Charging",
        "Power adapter and low battery",
    ),
    choice(
        ALERTS,
        "NoVolume",
        "Volume",
        "Level, mute and output, along with the macOS indicator",
    ),
    choice(
        SHELF,
        "NoDrop",
        "Drop files on the notch",
        "The shelf keeps references until you quit",
    ),
    choice(
        CALENDAR,
        "CalendarAtLaunch",
        "Load events at launch",
        "Only if you already allowed access",
    ),
    choice(
        DISPLAYS,
        "HideVirtual",
        "Virtual notch",
        "On screens without a camera",
    ),
    choice(
        DISPLAYS,
        "MainOnly",
        "Main display only",
        "Hide Nox on every other screen",
    ),
    choice(
        PERFORMANCE,
        "SavePower",
        "Energy saver",
        "Fewer live updates, still sound bars",
    ),
    choice(
        PERFORMANCE,
        "NoStats",
        "System figures",
        "Processor, memory and network",
    ),
    choice(
        PRIVACY,
        "Redact",
        "Hide event names",
        "The notch only says that something is next",
    ),
    choice(
        SHORTCUTS,
        "NoKeys",
        "Page shortcuts",
        "One key for each card of the menu",
    ),
    choice(
        SHORTCUTS,
        "Letters",
        "Letters instead of digits",
        "T  F  S  M  Y  A  in place of  1 to 6",
    ),
];
/// Pane, row title, button, tool.
const LINKS: &[(usize, &str, &str, isize)] = &[
    (0, "Setup guide", "Open", GUIDE),
    (0, "Welcome animation", "Replay", 8),
    (2, "See the current motion", "Preview", 8),
    (3, "Apple Music", "Connect", 5),
    (3, "Spotify", "Connect", 6),
    (3, "Current player", "Disconnect", 7),
    (4, "Focus for 25 minutes", "Start", 9),
    (4, "Stopwatch", "Show", 10),
    (SHELF, "File Shelf", "Open", 4),
    (CLIPBOARD, "Clipboard history", "Open", 0),
    (CLIPBOARD, "Forget everything", "Clear & disable", 1),
    (CALENDAR, "Schedule", "Open", 2),
    (CALENDAR, "Forget events", "Clear & disable", 3),
    (PERFORMANCE, "System card", "Show", 11),
    (PRIVACY, "Music player", "Disconnect", 7),
    (PRIVACY, "Clipboard history", "Clear & disable", 1),
    (PRIVACY, "Calendar", "Clear & disable", 3),
    #[cfg(feature = "distribution")]
    (ABOUT, "License", "Import…", 12),
];
pub(super) fn shortcut(i: usize) -> &'static str {
    if on("NoKeys") {
        return "";
    }
    if on("Letters") {
        ["t", "f", "s", "m", "y", "a"][i]
    } else {
        ["1", "2", "3", "4", "5", "6"][i]
    }
}
pub(super) fn on(key: &str) -> bool {
    if key == "Login" {
        // SAFETY: macOS 14+, main application service only.
        return unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled };
    }
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(key))
}
const W: f64 = 720.;
/// With its title bar, it fits under the menu bar of a small screen.
const H: f64 = 604.;
const SIDE: f64 = 204.;
/// Where the rows start, and the four lines a note can take below them.
const TOP: f64 = H - 110.;
const NOTE: f64 = 64.;
/// Rows of the assistants, two for each. The note below them must stay whole.
const TIGHT: f64 = 44.;
const _: () = assert!(TOP - TIGHT * 2. * Assistant::ALL.len() as f64 - 16. - NOTE >= 0.);
/// The tool that opens the setup guide.
pub(super) const GUIDE: isize = 19;
/// Shows or hides the lyrics on the desktop.
pub(super) const DESK: isize = 20;
/// Buttons to connect an assistant: `STEP` tags for each, far from other tools.
const STEP: isize = 6;
const STEPS: std::ops::Range<isize> = 100..100 + STEP * Assistant::ALL.len() as isize;
/// Asks before it connects.
pub(super) const ASK: isize = 0;
#[cfg(feature = "gallery")]
const CANCEL: isize = 2;
pub(super) const LEAVE: isize = 3;
pub(super) const fn step(who: Assistant, step: isize) -> isize {
    STEPS.start + who as isize * STEP + step
}
/// Stops the build if another tool has the tag of one of these buttons.
pub(super) const fn apart(tools: &[(isize, &str, &str)]) {
    let mut i = 0;
    while i < tools.len() {
        assert!(tools[i].0 < STEPS.start || tools[i].0 >= STEPS.end);
        i += 1
    }
}
const _: () = {
    let mut i = 0;
    while i < LINKS.len() {
        apart(&[(LINKS[i].3, "", "")]);
        i += 1
    }
};

/// Rows of one group, from top to bottom.
struct Rows<'a> {
    view: &'a NSView,
    y: f64,
    height: f64,
    first: bool,
}
const LEFT: f64 = SIDE + 24.;
const WIDTH: f64 = W - LEFT - 24.;
impl<'a> Rows<'a> {
    fn new(view: &'a NSView, top: f64, count: usize, height: f64) -> Self {
        let total = height * count as f64;
        ui::group(view, rect(LEFT, top - total, WIDTH, total));
        Self {
            view,
            y: top,
            height,
            first: true,
        }
    }
    /// Returns the vertical middle of the new row.
    fn add(&mut self, title: &str, detail: &str, control: f64) -> f64 {
        let h = self.height;
        if !std::mem::take(&mut self.first) {
            ui::line(self.view, LEFT + 16., self.y, WIDTH - 32.);
        }
        self.y -= h;
        let middle = self.y + h / 2.;
        let (x, w) = (LEFT + 16., WIDTH - 32. - control);
        let text = |value: &str, y, h, size, ink| {
            ui::text(self.view, value, rect(x, y, w, h), size, ink);
        };
        if detail.is_empty() {
            text(title, middle - 9., 18., 13., Ink::Plain);
        } else {
            text(title, middle, 18., 13., Ink::Plain);
            text(detail, middle - 16., 15., 11., Ink::Soft);
        }
        middle
    }
    fn value(&mut self, title: &str, value: &str) {
        let y = self.add(title, "", 250.);
        let frame = rect(LEFT + WIDTH - 266., y - 9., 250., 18.);
        let text = ui::text(self.view, value, frame, 13., Ink::Soft);
        text.setAlignment(NSTextAlignment::Right);
    }
    fn switch(&mut self, title: &str, detail: &str, state: bool) -> Retained<NSSwitch> {
        let y = self.add(title, detail, 56.);
        let b = NSSwitch::new(self.view.mtm());
        b.setControlSize(NSControlSize::Small);
        b.sizeToFit();
        let size = b.frame().size;
        b.setFrame(rect(
            LEFT + WIDTH - 14. - size.width,
            y - size.height / 2.,
            size.width,
            size.height,
        ));
        b.setState(state as isize);
        b.setAccessibilityLabel(Some(&NSString::from_str(title)));
        self.view.addSubview(&b);
        b
    }
}
impl Delegate {
    pub(super) fn preferences(&self) {
        self.preferences_at(0)
    }
    pub(super) fn preferences_at(&self, index: usize) {
        let Some(pane) = PANES.get(index) else {
            return;
        };
        self.ivars().pane.set(index);
        let mtm = self.mtm();
        let win = self.ivars().settings.get_or_init(|| {
            let w = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    rect(0., 0., W, H),
                    NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { w.setReleasedWhenClosed(false) };
            ui::dress(&w);
            w.setDelegate(Some(ProtocolObject::from_ref(self)));
            w.setRestorable(false);
            w.center();
            w
        });
        win.setTitle(&NSString::from_str(&format!("Nox · {}", pane.name)));
        win.setContentView(Some(&self.page(index)));
        NSApplication::sharedApplication(mtm).activate();
        win.makeKeyAndOrderFront(None);
    }
    /// All that the window shows for one pane.
    fn page(&self, index: usize) -> Retained<NSView> {
        let pane = &PANES[index];
        let talk = self.ivars().talk.take();
        let v = ui::glass(self.mtm(), W, H);
        self.sidebar(&v, index);
        ui::header(
            &v,
            pane.icon,
            pane.name,
            pane.excerpt,
            rect(LEFT, H - 86., WIDTH, 42.),
        );
        let mut top = TOP;
        if index == ABOUT {
            top = self.about(&v, top);
        }
        top = self.options(&v, index, top);
        if index == ASSISTANTS {
            top = self.assistants(&v, talk, top);
        }
        if index == DISPLAYS {
            top = self.displays(&v, top);
        }
        let count = LINKS.iter().filter(|l| l.0 == index).count();
        if count > 0 {
            let mut rows = Rows::new(&v, top, count, 44.);
            for &(_, title, name, tag) in LINKS.iter().filter(|l| l.0 == index) {
                #[cfg(feature = "distribution")]
                if tag == 12 && !distribution::available() {
                    rows.value(title, "Not available in this build");
                    continue;
                }
                let y = rows.add(title, "", 170.);
                self.press(&v, title, name, tag, (LEFT + WIDTH - 12., y));
            }
            top = rows.y - 16.;
        }
        if matches!(index, 3 | ALERTS) {
            let output = signals::audio_label().unwrap_or_else(|| "Unavailable".into());
            let mut rows = Rows::new(&v, top, if index == 3 { 2 } else { 1 }, 40.);
            rows.value("Sound output", &output);
            if index == 3 {
                rows.value(
                    "Open now",
                    match (
                        media::running(Player::Music),
                        media::running(Player::Spotify),
                    ) {
                        (true, true) => "Music and Spotify",
                        (true, false) => "Music",
                        (false, true) => "Spotify",
                        _ => "No player",
                    },
                );
            }
            top = rows.y - 16.;
        }
        let note = match index {
            ASSISTANTS => &talk.map_or_else(assistant::rest, |(who, talk)| talk.note(who)),
            ALERTS => "Nox adds to the macOS indicators, it does not replace them.",
            SHELF => "Up to 128 references, cleared when Nox quits.",
            CLIPBOARD => "History stays in memory only. Pinned entries expire too.",
            CALENDAR => "Today and tomorrow, read only.",
            DISPLAYS => "Nox remembers the screens you turn off.",
            PRIVACY => "Titles, files and copies stay in memory on this Mac.",
            SHORTCUTS => "Open the menu from the moon in the menu bar, then press a key.",
            _ => "",
        };
        if !note.is_empty() {
            // The last thing in the window.
            let frame = rect(LEFT + 16., top + 4. - NOTE, WIDTH - 32., NOTE);
            ui::prose(&v, note, frame, 11.);
        }
        v
    }
    fn options(&self, v: &NSView, group: usize, top: f64) -> f64 {
        let count = OPTIONS.iter().filter(|c| c.pane == group).count();
        if count == 0 {
            return top;
        }
        let mut rows = Rows::new(v, top, count, 48.);
        self.switches(&mut rows, group);
        rows.y - 16.
    }
    fn switches(&self, rows: &mut Rows, group: usize) {
        for (i, c) in OPTIONS.iter().enumerate().filter(|(_, c)| c.pane == group) {
            let b = rows.switch(c.title, c.detail, on(c.key) != c.inverted());
            b.setTag(i as isize);
            // Each assistant has the same row.
            if let Some(who) = Assistant::ALL.get(group.wrapping_sub(PANES.len())) {
                let name = format!("{}, {}", who.facts().name, c.title);
                b.setAccessibilityLabel(Some(&NSString::from_str(&name)));
            }
            self.wire(&b, sel!(noxPref:));
        }
    }
    fn assistants(&self, v: &NSView, talk: Option<(Assistant, Talk)>, top: f64) -> f64 {
        let mut rows = Rows::new(v, top, Assistant::ALL.len() * 2, TIGHT);
        for who in Assistant::ALL {
            let talk = talk.filter(|(one, _)| *one == who);
            self.assistant(&mut rows, who, talk.map_or(Talk::Rest, |(_, talk)| talk));
        }
        rows.y - 16.
    }
    /// The file of another app only changes after a second, explicit click.
    fn assistant(&self, rows: &mut Rows, who: Assistant, talk: Talk) {
        let (v, facts) = (rows.view, who.facts());
        let right = LEFT + WIDTH - 12.;
        let (cancel, listen, disconnect) = (("Cancel", 2), ("Listen", 5), ("Disconnect", LEAVE));
        let connect = ("Connect…", ASK);
        let state = assistant::state(who);
        let ask = format!("Change ~/{}?", facts.file);
        let adds = format!("Adds one Nox hook to {} events", facts.events.len());
        let write = if talk == Talk::Again {
            "Try again"
        } else {
            "Add hooks"
        };
        // The last button of the row, then the one before it.
        let (title, detail, last, before) = match (talk, state) {
            (Talk::Ask | Talk::Again, _) => (ask.as_str(), adds.as_str(), (write, 1), Some(cancel)),
            (Talk::Paste(_) | Talk::Copied | Talk::Absent, _) => (
                "Add the lines yourself",
                "Copies only the hooks of Nox",
                listen,
                Some(("Copy lines", 4)),
            ),
            (_, Link::Out) => (facts.name, state.text(who), connect, None),
            // Repairs them where they are, which can keep their approval.
            (_, Link::Missing | Link::Left) if facts.placed => {
                (facts.name, state.text(who), connect, Some(disconnect))
            }
            (_, Link::Ready) => (facts.name, state.text(who), listen, Some(disconnect)),
            _ => (facts.name, state.text(who), disconnect, None),
        };
        let y = rows.add(title, detail, if before.is_some() { 200. } else { 130. });
        let left = self.press(v, title, last.0, step(who, last.1), (right, y));
        if let Some((name, tag)) = before {
            self.press(v, title, name, step(who, tag), (left - 6., y));
        }
        self.switches(rows, PANES.len() + who as usize);
    }
    /// A button that ends at this place. Returns its left edge.
    fn press(&self, v: &NSView, title: &str, name: &str, tag: isize, end: (f64, f64)) -> f64 {
        let b = self.button(name, 100 + tag);
        b.sizeToFit();
        let w = b.frame().size.width.max(84.);
        b.setFrame(rect(end.0 - w, end.1 - 15., w, 30.));
        b.setAccessibilityLabel(Some(&NSString::from_str(&format!("{title}, {name}"))));
        v.addSubview(&b);
        end.0 - w
    }
    fn wire(&self, control: &NSControl, action: Sel) {
        // SAFETY: the app delegate outlives its windows. Its selectors take one sender.
        unsafe {
            control.setTarget(Some(self));
            control.setAction(Some(action));
        }
    }
    fn button(&self, name: &str, tag: isize) -> Retained<NSButton> {
        // SAFETY: same target and lifetime as `wire`.
        let b = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(name),
                Some(self),
                Some(sel!(noxSection:)),
                self.mtm(),
            )
        };
        b.setTag(tag);
        b
    }
    fn sidebar(&self, v: &NSView, index: usize) {
        ui::material(v, rect(0., 0., SIDE, H), NSVisualEffectMaterial::Sidebar);
        let night = surface::color("17152C").colorWithAlphaComponent(0.55);
        ui::fill(v, rect(0., 0., SIDE, H), 0., &night, None);
        ui::fill(
            v,
            rect(SIDE, 0., 1., H),
            0.,
            &NSColor::colorWithWhite_alpha(1., 0.07),
            None,
        );
        for (i, pane) in PANES.iter().enumerate() {
            let y = H - 80. - 32. * i as f64;
            if i == index {
                ui::fill(
                    v,
                    rect(10., y, SIDE - 20., 30.),
                    8.,
                    &NSColor::colorWithWhite_alpha(1., 0.12),
                    None,
                );
            }
            ui::tile(v, pane.icon.0, pane.icon.1, 18., y + 4., 22.);
            ui::text(
                v,
                pane.name,
                rect(49., y + 6.5, SIDE - 64., 17.),
                13.,
                if i == index { Ink::Strong } else { Ink::Plain },
            );
            let b = self.button(pane.name, i as isize);
            b.setTransparent(true);
            b.setFrame(rect(10., y, SIDE - 20., 30.));
            v.addSubview(&b);
        }
    }
    fn about(&self, v: &NSView, top: f64) -> f64 {
        if let Some(icon) = NSApplication::sharedApplication(self.mtm()).applicationIconImage() {
            let side = 112.;
            let frame = rect(LEFT + (WIDTH - side) / 2., top - side, side, side);
            let logo = NSImageView::initWithFrame(NSImageView::alloc(self.mtm()), frame);
            logo.setImage(Some(&icon));
            v.addSubview(&logo);
        }
        let mut rows = Rows::new(v, top - 130., 3, 40.);
        rows.value("Version", env!("CARGO_PKG_VERSION"));
        rows.value("Updates", "Manual in this build");
        #[cfg(not(feature = "distribution"))]
        rows.value("License", "Not needed for local use");
        #[cfg(feature = "distribution")]
        rows.value(
            "License",
            if self.ivars().receipt_rejected.get() {
                "Import failed, receipt unchanged"
            } else {
                distribution::status()
            },
        );
        rows.y - 16.
    }
    fn displays(&self, v: &NSView, top: f64) -> f64 {
        let list = NSScreen::screens(self.mtm());
        let screens: Vec<_> = (0..list.count().min(5))
            .map(|i| list.objectAtIndex(i))
            .enumerate()
            .filter_map(|(i, s)| Some((i, screen_id(&s)?, s)))
            .collect();
        if screens.is_empty() {
            return top;
        }
        let primary = on("MainOnly");
        let mut rows = Rows::new(v, top, screens.len(), 48.);
        for (i, id, screen) in screens {
            let layout = geometry(&screen, virtual_enabled());
            let detail = match &layout {
                Some(l) if l.physical => "Camera notch",
                Some(_) => "Virtual notch",
                None => "Not shown on this screen",
            };
            let shown = if primary {
                i == 0
            } else {
                !self.ivars().screens_off.borrow().hides(id)
            };
            let name = screen.localizedName().to_string();
            let b = rows.switch(&name, detail, shown && layout.is_some());
            b.setTag(id as isize);
            b.setEnabled(!primary && layout.is_some());
            self.wire(&b, sel!(noxDisplay:));
        }
        rows.y - 16.
    }
    pub(super) fn tool_action(&self, tag: isize) {
        match tag {
            0 => clipboard::show(self.mtm()),
            1 => clipboard::disable(),
            2 => calendar::show(self.mtm()),
            3 => {
                calendar::disable();
                if self.ivars().pane.get() == CALENDAR
                    && self.ivars().settings.get().is_some_and(|w| w.isVisible())
                {
                    self.preferences_at(CALENDAR)
                }
            }
            4 => shelf::show(self.mtm()),
            5 => self.player(Some(Player::Music)),
            6 => self.player(Some(Player::Spotify)),
            7 => self.player(None),
            DESK => {
                if self.ivars().deck.borrow().track.is_none() {
                    self.act(Action::Select(Page::Music));
                    self.peek()
                } else {
                    self.desk(!self.ivars().desk.on.get())
                }
            }
            8 => self.rebuild(true),
            9 => self.act(Action::Start(25)),
            10 => self.act(Action::Select(Page::Watch)),
            11 => self.act(Action::Select(Page::System)),
            #[cfg(feature = "distribution")]
            12 => {
                if let Some(ok) = distribution::import(self.mtm()) {
                    self.ivars().receipt_rejected.set(!ok);
                    self.preferences_at(ABOUT);
                }
            }
            tag if STEPS.contains(&tag) => {
                let tag = tag - STEPS.start;
                let who = Assistant::ALL[(tag / STEP) as usize];
                let talk = match tag % STEP {
                    ASK => Talk::Ask,
                    1 => self.connect(who),
                    LEAVE => self.disconnect(who),
                    4 => self.copy_lines(who),
                    5 => self.listen(who),
                    _ => Talk::Rest,
                };
                self.ivars().talk.set(Some((who, talk)));
                self.preferences_at(ASSISTANTS)
            }
            GUIDE => {
                self.open_guide(0);
            }
            _ => {}
        }
        if matches!(tag, 5 | 6 | 9..=11) {
            self.peek()
        }
    }
    pub(super) fn peek(&self) {
        self.ivars().deck.borrow_mut().local = false;
        let list = self.ivars().islands.borrow().clone();
        for island in list {
            island.send(Event::Open);
            island.send(Event::Peek)
        }
    }
    pub(super) fn preference(&self, b: &NSSwitch) {
        let Some(choice) = OPTIONS.get(b.tag() as usize) else {
            return;
        };
        let key = choice.key;
        self.apply(key, (b.state() != 0) != choice.inverted());
        if key == "Login" {
            b.setState(on(key) as isize);
            return;
        }
        if key == "CalendarAtLaunch" {
            return;
        }
        if let Some(menu) = self.ivars().status.get().and_then(|s| s.menu(self.mtm())) {
            for i in 0..6 {
                if let Some(item) = menu.itemAtIndex(i) {
                    item.setKeyEquivalent(&NSString::from_str(shortcut(i as usize)));
                }
            }
            if let Some(item) = menu.itemWithTag(85) {
                item.setState(virtual_enabled() as isize);
            }
        }
        self.rebuild(false);
        if self.ivars().pane.get() == DISPLAYS {
            self.preferences_at(DISPLAYS)
        }
    }
    /// Writes one setting and tells what depends on it. The caller redraws.
    pub(super) fn apply(&self, key: &str, set: bool) {
        if key == "Login" {
            // SAFETY: only register the main bundle on an explicit click.
            unsafe {
                let s = SMAppService::mainAppService();
                let result = if set {
                    s.registerAndReturnError()
                } else {
                    s.unregisterAndReturnError()
                };
                if result.is_err() || s.status() == SMAppServiceStatus::RequiresApproval {
                    SMAppService::openSystemSettingsLoginItems()
                }
            }
            return;
        }
        NSUserDefaults::standardUserDefaults().setBool_forKey(set, &NSString::from_str(key));
        self.ivars().deck.borrow_mut().prefer_music = on("MusicFirst");
        if matches!(key, "NoPower" | "NoVolume" | "NoBluetooth") {
            self.ivars().sources.borrow_mut().configure();
        }
        if key == "CalendarAtLaunch" {
            if set {
                calendar::restore(self.mtm())
            } else {
                calendar::disable()
            }
        }
        if key == "LocalEvents" {
            self.jobs();
        }
        let mut all = Assistant::ALL.into_iter();
        if let Some(who) = all.find(|who| who.facts().prompt == key) {
            self.ivars().deck.borrow_mut().agents.show_words(who, set);
        }
        if key == "NoArtwork" {
            self.ivars().media.forget();
            self.transport(None);
        }
        if key == "NoDesk" {
            self.desk(false);
            self.desk_item();
        }
        if key == "Online" {
            self.ivars().media.words.take();
            self.transport(None);
        }
    }
}

/// The pane of the assistants, for checks and pictures. Reads none of their files.
#[cfg(feature = "gallery")]
impl Delegate {
    /// Every question in the real window, then back: always on the same pane.
    pub(super) fn exercise_assistants(&self) {
        assistant::UNREAD.set(true);
        let shown = |asked| {
            assert_eq!(self.ivars().pane.get(), ASSISTANTS);
            let win = self.ivars().settings.get().expect("the settings window");
            assert_eq!(win.title().to_string(), "Nox · Assistants");
            win.displayIfNeeded();
            legible(&win.contentView().expect("the open pane"), asked);
            win
        };
        for who in Assistant::ALL {
            self.tool_action(step(who, ASK));
            shown(Some(who));
            self.tool_action(step(who, CANCEL));
            shown(None).close();
        }
    }
}
/// Each assistant has its row, and nothing cuts the note.
#[cfg(feature = "gallery")]
fn legible(view: &NSView, asked: Option<Assistant>) {
    let labels: Vec<_> = view
        .subviews()
        .iter()
        .filter_map(|v| v.downcast::<NSTextField>().ok())
        .collect();
    let find = |text: &str| {
        let mut all = labels.iter();
        all.find(|l| l.stringValue().to_string() == text)
            .unwrap_or_else(|| panic!("not in the pane: {text}"))
    };
    for who in Assistant::ALL {
        if asked == Some(who) {
            find(&format!("Change ~/{}?", who.facts().file));
        } else {
            find(who.facts().name);
        }
    }
    let note = find(&asked.map_or_else(assistant::rest, |who| Talk::Ask.note(who)));
    let frame = note.frame();
    let room = rect(0., 0., frame.size.width, 1000.);
    let need = note.cell().expect("a text cell").cellSizeForBounds(room);
    assert!(frame.origin.y >= 0. && need.height <= frame.size.height);
}
/// One picture for each question. Opens no window.
#[cfg(feature = "gallery")]
pub(super) fn render_gallery(mtm: MainThreadMarker, dir: &std::path::Path) -> Option<()> {
    assistant::UNREAD.set(true);
    let delegate = Delegate::new(mtm);
    for who in Assistant::ALL {
        delegate.ivars().talk.set(Some((who, Talk::Ask)));
        let view = delegate.page(ASSISTANTS);
        legible(&view, Some(who));
        // The desktop never shows through: a plain night stands for the glass.
        let all = view.frame();
        let root = NSView::initWithFrame(NSView::alloc(mtm), all);
        root.setAppearance(ui::dark().as_deref());
        ui::fill(&root, all, 0., &surface::color("0E0D18"), None);
        root.addSubview(&view);
        let image = root.bitmapImageRepForCachingDisplayInRect(all)?;
        root.cacheDisplayInRect_toBitmapImageRep(all, &image);
        // SAFETY: a PNG without any property.
        let png = unsafe {
            image.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }?;
        let name = format!("settings-{}.png", who.facts().word);
        std::fs::write(dir.join(name), png.to_vec()).ok()?;
    }
    Some(())
}
