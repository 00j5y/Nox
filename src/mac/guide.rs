//! The guide of the first launch. The night leaves the notch, asks four
//! questions and goes back. The window and its layers only exist meanwhile:
//! no picture, no frame callback, Core Animation moves everything.
use super::*;
use nox::{
    guide::{self, Guide as Plan, LAST, Pick, Picks, Press, beat},
    media::Player,
    scene::{Box2, Node, Paint},
};
use player::{Board, board, still, track};
use surface::{
    Tile, color, frame, gradient, light, number_animation, rect_of, spring_animation, sync,
};

define_class!(
    // SAFETY: NSView's main-thread requirement is preserved, no added storage.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Sky;
    unsafe impl NSObjectProtocol for Sky {}
    impl Sky {
        #[unsafe(method(acceptsFirstResponder))]
        fn first(&self) -> bool { true }
        #[unsafe(method(acceptsFirstMouse:))]
        fn click_through(&self, _event: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) {
            let p = event.locationInWindow();
            with(|d, g| {
                if let Some(press) = g.plan.hit(g.step.get(), p.x, p.y) {
                    d.answer(press)
                }
            })
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            let p = event.locationInWindow();
            with(|_, g| g.point(g.plan.hit(g.step.get(), p.x, p.y)))
        }
        #[unsafe(method(mouseExited:))]
        fn left(&self, _event: &NSEvent) { with(|_, g| g.point(None)) }
        #[unsafe(method(keyDown:))]
        fn key(&self, event: &NSEvent) {
            let press = match event.keyCode() {
                53 => Press::Later,
                36 | 76 | 124 => Press::Next,
                123 => Press::Back,
                code @ 18..=21 => Press::Tile(usize::from(code - 18)),
                _ => return,
            };
            if !event.isARepeat() {
                controller::with_owner(|d| d.answer(press))
            }
        }
    }
);
fn with(f: impl FnOnce(&Delegate, &Guide)) {
    controller::with_owner(|d| {
        let guide = d.ivars().guide.borrow().clone();
        if let Some(guide) = guide {
            f(d, &guide)
        }
    })
}

/// One movement that starts after a delay. `stay` keeps its last value until
/// the window disappears.
struct Move {
    after: f64,
    lasts: f64,
    curve: [f32; 4],
    stay: bool,
}
const OUT: [f32; 4] = [0., 0., 0.2, 1.];
const SOFT: [f32; 4] = [0.42, 0., 0.58, 1.];
/// The disc of the night opens slowly, then falls over the screen.
const POUR: [f32; 4] = [0.7, 0., 0.2, 1.];
const PULL: [f32; 4] = [0.6, 0., 0.3, 1.];
impl Move {
    fn new(lasts: f64, curve: [f32; 4]) -> Self {
        Self {
            after: 0.,
            lasts,
            curve,
            stay: false,
        }
    }
    fn after(mut self, seconds: f64) -> Self {
        self.after = seconds;
        self
    }
    fn stay(mut self) -> Self {
        self.stay = true;
        self
    }
    fn run(self, layer: &CALayer, key: &NSString, from: f64, to: f64) {
        let a = CABasicAnimation::animationWithKeyPath(Some(key));
        let [a1, b1, a2, b2] = self.curve;
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithControlPoints(
            a1, b1, a2, b2,
        )));
        a.setDuration(self.lasts);
        a.setRemovedOnCompletion(!self.stay);
        start(layer, &a, key, from, to, self.after)
    }
}
fn start(layer: &CALayer, a: &CABasicAnimation, key: &NSString, from: f64, to: f64, after: f64) {
    // SAFETY: used only for scalar properties, and a system constant.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
        a.setFillMode(kCAFillModeBoth);
    }
    a.setBeginTime(CACurrentMediaTime() + after);
    layer.addAnimation_forKey(a, Some(key));
}
/// Stiffness, damping and delay. Mass 1.
fn bounce(layer: &CALayer, key: &NSString, (from, to): (f64, f64), (k, c): (f64, f64), after: f64) {
    let a = CASpringAnimation::animationWithKeyPath(Some(key));
    a.setMass(1.);
    a.setStiffness(k);
    a.setDamping(c);
    a.setDuration(a.settlingDuration());
    start(layer, &a, key, from, to, after)
}
/// Goes there and back for as long as the guide is open.
fn sway(layer: &CALayer, key: &NSString, to: f64, half: f64, phase: f64) {
    let a = CABasicAnimation::animationWithKeyPath(Some(key));
    // SAFETY: scalar values for scalar key paths, and a system constant.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(0.)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
            kCAMediaTimingFunctionEaseInEaseOut,
        )));
    }
    a.setAdditive(true);
    a.setAutoreverses(true);
    a.setDuration(half);
    a.setTimeOffset(phase * half * 2.);
    a.setRepeatCount(f32::MAX);
    // Slow lights need no high refresh rate. The display can slow down.
    a.setPreferredFrameRateRange(CAFrameRateRange {
        minimum: 12.,
        maximum: 30.,
        preferred: 24.,
    });
    layer.addAnimation_forKey(&a, Some(&key.stringByAppendingString(ns_string!(".sway"))));
}
fn plain(parent: &CALayer, frame: NSRect) -> Retained<CALayer> {
    let l = CALayer::layer();
    l.setFrame(frame);
    parent.addSublayer(&l);
    l
}
fn around(x: f64, y: f64, side: f64) -> NSRect {
    frame(x - side / 2., y - side / 2., side, side)
}
/// A light without an edge: it loses most of its strength halfway.
fn glow(hex: &str) -> Retained<NSArray<AnyObject>> {
    let tint = color(hex);
    let steps = [1., 0.38, 0.].map(|a| tint.colorWithAlphaComponent(a).CGColor());
    let list: [&AnyObject; 3] = [
        (*steps[0]).as_ref(),
        (*steps[1]).as_ref(),
        (*steps[2]).as_ref(),
    ];
    NSArray::from_slice(&list)
}
fn lamp(parent: &CALayer, place: NSRect, hex: &str, alpha: f64) -> Retained<CAGradientLayer> {
    let l = CAGradientLayer::layer();
    // SAFETY: a system constant and an array of CGColor objects.
    unsafe {
        l.setType(kCAGradientLayerRadial);
        l.setColors(Some(&glow(hex)));
    }
    l.setStartPoint(NSPoint::new(0.5, 0.5));
    l.setEndPoint(NSPoint::new(1., 1.));
    l.setFrame(place);
    l.setOpacity(alpha as f32);
    parent.addSublayer(&l);
    l
}

