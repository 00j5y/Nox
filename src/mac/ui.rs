//! Shared look of the four Nox windows: dark glass, rounded groups and system
//! symbols. Views exist only while their window is open.
use super::*;

/// Accent colours, close to those of the system settings.
pub(super) const GRAY: &str = "8E8E98";
pub(super) const BLUE: &str = "3B8BFF";
pub(super) const VIOLET: &str = "8F7BFF";
pub(super) const PINK: &str = "FF5C8A";
pub(super) const ORANGE: &str = "FF9A4D";
pub(super) const RED: &str = "FF5A57";
pub(super) const TEAL: &str = "2FC2A4";
pub(super) const INDIGO: &str = "6A6DF2";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ink {
    Strong,
    Plain,
    Soft,
}

pub(super) fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
/// Content runs under a clear title bar. The window moves from any empty place.
pub(super) fn dress(window: &NSWindow) {
    window.setStyleMask(window.styleMask() | NSWindowStyleMask::FullSizeContentView);
    window.setTitlebarAppearsTransparent(true);
    window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
    window.setMovableByWindowBackground(true);
    window.setAppearance(dark().as_deref());
}
pub(super) fn dark() -> Option<Retained<NSAppearance>> {
    // SAFETY: constant name supplied by AppKit.
    NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua })
}
/// Blurred background that follows the desktop, tinted towards the night.
pub(super) fn glass(mtm: MainThreadMarker, w: f64, h: f64) -> Retained<NSView> {
    let root = NSView::initWithFrame(NSView::alloc(mtm), rect(0., 0., w, h));
    material(
        &root,
        rect(0., 0., w, h),
        NSVisualEffectMaterial::UnderWindowBackground,
    );
    let tint = surface::color("0E0D18").colorWithAlphaComponent(0.62);
    fill(&root, rect(0., 0., w, h), 0., &tint, None);
    root
}
pub(super) fn material(view: &NSView, frame: NSRect, material: NSVisualEffectMaterial) {
    let effect = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(view.mtm()), frame);
    effect.setMaterial(material);
    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    effect.setState(NSVisualEffectState::Active);
    view.addSubview(&effect);
}
pub(super) fn fill(
    view: &NSView,
    frame: NSRect,
    radius: f64,
    color: &NSColor,
    border: Option<&NSColor>,
) -> Retained<NSBox> {
    let shape = NSBox::initWithFrame(NSBox::alloc(view.mtm()), frame);
    shape.setBoxType(NSBoxType::Custom);
    shape.setTitlePosition(NSTitlePosition::NoTitle);
    shape.setCornerRadius(radius);
    shape.setFillColor(color);
    shape.setBorderWidth(if border.is_some() { 1. } else { 0. });
    if let Some(border) = border {
        shape.setBorderColor(border)
    }
    view.addSubview(&shape);
    shape
}
fn white(alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithWhite_alpha(1., alpha)
}
/// Rounded group of rows.
pub(super) fn group(view: &NSView, frame: NSRect) -> Retained<NSBox> {
    fill(view, frame, 12., &white(0.055), Some(&white(0.075)))
}
pub(super) fn line(view: &NSView, x: f64, y: f64, w: f64) -> Retained<NSBox> {
    fill(view, rect(x, y, w, 1.), 0., &white(0.07), None)
}
pub(super) fn text(
    view: &NSView,
    value: &str,
    frame: NSRect,
    size: f64,
    ink: Ink,
) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(value), view.mtm());
    label.setFrame(frame);
    label.setUsesSingleLineMode(true);
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    // SAFETY: weights are constants of the system framework.
    let weight = unsafe {
        match ink {
            Ink::Strong => NSFontWeightSemibold,
            _ => NSFontWeightRegular,
        }
    };
    label.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
    let color = if ink == Ink::Soft {
        NSColor::secondaryLabelColor()
    } else {
        NSColor::labelColor()
    };
    label.setTextColor(Some(&color));
    view.addSubview(&label);
    label
}
/// A text of several lines, wrapped inside its frame.
pub(super) fn prose(view: &NSView, value: &str, frame: NSRect, size: f64) -> Retained<NSTextField> {
    let label = text(view, value, frame, size, Ink::Soft);
    label.setUsesSingleLineMode(false);
    label.setMaximumNumberOfLines(0);
    label.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    label
}
pub(super) fn image(name: &str, points: f64) -> Option<Retained<NSImage>> {
    // SAFETY: the weight is a constant of the system framework.
    let shape = NSImageSymbolConfiguration::configurationWithPointSize_weight(points, unsafe {
        NSFontWeightMedium
    });
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)?
        .imageWithSymbolConfiguration(&shape)
}
pub(super) fn symbol(
    view: &NSView,
    name: &str,
    frame: NSRect,
    points: f64,
    tint: &NSColor,
) -> Retained<NSImageView> {
    let picture = NSImageView::initWithFrame(NSImageView::alloc(view.mtm()), frame);
    picture.setImage(image(name, points).as_deref());
    picture.setContentTintColor(Some(tint));
    picture.setAccessibilityElement(false);
    view.addSubview(&picture);
    picture
}
/// White symbol on a coloured square, as in the system settings.
pub(super) fn tile(view: &NSView, name: &str, tint: &str, x: f64, y: f64, side: f64) {
    let frame = rect(x, y, side, side);
    fill(view, frame, side * 0.25, &surface::color(tint), None);
    symbol(view, name, frame, side * 0.54, &NSColor::whiteColor());
}
/// Header shared by every window. `top` is the upper edge.
pub(super) fn header(
    view: &NSView,
    icon: (&str, &str),
    title: &str,
    detail: &str,
    frame: NSRect,
) -> Retained<NSTextField> {
    let (x, y) = (frame.origin.x, frame.origin.y);
    tile(view, icon.0, icon.1, x, y, 42.);
    let w = frame.size.width - 56.;
    text(
        view,
        title,
        rect(x + 56., y + 19., w, 26.),
        20.,
        Ink::Strong,
    );
    text(view, detail, rect(x + 56., y, w, 17.), 12.5, Ink::Soft)
}
/// Large quiet symbol with two lines, for a window with nothing to list.
pub(super) fn empty(
    view: &NSView,
    icon: &str,
    title: &str,
    detail: &str,
    middle: NSPoint,
) -> Vec<Retained<NSView>> {
    let (x, y) = (middle.x - 180., middle.y);
    let tint = surface::color(VIOLET);
    let picture = symbol(view, icon, rect(x, y + 4., 360., 62.), 42., &tint);
    let title = text(view, title, rect(x, y - 30., 360., 22.), 15., Ink::Strong);
    let detail = prose(view, detail, rect(x, y - 72., 360., 36.), 12.);
    title.setAlignment(NSTextAlignment::Center);
    detail.setAlignment(NSTextAlignment::Center);
    vec![
        picture.into_super().into_super(),
        title.into_super().into_super(),
        detail.into_super().into_super(),
    ]
}
pub(super) fn decorate(button: &NSButton, icon: &str, points: f64) {
    if let Some(image) = image(icon, points) {
        button.setImage(Some(&image));
        let title = button.title().to_string();
        button.setImagePosition(if title.is_empty() {
            NSCellImagePosition::ImageOnly
        } else {
            // AppKit leaves no air between a symbol and its title.
            let title = format!("\u{2009}{}", title.trim_start());
            button.setTitle(&NSString::from_str(&title));
            NSCellImagePosition::ImageLeading
        });
        button.setImageHugsTitle(true);
    }
}
/// Violet button for the main action of a window.
pub(super) fn promote(button: &NSButton) {
    button.setBezelColor(Some(&surface::color("6E5BE8")));
}
/// Symbol alone, with its name for tooltips and VoiceOver.
pub(super) fn bare(button: &NSButton, icon: &str, name: &str) {
    button.setTitle(ns_string!(""));
    button.setBordered(false);
    button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    decorate(button, icon, 14.);
    let name = NSString::from_str(name);
    button.setToolTip(Some(&name));
    button.setAccessibilityLabel(Some(&name));
}
