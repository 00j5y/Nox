//! One small panel per bubble, which lives only while its bubble shows. No
//! bubble panel covers the gap beside the notch, but the transparent corners of
//! the notch panel do: they also cover a sliver of each bubble. So a bubble at
//! rest stands in front of the notch, and behind it while it moves.
use super::surface::{Tile, as_object, clear, frame, path_of, rect_of, sync};
use super::*;
use nox::bubble::{Bubble, Motion, Pose, Side, Spot, Zone, cover, outline, travel};
use nox::wing::Mark;
use objc2::Message;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGMutablePath;

/// The clock of Core Animation, in seconds. It stops while the Mac sleeps.
fn media_time() -> f64 {
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: clock_gettime initializes a valid timespec on success.
    if unsafe { libc::clock_gettime(libc::CLOCK_UPTIME_RAW, time.as_mut_ptr()) } != 0 {
        return 0.;
    }
    let time = unsafe { time.assume_init() };
    time.tv_sec as f64 + time.tv_nsec as f64 / 1e9
}

struct BeadData {
    side: Side,
    layout: Layout,
    spot: Spot,
    scale: f64,
    motion: Cell<Motion>,
    bubble: Cell<Option<Bubble>>,
    skin: Retained<CAShapeLayer>,
    content: Retained<CALayer>,
    picture: Retained<CALayer>,
    tiles: RefCell<Vec<Tile>>,
}

define_class!(
    // SAFETY: NSView's main-thread requirement is preserved.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = BeadData]
    struct Bead;
    unsafe impl NSObjectProtocol for Bead {}
    impl Bead {
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self,_event:Option<&NSEvent>)->bool{true}
        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self)->bool{self.open()}
        #[unsafe(method(mouseDown:))]
        fn click(&self,event:&NSEvent){
            let Some(window)=self.window() else{return};
            let d=self.ivars();
            let (o,p)=(window.frame().origin,event.locationInWindow());
            let pose=d.motion.get().target();
            let spot=Spot{flank:pose.flank,..d.spot};
            // The corners around the round ends open nothing.
            let zone=spot.hit([Some(pose.width);2],o.x+p.x-d.layout.center,d.layout.top-o.y-p.y);
            if zone==Some(Zone::Bubble(d.side)){self.open();}
        }
    }
);

