//! Static layer tree. Core Animation owns interpolation, including the intro.
//! No display link, frame callback or window-sized captured textures.
use super::*;
use cover::{Cover, Turn};
use nox::icon::{Icon, Step};
use nox::scene::{self, Align, Face, Node, Paint, Type};
use nox::wing::{self, Mark, Wing};
pub(super) struct Tile {
    node: Node,
    pub(super) layer: Retained<CALayer>,
}

impl Tile {
    // On a running clock or a new card, retain layers of the same kind and
    // their backing stores. Do not retain tiles once the panel is closed.
    fn update(&self, new: &Node, reduced: bool) -> bool {
        let old = &self.node;
        if old == new {
            return true;
        }
        let b = &new.frame;
        let tint = (old.color != new.color).then(|| color(new.color).CGColor());
        match (&old.paint, &new.paint) {
            (Paint::Text(was, size, side, kind), Paint::Text(text, pt, align, font))
                if size == pt && side == align && kind == font && old.frame == *b =>
            {
                let Some(label) = self.layer.downcast_ref::<CATextLayer>() else {
                    return false;
                };
                if was != text {
                    // SAFETY: CATextLayer copies the supplied NSString.
                    unsafe { label.setString(Some(&NSString::from_str(text))) };
                }
                if let Some(tint) = &tint {
                    label.setForegroundColor(Some(tint));
                }
                true
            }
            (Paint::Icon(was), Paint::Icon(icon)) if was == icon && old.frame == *b => {
                let Some(shape) = self.layer.downcast_ref::<CAShapeLayer>() else {
                    return false;
                };
                ink(shape, new.color, icon.solid());
                true
            }
            // Both padlock states share one path topology: the shackle swings.
            (
                Paint::Icon(Icon::Shackle | Icon::Loose),
                Paint::Icon(to @ (Icon::Shackle | Icon::Loose)),
            ) if old.frame == *b => {
                let Some(shape) = self.layer.downcast_ref::<CAShapeLayer>() else {
                    return false;
                };
                let from = shape.path();
                trace(shape, *to, b.w, new.color);
                if !reduced && let (Some(from), Some(to)) = (from, shape.path()) {
                    let a = spring(ns_string!("path"));
                    a.setStiffness(420.);
                    a.setDamping(17.);
                    a.setDuration(a.settlingDuration());
                    // SAFETY: CGPath values for CAShapeLayer.path.
                    unsafe {
                        a.setFromValue(Some(as_object(&from)));
                        a.setToValue(Some(as_object(&to)));
                    }
                    shape.addAnimation_forKey(&a, Some(ns_string!("path")));
                }
                true
            }
            (Paint::Ring(from, was), Paint::Ring(to, stroke))
            | (Paint::Dial(from, was), Paint::Dial(to, stroke))
                if was == stroke && old.frame == *b =>
            {
                let Some(shape) = self.layer.downcast_ref::<CAShapeLayer>() else {
                    return false;
                };
                if let Some(tint) = &tint {
                    shape.setStrokeColor(Some(tint));
                }
                let end = shape.strokeEnd();
                shape.setStrokeEnd(*to);
                if !reduced && (from - to).abs() > 0.004 {
                    number_animation(shape, ns_string!("strokeEnd"), end, *to, 0.28)
                }
                true
            }
            (Paint::Aura, Paint::Aura) if old.frame == *b => {
                let clear = color(new.color).colorWithAlphaComponent(0.);
                self.blend(&color(new.color), &clear, reduced)
            }
            (Paint::Blend(was, _), Paint::Blend(r, to)) if was == r && old.frame == *b => {
                self.blend(&color(new.color), &color(to), reduced)
            }
            (Paint::Pill(_), Paint::Pill(r)) => {
                self.layer.setFrame(rect_of(b));
                self.layer.setCornerRadius(*r);
                if let Some(tint) = &tint {
                    self.layer.setBackgroundColor(Some(tint));
                }
                true
            }
            (Paint::Level, Paint::Level) => {
                self.layer.setFrame(rect_of(b));
                level(&self.layer, b);
                if let Some(tint) = &tint {
                    self.layer.setBackgroundColor(Some(tint));
                }
                if !reduced && (old.frame.w - b.w).abs() > 1.5 {
                    let key = ns_string!("bounds.size.width");
                    number_animation(&self.layer, key, old.frame.w, b.w, 0.28)
                }
                true
            }
            _ => false,
        }
    }
    fn blend(&self, from: &NSColor, to: &NSColor, reduced: bool) -> bool {
        let Some(layer) = self.layer.downcast_ref::<CAGradientLayer>() else {
            return false;
        };
        let colors = pair(from, to);
        // SAFETY: arrays of CGColor objects, for the property and its key path.
        unsafe {
            let old = layer.colors();
            layer.setColors(Some(&colors));
            if !reduced {
                let a = CABasicAnimation::animationWithKeyPath(Some(ns_string!("colors")));
                a.setFromValue(old.as_deref().map(|c| c.as_ref()));
                a.setToValue(Some(&colors));
                a.setDuration(0.18);
                layer.addAnimation_forKey(&a, Some(ns_string!("colors")));
            }
        }
        true
    }
}
fn pair(from: &NSColor, to: &NSColor) -> Retained<NSArray<AnyObject>> {
    let (from, to) = (from.CGColor(), to.CGColor());
    let colors: [&AnyObject; 2] = [(*from).as_ref(), (*to).as_ref()];
    NSArray::from_slice(&colors)
}

pub(super) fn clear(tiles: &mut Vec<Tile>) {
    for tile in tiles.drain(..) {
        tile.layer.removeFromSuperlayer()
    }
}

/// An empty level shows nothing. A tiny one never rounds past its own width.
fn level(layer: &CALayer, b: &scene::Box2) {
    layer.setCornerRadius(b.h.min(b.w) / 2.);
    layer.setHidden(b.w < 0.5);
}

use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGMutablePath as Path, CGPath};
use std::ptr::null;

/// The desktop behind an open notch, cut to the same outline.
struct Pane {
    host: Retained<NSView>,
    glass: Retained<NSView>,
    mask: Retained<CAShapeLayer>,
}

