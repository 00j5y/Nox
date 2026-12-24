//! What shows through an open notch. The resting notch stays solid black.
//! macOS 26 draws its own clear glass, earlier systems blur the desktop.
use super::*;

/// The switch in Nox and the accessibility setting both turn it off.
pub(super) fn allowed() -> bool {
    !settings::on("NoGlass")
        && !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}
/// A view the system fills with the desktop behind the window.
pub(super) fn pane(mtm: MainThreadMarker, frame: NSRect, radius: f64) -> Retained<NSView> {
    // The class only exists on macOS 26 and later.
    if objc2::runtime::AnyClass::get(c"NSGlassEffectView").is_some() {
        let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), frame);
        glass.setStyle(NSGlassEffectViewStyle::Clear);
        glass.setCornerRadius(radius);
        let empty = NSView::initWithFrame(NSView::alloc(mtm), frame);
        glass.setContentView(Some(&empty));
        return glass.into_super();
    }
    let blur = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), frame);
    blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
    blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    blur.setState(NSVisualEffectState::Active);
    blur.setWantsLayer(true);
    if let Some(layer) = blur.layer() {
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true)
    }
    blur.into_super()
}