impl Bead {
    fn make(
        mtm: MainThreadMarker,
        surface: &Surface,
        side: Side,
        spot: Spot,
        at: Pose,
    ) -> Retained<Self> {
        let host = CALayer::layer();
        let skin = CAShapeLayer::layer();
        skin.setContentsScale(surface.scale);
        skin.setFillColor(Some(&NSColor::blackColor().CGColor()));
        host.addSublayer(&skin);
        let content = CALayer::layer();
        content.setFrame(frame(0., 0., spot.height, spot.height));
        host.addSublayer(&content);
        let picture = CALayer::layer();
        let (place, round) = cover(spot.height);
        picture.setFrame(rect_of(&place));
        picture.setCornerRadius(round);
        picture.setMasksToBounds(true);
        picture.setZPosition(1.);
        content.addSublayer(&picture);
        let this = Self::alloc(mtm).set_ivars(BeadData {
            side,
            layout: surface.layout,
            spot,
            scale: surface.scale,
            motion: Cell::new(Motion::still(at)),
            bubble: Cell::new(None),
            skin,
            content,
            picture,
            tiles: RefCell::default(),
        });
        // SAFETY: standard designated initializer, with all variables set above.
        let view: Retained<Self> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::default()] };
        view.setLayer(Some(&host));
        view.setWantsLayer(true);
        view.setAccessibilityElement(true);
        // SAFETY: constant supplied by AppKit.
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityButtonRole }));
        view
    }
    /// Shows the card of this activity, on the screen of this bubble only.
    fn open(&self) -> bool {
        let d = self.ivars();
        let (Some(window), Some(bubble)) = (self.window(), d.bubble.get()) else {
            return false;
        };
        if d.motion.get().target().out == 0. {
            return false;
        }
        // The card can take the place of this view before the end of the call.
        let _alive = self.retain();
        controller::with_owner(|owner| {
            let islands = owner.ivars().islands.borrow().clone();
            let here = |i: &&Retained<Island>| i.ivars().beads.holds(&window);
            let Some(island) = islands.iter().find(here) else {
                return;
            };
            owner.act(Action::Select(bubble.live.page()));
            island.send(Event::Open);
            island.send(Event::Peek)
        });
        true
    }
    fn dress(&self, bubble: Bubble, media: &media::Transport, reduced: bool) {
        let d = self.ivars();
        let image = media.cover.borrow();
        let picture = image
            .as_deref()
            .filter(|_| bubble.mark == Mark::Cover)
            .map(|image| image.as_ref() as &AnyObject);
        // SAFETY: only a retained CGImage is used as layer content.
        unsafe { d.picture.setContents(picture) };
        let old = d.bubble.replace(Some(bubble));
        if old == Some(bubble) {
            return;
        }
        let mut tiles = d.tiles.borrow_mut();
        if old.is_none_or(|o| o.live != bubble.live) {
            clear(&mut tiles);
            // Only a new activity changes the name. A running clock says nothing.
            let name = format!("Nox · {}", bubble.live.name());
            self.setAccessibilityLabel(Some(&NSString::from_str(&name)));
        }
        let nodes = bubble.draw(d.spot.height);
        sync(&d.content, &mut tiles, nodes, d.scale, reduced)
    }
    /// Fits the panel to a range of distances from the camera and returns
    /// where the camera and the centre line are inside it.
    fn fit(&self, panel: &NSPanel, near: f64, far: f64) -> NSPoint {
        let d = self.ivars();
        let place = |away: f64| d.layout.center + d.side.sign() * away;
        let (a, b) = (place(near), place(far));
        let (left, right) = (a.min(b).floor(), a.max(b).ceil());
        let (bottom, top) = (d.layout.top - d.spot.height, d.layout.top);
        let (bottom, top) = (bottom.floor(), top.ceil());
        panel.setFrame_display(frame(left, bottom, right - left, top - bottom), true);
        let middle = d.layout.top - d.spot.radius();
        NSPoint::new(d.layout.center - left, middle - bottom)
    }
    fn path(&self, at: NSPoint, pose: Pose) -> CFRetained<CGMutablePath> {
        let d = self.ivars();
        let place = |x: f64, y: f64| (at.x + d.side.sign() * (pose.flank + x), at.y + y);
        path_of(outline(&d.spot, pose), place)
    }
    fn middle(&self, at: NSPoint, pose: Pose) -> f64 {
        let d = self.ivars();
        at.x + d.side.sign() * (pose.flank + travel(&d.spot, pose) + pose.width / 2.)
    }
    fn draw(&self, at: NSPoint, pose: Pose) {
        let d = self.ivars();
        d.skin.setPath(Some(&self.path(at, pose)));
        d.content
            .setPosition(NSPoint::new(self.middle(at, pose), at.y));
    }
    /// At rest the panel is no larger than the bubble. It takes clicks, before
    /// the transparent corner of the notch.
    fn rest(&self, panel: &NSPanel, notch: &NSPanel) {
        let d = self.ivars();
        let pose = d.motion.get().target();
        let near = pose.flank + travel(&d.spot, pose);
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        d.skin.removeAllAnimations();
        d.content.removeAllAnimations();
        let at = self.fit(panel, near, near + pose.width);
        self.draw(at, pose);
        CATransaction::commit();
        panel.orderWindow_relativeTo(NSWindowOrderingMode::Above, notch.windowNumber());
        panel.setIgnoresMouseEvents(false)
    }
    /// Turns towards `to` from the place on screen, at any moment. The panel
    /// covers the whole path and lets clicks through until the end.
    fn go(&self, panel: &NSPanel, notch: &NSPanel, surface: &Surface, to: Pose) {
        let d = self.ivars();
        panel.setIgnoresMouseEvents(true);
        let time = media_time();
        let motion = d.motion.get().turn(to, time, settings::on("Fast"));
        d.motion.set(motion);
        let poses: Vec<Pose> = motion.poses().collect();
        let near = poses.iter().map(|p| p.flank - d.spot.lip() - 2.);
        let far = |p: &Pose| p.flank + travel(&d.spot, *p) + p.width;
        let far = poses.iter().map(far);
        let at = self.fit(
            panel,
            near.fold(f64::INFINITY, f64::min),
            far.fold(f64::NEG_INFINITY, f64::max),
        );
        self.draw(at, to);
        let run = |layer: &CALayer, key: &NSString, values: &[&AnyObject]| {
            let a = CAKeyframeAnimation::animationWithKeyPath(Some(key));
            // SAFETY: CGPath objects for a path, numbers for a position.
            unsafe { a.setValues(Some(&NSArray::from_slice(values))) };
            a.setDuration(motion.span());
            // The same start as the portable movement, to reverse without a jump.
            a.setBeginTime(time);
            surface.smooth(&a);
            layer.addAnimation_forKey(&a, Some(key));
        };
        let paths: Vec<_> = poses.iter().map(|p| self.path(at, *p)).collect();
        let paths: Vec<_> = paths.iter().map(|p| as_object(p)).collect();
        run(&d.skin, ns_string!("path"), &paths);
        let places: Vec<_> = poses
            .iter()
            .map(|p| NSNumber::numberWithDouble(self.middle(at, *p)))
            .collect();
        let places: Vec<_> = places.iter().map(|n| (**n).as_ref()).collect();
        run(&d.content, ns_string!("position.x"), &places);
        // Behind the notch, so that a bubble really comes out of it.
        panel.orderWindow_relativeTo(NSWindowOrderingMode::Below, notch.windowNumber());
    }
}