pub(super) struct Surface {
    pub(super) layout: Layout,
    body: Retained<CALayer>,
    /// Black at the camera, then clearer towards the bottom.
    veil: Retained<CAGradientLayer>,
    pane: Option<Pane>,
    /// Light under the pointer.
    glow: Retained<CALayer>,
    lit: RefCell<Option<scene::Box2>>,
    face: RefCell<Option<Face>>,
    tint: Cell<Option<[f64; 3]>>,
    mask: Retained<CAShapeLayer>,
    lockup: Retained<CALayer>,
    orb: Retained<CALayer>,
    card: Retained<CALayer>,
    art: Cover,
    tiles: RefCell<Vec<Tile>>,
    pub(super) scale: f64,
    refresh: f32,
    /// The resting notch: content on each side of the camera.
    beside: Retained<CALayer>,
    sleeve: Retained<CALayer>,
    /// The icon of an assistant on its card, over the neutral sign.
    badge: Retained<CALayer>,
    marks: RefCell<Vec<Tile>>,
    wing: RefCell<Option<Wing>>,
    awake: Cell<bool>,
    short: Cell<bool>,
    page: Cell<Option<usize>>,
}

pub(super) fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub(super) fn rect_of(b: &scene::Box2) -> NSRect {
    frame(b.x, b.y, b.w, b.h)
}

// Both states use the same path topology, relative to the expanded rectangle.
fn outline(mask: &CAShapeLayer, full: Size, size: Size) {
    let x = (full.w - size.w) * 0.5;
    let r = full.w - x;
    let y = full.h - size.h;
    let top = full.h;
    let lip = (size.h * 0.18).min(7.);
    let radius = (size.h * 0.44).min(22.);
    let l = x + lip;
    let b = r - lip;
    let path = Path::new();
    let p = Some(&*path);
    // SAFETY: path is live, exclusively constructed here, null means identity transform.
    unsafe {
        Path::move_to_point(p, null(), x, top);
        Path::add_quad_curve_to_point(p, null(), l, top, l, top - lip);
        Path::add_line_to_point(p, null(), l, y + radius);
        Path::add_quad_curve_to_point(p, null(), l, y, l + radius, y);
        Path::add_line_to_point(p, null(), b - radius, y);
        Path::add_quad_curve_to_point(p, null(), b, y, b, y + radius);
        Path::add_line_to_point(p, null(), b, top - lip);
        Path::add_quad_curve_to_point(p, null(), b, top, r, top);
    }
    Path::close_subpath(p);
    mask.setPath(Some(&path));
}

/// The brand orb. Raw 72 pixel coverage avoids loading an image decoder at launch.
fn mark() -> Retained<CALayer> {
    use objc2_core_graphics::*;
    const SIDE: usize = 72;
    static ORB: &[u8; SIDE * SIDE] = include_bytes!("../../packaging/orb.gray");
    let orb = CALayer::layer();
    orb.setFrame(frame(0., 3., 36., 36.));
    let image = CGColorSpace::new_device_rgb().and_then(|space| {
        // SAFETY: CoreGraphics allocates the rows. RGBA, 8 bits per channel.
        let ctx = unsafe {
            CGBitmapContextCreate(
                std::ptr::null_mut(),
                SIDE,
                SIDE,
                8,
                SIDE * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }?;
        let data = CGBitmapContextGetData(Some(&ctx)).cast::<u8>();
        if data.is_null() || CGBitmapContextGetBytesPerRow(Some(&ctx)) != SIDE * 4 {
            return None;
        }
        // SAFETY: the live context owns SIDE rows of SIDE * 4 bytes, not aliased here.
        let pixels = unsafe { std::slice::from_raw_parts_mut(data, SIDE * SIDE * 4) };
        for (pixel, &alpha) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(ORB) {
            let tint = |c: u32| (c * u32::from(alpha) / 255) as u8;
            *pixel = [tint(241), tint(241), tint(250), alpha];
        }
        CGBitmapContextCreateImage(Some(&ctx))
    });
    // SAFETY: only a retained CGImage is used as layer content.
    unsafe { orb.setContents(image.as_ref().map(|i| i.as_ref())) };
    orb
}

/// System faces only. Digits are rounded and all share the same width.
pub(super) fn typeface(size: f64, kind: Type) -> Retained<NSFont> {
    // SAFETY: weights and designs are constants of the system frameworks.
    unsafe {
        match kind {
            Type::Body => NSFont::systemFontOfSize_weight(size, NSFontWeightRegular),
            Type::Strong => NSFont::systemFontOfSize_weight(size, NSFontWeightSemibold),
            Type::Digits => {
                let font =
                    NSFont::monospacedDigitSystemFontOfSize_weight(size, NSFontWeightSemibold);
                font.fontDescriptor()
                    .fontDescriptorWithDesign(NSFontDescriptorSystemDesignRounded)
                    .and_then(|d| NSFont::fontWithDescriptor_size(&d, size))
                    .unwrap_or(font)
            }
        }
    }
}

pub(super) fn label(
    value: &NSString,
    scale: f64,
    size: f64,
    kind: Type,
    rect: NSRect,
) -> Retained<CATextLayer> {
    let layer = CATextLayer::layer();
    layer.setFrame(rect);
    layer.setContentsScale(scale);
    let font = typeface(size, kind);
    // SAFETY: NSFont is toll-free bridged to CTFont, which CATextLayer retains.
    unsafe {
        let font = Retained::as_ptr(&font).cast::<objc2_core_foundation::CFType>();
        layer.setFont(Some(&*font))
    }
    layer.setFontSize(size);
    layer.setForegroundColor(Some(&NSColor::whiteColor().CGColor()));
    // SAFETY: CATextLayer copies an NSString or attributed string.
    unsafe { layer.setString(Some(value)) };
    layer
}

fn ink(shape: &CAShapeLayer, tint: &str, solid: bool) {
    let tint = color(tint).CGColor();
    shape.setStrokeColor(Some(&tint));
    shape.setFillColor(solid.then_some(&*tint));
}

/// Copies portable steps into a system path. `place` changes the axes.
pub(super) fn path_of(
    steps: impl IntoIterator<Item = Step>,
    place: impl Fn(f64, f64) -> (f64, f64),
) -> CFRetained<Path> {
    let path = Path::new();
    let p = Some(&*path);
    // SAFETY: path is live and exclusive here. Null means identity transform.
    unsafe {
        for step in steps {
            match step {
                Step::Move([a, b]) => {
                    let (x, y) = place(a, b);
                    Path::move_to_point(p, null(), x, y)
                }
                Step::Line([a, b]) => {
                    let (x, y) = place(a, b);
                    Path::add_line_to_point(p, null(), x, y)
                }
                Step::Quad([a, b, c, d]) => {
                    let ((a, b), (x, y)) = (place(a, b), place(c, d));
                    Path::add_quad_curve_to_point(p, null(), a, b, x, y)
                }
                Step::Cubic([a, b, c, d, e, f]) => {
                    let ((a, b), (c, d), (x, y)) = (place(a, b), place(c, d), place(e, f));
                    Path::add_curve_to_point(p, null(), a, b, c, d, x, y)
                }
                Step::Close => Path::close_subpath(p),
            }
        }
    }
    path
}

/// Icons are drawn on a 24 point grid with y down.
fn trace(shape: &CAShapeLayer, icon: Icon, side: f64, tint: &str) {
    let k = side / 24.;
    let path = path_of(icon.steps(), |x, y| (x * k, side - y * k));
    shape.setPath(Some(&path));
    shape.setLineWidth(icon.stroke() * k);
    // SAFETY: constants supplied by QuartzCore.
    unsafe {
        shape.setLineCap(kCALineCapRound);
        shape.setLineJoin(kCALineJoinRound);
    }
    ink(shape, tint, icon.solid());
}

/// The real product, drawn by the system. Pixels match the screen exactly.
fn symbol(name: &str, pixels: f64, tint: &str) -> Option<Retained<CALayer>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    // SAFETY: the weight is a constant of the system framework.
    let shape = NSImageSymbolConfiguration::configurationWithPointSize_weight(pixels, unsafe {
        NSFontWeightRegular
    });
    let paint = NSImageSymbolConfiguration::configurationWithHierarchicalColor(&color(tint));
    let image =
        image.imageWithSymbolConfiguration(&shape.configurationByApplyingConfiguration(&paint))?;
    // SAFETY: a null rectangle asks for the natural size of the image.
    let bitmap =
        unsafe { image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }?;
    let layer = CALayer::layer();
    // SAFETY: a retained CGImage is documented layer content.
    unsafe {
        layer.setContents(Some(bitmap.as_ref()));
        layer.setContentsGravity(kCAGravityResizeAspect);
    }
    Some(layer)
}

