//! Static layer tree. Core Animation owns interpolation, including the intro.
//! No display link, frame callback or window-sized captured textures.
use super::*;
use nox::scene::{self, Face, Node, Paint};
struct Tile {
    node: Node,
    layer: Retained<CALayer>,
}

impl Tile {
    // On a running clock or progress update, retain the text layer, font
    // and backing geometry. Do not retain tiles once the panel is closed.
    fn update(&self, new: &Node) -> bool {
        if &self.node == new {
            return true;
        }
        if self.node.color != new.color {
            return false;
        }
        let b = &new.frame;
        match (&self.node.paint, &new.paint) {
            (Paint::Text(_, size, center), Paint::Text(text, pt, aligned))
                if size == pt && center == aligned && self.node.frame == *b =>
            {
                let Some(label) = self.layer.downcast_ref::<CATextLayer>() else {
                    return false;
                };
                // SAFETY: CATextLayer copies the supplied NSString.
                unsafe { label.setString(Some(&NSString::from_str(text))) };
                true
            }
            (Paint::Pill(_), Paint::Pill(r)) => {
                self.layer.setFrame(frame(b.x, b.y, b.w, b.h));
                self.layer.setCornerRadius(*r);
                true
            }
            _ => false,
        }
    }
}

use objc2_core_graphics::{CGMutablePath as Path, CGPath};
use std::ptr::null;

pub(super) struct Surface {
    layout: Layout,
    body: Retained<CALayer>,
    mask: Retained<CAShapeLayer>,
    lockup: Retained<CALayer>,
    orb: Retained<CALayer>,
    card: Retained<CALayer>,
    art: Retained<CALayer>,
    tiles: RefCell<Vec<Tile>>,
    scale: f64,
    refresh: f32,
    badge: Retained<CATextLayer>,
    dot: Retained<CALayer>,
    compact: Cell<bool>,
}

fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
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

