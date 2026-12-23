//! Static layer tree. Core Animation owns interpolation, including the intro.
//! No display link, frame callback, bitmaps or window-sized captured textures.
use super::*;
use objc2_core_graphics::{CGMutablePath as Path, CGPath};
use std::ptr::null;

pub(super) struct Surface {
    layout: Layout,
    body: Retained<CALayer>,
    mask: Retained<CAShapeLayer>,
    lockup: Retained<CALayer>,
    moon: Retained<CAShapeLayer>,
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

fn mark(scale: f64) -> Retained<CAShapeLayer> {
    let moon = CAShapeLayer::layer();
    moon.setContentsScale(scale);
    moon.setFrame(frame(0., 3., 36., 36.));
    let path = Path::new();
    let p = Some(&*path);
    // SAFETY: only local path construction, no pointers escape.
    unsafe {
        Path::move_to_point(p, null(), 19., 34.);
        Path::add_curve_to_point(p, null(), -4., 34., -4., 2., 18., 2.);
        Path::add_curve_to_point(p, null(), 26., 2., 32., 7., 34., 15.);
        Path::add_curve_to_point(p, null(), 19., 7., 6., 24., 19., 34.);
        Path::close_subpath(p);
        Path::move_to_point(p, null(), 27., 34.);
        for (x, y) in [
            (28.5, 29.5),
            (33., 28.),
            (28.5, 26.5),
            (27., 22.),
            (25.5, 26.5),
            (21., 28.),
            (25.5, 29.5),
        ] {
            Path::add_line_to_point(p, null(), x, y);
        }
    }
    Path::close_subpath(p);
    moon.setPath(Some(&path));
    moon.setFillColor(Some(
        &NSColor::colorWithSRGBRed_green_blue_alpha(0.79, 0.73, 1., 1.).CGColor(),
    ));
    moon
}

fn label(value: &NSString, scale: f64, size: f64, rect: NSRect) -> Retained<CATextLayer> {
    let layer = CATextLayer::layer();
    layer.setFrame(rect);
    layer.setContentsScale(scale);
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
        let moon = mark(scale);
        lockup.addSublayer(&moon);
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
        let s = Self {
            layout,
            body,
            mask,
            lockup,
            moon,
        };
        s.place(layout.closed);
        CATransaction::commit();
        s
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
        let target = if open {
            self.layout.open
        } else {
            self.layout.closed
        };
        outline(&self.mask, self.layout.open, target);
        let end = if open { 1. } else { 0. };
        self.lockup.setOpacity(end);
        if reduced {
            self.mask.removeAllAnimations();
            self.lockup.removeAllAnimations();
            self.moon.removeAllAnimations();
            return 0.;
        }
        let a = spring(ns_string!("path"));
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
            number_animation(&self.moon, ns_string!("transform.scale"), 0.48, 1., 0.38);
        }
        a.duration()
    }
}

fn as_object(path: &CGPath) -> &AnyObject {
    path.as_ref()
}