fn ring(b: &scene::Box2, ratio: f64, stroke: f64, tint: &str) -> Retained<CAShapeLayer> {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let shape = CAShapeLayer::layer();
    let path = Path::new();
    let (cx, cy, r) = (b.w / 2., b.h / 2., (b.w - stroke) / 2.);
    // SAFETY: path is live and exclusive here. Null means identity transform.
    unsafe {
        Path::add_arc(
            Some(&path),
            null(),
            cx,
            cy,
            r,
            FRAC_PI_2,
            FRAC_PI_2 - TAU,
            true,
        );
        shape.setLineCap(kCALineCapRound);
    }
    shape.setPath(Some(&path));
    shape.setFillColor(None);
    shape.setStrokeColor(Some(&color(tint).CGColor()));
    shape.setLineWidth(stroke);
    shape.setStrokeEnd(ratio);
    shape
}

/// The system draws gradients on the GPU, without a bitmap per layer.
pub(super) fn gradient(from: &NSColor, to: &NSColor, radial: bool) -> Retained<CAGradientLayer> {
    let layer = CAGradientLayer::layer();
    // SAFETY: the array holds CGColor objects, as documented for this property.
    unsafe { layer.setColors(Some(&pair(from, to))) };
    if radial {
        // SAFETY: constant supplied by QuartzCore.
        layer.setType(unsafe { kCAGradientLayerRadial });
        layer.setStartPoint(NSPoint::new(0.5, 0.5));
        layer.setEndPoint(NSPoint::new(1., 1.));
    } else {
        layer.setStartPoint(NSPoint::new(0.5, 1.));
        layer.setEndPoint(NSPoint::new(0.5, 0.));
    }
    layer
}

pub(super) fn spring(key: &NSString) -> Retained<CASpringAnimation> {
    let a = CASpringAnimation::animationWithKeyPath(Some(key));
    a.setMass(1.);
    a.setStiffness(340.);
    a.setDamping(32.);
    if settings::on("Fast") {
        a.setStiffness(640.);
        a.setDamping(46.);
    }
    a.setDuration(a.settlingDuration());
    a
}

pub(super) fn number_animation(layer: &CALayer, key: &NSString, from: f64, to: f64, duration: f64) {
    let a = CABasicAnimation::animationWithKeyPath(Some(key));
    // SAFETY: used only for scalar properties and their key paths.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
            kCAMediaTimingFunctionEaseOut,
        )));
    }
    a.setDuration(duration);
    layer.addAnimation_forKey(&a, Some(key));
}