struct Slot {
    panel: Retained<NSPanel>,
    bead: Retained<Bead>,
}
/// The two bubbles of one screen, left then right.
#[derive(Default)]
pub(super) struct Beads {
    slots: RefCell<[Option<Slot>; 2]>,
    flank: Cell<Option<f64>>,
}
impl Beads {
    /// Moves both bubbles towards `row`, or back into the notch without one.
    /// After a new movement, returns the time until both may land.
    pub(super) fn show(
        &self,
        notch: &NSPanel,
        surface: &Surface,
        row: Option<&Row>,
        media: &media::Transport,
        reduced: bool,
    ) -> Option<f64> {
        let flank = surface.rest().w / 2.;
        // A new bubble leaves the side the notch had before this change.
        let before = self.flank.replace(Some(flank)).unwrap_or(flank);
        let mut moved = false;
        for (slot, side) in self.slots.borrow_mut().iter_mut().zip(Side::BOTH) {
            let bubble = row.and_then(|r| r.bubbles[side as usize]);
            let width = bubble.map(|b| b.width(surface.layout.closed.h));
            if slot.is_none()
                && let Some(width) = width
                && let Some(spot) = row.and_then(|r| r.spot)
            {
                let mtm = notch.mtm();
                let at = Pose {
                    flank: before,
                    width,
                    out: 0.,
                };
                let bead = Bead::make(mtm, surface, side, spot, at);
                let panel = overlay(mtm, NSRect::default());
                panel.setContentView(Some(&bead));
                *slot = Some(Slot { panel, bead });
            }
            let Some(Slot { panel, bead }) = slot else {
                continue;
            };
            if let Some(bubble) = bubble {
                bead.dress(bubble, media, reduced)
            }
            let motion = &bead.ivars().motion;
            let to = Pose {
                flank,
                // A bubble leaves with the shape it had.
                width: width.unwrap_or(motion.get().target().width),
                out: if bubble.is_some() { 1. } else { 0. },
            };
            if motion.get().target() == to {
                continue;
            }
            if !reduced {
                bead.go(panel, notch, surface, to);
                moved = true
            } else if bubble.is_some() {
                motion.set(Motion::still(to));
                bead.rest(panel, notch)
            } else {
                panel.orderOut(None);
                *slot = None
            }
        }
        // The other bubble may still be on its way, at another speed.
        moved.then(|| {
            let (slots, now) = (self.slots.borrow(), media_time());
            let left = |s: &Slot| s.bead.ivars().motion.get().left(now);
            slots.iter().flatten().map(left).fold(0., f64::max)
        })
    }
    /// Every movement is over: hidden bubbles leave no panel behind.
    pub(super) fn land(&self, notch: &NSPanel) {
        for slot in self.slots.borrow_mut().iter_mut() {
            let Some(Slot { panel, bead }) = slot else {
                continue;
            };
            if bead.ivars().motion.get().target().out > 0. {
                bead.rest(panel, notch)
            } else {
                panel.orderOut(None);
                *slot = None
            }
        }
    }
    pub(super) fn clear(&self) {
        for slot in self.slots.take().into_iter().flatten() {
            slot.panel.orderOut(None)
        }
    }
    fn holds(&self, window: &NSWindow) -> bool {
        let slots = self.slots.borrow();
        slots
            .iter()
            .flatten()
            .any(|s| s.panel.windowNumber() == window.windowNumber())
    }
    #[cfg(feature = "gallery")]
    pub(super) fn standing(&self) -> usize {
        let slots = self.slots.borrow();
        let out = |s: &&Slot| s.bead.ivars().motion.get().target().out > 0.;
        slots.iter().flatten().filter(out).count()
    }
}

/// Offscreen layers of both bubbles, in a panel with the size of an open notch.
#[cfg(feature = "gallery")]
pub(super) fn still(
    mtm: MainThreadMarker,
    surface: &Surface,
    row: &Row,
    out: f64,
) -> Vec<Retained<CALayer>> {
    let Some(spot) = row.spot else {
        return Vec::new();
    };
    let open = surface.layout.open;
    let at = NSPoint::new(open.w / 2., open.h - spot.radius());
    let sides = Side::BOTH.into_iter().zip(row.bubbles);
    sides
        .filter_map(|(side, bubble)| {
            let pose = Pose {
                flank: spot.flank,
                width: bubble?.width(spot.height),
                out,
            };
            let bead = Bead::make(mtm, surface, side, spot, pose);
            bead.dress(bubble?, &media::Transport::default(), true);
            bead.draw(at, pose);
            bead.layer()
        })
        .collect()
}