/// One answer: a layer of its own, so that it lifts and beats as a whole.
struct Answer {
    host: Retained<CALayer>,
    tiles: Vec<Tile>,
}
struct Page {
    host: Retained<CALayer>,
    words: Vec<Tile>,
    answers: Vec<Answer>,
    /// Behind the main button.
    lamp: Option<usize>,
}
pub(super) struct Guide {
    window: Retained<Board>,
    sky: Retained<Sky>,
    frame: NSRect,
    plan: Plan,
    scale: f64,
    reduced: bool,
    before: Picks,
    picks: Cell<Picks>,
    step: Cell<usize>,
    pointed: Cell<Option<Press>>,
    leaving: Cell<bool>,
    keep: Cell<bool>,
    /// A disc larger than the screen, centred on the camera.
    night: Retained<CALayer>,
    dusk: Retained<CALayer>,
    lights: [Retained<CAGradientLayer>; 3],
    orb: Retained<CALayer>,
    float: Retained<CALayer>,
    pages: Retained<CALayer>,
    page: RefCell<Option<Page>>,
    gone: RefCell<Option<Page>>,
    dots: Retained<CALayer>,
    marks: RefCell<Vec<Tile>>,
    spot: Retained<CALayer>,
    lit: RefCell<Option<Box2>>,
    buttons: RefCell<Vec<Retained<NSButton>>>,
    /// The notch itself shows what an answer brings.
    demo: Surface,
    halo: Retained<CAGradientLayer>,
    shown: Cell<Option<Pick>>,
}
/// Diameter of the light around the orb.
const HALO: f64 = guide::ORB * 3.1;
impl Guide {
    fn new(mtm: MainThreadMarker, screen: &NSScreen, picks: Picks) -> Option<Self> {
        let area = screen.frame();
        let size = Size {
            w: area.size.width,
            h: area.size.height,
        };
        let layout = geometry(screen, true)?;
        let camera = layout.center - area.origin.x;
        let plan = Plan::new(size, camera, &layout)?;
        let scale = screen.backingScaleFactor();
        let all = frame(0., 0., size.w, size.h);
        // SAFETY: Standard designated initializer.
        let sky: Retained<Sky> = unsafe { msg_send![Sky::alloc(mtm), initWithFrame: all] };
        track(&sky);
        let host = CALayer::layer();
        sky.setLayer(Some(&host));
        sky.setWantsLayer(true);

        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // Reaches both lower corners. A plain colour: no bitmap behind it.
        let far = (size.w.max(2. * camera.max(size.w - camera)) / 2.).hypot(size.h) + 30.;
        let night = plain(&host, around(camera, size.h, 2. * far));
        lamp(&night, around(far, far, 2.5 * far), "9C7BFF", 0.9);
        let disc = plain(&night, around(far, far, 2. * far));
        disc.setCornerRadius(far);
        disc.setBackgroundColor(Some(&color("0A0812").CGColor()));
        let dusk = gradient(&color("0D0A1A"), &color("181130"), false);
        dusk.setFrame(all);
        dusk.setMasksToBounds(true);
        host.addSublayer(&dusk);
        let aurora = plan.aurora(0);
        let lights = [0, 1, 2].map(|i| {
            let (x, y, side, hex) = aurora[i];
            lamp(&dusk, around(x, y, side), hex, guide::LIGHT[i])
        });
        let reduced = motion_reduced();
        for (x, y, side, phase) in guide::stars(size) {
            let star = plain(&dusk, around(x, y, side));
            star.setCornerRadius(side / 2.);
            star.setBackgroundColor(Some(&NSColor::whiteColor().CGColor()));
            star.setOpacity(if reduced { 0.45 } else { 0.16 });
            if !reduced {
                sway(&star, ns_string!("opacity"), 0.6, 1.7 + 1.5 * phase, phase)
            }
        }
        if !reduced {
            let paths = [(70., 30., 14.), (90., -40., 17.), (-90., -44., 20.)];
            for (light, (dx, dy, half)) in lights.iter().zip(paths) {
                sway(light, ns_string!("position.x"), dx, half / 2., 0.);
                sway(light, ns_string!("position.y"), dy, half / 2., 0.)
            }
        }
        let edge = size.h - layout.open.h * 0.4;
        let halo = lamp(&host, around(camera, edge, 620.), "8F6CFF", 0.);
        let pages = plain(&host, all);
        let spot = plain(&host, NSRect::default());
        spot.setOpacity(0.);
        spot.setBackgroundColor(Some(&color("FFFFFF1C").CGColor()));
        let dots = plain(&host, all);
        let orb = plain(&host, frame(0., 0., guide::ORB, guide::ORB));
        let middle = guide::ORB / 2.;
        let float = plain(&orb, frame(0., 0., guide::ORB, guide::ORB));
        lamp(&float, around(middle, middle, HALO), "8F6CFF", 0.5);
        let ball = plain(&float, frame(0., 0., guide::ORB, guide::ORB));
        ball.setCornerRadius(middle);
        ball.setMasksToBounds(true);
        sync(&ball, &mut Vec::new(), guide::mark().into(), scale, true);

        // No window yet: this notch stays opaque, like the camera.
        let place = rect(layout, layout.open);
        let view = NSView::initWithFrame(
            NSView::alloc(mtm),
            frame(
                place.origin.x - area.origin.x,
                place.origin.y - area.origin.y,
                layout.open.w,
                layout.open.h,
            ),
        );
        let demo = Surface::new(&view, layout, scale);
        demo.place(layout.open);
        demo.transition(false, true, false);
        CATransaction::commit();

        let window = board(mtm, area, &sky);
        window.setTitle(ns_string!("Nox setup guide"));
        if let Some(content) = window.contentView() {
            content.addSubview(&view)
        }
        Some(Self {
            window,
            sky,
            frame: area,
            plan,
            scale,
            reduced,
            before: picks,
            picks: Cell::new(picks),
            step: Cell::new(0),
            pointed: Cell::new(None),
            leaving: Cell::new(false),
            keep: Cell::new(false),
            night,
            dusk: dusk.into_super(),
            lights,
            orb,
            float,
            pages,
            page: RefCell::new(None),
            gone: RefCell::new(None),
            dots,
            marks: RefCell::default(),
            spot,
            lit: RefCell::new(None),
            buttons: RefCell::default(),
            demo,
            halo,
            shown: Cell::new(None),
        })
    }
    /// The first page, with the night in front of it.
    fn enter(&self, step: usize) {
        let moves = !self.reduced;
        if moves {
            let scale = ns_string!("transform.scale");
            Move::new(beat::POUR, POUR).run(&self.night, scale, 0.001, 1.);
            Move::new(beat::SKY.1, SOFT).after(beat::SKY.0).run(
                &self.dusk,
                ns_string!("opacity"),
                0.,
                1.,
            );
        }
        self.step.set(step);
        let late = if step == 0 {
            beat::WORDS
        } else {
            beat::POUR + 0.2
        };
        still(|| {
            self.build(step, 0., late);
            self.recolour(step);
            self.travel(None, step);
        });
        self.preview(Plan::opening(step, self.picks.get()));
        self.label()
    }
    fn go(&self, step: usize) {
        let old = self.step.replace(step);
        if old == step {
            return;
        }
        let side = if step > old { 1. } else { -1. };
        still(|| {
            if let Some(page) = self.page.take() {
                if !self.reduced {
                    let host = &page.host;
                    Move::new(beat::LEAVE, SOFT)
                        .stay()
                        .run(host, ns_string!("opacity"), 1., 0.);
                    Move::new(beat::LEAVE, SOFT).stay().run(
                        host,
                        ns_string!("transform.translation.x"),
                        0.,
                        -beat::SHIFT * side,
                    );
                }
                self.gone.replace(Some(page));
            }
            self.point(None);
            self.build(step, beat::SHIFT * side, 0.1);
            self.recolour(step);
            self.travel(Some(old), step);
        });
        if self.reduced {
            self.tidy()
        }
        self.preview(Plan::opening(step, self.picks.get()));
        self.label()
    }
    /// Frees the page that just left.
    fn tidy(&self) {
        if let Some(page) = self.gone.take() {
            page.host.removeFromSuperlayer()
        }
    }
    fn nodes(&self, step: usize) -> Vec<Node> {
        self.plan.words(step, self.picks.get(), self.before)
    }
    fn build(&self, step: usize, side: f64, late: f64) {
        self.sweep();
        let host = plain(&self.pages, self.pages.bounds());
        let nodes = self.nodes(step);
        let order = Plan::order(step, &nodes);
        let lamp = nodes.iter().position(|n| matches!(n.paint, Paint::Aura));
        if step == LAST && !self.reduced {
            self.rings(&host)
        }
        let mut words = Vec::new();
        sync(&host, &mut words, nodes, self.scale, true);
        let choices = guide::question(step).map_or(0, |q| q.choices.len());
        let answers: Vec<_> = (0..choices)
            .map(|i| {
                let on = self.has(step, i);
                let tile = plain(&host, rect_of(&self.plan.tile(step, i)));
                tile.setCornerRadius(guide::ROUND);
                tile.setBorderWidth(1.2);
                tile.setBorderColor(Some(&color(Plan::edge(step, on)).CGColor()));
                let mut tiles = Vec::new();
                sync(
                    &tile,
                    &mut tiles,
                    self.plan.face(step, i, on),
                    self.scale,
                    true,
                );
                Answer { host: tile, tiles }
            })
            .collect();
        if !self.reduced {
            // Questions come from the side, the first and last pages from below.
            let ends = choices == 0;
            for (tile, n) in words.iter().zip(&order) {
                let after = late + *n as f64 * beat::STEP;
                let slides = !ends && *n < guide::WORDS;
                let x = if slides { side } else { 0. };
                let y = if ends { -24. } else { 0. };
                arrive(&tile.layer, x, y, 1., after)
            }
            for (i, answer) in answers.iter().enumerate() {
                let after = late + (guide::WORDS + i) as f64 * beat::STEP;
                arrive(&answer.host, side * 0.6, -30., 0.9, after)
            }
        }
        self.page.replace(Some(Page {
            host,
            words,
            answers,
            lamp,
        }));
    }
    /// Two quick clicks: the page before the last one is gone already.
    fn sweep(&self) {
        // SAFETY: a plain read on the main thread.
        let layers = unsafe { self.pages.sublayers() }.map_or(0, |l| l.count());
        if layers > 1 {
            // SAFETY: only pages are sublayers here, and none is shown now.
            unsafe { self.pages.setSublayers(None) };
            if let Some(page) = &*self.gone.borrow() {
                self.pages.addSublayer(&page.host)
            }
        }
    }
    /// Three circles leave the orb once everything is ready.
    fn rings(&self, host: &CALayer) {
        let (x, y, side) = self.plan.orb(LAST);
        let wide = side + 500.;
        for i in 0..3 {
            let ring = plain(host, around(x, y, wide));
            ring.setCornerRadius(wide / 2.);
            ring.setBorderWidth(2.);
            ring.setBorderColor(Some(&color("C6B2FF").CGColor()));
            ring.setOpacity(0.);
            let after = 0.35 + 0.16 * f64::from(i);
            let key = ns_string!("transform.scale");
            Move::new(1.25, OUT)
                .after(after)
                .run(&ring, key, side / wide, 1.);
            let a = CABasicAnimation::animationWithKeyPath(Some(ns_string!("opacity")));
            // SAFETY: scalar values for a scalar key path.
            unsafe {
                a.setFromValue(Some(&NSNumber::numberWithDouble(0.55)));
                a.setToValue(Some(&NSNumber::numberWithDouble(0.)));
            }
            a.setDuration(1.25);
            a.setBeginTime(CACurrentMediaTime() + after);
            ring.addAnimation_forKey(&a, Some(ns_string!("opacity")));
        }
    }
    fn recolour(&self, step: usize) {
        for (light, (.., hex)) in self.lights.iter().zip(self.plan.aurora(step)) {
            let to = glow(hex);
            // SAFETY: arrays of CGColor objects, for the property and its key path.
            unsafe {
                let from = light
                    .presentationLayer()
                    .and_then(|p| p.downcast::<CAGradientLayer>().ok())
                    .and_then(|p| p.colors());
                light.setColors(Some(&to));
                if self.reduced {
                    continue;
                }
                let a = CABasicAnimation::animationWithKeyPath(Some(ns_string!("colors")));
                a.setFromValue(from.as_deref().map(|c| c.as_ref()));
                a.setToValue(Some(&to));
                a.setDuration(1.1);
                light.addAnimation_forKey(&a, Some(ns_string!("colors")));
            }
        }
    }
    /// The orb falls out of the camera, then hops from dot to dot.
    fn travel(&self, from: Option<usize>, step: usize) {
        let (x, y, side) = self.plan.orb(step);
        let big = side / guide::ORB;
        let (camera, edge) = self.plan.camera;
        // SAFETY: presentation snapshots are read on the main thread only.
        let now = unsafe { self.orb.presentationLayer() };
        let old = self.plan.orb(from.unwrap_or(step));
        let (at, was) = match (from, now) {
            (None, _) => ((camera, edge + 14.), 24. / guide::ORB),
            (_, Some(p)) => {
                let (at, m) = (p.position(), p.transform());
                ((at.x, at.y), m.m11)
            }
            _ => ((old.0, old.1), old.2 / guide::ORB),
        };
        self.orb.setPosition(NSPoint::new(x, y));
        self.orb
            .setTransform(CATransform3D::new_scale(big, big, 1.));
        let marks = self.plan.dots(step);
        let had = !self.marks.borrow().is_empty();
        let has = !marks.is_empty();
        if has {
            sync(
                &self.dots,
                &mut self.marks.borrow_mut(),
                marks,
                self.scale,
                true,
            )
        }
        let opacity = ns_string!("opacity");
        self.dots.setOpacity(if has { 1. } else { 0. });
        let bob = ns_string!("transform.translation.y");
        self.float.removeAllAnimations();
        if self.reduced {
            return;
        }
        let after = if from.is_none() { beat::DROP } else { 0. };
        if had != has {
            let (a, b) = if has { (0., 1.) } else { (1., 0.) };
            Move::new(0.3, SOFT)
                .after(after)
                .run(&self.dots, opacity, a, b)
        }
        let spring = beat::SPRING;
        let orb = &self.orb;
        bounce(orb, ns_string!("position.x"), (at.0, x), spring, after);
        bounce(orb, ns_string!("position.y"), (at.1, y), spring, after);
        let grow = if from.is_none() {
            (70., 15.)
        } else {
            (120., 18.)
        };
        bounce(orb, ns_string!("transform.scale"), (was, big), grow, after);
        if from.is_none() {
            Move::new(0.25, SOFT).after(after).run(orb, opacity, 0., 1.)
        }
        if guide::question(step).is_none() {
            sway(&self.float, bob, 5. / big, 2.4, 0.)
        } else if from.is_some_and(|f| guide::question(f).is_some()) {
            // A small jump over the space between two dots.
            let a = CABasicAnimation::animationWithKeyPath(Some(bob));
            // SAFETY: scalar values for a scalar key path, and a system constant.
            unsafe {
                a.setFromValue(Some(&NSNumber::numberWithDouble(0.)));
                a.setToValue(Some(&NSNumber::numberWithDouble(16. / big)));
                a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
                    kCAMediaTimingFunctionEaseOut,
                )));
            }
            a.setAutoreverses(true);
            a.setDuration(0.21);
            self.float.addAnimation_forKey(&a, Some(bob));
        }
    }
    fn has(&self, step: usize, i: usize) -> bool {
        guide::question(step)
            .and_then(|q| q.choices.get(i))
            .is_some_and(|c| self.picks.get().has(c.pick))
    }
    fn toggle(&self, i: usize) {
        let step = self.step.get();
        let Some(choice) = guide::question(step).and_then(|q| q.choices.get(i)) else {
            return;
        };
        let old = self.picks.get();
        let mut picks = old;
        picks.toggle(choice.pick);
        self.picks.set(picks);
        still(|| {
            let mut page = self.page.borrow_mut();
            let Some(page) = page.as_mut() else { return };
            let choices = guide::question(step).map_or(&[][..], |q| q.choices);
            for (n, (answer, c)) in page.answers.iter_mut().zip(choices).enumerate() {
                let on = picks.has(c.pick);
                if on == old.has(c.pick) {
                    continue;
                }
                let nodes = self.plan.face(step, n, on);
                let badge = nodes.iter().map(|n| n.frame.x > self.badge());
                let badge: Vec<_> = badge.collect();
                sync(
                    &answer.host,
                    &mut answer.tiles,
                    nodes,
                    self.scale,
                    self.reduced,
                );
                answer
                    .host
                    .setBorderColor(Some(&color(Plan::edge(step, on)).CGColor()));
                if self.reduced {
                    continue;
                }
                let scale = ns_string!("transform.scale");
                bounce(&answer.host, scale, (0.94, 1.), (420., 17.), 0.);
                if on {
                    for (tile, _) in answer.tiles.iter().zip(badge).filter(|(_, b)| *b) {
                        bounce(&tile.layer, scale, (0.5, 1.), (420., 17.), 0.)
                    }
                }
            }
        });
        self.preview(Some(i));
        self.label()
    }
    /// The check mark stands in the last 40 points of a tile.
    fn badge(&self) -> f64 {
        self.plan.tile(1, 0).w - 40.
    }
    fn point(&self, press: Option<Press>) {
        let old = self.pointed.replace(press);
        if old == press || self.leaving.get() {
            return;
        }
        let step = self.step.get();
        let page = self.page.borrow();
        let Some(page) = page.as_ref() else { return };
        still(|| {
            for (target, up) in [(old, false), (press, true)] {
                match target {
                    Some(Press::Tile(i)) => {
                        let Some(answer) = page.answers.get(i) else {
                            continue;
                        };
                        let b = self.plan.tile(step, i);
                        let y = b.y + b.h / 2. + if up { 3. } else { 0. };
                        let from = answer.host.position();
                        answer.host.setPosition(NSPoint::new(from.x, y));
                        if !self.reduced {
                            let key = ns_string!("position.y");
                            spring_animation(&answer.host, key, from.y, y)
                        }
                    }
                    Some(Press::Next) => {
                        let Some(tile) = page.lamp.and_then(|i| page.words.get(i)) else {
                            continue;
                        };
                        let to = if up { 1.35 } else { 1. };
                        tile.layer
                            .setTransform(CATransform3D::new_scale(to, to, 1.));
                        if !self.reduced {
                            let key = ns_string!("transform.scale");
                            number_animation(&tile.layer, key, 2.35 - to, to, 0.22)
                        }
                    }
                    _ => {}
                }
            }
        });
        let quiet = matches!(press, Some(Press::Back | Press::Later));
        let spot = self
            .plan
            .buttons(step, self.picks.get(), self.before)
            .into_iter()
            .find(|(p, ..)| quiet && Some(*p) == press)
            .map(|(_, b, _)| b);
        let was = self.lit.replace(spot.clone());
        if was != spot {
            light(&self.spot, was.as_ref(), spot.as_ref(), self.reduced)
        }
        if let Some(Press::Tile(i)) = press {
            self.preview(Some(i))
        }
    }
    /// The real drawing of the notch, with invented content.
    fn preview(&self, i: Option<usize>) {
        let pick = i.and_then(|i| {
            let q = guide::question(self.step.get())?;
            Some(q.choices.get(i)?.pick)
        });
        let old = self.shown.replace(pick);
        if old == pick {
            return;
        }
        still(|| {
            let face = pick.map(Pick::demo);
            if let Some(face) = &face {
                let resized = self.demo.shorten(face.banner);
                self.demo.paint(Some(face), self.reduced);
                if old.is_none() || resized {
                    self.demo.transition(true, self.reduced, false);
                }
            } else {
                self.demo.transition(false, self.reduced, false);
            }
            let to = if face.is_some() { 0.42 } else { 0. };
            let from = f64::from(self.halo.opacity());
            self.halo.setOpacity(to);
            if !self.reduced && from != f64::from(to) {
                let key = ns_string!("opacity");
                number_animation(&self.halo, key, from, to.into(), 0.4)
            }
        })
    }
    /// VoiceOver reads and presses real buttons, under the drawing.
    fn label(&self) {
        let step = self.step.get();
        let question = guide::question(step);
        let title = question.map_or(
            if step == 0 {
                "Meet Nox"
            } else {
                "Nox is ready"
            },
            |q| q.title,
        );
        let title = NSString::from_str(title);
        self.sky.setAccessibilityElement(true);
        self.sky
            .setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        self.sky.setAccessibilityLabel(Some(&title));
        let mut list: Vec<(isize, Box2, String)> = Vec::new();
        for (i, c) in question.map_or(&[][..], |q| q.choices).iter().enumerate() {
            let state = if self.has(step, i) { "on" } else { "off" };
            let [a, b] = c.lines;
            list.push((
                10 + i as isize,
                self.plan.tile(step, i),
                format!("{}, {state}. {a} {b}", c.title),
            ));
        }
        for (press, b, name) in self.plan.buttons(step, self.picks.get(), self.before) {
            let tag = match press {
                Press::Next => 0,
                Press::Back => 1,
                _ => 2,
            };
            list.push((tag, b, name.into()))
        }
        let mut buttons = self.buttons.borrow_mut();
        // A toggle keeps its button, and with it the VoiceOver cursor.
        if buttons.len() == list.len() && buttons.iter().zip(&list).all(|(b, l)| b.tag() == l.0) {
            for (button, (_, b, name)) in buttons.iter().zip(&list) {
                button.setFrame(rect_of(b));
                button.setAccessibilityLabel(Some(&NSString::from_str(name)))
            }
            return;
        }
        for button in buttons.drain(..) {
            button.removeFromSuperview()
        }
        let Some(content) = self.window.contentView() else {
            return;
        };
        controller::with_owner(|d| {
            for (tag, b, name) in list {
                let name = NSString::from_str(&name);
                // SAFETY: the owner implements this selector and outlives the window.
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &name,
                        Some(d),
                        Some(sel!(noxGuide:)),
                        self.window.mtm(),
                    )
                };
                button.setTransparent(true);
                button.setTag(tag);
                button.setFrame(rect_of(&b));
                button.setAccessibilityLabel(Some(&name));
                content.addSubview_positioned_relativeTo(
                    &button,
                    NSWindowOrderingMode::Below,
                    Some(&self.sky),
                );
                buttons.push(button)
            }
        });
        // SAFETY: a constant notification name for a live element.
        unsafe {
            NSAccessibilityPostNotification(&self.sky, NSAccessibilityLayoutChangedNotification)
        }
    }
    /// Everything goes back where it came from.
    fn leave(&self) {
        self.preview(None);
        still(|| {
            let opacity = ns_string!("opacity");
            for layer in [&self.pages, &self.dots, &self.spot] {
                let from = f64::from(layer.opacity());
                Move::new(beat::LEAVE, SOFT)
                    .stay()
                    .run(layer, opacity, from, 0.)
            }
            Move::new(0.25, SOFT)
                .stay()
                .run(&self.dusk, opacity, 1., 0.);
            let scale = ns_string!("transform.scale");
            Move::new(beat::CLOSE - 0.15, PULL).after(0.15).stay().run(
                &self.night,
                scale,
                1.,
                0.001,
            );
            // SAFETY: presentation snapshots are read on the main thread only.
            let now = unsafe { self.orb.presentationLayer() };
            let (at, big) = now.map_or_else(
                || (self.orb.position(), self.orb.transform().m11),
                |p| (p.position(), p.transform().m11),
            );
            let (x, edge) = self.plan.camera;
            for (key, from, to) in [
                (ns_string!("position.x"), at.x, x),
                (ns_string!("position.y"), at.y, edge + 14.),
                (scale, big, 20. / guide::ORB),
            ] {
                Move::new(0.55, PULL).stay().run(&self.orb, key, from, to)
            }
            Move::new(0.1, SOFT)
                .after(0.45)
                .stay()
                .run(&self.orb, opacity, 1., 0.);
        })
    }
}
/// Slides, grows and fades in after a delay, invisible until then.
fn arrive(layer: &CALayer, x: f64, y: f64, small: f64, after: f64) {
    const SPRING: (f64, f64) = (150., 20.);
    let alpha = f64::from(layer.opacity());
    Move::new(0.3, SOFT)
        .after(after)
        .run(layer, ns_string!("opacity"), 0., alpha);
    if x != 0. {
        let key = ns_string!("transform.translation.x");
        bounce(layer, key, (x, 0.), SPRING, after)
    }
    if y != 0. {
        let key = ns_string!("transform.translation.y");
        bounce(layer, key, (y, 0.), SPRING, after)
    }
    if small != 1. {
        let key = ns_string!("transform.scale");
        bounce(layer, key, (small, 1.), SPRING, after)
    }
}