impl Surface {
    pub(super) fn new(view: &NSView, layout: Layout, scale: f64) -> Self {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let host = CALayer::layer();
        host.setContentsScale(scale);
        view.setLayer(Some(&host));
        view.setWantsLayer(true);
        let body = CALayer::layer();
        let mask = CAShapeLayer::layer();
        let open = layout.open;
        mask.setFrame(frame(0., 0., open.w, open.h));
        mask.setContentsScale(scale);
        outline(&mask, open, layout.closed);
        // SAFETY: mask belongs only to body, never added as a sublayer.
        unsafe { body.setMask(Some(&mask)) };
        host.addSublayer(&body);
        let veil = CAGradientLayer::layer();
        veil.setStartPoint(NSPoint::new(0.5, 1.));
        veil.setEndPoint(NSPoint::new(0.5, 0.));
        body.addSublayer(&veil);
        let pane = view
            .window()
            .and(unsafe { view.superview() })
            .filter(|_| glass::allowed())
            .map(|parent| Pane::new(view, &parent, layout, scale));
        let lockup = CALayer::layer();
        let compact = open.w < 232.;
        let w = if compact { 96. } else { 200. };
        lockup.setFrame(frame(
            ((open.w - w) * 0.5).round(),
            ((open.h - layout.closed.h - 42.) * 0.5).round(),
            w,
            42.,
        ));
        lockup.setOpacity(0.);
        let orb = mark();
        lockup.addSublayer(&orb);
        lockup.addSublayer(&label(
            ns_string!("Nox"),
            scale,
            19.,
            Type::Strong,
            frame(46., if compact { 9. } else { 18. }, w - 46., 24.),
        ));
        if !compact {
            let tag = label(
                ns_string!("Less memory. More magic."),
                scale,
                11.,
                Type::Body,
                frame(46., 1., 154., 15.),
            );
            tag.setOpacity(0.72);
            lockup.addSublayer(&tag);
        }
        body.addSublayer(&lockup);
        let card = CALayer::layer();
        card.setFrame(frame(0., 0., open.w, scene::LANE));
        body.addSublayer(&card);
        let art = Cover::new(&scene::COVER, scene::COVER_RADIUS, false);
        card.addSublayer(&art.stand);
        let badge = CALayer::layer();
        badge.setMasksToBounds(true);
        badge.setZPosition(1.);
        card.addSublayer(&badge);
        let glow = CALayer::layer();
        glow.setZPosition(2.);
        glow.setOpacity(0.);
        glow.setBackgroundColor(Some(&color("FFFFFF26").CGColor()));
        card.addSublayer(&glow);
        let beside = CALayer::layer();
        beside.setOpacity(0.);
        body.addSublayer(&beside);
        let sleeve = CALayer::layer();
        sleeve.setFrame(rect_of(&wing::cover(layout.closed)));
        sleeve.setCornerRadius(5.);
        sleeve.setMasksToBounds(true);
        sleeve.setZPosition(1.);
        beside.addSublayer(&sleeve);
        let s = Self {
            scale,
            refresh: view
                .window()
                .and_then(|w| w.screen())
                .map_or(60., |s| s.maximumFramesPerSecond().clamp(1, 120) as f32),
            card,
            art,
            tiles: RefCell::new(Vec::new()),
            beside,
            sleeve,
            badge,
            marks: RefCell::new(Vec::new()),
            wing: RefCell::new(None),
            awake: Cell::new(false),
            short: Cell::new(false),
            page: Cell::new(None),
            layout,
            body,
            veil,
            pane,
            glow,
            lit: RefCell::new(None),
            face: RefCell::new(None),
            tint: Cell::new(None),
            mask,
            lockup,
            orb,
        };
        s.shade();
        s.place(layout.closed);
        CATransaction::commit();
        s
    }
    pub(super) fn rest(&self) -> Size {
        let mut size = self.layout.closed;
        if let Some(wing) = &*self.wing.borrow() {
            size.w += 2. * wing.side()
        }
        size
    }
    pub(super) fn fits(&self, wing: &Wing) -> bool {
        wing.side() * 2. <= self.layout.open.w - self.layout.closed.w
    }
    /// Alerts use a shorter panel. Returns whether the outline must follow.
    pub(super) fn shorten(&self, short: bool) -> bool {
        let changed = self.short.replace(short) != short;
        if changed {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            self.shade();
            CATransaction::commit();
        }
        changed
    }
    /// The gradient ends at the lower edge of what is open.
    fn shade(&self) {
        let (open, full) = (self.layout.open, self.full());
        let camera = (self.layout.closed.h / full.h).min(1.);
        self.veil
            .setFrame(frame(0., open.h - full.h, open.w, full.h));
        let clear = self.pane.is_some();
        let steps = [1., 0.95, 0.82, 0.62, 0.44, 0.34];
        let alpha = |i: usize| if clear { steps[i] } else { 1. };
        let mut colors = vec![NSColor::blackColor().CGColor()];
        let mut stops = vec![NSNumber::numberWithDouble(0.)];
        for i in 0..steps.len() {
            let at = camera + (1. - camera) * i as f64 / (steps.len() - 1) as f64;
            stops.push(NSNumber::numberWithDouble(at));
            let black = NSColor::blackColor().colorWithAlphaComponent(alpha(i));
            colors.push(black.CGColor());
        }
        let colors: Vec<&AnyObject> = colors.iter().map(|c| (**c).as_ref()).collect();
        // SAFETY: the array holds CGColor objects, as documented for this property.
        unsafe { self.veil.setColors(Some(&NSArray::from_slice(&colors))) };
        self.veil
            .setLocations(Some(&NSArray::from_retained_slice(&stops)));
        if let Some(pane) = &self.pane {
            // The lip at the top of the outline stays outside.
            pane.glass
                .setFrame(frame(7., open.h - full.h, open.w - 14., full.h));
        }
    }
    /// Light behind the control under the pointer.
    pub(super) fn hover(&self, point: Option<(f64, f64)>, reduced: bool) {
        let spot = point.and_then(|(x, y)| {
            let face = self.face.borrow();
            scene::hover(self.layout.open.w, face.as_ref()?, x, y)
        });
        let old = self.lit.replace(spot.clone());
        if old == spot {
            return;
        }
        light(&self.glow, old.as_ref(), spot.as_ref(), reduced);
    }
    pub(super) fn is_short(&self) -> bool {
        self.short.get()
    }
    fn full(&self) -> Size {
        let mut size = self.layout.open;
        if self.short.get() {
            size.h = (size.h - scene::LANE + scene::HUD).max(self.layout.closed.h)
        }
        size
    }
    /// Content beside the camera. Returns whether the resting size changed.
    /// A new kind slides out of the camera, a new value replaces the old one.
    pub(super) fn wings(
        &self,
        wing: Option<Wing>,
        open: bool,
        media: &media::Transport,
        reduced: bool,
        quiet: bool,
    ) -> bool {
        let wing = wing.filter(|w| self.fits(w));
        let before = self.rest();
        let old = self.wing.replace(wing.clone());
        let changed = self.rest() != before;
        let Some(wing) = wing.filter(|_| !open) else {
            self.sleep(reduced);
            return changed;
        };
        let image = picture(wing.mark, media);
        let picture = image.as_deref().map(|image| image.as_ref() as &AnyObject);
        // SAFETY: only a retained CGImage is used as layer content.
        unsafe { self.sleeve.setContents(picture) };
        let kept = self.awake.replace(true) && old.as_ref().is_some_and(|o| o.same_kind(&wing));
        if kept && old.as_ref() == Some(&wing) {
            // The picture often arrives after the title. Only the colour is new then.
            dye(&self.marks.borrow(), media.accent());
            return changed;
        }
        let size = self.rest();
        let open = self.layout.open;
        self.beside.setFrame(frame(
            (open.w - size.w) / 2.,
            open.h - size.h,
            size.w,
            size.h,
        ));
        let mut tiles = self.marks.borrow_mut();
        if !kept {
            self.beside.removeAllAnimations();
            self.beside.setOpacity(1.);
            clear(&mut tiles);
        }
        let nodes = wing.draw(self.layout.closed);
        sync(&self.beside, &mut tiles, nodes, self.scale, reduced);
        dye(&tiles, media.accent());
        if reduced || quiet {
            return changed;
        }
        let middle = size.w / 2.;
        let slide = ns_string!("transform.translation.x");
        if !kept {
            for tile in tiles.iter() {
                let from = if tile.node.frame.x < middle {
                    14.
                } else {
                    -14.
                };
                number_animation(&tile.layer, slide, from, 0., 0.34);
                number_animation(&tile.layer, ns_string!("opacity"), 0., 1., 0.26);
            }
            number_animation(&self.sleeve, slide, 14., 0., 0.34);
        }
        if let Mark::Lock(_) = wing.mark {
            let a = spring(ns_string!("transform.scale"));
            a.setDamping(15.);
            a.setDuration(a.settlingDuration());
            // SAFETY: scalar values for a scalar key path.
            unsafe {
                a.setFromValue(Some(&NSNumber::numberWithDouble(if kept {
                    1.22
                } else {
                    0.6
                })));
                a.setToValue(Some(&NSNumber::numberWithDouble(1.)));
            }
            for tile in tiles.iter() {
                tile.layer.addAnimation_forKey(&a, Some(ns_string!("beat")));
            }
        }
        changed
    }
    /// Fades the wings and stops their movement. Nothing repeats out of sight.
    fn sleep(&self, reduced: bool) {
        if !self.awake.replace(false) {
            return;
        }
        for tile in self.marks.borrow().iter() {
            tile.layer.removeAnimationForKey(ns_string!("wave"))
        }
        self.beside.setOpacity(0.);
        if !reduced {
            number_animation(&self.beside, ns_string!("opacity"), 1., 0., 0.11)
        }
    }
    /// Frees hidden content once every movement is over.
    pub(super) fn rested(&self) {
        if let Some(pane) = &self.pane {
            pane.host.setHidden(true)
        }
        if !self.awake.get() {
            // SAFETY: an empty layer needs no content.
            unsafe { self.sleeve.setContents(None) };
            for tile in self.marks.borrow_mut().drain(..) {
                tile.layer.removeFromSuperlayer()
            }
        }
    }
    pub(super) fn cover(&self, face: &Face, m: &media::Transport, reduced: bool) {
        if face.page != Page::Music || self.layout.open.w < 240. {
            return;
        }
        self.tint.set(m.accent());
        // A card that opens takes the picture as it is.
        let still = reduced || self.page.get().is_none();
        let turn = if still { Turn::Still } else { m.turn.get() };
        self.art.show(m.cover.borrow().as_deref(), turn)
    }
    /// The small cover beside the camera grows into the one of the card.
    fn grow(&self) {
        let from = {
            let wing = self.wing.borrow();
            let Some(wing) = wing.as_ref().filter(|w| w.mark == Mark::Cover) else {
                return;
            };
            let b = wing::cover(self.layout.closed);
            let open = self.layout.open;
            let w = self.layout.closed.w + 2. * wing.side();
            scene::Box2 {
                x: (open.w - w) / 2. + b.x,
                y: open.h - self.layout.closed.h + b.y,
                ..b
            }
        };
        let to = &scene::COVER;
        let pairs = [
            (
                ns_string!("transform.translation.x"),
                from.x + from.w / 2. - to.x - to.w / 2.,
                0.,
            ),
            (
                ns_string!("transform.translation.y"),
                from.y + from.h / 2. - to.y - to.h / 2.,
                0.,
            ),
            (ns_string!("transform.scale"), from.w / to.w, 1.),
        ];
        for (key, from, to) in pairs {
            spring_animation(&self.art.stand, key, from, to)
        }
    }
    /// Puts the icon of the installed app exactly over the neutral sign.
    fn sign(&self, face: Option<&Face>) {
        let place = face.and_then(Face::badge);
        let image = face.and_then(|f| assistant::picture(f.agent?));
        let picture = image.as_deref().map(|image| image.as_ref() as &AnyObject);
        // SAFETY: only a retained CGImage is used as layer content.
        unsafe { self.badge.setContents(picture) };
        self.badge.setHidden(picture.is_none());
        if let Some((b, round)) = place {
            self.badge.setFrame(rect_of(&b));
            self.badge.setCornerRadius(round);
        }
    }
    pub(super) fn paint(&self, face: Option<&Face>, reduced: bool) {
        if face.is_none_or(|f| f.banner || f.page != Page::Music) {
            self.art.clear()
        }
        self.face.replace(face.cloned());
        self.sign(face);
        let Some(face) = face else {
            self.card.setHidden(true);
            self.page.set(None);
            for tile in self.tiles.borrow_mut().drain(..) {
                tile.layer.removeFromSuperlayer()
            }
            return;
        };
        self.lockup.removeAllAnimations();
        self.lockup.setOpacity(0.);
        self.card.setHidden(false);
        let reversing = self.card.opacity() == 0.;
        let prior = if reversing {
            unsafe { self.card.presentationLayer() }.map_or(0., |p| f64::from(p.opacity()))
        } else {
            0.
        };
        self.card.setOpacity(1.);
        let mut tiles = self.tiles.borrow_mut();
        let nodes = scene::draw(self.layout.open.w, face);
        // Alerts, then one place per page. A new card enters from its own side.
        let place = if face.banner {
            0
        } else {
            1 + Page::ALL.iter().position(|p| *p == face.page).unwrap_or(0)
        };
        let old = self.page.replace(Some(place));
        let refresh = old != Some(place);
        while tiles.len() > nodes.len() {
            if let Some(tile) = tiles.pop() {
                tile.layer.removeFromSuperlayer()
            }
        }
        let still = reduced || refresh;
        for (i, node) in nodes.into_iter().enumerate() {
            if let Some(tile) = tiles.get_mut(i) {
                let from = tile.node.frame.x;
                if tile.update(&node, still) {
                    // The tab capsule glides to the selected page.
                    if i == 1 && !reduced && !face.banner && from != node.frame.x && old != Some(0)
                    {
                        let a = spring(ns_string!("transform.translation.x"));
                        // SAFETY: scalar values for a scalar key path.
                        unsafe {
                            let from = NSNumber::numberWithDouble(from - node.frame.x);
                            a.setFromValue(Some(&from));
                            a.setToValue(Some(&NSNumber::numberWithDouble(0.)));
                        }
                        tile.layer
                            .addAnimation_forKey(&a, Some(ns_string!("glide")));
                    }
                    tile.node = node;
                    continue;
                }
            }
            let layer = build(&node, i, reduced, self.scale);
            if i < tiles.len() {
                // SAFETY: every tile remains a direct child of card until removed.
                // Keep backgrounds behind reused foreground layers across pages.
                unsafe { self.card.replaceSublayer_with(&tiles[i].layer, &layer) };
                tiles[i] = Tile { node, layer }
            } else {
                self.card.addSublayer(&layer);
                tiles.push(Tile { node, layer })
            }
        }
        dye(&tiles, self.tint.get());
        if refresh {
            // The control under the pointer is another one now.
            self.lit.take();
            self.glow.setOpacity(0.);
        }
        if reduced {
            return;
        }
        if old.is_none() && face.live() {
            self.grow()
        }
        if old.is_none() || reversing {
            number_animation(&self.card, ns_string!("opacity"), prior, 1., 0.19)
        }
        if !refresh {
            return;
        }
        let (key, shift) = match old {
            Some(from) if from > 0 && place > 0 => (
                ns_string!("transform.translation.x"),
                if place > from { 18. } else { -18. },
            ),
            _ => (ns_string!("transform.translation.y"), 9.),
        };
        let header = if face.banner { 0 } else { scene::HEADER };
        for tile in tiles.iter().skip(header) {
            let l = &tile.layer;
            number_animation(l, key, shift, 0., 0.32);
            if old.is_some() {
                number_animation(l, ns_string!("opacity"), 0., 1., 0.24);
            }
            match tile.node.paint {
                Paint::Ring(end, _) if end < 1. => {
                    number_animation(l, ns_string!("strokeEnd"), 0., end, 0.62)
                }
                Paint::Level => {
                    let w = tile.node.frame.w;
                    number_animation(l, ns_string!("bounds.size.width"), 0., w, 0.52)
                }
                _ => {}
            }
        }
        if key.isEqualToString(ns_string!("transform.translation.x")) {
            number_animation(&self.art.stand, key, shift, 0., 0.32);
            number_animation(&self.badge, key, shift, 0., 0.32)
        }
    }
    /// Uses the full refresh rate of a fast screen, except on a low power budget.
    pub(super) fn smooth(&self, a: &CAAnimation) {
        if self.refresh > 60. && !settings::on("SavePower") {
            a.setPreferredFrameRateRange(CAFrameRateRange {
                minimum: 60.,
                maximum: self.refresh,
                preferred: self.refresh,
            });
        }
    }
}

