//! A square cover. It turns over when the next track has another picture.
use super::*;
use nox::scene::Box2;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGImage, CGPath};
use surface::{number_animation, rect_of};

pub(super) type Picture = CFRetained<CGImage>;
pub(super) struct Cover {
    pub(super) stand: Retained<CALayer>,
    front: Retained<CALayer>,
    /// Previous picture, only kept while it turns away.
    past: Retained<CALayer>,
    turned: Cell<Option<u64>>,
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Turn {
    Still,
    Next,
    Back,
}
const TURN: f64 = 0.62;

impl Cover {
    pub(super) fn new(b: &Box2, radius: f64, shadow: bool) -> Self {
        let stand = CALayer::layer();
        stand.setFrame(rect_of(b));
        stand.setZPosition(1.);
        let mut depth = CATransform3D::new_scale(1., 1., 1.);
        depth.m34 = -1. / (b.w * 5.);
        stand.setSublayerTransform(depth);
        let inside = Box2 { x: 0., y: 0., ..*b };
        if shadow {
            // SAFETY: no transform, and a radius below half of the side.
            let path = unsafe {
                CGPath::with_rounded_rect(rect_of(&inside), radius, radius, std::ptr::null())
            };
            stand.setShadowPath(Some(&path));
            stand.setShadowOpacity(0.38);
            stand.setShadowRadius(28.);
            stand.setShadowOffset(NSSize::new(0., -14.));
        }
        let side = || {
            let l = CALayer::layer();
            l.setFrame(rect_of(&inside));
            l.setCornerRadius(radius);
            l.setMasksToBounds(true);
            l.setDoubleSided(false);
            // SAFETY: constant supplied by QuartzCore.
            l.setContentsGravity(unsafe { kCAGravityResizeAspectFill });
            stand.addSublayer(&l);
            l
        };
        let (past, front) = (side(), side());
        past.setOpacity(0.);
        Self {
            stand,
            front,
            past,
            turned: Cell::new(None),
        }
    }
    pub(super) fn clear(&self) {
        // SAFETY: an empty layer needs no content.
        unsafe {
            self.front.setContents(None);
            self.past.setContents(None)
        }
    }
    pub(super) fn show(&self, image: Option<&CGImage>, turn: Turn) {
        let now = controller::now();
        if self.turned.get().is_some_and(|t| now > t + 900) {
            self.turned.set(None);
            // SAFETY: an empty layer needs no content.
            unsafe { self.past.setContents(None) }
        }
        let image = image.map(|i| i.as_ref() as &AnyObject);
        // SAFETY: contents only ever holds a CGImage set below.
        let old = unsafe { self.front.contents() };
        if old.as_deref().map(std::ptr::from_ref) == image.map(std::ptr::from_ref) {
            return;
        }
        // SAFETY: only a retained CGImage is used as layer content.
        unsafe { self.front.setContents(image) };
        if turn == Turn::Still || image.is_none() {
            return;
        }
        let Some(old) = old else {
            number_animation(&self.front, ns_string!("opacity"), 0., 1., 0.22);
            return;
        };
        // SAFETY: the same retained CGImage as before.
        unsafe { self.past.setContents(Some(&old)) };
        self.turned.set(Some(now));
        let half = if turn == Turn::Next { 1. } else { -1. } * std::f64::consts::PI;
        spin(&self.past, 0., half);
        spin(&self.front, -half, 0.);
        number_animation(&self.past, ns_string!("opacity"), 1., 1., TURN);
    }
}
fn spin(layer: &CALayer, from: f64, to: f64) {
    let key = ns_string!("transform.rotation.y");
    let a = CABasicAnimation::animationWithKeyPath(Some(key));
    // SAFETY: scalar values for a scalar key path, and a system constant.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
            kCAMediaTimingFunctionEaseInEaseOut,
        )));
    }
    a.setDuration(TURN);
    layer.addAnimation_forKey(&a, Some(ns_string!("turn")));
}