unsafe extern "C" {
    fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
}
#[cfg(feature = "gallery")]
thread_local! {
    static LAST_SKY: RefCell<Option<objc2::rc::Weak<Sky>>> = const { RefCell::new(None) };
    static LAST_NIGHT: RefCell<Option<objc2::rc::Weak<CALayer>>> = const { RefCell::new(None) };
}
/// Written once the guide was closed, whatever the answers.
pub(super) const SEEN: &str = "Guided";
impl Delegate {
    /// What is on right now.
    fn answers(&self) -> Picks {
        let mut picks = Picks::default();
        for choice in Pick::all() {
            let on = match choice.pick {
                Pick::Music => media::chosen() == Some(Player::Music),
                Pick::Spotify => media::chosen() == Some(Player::Spotify),
                Pick::Claude => assistant::state(Assistant::Claude) == nox::hooks::Link::On,
                p => p.key().is_some_and(|(key, no)| settings::on(key) != no),
            };
            picks.set(choice.pick, on)
        }
        picks
    }
    /// Returns whether a screen has room for it.
    pub(super) fn open_guide(&self, step: usize) -> bool {
        let data = self.ivars();
        if data.guide.borrow().is_some() {
            return true;
        }
        let list = NSScreen::screens(self.mtm());
        let screens: Vec<_> = (0..list.count()).map(|i| list.objectAtIndex(i)).collect();
        // The screen with a camera first.
        let camera = |s: &&Retained<NSScreen>| geometry(s, false).is_some_and(|l| l.physical);
        let Some(screen) = screens.iter().find(camera).or(screens.first()) else {
            return false;
        };
        let Some(guide) = Guide::new(self.mtm(), screen, self.answers()) else {
            return false;
        };
        self.drop_show();
        let guide = std::rc::Rc::new(guide);
        data.guide.replace(Some(guide.clone()));
        let islands = data.islands.borrow().clone();
        for island in islands {
            island.send(Event::Exit);
            island.send(Event::Timeout);
        }
        guide.enter(step.min(LAST));
        guide.window.makeKeyAndOrderFront(None);
        guide.window.makeFirstResponder(Some(&guide.sky));
        true
    }
    /// Every click and key of the guide.
    pub(super) fn answer(&self, press: Press) {
        let Some(guide) = self.ivars().guide.borrow().clone() else {
            return;
        };
        if guide.leaving.get() {
            return;
        }
        let step = guide.step.get();
        match press {
            Press::Tile(i) => return guide.toggle(i),
            Press::Later => return self.close_guide(false),
            Press::Next if step == LAST => return self.close_guide(true),
            Press::Next => guide.go(step + 1),
            Press::Back if step == 0 => return,
            Press::Back => guide.go(step - 1),
        }
        // SAFETY: registered selector with one nullable object.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxPage:),
                None,
            );
            self.performSelector_withObject_afterDelay(sel!(noxPage:), None, beat::LEAVE + 0.05)
        }
    }
    pub(super) fn guide_page(&self) {
        let guide = self.ivars().guide.borrow().clone();
        if let Some(guide) = guide {
            return guide.tidy();
        }
        // The guide is over: its empty pages go back to macOS at once.
        // SAFETY: documented call, a null zone means every zone.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }
    fn close_guide(&self, keep: bool) {
        let Some(guide) = self.ivars().guide.borrow().clone() else {
            return;
        };
        guide.leaving.set(true);
        guide.keep.set(keep);
        guide.window.setIgnoresMouseEvents(true);
        NSUserDefaults::standardUserDefaults().setBool_forKey(true, &NSString::from_str(SEEN));
        if guide.reduced {
            return self.guide_over();
        }
        guide.leave();
        // SAFETY: registered selector with one nullable object.
        unsafe { self.performSelector_withObject_afterDelay(sel!(noxNight:), None, beat::CLOSE) }
    }
    /// Frees the window and all of its layers. Applies nothing.
    pub(super) fn drop_guide(&self) -> Option<std::rc::Rc<Guide>> {
        let guide = self.ivars().guide.take()?;
        for name in [sel!(noxNight:), sel!(noxPage:)] {
            // SAFETY: registered selectors. A late one must not touch the next guide.
            unsafe {
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(self, name, None)
            }
        }
        guide.window.orderOut(None);
        Some(guide)
    }
    /// The answers count from here on, and only the ones that changed.
    pub(super) fn guide_over(&self) {
        let Some(guide) = self.drop_guide() else {
            return;
        };
        let (before, picks, keep) = (guide.before, guide.picks.get(), guide.keep.get());
        drop(guide);
        // SAFETY: registered selector with one nullable object.
        unsafe { self.performSelector_withObject_afterDelay(sel!(noxPage:), None, 3.) }
        if keep {
            for (key, set) in picks.changes(before) {
                self.apply(key, set)
            }
        }
        self.rebuild(!settings::on("SkipIntro"));
        if !keep {
            return;
        }
        let new = |p| picks.has(p) && !before.has(p);
        let old = |p| before.has(p) && !picks.has(p);
        if new(Pick::Music) {
            self.player(Some(Player::Music))
        } else if new(Pick::Spotify) {
            self.player(Some(Player::Spotify))
        } else if old(Pick::Music) || old(Pick::Spotify) {
            self.player(None)
        }
        if new(Pick::Calendar) {
            calendar::ask(self.mtm())
        }
        // The file of Claude Code only changes after a second click there.
        if new(Pick::Claude) {
            self.tool_action(settings::step(Assistant::Claude, settings::ASK))
        } else if old(Pick::Claude) {
            self.tool_action(settings::step(Assistant::Claude, settings::LEAVE))
        }
    }
    /// Another screen or another size: the same page, at its new place.
    pub(super) fn guide_moved(&self) {
        let Some(guide) = self.ivars().guide.borrow().clone() else {
            return;
        };
        let here = guide.window.screen().map(|s| s.frame());
        if here == Some(guide.frame) && guide.reduced == motion_reduced() {
            return;
        }
        if guide.leaving.get() {
            return self.guide_over();
        }
        let (step, picks) = (guide.step.get(), guide.picks.get());
        drop(guide);
        self.drop_guide();
        if self.open_guide(step) {
            with(|_, guide| {
                guide.picks.set(picks);
                still(|| {
                    if let Some(page) = guide.page.take() {
                        page.host.removeFromSuperlayer()
                    }
                    guide.build(step, 0., 0.)
                });
                guide.label()
            })
        }
    }
    /// One turn of the run loop later: nothing of the guide is left in memory.
    #[cfg(feature = "gallery")]
    pub(super) fn guide_freed(&self) {
        let sky = LAST_SKY.with_borrow(|w| w.as_ref().is_some_and(|w| w.load().is_none()));
        let night = LAST_NIGHT.with_borrow(|w| w.as_ref().is_some_and(|w| w.load().is_none()));
        assert!(sky, "The view of the guide is still alive");
        assert!(night, "The layers of the guide are still alive");
        println!("Guide freed");
    }
    /// From the first page to the last, without applying anything.
    #[cfg(feature = "gallery")]
    pub(super) fn exercise_guide(&self) {
        assert!(self.open_guide(0));
        let before = self.answers();
        for step in 0..LAST {
            with(|_, g| assert_eq!(g.step.get(), step));
            self.answer(Press::Tile(0));
            self.answer(Press::Next);
        }
        with(|_, g| {
            assert_eq!(g.step.get(), LAST);
            assert_ne!(g.picks.get(), before);
            assert_eq!(g.buttons.borrow().len(), 2);
        });
        with(|_, g| {
            LAST_SKY.set(Some(objc2::rc::Weak::from_retained(&g.sky)));
            LAST_NIGHT.set(Some(objc2::rc::Weak::from_retained(&g.night)));
        });
        self.drop_guide();
        assert!(self.ivars().guide.borrow().is_none());
        assert_eq!(self.answers(), before);
    }
}