/// The picture that takes the place of the cover beside the camera.
pub(super) fn picture(mark: Mark, media: &media::Transport) -> Option<cover::Picture> {
    match mark {
        Mark::Cover => media.cover.borrow().clone(),
        Mark::App(source) => assistant::picture(source),
        _ => None,
    }
}
/// One layer for one drawn element.
fn build(node: &Node, i: usize, reduced: bool, scale: f64) -> Retained<CALayer> {
    let b = &node.frame;
    let f = rect_of(b);
    let flat = |radius: f64| {
        let l = CALayer::layer();
        l.setFrame(f);
        l.setCornerRadius(radius);
        l.setBackgroundColor(Some(&color(node.color).CGColor()));
        l
    };
    match &node.paint {
        Paint::Text(t, size, align, kind) => {
            let l = label(&NSString::from_str(t), scale, *size, *kind, f);
            l.setForegroundColor(Some(&color(node.color).CGColor()));
            // SAFETY: constants supplied by QuartzCore.
            unsafe {
                l.setTruncationMode(kCATruncationEnd);
                match align {
                    Align::Left => {}
                    Align::Center => l.setAlignmentMode(kCAAlignmentCenter),
                    Align::Right => l.setAlignmentMode(kCAAlignmentRight),
                }
            }
            l.into_super()
        }
        Paint::Icon(icon) => {
            if let Some(l) = icon
                .symbol()
                .and_then(|name| symbol(name, b.w * scale, node.color))
            {
                l.setFrame(f);
                return l;
            }
            let l = CAShapeLayer::layer();
            l.setFrame(f);
            trace(&l, *icon, b.w, node.color);
            l.into_super()
        }
        Paint::Ring(ratio, stroke) => {
            let l = ring(b, *ratio, *stroke, node.color);
            l.setFrame(f);
            l.into_super()
        }
        Paint::Dial(ratio, stroke) => {
            let l = ring(b, *ratio, *stroke, node.color);
            let turn = std::f64::consts::PI * (b.w - stroke) / scene::DASHES as f64;
            let (dash, space) = (turn * scene::DASH, turn * (1. - scene::DASH));
            let pattern = [dash, space].map(NSNumber::numberWithDouble);
            // SAFETY: constant supplied by QuartzCore. Round ends would close
            // the space between dashes.
            unsafe { l.setLineCap(kCALineCapButt) };
            l.setLineDashPattern(Some(&NSArray::from_retained_slice(&pattern)));
            // The top is in the middle of a space.
            l.setLineDashPhase(dash + space / 2.);
            l.setFrame(f);
            l.into_super()
        }
        Paint::Aura => {
            let tint = color(node.color);
            let l = gradient(&tint, &tint.colorWithAlphaComponent(0.), true);
            l.setFrame(f);
            l.into_super()
        }
        Paint::Blend(r, to) => {
            let l = gradient(&color(node.color), &color(to), false);
            l.setFrame(f);
            l.setCornerRadius(*r);
            l.into_super()
        }
        Paint::Pill(r) => flat(*r),
        Paint::Level => {
            let l = flat(0.);
            level(&l, b);
            // Grow from the left edge. Setting the frame again keeps it there.
            l.setAnchorPoint(NSPoint::new(0., 0.5));
            l.setFrame(f);
            l
        }
        Paint::Wave(playing) => {
            let l = flat(b.w / 2.);
            if *playing && !reduced && !settings::on("SavePower") {
                let a =
                    CABasicAnimation::animationWithKeyPath(Some(ns_string!("transform.scale.y")));
                // SAFETY: scalar values for a scalar key path.
                unsafe {
                    a.setFromValue(Some(&NSNumber::numberWithFloat(0.35)));
                    a.setToValue(Some(&NSNumber::numberWithFloat(1.)))
                }
                a.setDuration(0.26 + 0.047 * ((i * 7) % 5) as f64);
                a.setAutoreverses(true);
                a.setRepeatCount(f32::MAX);
                // Bars need no high refresh rate. The display can slow down.
                a.setPreferredFrameRateRange(CAFrameRateRange {
                    minimum: 12.,
                    maximum: 30.,
                    preferred: 24.,
                });
                l.addAnimation_forKey(&a, Some(ns_string!("wave")));
            }
            l
        }
    }
}
/// Brings a layer to a new drawing. Same kinds in the same order keep their layers.
pub(super) fn sync(
    host: &CALayer,
    tiles: &mut Vec<Tile>,
    nodes: Vec<Node>,
    scale: f64,
    reduced: bool,
) {
    for tile in tiles.drain(nodes.len().min(tiles.len())..) {
        tile.layer.removeFromSuperlayer()
    }
    for (i, node) in nodes.into_iter().enumerate() {
        match tiles.get_mut(i) {
            Some(tile) if tile.update(&node, reduced) => tile.node = node,
            Some(tile) => {
                let layer = build(&node, i, reduced, scale);
                // SAFETY: every tile stays a direct child of its host.
                unsafe { host.replaceSublayer_with(&tile.layer, &layer) };
                *tile = Tile { node, layer }
            }
            None => {
                let layer = build(&node, i, reduced, scale);
                host.addSublayer(&layer);
                tiles.push(Tile { node, layer })
            }
        }
    }
}
/// Sound bars take a colour of the cover, or their own without one.
pub(super) fn dye(tiles: &[Tile], tint: Option<[f64; 3]>) {
    for tile in tiles {
        if matches!(tile.node.paint, Paint::Wave(_)) {
            let tint = tint.map_or_else(|| color(tile.node.color), |c| rgb(c, 1.));
            let tint = tint.CGColor();
            tile.layer.setBackgroundColor(Some(&tint))
        }
    }
}
/// Moves or fades the light behind a control.
pub(super) fn light(
    glow: &CALayer,
    old: Option<&scene::Box2>,
    new: Option<&scene::Box2>,
    reduced: bool,
) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    if let Some(b) = new {
        glow.setFrame(rect_of(b));
        glow.setCornerRadius((b.h.min(b.w) / 2.).min(20.));
    }
    let (from, to) = (glow.opacity(), if new.is_some() { 1. } else { 0. });
    glow.setOpacity(to);
    if !reduced {
        number_animation(glow, ns_string!("opacity"), from.into(), to.into(), 0.16);
        if old.is_none() && new.is_some() {
            number_animation(glow, ns_string!("transform.scale"), 0.8, 1., 0.18)
        }
    }
    CATransaction::commit();
}
pub(super) fn spring_animation(layer: &CALayer, key: &NSString, from: f64, to: f64) {
    let a = spring(key);
    // SAFETY: used only for scalar properties and their key paths.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
    }
    layer.addAnimation_forKey(&a, Some(key));
}