fn label(value: &NSString, scale: f64, size: f64, rect: NSRect) -> Retained<CATextLayer> {
    let layer = CATextLayer::layer();
    layer.setFrame(rect);
    layer.setContentsScale(scale);
    let font = if size >= 15. {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    let name = objc2_core_foundation::CFString::from_str(&font.fontName().to_string());
    // SAFETY: CATextLayer accepts a PostScript font name as CFString.
    unsafe { layer.setFont(Some(name.as_ref())) }
    layer.setFontSize(size);
    layer.setForegroundColor(Some(&NSColor::whiteColor().CGColor()));
    // SAFETY: CATextLayer copies an NSString or attributed string.
    unsafe { layer.setString(Some(value)) };
    layer
}

fn spring(key: &NSString) -> Retained<CASpringAnimation> {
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

fn number_animation(layer: &CALayer, key: &NSString, from: f32, to: f32, duration: f64) {
    let a = CABasicAnimation::animationWithKeyPath(Some(key));
    // SAFETY: used only for scalar properties opacity and transform.scale.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithFloat(from)));
        a.setToValue(Some(&NSNumber::numberWithFloat(to)));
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
        body.setBackgroundColor(Some(&NSColor::blackColor().CGColor()));
        // SAFETY: mask belongs only to body, never added as a sublayer.
        unsafe { body.setMask(Some(&mask)) };
        host.addSublayer(&body);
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
            frame(46., if compact { 9. } else { 18. }, w - 46., 24.),
        ));
        if !compact {
            let tag = label(
                ns_string!("Less memory. More magic."),
                scale,
                11.,
                frame(46., 1., 154., 15.),
            );
            tag.setOpacity(0.72);
            lockup.addSublayer(&tag);
        }
        body.addSublayer(&lockup);
        let card = CALayer::layer();
        card.setFrame(frame(0., 0., open.w, scene::LANE));
        body.addSublayer(&card);
        let art = CALayer::layer();
        art.setFrame(frame(26., 69., 42., 42.));
        art.setCornerRadius(10.);
        art.setMasksToBounds(true);
        art.setZPosition(1.);
        card.addSublayer(&art);
        let badge = label(ns_string!(""), scale, 11., frame(0., 0., 57., 16.));
        let dot = CALayer::layer();
        dot.setCornerRadius(3.);
        dot.setBackgroundColor(Some(&color(scene::MINT).CGColor()));
        badge.setHidden(true);
        dot.setHidden(true);
        body.addSublayer(&badge);
        body.addSublayer(&dot);
        let s = Self {
            scale,
            refresh: view
                .window()
                .and_then(|w| w.screen())
                .map_or(60., |s| s.maximumFramesPerSecond().clamp(1, 120) as f32),
            card,
            art,
            tiles: RefCell::new(Vec::new()),
            badge,
            dot,
            compact: Cell::new(false),
            layout,
            body,
            mask,
            lockup,
            orb,
        };
        s.place(layout.closed);
        CATransaction::commit();
        s
    }
    pub(super) fn rest(&self) -> Size {
        let mut size = self.layout.closed;
        if self.compact.get() {
            size.w = (size.w + 132.).min(self.layout.open.w)
        }
        size
    }
    pub(super) fn supports_badge(&self) -> bool {
        self.layout.open.w - self.layout.closed.w >= 126.
    }
    pub(super) fn compact(&self, badge: &str, open: bool) -> bool {
        let on = !badge.is_empty() && self.supports_badge();
        let changed = self.compact.replace(on) != on;
        let size = self.rest();
        let mid = self.layout.open.w / 2.;
        let y = self.layout.open.h - size.h * 0.5;
        self.badge.setHidden(!on || open);
        self.dot.setHidden(!on || open);
        if on {
            self.badge
                .setFrame(frame(mid + size.w / 2. - 62., y - 8., 57., 16.));
            self.dot
                .setFrame(frame(mid - size.w / 2. + 24., y - 3., 6., 6.));
            // SAFETY: CATextLayer copies the NSString.
            unsafe { self.badge.setString(Some(&NSString::from_str(badge))) };
        }
        if changed && !open {
            outline(&self.mask, self.layout.open, size);
        }
        changed
    }
    pub(super) fn cover(&self, face: &Face, m: &media::Transport, reduced: bool) {
        if face.page != Page::Music || self.layout.open.w < 300. {
            return;
        }
        let image = m.cover.borrow();
        let image = image.as_deref().map(|img| img.as_ref() as &AnyObject);
        if unsafe { self.art.contents() }
            .as_deref()
            .map(std::ptr::from_ref)
            == image.map(std::ptr::from_ref)
        {
            return;
        }
        // SAFETY: only a retained CGImage is used as layer content.
        unsafe { self.art.setContents(image) }
        if !reduced && image.is_some() {
            number_animation(&self.art, ns_string!("opacity"), 0., 1., 0.22)
        }
    }
    pub(super) fn paint(&self, face: Option<&Face>, reduced: bool) {
        if face.is_none_or(|f| f.banner || f.page != Page::Music) {
            unsafe { self.art.setContents(None) }
        }
        let Some(face) = face else {
            self.card.setHidden(true);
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
            unsafe { self.card.presentationLayer() }.map_or(0., |p| p.opacity())
        } else {
            0.
        };
        self.card.setOpacity(1.);
        let mut tiles = self.tiles.borrow_mut();
        let mut nodes = scene::draw(self.layout.open.w, face);
        // Keep no hidden repeating animations beneath a cover.
        if face.page == Page::Music && unsafe { self.art.contents() }.is_some() {
            nodes.retain(|n| !matches!(n.paint, Paint::Wave(_)));
        }
        let refresh = tiles.is_empty() || tiles.first().map(|t| &t.node) != nodes.first();
        while tiles.len() > nodes.len() {
            if let Some(tile) = tiles.pop() {
                tile.layer.removeFromSuperlayer()
            }
        }
        for (i, node) in nodes.into_iter().enumerate() {
            if let Some(tile) = tiles.get_mut(i)
                && tile.update(&node)
            {
                tile.node = node;
                continue;
            }
            let b = &node.frame;
            let f = frame(b.x, b.y, b.w, b.h);
            let tint = color(node.color).CGColor();
            let layer = match &node.paint {
                Paint::Text(t, size, center) => {
                    let l = label(&NSString::from_str(t), self.scale, *size, f);
                    l.setForegroundColor(Some(&tint));
                    // SAFETY: constants supplied by QuartzCore.
                    unsafe {
                        l.setTruncationMode(kCATruncationEnd);
                        if *center {
                            l.setAlignmentMode(kCAAlignmentCenter);
                        }
                    }
                    l.into_super()
                }
                Paint::Wave(playing) => {
                    let l = CALayer::layer();
                    l.setFrame(f);
                    l.setCornerRadius(1.5);
                    l.setBackgroundColor(Some(&tint));
                    if *playing && !reduced && !settings::on("SavePower") {
                        let a = CABasicAnimation::animationWithKeyPath(Some(ns_string!(
                            "transform.scale.y"
                        )));
                        unsafe {
                            a.setFromValue(Some(&NSNumber::numberWithFloat(0.35)));
                            a.setToValue(Some(&NSNumber::numberWithFloat(1.)))
                        }
                        a.setDuration(0.26 + 0.047 * ((i * 7) % 5) as f64);
                        a.setAutoreverses(true);
                        a.setRepeatCount(f32::MAX);
                        l.addAnimation_forKey(&a, Some(ns_string!("wave")));
                    }
                    l
                }
                Paint::Pill(r) => {
                    let l = CALayer::layer();
                    l.setFrame(f);
                    l.setCornerRadius(*r);
                    l.setBackgroundColor(Some(&tint));
                    l
                }
            };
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
        if (refresh || reversing) && !reduced {
            number_animation(&self.card, ns_string!("opacity"), prior, 1., 0.19)
        }
    }
    pub(super) fn place(&self, size: Size) {
        let open = self.layout.open;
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
        let target = if open { self.layout.open } else { self.rest() };
        outline(&self.mask, self.layout.open, target);
        let end = if intro { 1. } else { 0. };
        self.lockup.setOpacity(end);
        if reduced {
            self.mask.removeAllAnimations();
            self.lockup.removeAllAnimations();
            self.orb.removeAllAnimations();
            return 0.;
        }
        if !open && !self.card.isHidden() {
            let alpha = unsafe { self.card.presentationLayer() }
                .map_or(self.card.opacity(), |p| p.opacity());
            self.card.setOpacity(0.);
            number_animation(&self.card, ns_string!("opacity"), alpha, 0., 0.105);
        }
        let a = spring(ns_string!("path"));
        if self.refresh > 60. && !settings::on("SavePower") {
            a.setPreferredFrameRateRange(CAFrameRateRange {
                minimum: 60.,
                maximum: self.refresh,
                preferred: self.refresh,
            });
        }
        if let (Some(from), Some(to)) = (prior, self.mask.path()) {
            // SAFETY: Core Animation takes CGPath objects for CAShapeLayer.path.
            // These are retained CF objects of the same type and path topology.
            unsafe {
                a.setFromValue(Some(as_object(&from)));
                a.setToValue(Some(as_object(&to)));
            }
            self.mask.addAnimation_forKey(&a, Some(ns_string!("path")));
        }
        number_animation(
            &self.lockup,
            ns_string!("opacity"),
            alpha,
            end,
            if open { 0.26 } else { 0.09 },
        );
        if intro {
            number_animation(&self.orb, ns_string!("transform.scale"), 0.48, 1., 0.38);
        }
        a.duration()
    }
}

