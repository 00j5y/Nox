//! Native, lazy settings. All controls share the delegate's main-thread lifetime.
use super::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
// Display numbers are only used while attached, never persisted across launches.
pub(super) fn screen_id(screen: &NSScreen) -> Option<u32> {
    let id = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?;
    Some(id.downcast_ref::<NSNumber>()?.unsignedIntValue()).filter(|v| *v != 0)
}
const PANES: [(&str, &str, &str); 14] = [
    (
        "General",
        "Welcome to Nox",
        "Hover to expand. Click a title to change cards.",
    ),
    (
        "Appearance",
        "Shape & size",
        "Nox keeps the camera area clear on each screen.",
    ),
    (
        "Animations",
        "Motion",
        "System Reduce Motion always takes priority.",
    ),
    (
        "Media",
        "Now playing",
        "Connect a running player for this session only.",
    ),
    (
        "Live Activities",
        "At a glance",
        "Meetings take priority in the last five minutes.",
    ),
    (
        "System HUD",
        "System feedback",
        "These alerts appear alongside the macOS indicators.",
    ),
    (
        "File Shelf",
        "Drop & share",
        "Drag files onto the island. Originals stay in place.",
    ),
    (
        "Clipboard",
        "Capture on demand",
        "Off at launch. Only Capture reads the clipboard.",
    ),
    (
        "Calendar",
        "Your schedule",
        "Connect from the calendar window to allow access.",
    ),
    (
        "Displays",
        "Choose your screens",
        "Virtual islands can appear on displays without a notch.",
    ),
    (
        "Performance",
        "Energy & diagnostics",
        "System samples stop when the card is hidden.",
    ),
    (
        "Privacy",
        "Private by default",
        "No telemetry, account or cloud service required.",
    ),
    (
        "Advanced",
        "Menu shortcuts",
        "These shortcuts work inside the Nox menu.",
    ),
    ("About & License", "Nox", "Less memory. More magic."),
];
const OPTIONS: &[(usize, &str, &str)] = &[
    (
        4,
        "LocalEvents",
        "Accept local progress reports from other apps",
    ),
    (0, "Login", "Open Nox at login"),
    (0, "SkipIntro", "Skip the welcome animation"),
    (0, "Instant", "Open immediately on hover"),
    (1, "Wide", "Wide island · 426 pt when space allows"),
    (1, "Tall", "Taller virtual notch · 30 pt"),
    (1, "NoBadge", "Hide the compact activity badge"),
    (2, "Fast", "Faster spring"),
    (2, "Still", "Reduce motion in Nox"),
    (3, "Artwork", "Local artwork from Apple Music"),
    (4, "MusicFirst", "Prioritize music over timers"),
    (4, "Quiet", "Hide session completion banners"),
    (5, "PowerHUD", "Charging and low battery alerts"),
    (
        5,
        "BluetoothHUD",
        "Bluetooth audio devices, including AirPods",
    ),
    (5, "AudioHUD", "Volume, mute and output changes"),
    (6, "NoDrop", "Disable dropping onto the island"),
    (
        8,
        "CalendarAtLaunch",
        "Load upcoming events at launch if authorized",
    ),
    (9, "MainOnly", "Use only the primary display"),
    (9, "HideVirtual", "Hide virtual notches"),
    (10, "SavePower", "Energy saver · fewer live updates"),
    (10, "NoStats", "Disable CPU, RAM and network sampling"),
    (11, "Redact", "Hide event names on the island"),
    (12, "NoKeys", "Disable page shortcuts"),
    (12, "Letters", "Use letters instead of digits"),
];
const LINKS: &[(usize, &str, isize)] = &[
    (0, "Replay welcome", 8),
    (2, "Preview motion", 8),
    (3, "Connect Apple Music", 5),
    (3, "Connect Spotify", 6),
    (3, "Disconnect player", 7),
    (4, "Focus for 25 minutes", 9),
    (4, "Show stopwatch", 10),
    (6, "Open File Shelf", 4),
    (7, "Open Clipboard", 0),
    (7, "Clear & disable history", 1),
    (8, "Open Calendar", 2),
    (8, "Clear & disable calendar", 3),
    (10, "Show system card", 11),
    (11, "Disconnect player", 7),
    (11, "Clear & disable history", 1),
    (11, "Clear & disable calendar", 3),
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
fn bounds(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
fn label(v: &NSView, title: &str, y: f64, size: f64) {
    let text = NSTextField::labelWithString(&NSString::from_str(title), v.mtm());
    text.setFrame(bounds(213., y, 360., size + 9.));
    if size > 12. {
        text.setFont(Some(&NSFont::boldSystemFontOfSize(size)))
    } else {
        text.setFont(Some(&NSFont::systemFontOfSize(size)));
        text.setTextColor(Some(&NSColor::secondaryLabelColor()));
    }
    v.addSubview(&text);
}
impl Delegate {
    pub(super) fn preferences(&self) {
        self.preferences_at(0)
    }
    pub(super) fn preferences_at(&self, index: usize) {
        let Some(&(category, title, excerpt)) = PANES.get(index) else {
            return;
        };
        self.ivars().pane.set(index);
        let mtm = self.mtm();
        let win = self.ivars().settings.get_or_init(|| {
            let w = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    bounds(0., 0., 600., 500.),
                    NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { w.setReleasedWhenClosed(false) };
            w.setDelegate(Some(ProtocolObject::from_ref(self)));
            w.setRestorable(false);
            w.center();
            w
        });
        win.setTitle(&NSString::from_str(&format!("Nox   ·   {category}")));
        let v = NSView::initWithFrame(NSView::alloc(mtm), bounds(0., 0., 600., 500.));
        let button = |name: &str, tag: isize, x: f64, y: f64, w: f64, selected: bool| {
            let b = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(name),
                    Some(self),
                    Some(sel!(noxSection:)),
                    mtm,
                )
            };
            b.setTag(tag);
            b.setFrame(bounds(x, y, w, 29.));
            if tag < 100 {
                b.setAlignment(NSTextAlignment::Left);
                b.setBordered(selected);
                if selected {
                    b.setContentTintColor(Some(&NSColor::systemPurpleColor()))
                }
            }
            v.addSubview(&b);
        };
        let sidebar = NSView::initWithFrame(NSView::alloc(mtm), bounds(0., 0., 182., 500.));
        sidebar.setWantsLayer(true);
        if let Some(layer) = sidebar.layer() {
            layer.setBackgroundColor(Some(&NSColor::colorWithWhite_alpha(0.5, 0.09).CGColor()));
        }
        v.addSubview(&sidebar);
        for (i, (name, _, _)) in PANES.iter().enumerate() {
            button(
                name,
                i as isize,
                18.,
                452. - 32. * i as f64,
                146.,
                i == index,
            );
        }
        label(&v, category, 444., 12.);
        label(&v, title, 401., 26.);
        label(&v, excerpt, 373., 12.);
        let mut y = 317.;
        for (i, &(section, key, name)) in OPTIONS.iter().enumerate() {
            if section != index {
                continue;
            }
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    &NSString::from_str(name),
                    Some(self),
                    Some(sel!(noxPref:)),
                    mtm,
                )
            };
            b.setTag(i as isize);
            b.setFrame(bounds(213., y, 360., 26.));
            b.setState(on(key) as isize);
            v.addSubview(&b);
            y -= 36.;
        }
        y -= 18.;
        for &(section, name, tag) in LINKS {
            if section == index {
                button(name, 100 + tag, 209., y, 225., false);
                y -= 38.;
            }
        }
        #[cfg(feature = "distribution")]
        if index == 13 && distribution::available() {
            button("Import license…", 112, 209., y, 225., false);
        }
        let notes = match index {
            3 | 5 => {
                let mut lines = vec![format!(
                    "Output  ·  {}",
                    signals::audio_label().unwrap_or_else(|| "Unavailable".into())
                )];
                if index == 3 {
                    lines.push(
                        match (
                            media::running(Player::Music),
                            media::running(Player::Spotify),
                        ) {
                            (true, true) => "Music and Spotify are open",
                            (true, false) => "Music is open",
                            (false, true) => "Spotify is open",
                            _ => "Open Music or Spotify first",
                        }
                        .to_owned(),
                    );
                }
                lines
            }
            6 => vec!["Up to 128 references, cleared when Nox quits.".into()],
            7 => vec!["History stays in memory. Pins also expire.".into()],
            8 => vec!["Today and tomorrow · Read only".into()],
            9 => {
                let screens = NSScreen::screens(mtm);
                for i in 0..screens.count().min(7) {
                    let screen = screens.objectAtIndex(i);
                    let Some(id) = screen_id(&screen) else {
                        continue;
                    };
                    let text = format!(
                        "{}   ·   {}×",
                        screen.localizedName(),
                        screen.backingScaleFactor()
                    );
                    // SAFETY: the retained app delegate implements noxDisplay:.
                    let b = unsafe {
                        NSButton::checkboxWithTitle_target_action(
                            &NSString::from_str(&text),
                            Some(self),
                            Some(sel!(noxDisplay:)),
                            mtm,
                        )
                    };
                    b.setFrame(bounds(213., y, 360., 24.));
                    y -= 26.;
                    b.setTag(id as isize);
                    let primary = on("MainOnly");
                    let supported = geometry(&screen, virtual_enabled()).is_some();
                    b.setEnabled(!primary && supported);
                    let enabled = if primary {
                        i == 0
                    } else {
                        !self.ivars().hidden_displays.borrow().contains(&id)
                    };
                    b.setState((enabled && supported) as isize);
                    v.addSubview(&b);
                }
                vec!["Individual choices last until disconnect or quit.".into()]
            }
            10 => vec!["Energy saver pauses the playback animation.".into()],
            12 => vec!["Digits   1  2  3  4  5  6     /     Letters   T  F  S  M  Y  A".into()],
            13 => vec![
                format!("Developer build   ·   {}", env!("CARGO_PKG_VERSION")),
                #[cfg(not(feature = "distribution"))]
                "Local testing only. No license required.".into(),
                #[cfg(feature = "distribution")]
                distribution::status().into(),
                #[cfg(feature = "distribution")]
                if self.ivars().receipt_rejected.get() {
                    "Import failed. Existing receipt unchanged."
                } else {
                    ""
                }
                .into(),
                "Automatic updates are off in this build.".into(),
            ],
            _ => vec![],
        };
        for (i, note) in notes.iter().enumerate() {
            label(&v, note, 52. + 23. * (notes.len() - 1 - i) as f64, 12.);
        }
        win.setContentView(Some(&v));
        NSApplication::sharedApplication(mtm).activate();
        win.makeKeyAndOrderFront(None);
    }
    pub(super) fn tool_action(&self, tag: isize) {
        match tag {
            0 => clipboard::show(self.mtm()),
            1 => clipboard::disable(),
            2 => calendar::show(self.mtm()),
            3 => {
                calendar::disable();
                if self.ivars().pane.get() == 8
                    && self.ivars().settings.get().is_some_and(|w| w.isVisible())
                {
                    self.preferences_at(8)
                }
            }
            4 => shelf::show(self.mtm()),
            5 => self.player(Some(Player::Music)),
            6 => self.player(Some(Player::Spotify)),
            7 => self.player(None),
            8 => self.rebuild(true),
            9 => self.act(Action::Start(25)),
            10 => self.act(Action::Select(Page::Watch)),
            11 => self.act(Action::Select(Page::System)),
            #[cfg(feature = "distribution")]
            12 => {
                if let Some(ok) = distribution::import(self.mtm()) {
                    self.ivars().receipt_rejected.set(!ok);
                    self.preferences_at(13);
                }
            }
            _ => {}
        }
        if matches!(tag, 5 | 6 | 9..=11) {
            self.peek()
        }
    }
    pub(super) fn peek(&self) {
        let list = self.ivars().islands.borrow().clone();
        for island in list {
            island.send(Event::Open);
            island.send(Event::Peek)
        }
    }
    pub(super) fn preference(&self, b: &NSButton) {
        let Some((_, key, _)) = OPTIONS.get(b.tag() as usize) else {
            return;
        };
        let set = b.state() != 0;
        if *key == "Login" {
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
            b.setState(on(key) as isize);
            return;
        }
        NSUserDefaults::standardUserDefaults().setBool_forKey(set, &NSString::from_str(key));
        self.ivars().deck.borrow_mut().prefer_music = on("MusicFirst");
        if matches!(*key, "PowerHUD" | "AudioHUD" | "BluetoothHUD") {
            self.ivars().sources.borrow_mut().configure();
        }
        if *key == "CalendarAtLaunch" {
            if set {
                calendar::restore(self.mtm())
            } else {
                calendar::disable()
            }
            return;
        }
        if *key == "LocalEvents" {
            self.jobs();
        }
        if *key == "Artwork" {
            self.ivars().media.cover.take();
            self.transport(None);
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
        if self.ivars().pane.get() == 9 {
            self.preferences_at(9)
        }
    }
}