impl Pane {
    fn new(view: &NSView, parent: &NSView, layout: Layout, scale: f64) -> Self {
        let (mtm, open) = (view.mtm(), layout.open);
        let all = frame(0., 0., open.w, open.h);
        let host = NSView::initWithFrame(NSView::alloc(mtm), all);
        host.setWantsLayer(true);
        let mask = CAShapeLayer::layer();
        mask.setFrame(all);
        mask.setContentsScale(scale);
        outline(&mask, open, layout.closed);
        if let Some(layer) = host.layer() {
            // SAFETY: mask belongs only to this layer, never added as a sublayer.
            unsafe { layer.setMask(Some(&mask)) }
        }
        let glass = glass::pane(mtm, all, 22.);
        host.addSubview(&glass);
        host.setHidden(true);
        parent.addSubview_positioned_relativeTo(&host, NSWindowOrderingMode::Below, Some(view));
        Self { host, glass, mask }
    }
}

impl Surface {
    pub(super) fn place(&self, size: Size) {
        let open = self.layout.open;
        if let Some(pane) = &self.pane {
            pane.host
                .setFrameOrigin(NSPoint::new((size.w - open.w) * 0.5, size.h - open.h))
        }
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.body.setFrame(frame(
            (size.w - open.w) * 0.5,
            size.h - open.h,
            open.w,
            open.h,
        ));
        CATransaction::commit();
    }
    pub(super) fn transition(&self, open: bool, reduced: bool, intro: bool) -> f64 {
        // SAFETY: presentation snapshots are read on the main thread only.
        let prior = unsafe { self.mask.presentationLayer() }
            .and_then(|layer| layer.downcast::<CAShapeLayer>().ok())
            .and_then(|mask| mask.path())
            .or_else(|| self.mask.path());
        let alpha = unsafe { self.lockup.presentationLayer() }
            .map_or(self.lockup.opacity(), |l| l.opacity());
        let target = if open { self.full() } else { self.rest() };
        outline(&self.mask, self.layout.open, target);
        if let Some(pane) = &self.pane {
            outline(&pane.mask, self.layout.open, target);
            if open {
                pane.host.setHidden(false)
            }
        }
        let end = if intro { 1. } else { 0. };
        self.lockup.setOpacity(end as f32);
        if reduced {
            self.mask.removeAllAnimations();
            if let Some(pane) = &self.pane {
                pane.mask.removeAllAnimations();
                pane.host.setHidden(!open)
            }
            self.lockup.removeAllAnimations();
            self.orb.removeAllAnimations();
            return 0.;
        }
        if !open && !self.card.isHidden() {
            let alpha = unsafe { self.card.presentationLayer() }
                .map_or(self.card.opacity(), |p| p.opacity());
            self.card.setOpacity(0.);
            number_animation(&self.card, ns_string!("opacity"), alpha.into(), 0., 0.105);
        }
        let a = spring(ns_string!("path"));
        self.smooth(&a);
        if let (Some(from), Some(to)) = (prior, self.mask.path()) {
            // SAFETY: Core Animation takes CGPath objects for CAShapeLayer.path.
            // These are retained CF objects of the same type and path topology.
            unsafe {
                a.setFromValue(Some(as_object(&from)));
                a.setToValue(Some(as_object(&to)));
            }
            self.mask.addAnimation_forKey(&a, Some(ns_string!("path")));
            if let Some(pane) = &self.pane {
                pane.mask.addAnimation_forKey(&a, Some(ns_string!("path")))
            }
        }
        number_animation(
            &self.lockup,
            ns_string!("opacity"),
            alpha.into(),
            end,
            if open { 0.26 } else { 0.09 },
        );
        if intro {
            number_animation(&self.orb, ns_string!("transform.scale"), 0.48, 1., 0.38);
        }
        a.duration()
    }
}