fn as_object(path: &CGPath) -> &AnyObject {
    path.as_ref()
}

fn color(hex: &str) -> Retained<NSColor> {
    let c = u32::from_str_radix(hex, 16).unwrap_or(0xffffff);
    let channel = |shift: u32| f64::from((c >> shift) & 255) / 255.;
    NSColor::colorWithSRGBRed_green_blue_alpha(channel(16), channel(8), channel(0), 1.)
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
    for (i, face) in std::iter::once(None)
        .chain(scenes.iter().map(|(_, f)| Some(f)))
        .enumerate()
    {
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame(0., 0., w, h));
        let surface = Surface::new(&view, layout, 2.);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        surface.place(layout.open);
        surface.transition(true, true, face.is_none());
        surface.paint(face, true);
        if let Some(f) = face.filter(|f| f.page == Page::Focus) {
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
        for tile in surface.tiles.borrow().iter() {
            tile.layer.displayIfNeeded()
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
            eprintln!("Empty scene {}", i + 1);
            return None;
        }

        let image = CGBitmapContextCreateImage(Some(&ctx))?;
        let path = CFURL::from_file_path(dir.join(format!("{:02}.png", i + 1)))?;
        // SAFETY: single PNG image, no options dictionary.
        unsafe {
            let out =
                CGImageDestination::with_url(&path, &CFString::from_str("public.png"), 1, None)?;
            out.add_image(&image, None);
            if !out.finalize() {
                return None;
            }
        }
    }
    Some(())
}
