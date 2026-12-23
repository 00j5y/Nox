//! Native, lazy settings. All controls share the delegate's main-thread lifetime.
use super::*;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
const OPTIONS: &[(&str, &str)] = &[
    ("Login", "Open Nox at login"),
    ("PowerHUD", "Charging and low battery alerts"),
    ("AudioHUD", "Volume, mute and output changes"),
    ("SkipIntro", "Skip the welcome animation"),
    ("MainOnly", "Use only the primary display"),
    ("Wide", "Wider island when open"),
    ("Fast", "Faster spring"),
    ("Instant", "Open immediately on hover"),
    ("Still", "Reduce motion in Nox"),
    ("MusicFirst", "Prioritize music over timers"),
    ("Artwork", "Local artwork from Apple Music"),
    ("SavePower", "Energy saver · fewer live updates"),
];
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
    text.setFrame(bounds(28., y, 420., size + 9.));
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
        let mtm = self.mtm();
        let win = self.ivars().settings.get_or_init(|| {
            // SAFETY: main thread, retained for reuse, no release on close.
            let win = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    bounds(0., 0., 464., 532.),
                    NSWindowStyleMask::Titled
                        | NSWindowStyleMask::Closable
                        | NSWindowStyleMask::Miniaturizable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            unsafe { win.setReleasedWhenClosed(false) };
            win.setTitle(ns_string!("Nox  ·  Settings"));
            win.center();
            win
        });
        let v = NSView::initWithFrame(NSView::alloc(mtm), bounds(0., 0., 464., 532.));
        label(&v, "Nox", 475., 26.);
        label(&v, "Less memory. More magic.", 455., 12.);
        let mut y = 430.;
        for (i, (key, name)) in OPTIONS.iter().enumerate() {
            let section = match i {
                0 => "General & displays",
                5 => "Appearance & motion",
                9 => "Live activities & performance",
                _ => "",
            };
            if !section.is_empty() {
                y -= 12.;
                label(&v, section, y, 14.);
                y -= 29.;
            }
            // SAFETY: noxPref: takes the NSButton sender.
            let b = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    &NSString::from_str(name),
                    Some(self),
                    Some(sel!(noxPref:)),
                    mtm,
                )
            };
            b.setTag(i as isize);
            b.setFrame(bounds(28., y, 410., 24.));
            b.setState(on(key) as isize);
            v.addSubview(&b);
            y -= 21.;
        }
        label(&v, "Privacy", 68., 14.);
        label(
            &v,
            &format!(
                "Audio output  ·  {}",
                signals::audio_label().unwrap_or_else(|| "Unavailable".into())
            ),
            47.,
            12.,
        );
        label(
            &v,
            concat!(
                "Developer build  ·  ",
                env!("CARGO_PKG_VERSION"),
                "  ·  No activation required"
            ),
            24.,
            12.,
        );
        win.setContentView(Some(&v));
        NSApplication::sharedApplication(mtm).activate();
        win.makeKeyAndOrderFront(None);
    }
    pub(super) fn preference(&self, b: &NSButton) {
        let Some((key, _)) = OPTIONS.get(b.tag() as usize) else {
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
        if matches!(*key, "PowerHUD" | "AudioHUD") {
            self.ivars().sources.borrow_mut().configure();
        }
        if *key == "Artwork" {
            self.ivars().media.cover.take();
            self.transport(None);
        }
        self.rebuild(false);
    }
}