pub(super) fn as_object(path: &CGPath) -> &AnyObject {
    path.as_ref()
}

pub(super) fn color(hex: &str) -> Retained<NSColor> {
    let c = u32::from_str_radix(hex, 16).unwrap_or(0xffffff);
    // Six digits are opaque. Two more give the alpha.
    let c = if hex.len() > 6 { c } else { c << 8 | 255 };
    let channel = |shift: u32| f64::from((c >> shift) & 255) / 255.;
    rgb([channel(24), channel(16), channel(8)], channel(0))
}
pub(super) fn rgb([r, g, b]: [f64; 3], alpha: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, alpha)
}

/// Dedicated build only. Draw Nox layers offscreen, never the user's desktop.
#[cfg(feature = "gallery")]
pub(super) fn render_gallery() -> Option<()> {
    use objc2_core_foundation::{CFString, CFURL};
    use objc2_core_graphics::*;
    use objc2_image_io::CGImageDestination;
    let mtm = MainThreadMarker::new()?;
    let _app = NSApplication::sharedApplication(mtm);
    let layout = Screen {
        x: 0.,
        top: 982.,
        size: Size { w: 1512., h: 982. },
        inset: 32.,
        gap: Some((664., 848.)),
        scale: 2.,
    }
    .layout(true)?;
    let dir = std::env::current_dir().ok()?.join("nox-gallery");
    std::fs::create_dir(&dir).ok()?;
    let space = CGColorSpace::new_device_rgb()?;
    let w = layout.open.w;
    let h = layout.open.h;
    let scenes = nox::gallery::scenes();
    let export = |surface: &Surface, beads: &[Retained<CALayer>], name: &str| -> Option<()> {
        let Size { w, h } = surface.layout.open;
        // SAFETY: CoreGraphics allocates its own data. RGBA 8 bits per channel.
        let ctx = unsafe {
            CGBitmapContextCreate(
                std::ptr::null_mut(),
                w as usize * 2,
                h as usize * 2,
                8,
                0,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }?;
        CGContext::scale_ctm(Some(&ctx), 2., 2.);
        CGContext::clear_rect(Some(&ctx), frame(0., 0., w, h));
        for tile in surface
            .tiles
            .borrow()
            .iter()
            .chain(surface.marks.borrow().iter())
        {
            tile.layer.displayIfNeeded()
        }
        // The notch covers the root of a bubble that leaves it.
        for bead in beads {
            bead.renderInContext(&ctx)
        }
        surface.body.renderInContext(&ctx);
        // Validate the active pixels before encoding, excluding row padding.
        let stride = CGBitmapContextGetBytesPerRow(Some(&ctx));
        let height = CGBitmapContextGetHeight(Some(&ctx));
        let ptr = CGBitmapContextGetData(Some(&ctx));
        if ptr.is_null() || stride < (w as usize) * 8 || height == 0 {
            return None;
        }
        // SAFETY: CGContext owns the bitmap until this iteration ends. No
        // changes to the context occur while reading the initialized rows.
        let visible = (0..height)
            .map(|row| {
                let pixels = unsafe {
                    std::slice::from_raw_parts(ptr.cast::<u8>().add(row * stride), w as usize * 8)
                };
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[1] > 100 && p[2] > 100)
                    .count()
            })
            .sum::<usize>();
        if visible < 50 {
            eprintln!("Empty scene {name}");
            return None;
        }

        let image = CGBitmapContextCreateImage(Some(&ctx))?;
        let path = CFURL::from_file_path(dir.join(format!("{name}.png")))?;
        // SAFETY: single PNG image, no options dictionary.
        unsafe {
            let out =
                CGImageDestination::with_url(&path, &CFString::from_str("public.png"), 1, None)?;
            out.add_image(&image, None);
            if !out.finalize() {
                return None;
            }
        }
        Some(())
    };
    for (i, face) in std::iter::once(None)
        .chain(scenes.iter().map(|(_, f)| Some(f)))
        .enumerate()
    {
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame(0., 0., w, h));
        let surface = Surface::new(&view, layout, 2.);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        surface.place(layout.open);
        surface.shorten(face.is_some_and(|f| f.banner));
        surface.transition(true, true, face.is_none());
        surface.paint(face, true);
        if let Some(f) = face.filter(|f| f.title == "16:32") {
            let mut tick = f.clone();
            tick.title = "16:31".into();
            tick.ratio += 1. / 1500.;
            let before: Vec<_> = surface
                .tiles
                .borrow()
                .iter()
                .map(|t| t.layer.clone())
                .collect();
            surface.paint(Some(&tick), true);
            let tiles = surface.tiles.borrow();
            assert_eq!(before.len(), tiles.len());
            assert!(
                before
                    .iter()
                    .zip(tiles.iter())
                    .all(|(a, t)| std::ptr::eq(&**a, &*t.layer))
            );
            drop(tiles);
            surface.paint(face, true);
        }
        CATransaction::commit();
        export(&surface, &[], &format!("{:02}", i + 1))?;
    }
    for (i, (name, wing)) in nox::gallery::wings().into_iter().enumerate() {
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame(0., 0., w, h));
        let surface = Surface::new(&view, layout, 2.);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        surface.wings(Some(wing), false, &media::Transport::default(), true, true);
        surface.place(layout.open);
        surface.transition(false, true, false);
        CATransaction::commit();
        println!("wing {:02} {name}", i + 1);
        export(&surface, &[], &format!("wing-{:02}", i + 1))?;
    }
    for (i, scene) in nox::gallery::bubbles().into_iter().enumerate() {
        // Bubbles reach further than an open card: the canvas is larger here.
        let mut layout = scene.layout;
        layout.open.w = 480.;
        let open = layout.open;
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame(0., 0., open.w, open.h));
        let surface = Surface::new(&view, layout, 2.);
        let media = media::Transport::default();
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        surface.wings(scene.row.wing.clone(), false, &media, true, true);
        surface.place(open);
        surface.transition(false, true, false);
        let beads = bubble::still(mtm, &surface, &scene.row, scene.out);
        CATransaction::commit();
        println!("bubble {:02} {}", i + 1, scene.name);
        export(&surface, &beads, &format!("bubble-{:02}", i + 1))?;
    }
    settings::render_gallery(mtm, &dir)
}
