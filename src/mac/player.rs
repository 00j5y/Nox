//! The full screen player and the optional card of the lock screen.
//! Both windows only exist while they are visible. Core Animation moves
//! everything: no frame callback, no captured picture of the screen.
use super::*;
use cover::{Cover, Turn};
use nox::{
    activity::Track,
    lyrics::{Lyrics, Words},
    scene::{self, Box2, Face, MINT, Type},
    stage::{self, Stage, View},
};
use surface::{
    Tile, color, dye, frame, gradient, light, number_animation, rect_of, rgb, spring,
    spring_animation, sync, typeface,
};

define_class!(
    // SAFETY: a panel with one overridden query and no added storage.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    pub(super) struct Board;
    unsafe impl NSObjectProtocol for Board {}
    impl Board {
        // Borderless windows refuse the keyboard by default.
        #[unsafe(method(canBecomeKeyWindow))]
        fn key(&self) -> bool { true }
    }
);
define_class!(
    // SAFETY: NSView's main-thread requirement is preserved.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = bool]
    pub(super) struct Scene;
    unsafe impl NSObjectProtocol for Scene {}
    impl Scene {
        #[unsafe(method(acceptsFirstResponder))]
        fn first(&self) -> bool { true }
        #[unsafe(method(acceptsFirstMouse:))]
        fn click_through(&self, _event: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(mouseDown:))]
        fn down(&self, event: &NSEvent) { self.touch(event, false) }
        #[unsafe(method(mouseDragged:))]
        fn drag(&self, event: &NSEvent) { self.touch(event, true) }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            let p = event.locationInWindow();
            self.point(Some((p.x, p.y)))
        }
        #[unsafe(method(mouseExited:))]
        fn left(&self, _event: &NSEvent) { self.point(None) }
        #[unsafe(method(keyDown:))]
        fn key(&self, event: &NSEvent) {
            let action = match event.keyCode() {
                53 => Action::Close,
                49 => Action::Main,
                123 => Action::Prev,
                124 => Action::Next,
                37 => Action::Lyrics,
                code @ (125 | 126) => {
                    let now = signals::level().unwrap_or(0.) * 100.;
                    let next = now + if code == 126 { 6. } else { -6. };
                    Action::Volume(next.clamp(0., 100.) as u8)
                }
                _ => return,
            };
            controller::with_owner(|d| d.play(action))
        }
    }
);
impl Scene {
    fn make(mtm: MainThreadMarker, size: NSSize, card: bool) -> Retained<Self> {
        let all = NSRect::new(NSPoint::new(0., 0.), size);
        let this = Self::alloc(mtm).set_ivars(card);
        // SAFETY: Standard designated initializer.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: all] };
        track(&view);
        let host = CALayer::layer();
        view.setLayer(Some(&host));
        view.setWantsLayer(true);
        view.setAccessibilityElement(true);
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityGroupRole }));
        view
    }
    fn touch(&self, event: &NSEvent, drag: bool) {
        let p = event.locationInWindow();
        controller::with_owner(|d| d.touched(*self.ivars(), p.x, p.y, drag))
    }
    fn point(&self, p: Option<(f64, f64)>) {
        controller::with_owner(|d| {
            let data = d.ivars();
            if *self.ivars() {
                if let Some(card) = data.card.borrow().clone() {
                    card.hover(p)
                }
            } else if let Some(show) = data.show.borrow().clone() {
                show.hover(p, &data.media.words.borrow())
            }
        })
    }
}
/// Reports the pointer to a view that implements its mouse selectors.
pub(super) fn track(view: &NSView) {
    let options = NSTrackingAreaOptions::MouseEnteredAndExited
        | NSTrackingAreaOptions::MouseMoved
        | NSTrackingAreaOptions::ActiveAlways
        | NSTrackingAreaOptions::InVisibleRect;
    // SAFETY: the view owns the area and implements its selectors.
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::default(),
            options,
            Some(view),
            None,
        )
    };
    view.addTrackingArea(&area);
}
pub(super) fn board(mtm: MainThreadMarker, frame: NSRect, view: &NSView) -> Retained<Board> {
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    // SAFETY: designated initializer of NSPanel, no added instance variables.
    let window: Retained<Board> = unsafe {
        msg_send![Board::alloc(mtm), initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false]
    };
    // SAFETY: the owner keeps the panel for its whole lifetime.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);
    window.setHidesOnDeactivate(false);
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);
    // Above the menu bar and above the notch itself.
    window.setLevel(NSStatusWindowLevel + 2);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    window.setTitle(ns_string!("Nox player"));
    if let Some(content) = window.contentView() {
        content.addSubview(view)
    }
    window
}
/// Runs in one transaction without the default fades of Core Animation.
pub(super) fn still(f: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    f();
    CATransaction::commit();
}
/// Colours before a cover is known.
const NIGHT: [[f64; 3]; 3] = [[0.33, 0.27, 0.52], [0.17, 0.15, 0.3], [0.05, 0.05, 0.09]];
/// Part of the lyrics box above the line being sung.
const EYE: f64 = 0.36;
const LEAVE: f64 = 0.34;

struct Row {
    text: String,
    /// Distance from the top of the first line.
    top: f64,
    height: f64,
    layer: Option<Retained<CATextLayer>>,
}
pub(super) struct Show {
    window: Retained<Board>,
    scene: Retained<Scene>,
    stage: Stage,
    scale: f64,
    /// Where the cover comes from, in points of this screen.
    origin: Box2,
    back: Retained<CAGradientLayer>,
    colors: Cell<[[f64; 3]; 3]>,
    chrome: Retained<CALayer>,
    marks: RefCell<Vec<Tile>>,
    column: Retained<CALayer>,
    panel: Retained<CALayer>,
    tiles: RefCell<Vec<Tile>>,
    cover: Cover,
    drawn: RefCell<Option<(String, String)>>,
    verse: Retained<CALayer>,
    roll: Retained<CALayer>,
    rows: RefCell<Vec<Row>>,
    words: RefCell<Words>,
    line: Cell<Option<usize>>,
    note: Retained<CALayer>,
    notes: RefCell<Vec<Tile>>,
    glow: Retained<CALayer>,
    lit: RefCell<Option<Box2>>,
    view: RefCell<View>,
    lyrics: Cell<bool>,
    leaving: Cell<bool>,
}
fn backdrop(colors: [[f64; 3]; 3]) -> Retained<NSArray<AnyObject>> {
    let [main, second, deep] = colors.map(|c| rgb(c, 1.).CGColor());
    let list: [&AnyObject; 3] = [(*main).as_ref(), (*second).as_ref(), (*deep).as_ref()];
    NSArray::from_slice(&list)
}
impl Show {
    fn new(mtm: MainThreadMarker, screen: &NSScreen, origin: Option<NSRect>) -> Self {
        let area = screen.frame();
        let size = Size {
            w: area.size.width,
            h: area.size.height,
        };
        let stage = Stage::new(size, screen.safeAreaInsets().top);
        let scale = screen.backingScaleFactor();
        let scene = Scene::make(mtm, area.size, false);
        let window = board(mtm, area, &scene);
        let host = scene.layer().expect("layer");
        let all = frame(0., 0., size.w, size.h);
        let origin = origin.map_or(
            Box2 {
                x: size.w / 2. - 12.,
                y: size.h - 28.,
                w: 24.,
                h: 24.,
            },
            |r| Box2 {
                x: r.origin.x - area.origin.x,
                y: r.origin.y - area.origin.y,
                w: r.size.width,
                h: r.size.height,
            },
        );
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let layer = |parent: &CALayer, frame: NSRect| {
            let l = CALayer::layer();
            l.setFrame(frame);
            parent.addSublayer(&l);
            l
        };
        let back = CAGradientLayer::layer();
        back.setFrame(all);
        back.setStartPoint(NSPoint::new(0.18, 1.));
        back.setEndPoint(NSPoint::new(0.62, 0.));
        // SAFETY: the array holds CGColor objects.
        unsafe { back.setColors(Some(&backdrop(NIGHT))) };
        host.addSublayer(&back);
        // Darker towards the controls, whatever the cover.
        let clear = NSColor::blackColor().colorWithAlphaComponent(0.);
        let dark = NSColor::blackColor().colorWithAlphaComponent(0.42);
        let shade = gradient(&clear, &dark, false);
        shade.setFrame(all);
        back.addSublayer(&shade);

        let verse = layer(&host, rect_of(&stage.words()));
        let fade = CAGradientLayer::layer();
        fade.setFrame(frame(0., 0., stage.words().w, stage.words().h));
        fade.setStartPoint(NSPoint::new(0.5, 1.));
        fade.setEndPoint(NSPoint::new(0.5, 0.));
        let (none, full) = (clear.CGColor(), NSColor::blackColor().CGColor());
        let colors: [&AnyObject; 4] = [
            (*none).as_ref(),
            (*full).as_ref(),
            (*full).as_ref(),
            (*none).as_ref(),
        ];
        // SAFETY: CGColor objects, and a mask owned by this layer only.
        unsafe {
            fade.setColors(Some(&NSArray::from_slice(&colors)));
            verse.setMask(Some(&fade));
        }
        let stops = [0., 0.14, 0.8, 1.].map(NSNumber::numberWithDouble);
        fade.setLocations(Some(&NSArray::from_retained_slice(&stops)));
        let roll = layer(&verse, frame(0., 0., stage.words().w, 1.));
        roll.setAnchorPoint(NSPoint::new(0., 0.));
        let note = layer(&host, all);

        let column = layer(
            &host,
            frame(stage.left(false), stage.base, stage.width(), stage.height()),
        );
        let panel = layer(&column, frame(0., 0., stage.width(), stage.height()));
        let sheet = layer(&panel, rect_of(&stage.panel()));
        sheet.setCornerRadius(30.);
        sheet.setBackgroundColor(Some(&color("FFFFFF1C").CGColor()));
        sheet.setBorderColor(Some(&color("FFFFFF24").CGColor()));
        sheet.setBorderWidth(1.);
        let cover = Cover::new(&stage.art(), stage.radius(), true);
        cover.stand.setCornerRadius(stage.radius());
        column.addSublayer(&cover.stand);
        let chrome = layer(&host, all);
        let glow = layer(&host, NSRect::default());
        glow.setOpacity(0.);
        glow.setBackgroundColor(Some(&color("FFFFFF26").CGColor()));
        CATransaction::commit();
        Self {
            window,
            scene,
            stage,
            scale,
            origin,
            back,
            colors: Cell::new(NIGHT),
            chrome,
            marks: RefCell::default(),
            column,
            panel,
            tiles: RefCell::default(),
            cover,
            drawn: RefCell::new(None),
            verse,
            roll,
            rows: RefCell::default(),
            words: RefCell::default(),
            line: Cell::new(None),
            note,
            notes: RefCell::default(),
            glow,
            lit: RefCell::new(None),
            view: RefCell::default(),
            lyrics: Cell::new(settings::on("Verses")),
            leaving: Cell::new(false),
        }
    }
    /// Draws the current second. Only what changed is touched.
    fn update(&self, track: &Track, m: &media::Transport, now: u64, first: bool) {
        if self.leaving.get() {
            return;
        }
        let quiet = motion_reduced() || first;
        let mut view = View::new(track, now);
        view.volume = signals::level();
        view.lyrics = self.lyrics.get();
        view.date = controller::date(ns_string!("EEEE d MMMM"), 0.);
        view.clock = controller::hour(0.);
        let words = m.words.borrow();
        still(|| {
            let mut marks = self.marks.borrow_mut();
            let nodes = self.stage.chrome(&view);
            sync(&self.chrome, &mut marks, nodes, self.scale, quiet);
            // The sheet comes first in the panel, tiles follow it.
            let mut tiles = self.tiles.borrow_mut();
            let nodes = self.stage.column(&view);
            sync(&self.panel, &mut tiles, nodes, self.scale, quiet);
            self.picture(track, m, quiet);
            self.recolour(m.palette.get().unwrap_or(NIGHT), quiet);
            self.slide(view.lyrics, quiet);
            let show = view.lyrics && self.stage.roomy();
            let nodes = if show {
                self.stage.message(&words)
            } else {
                Vec::new()
            };
            sync(
                &self.note,
                &mut self.notes.borrow_mut(),
                nodes,
                self.scale,
                quiet,
            );
            if show {
                self.sing(track, &words, now, quiet)
            }
        });
        let label = format!("{} · {}", track.name, track.artist);
        self.scene
            .setAccessibilityLabel(Some(&NSString::from_str(&label)));
        self.view.replace(view);
    }
    fn picture(&self, track: &Track, m: &media::Transport, quiet: bool) {
        let id = (track.name.clone(), track.artist.clone());
        let same = self.drawn.borrow().as_ref() == Some(&id);
        let (large, small) = (m.large.borrow(), m.cover.borrow());
        let image = large.as_deref().or(small.as_deref());
        // A sharper copy of the same cover replaces it in place.
        let turn = if same || quiet {
            Turn::Still
        } else {
            m.turn.get()
        };
        // Something to look at while the picture loads, or without one.
        let blank = image.is_none().then(|| color("FFFFFF14").CGColor());
        self.cover.stand.setBackgroundColor(blank.as_deref());
        self.cover.show(image, turn);
        if image.is_some() {
            self.drawn.replace(Some(id));
        }
    }
    fn recolour(&self, colors: [[f64; 3]; 3], quiet: bool) {
        let old = self.colors.replace(colors);
        if old == colors {
            return;
        }
        let to = backdrop(colors);
        // SAFETY: arrays of CGColor objects, for the property and its key path.
        unsafe {
            self.back.setColors(Some(&to));
            if quiet {
                return;
            }
            let a = CABasicAnimation::animationWithKeyPath(Some(ns_string!("colors")));
            a.setFromValue(Some(&backdrop(old)));
            a.setToValue(Some(&to));
            a.setDuration(0.8);
            self.back
                .addAnimation_forKey(&a, Some(ns_string!("colors")));
        }
    }
    /// The column leaves the middle and the lyrics take the other side.
    fn slide(&self, lyrics: bool, quiet: bool) {
        let x = self.stage.left(lyrics) + self.stage.width() / 2.;
        let old = self.column.position();
        let alpha = if lyrics { 1. } else { 0. };
        for layer in [&self.verse, &self.note] {
            let from = layer.opacity();
            layer.setOpacity(alpha);
            if !quiet && from != alpha {
                number_animation(
                    layer,
                    ns_string!("opacity"),
                    from.into(),
                    alpha.into(),
                    0.32,
                );
                let from = if lyrics { 60. } else { 0. };
                spring_animation(
                    layer,
                    ns_string!("transform.translation.x"),
                    from,
                    60. - from,
                );
            }
        }
        if (old.x - x).abs() < 0.5 {
            return;
        }
        // SAFETY: presentation snapshots are read on the main thread only.
        let from = unsafe { self.column.presentationLayer() }.map_or(old.x, |p| p.position().x);
        self.column.setPosition(NSPoint::new(x, old.y));
        if !quiet {
            spring_animation(&self.column, ns_string!("position.x"), from, x)
        }
    }
    /// Keeps the current line at the same height and moves the text behind it.
    fn sing(&self, track: &Track, words: &Words, now: u64, quiet: bool) {
        let mut rows = self.rows.borrow_mut();
        let changed = *self.words.borrow() != *words;
        if changed {
            for row in rows.drain(..) {
                if let Some(l) = row.layer {
                    l.removeFromSuperlayer()
                }
            }
            self.line.set(None);
            if let Words::Found(lyrics) = words {
                *rows = self.measure(lyrics);
            }
            self.words.replace(words.clone());
        }
        let Words::Found(lyrics) = words else { return };
        let line = lyrics.current(track.at(now), track.duration);
        if !changed && self.line.get() == line {
            return;
        }
        self.line.set(line);
        let size = self.stage.words();
        let at = line.unwrap_or(0);
        let top = rows.get(at).map_or(0., |r| r.top);
        let shift = size.h * (1. - EYE) + top;
        let margin = self.stage.verse() * 3.;
        for (i, row) in rows.iter_mut().enumerate() {
            let y = shift - row.top;
            let seen = y > -margin && y - row.height < size.h + margin;
            let alpha = match line {
                _ if !lyrics.synced => 0.8,
                Some(n) if n == i => 1.,
                _ => 0.34,
            };
            match (&row.layer, seen) {
                (Some(l), false) => {
                    l.removeFromSuperlayer();
                    row.layer = None
                }
                (Some(l), true) => {
                    let from = l.opacity();
                    l.setOpacity(alpha);
                    if from != alpha && !quiet {
                        let (a, b) = (from.into(), alpha.into());
                        number_animation(l, ns_string!("opacity"), a, b, 0.3)
                    }
                }
                (None, true) => {
                    let l = surface::label(
                        &NSString::from_str(&row.text),
                        self.scale,
                        self.stage.verse(),
                        Type::Strong,
                        frame(0., -row.top - row.height, size.w, row.height),
                    );
                    l.setWrapped(true);
                    l.setOpacity(alpha);
                    self.roll.addSublayer(&l);
                    row.layer = Some(l)
                }
                (None, false) => {}
            }
        }
        // SAFETY: presentation snapshots are read on the main thread only.
        let from = unsafe { self.roll.presentationLayer() }
            .map_or(self.roll.position().y, |p| p.position().y);
        self.roll.setPosition(NSPoint::new(0., shift));
        if !quiet && !changed {
            let a = spring(ns_string!("position.y"));
            a.setStiffness(120.);
            a.setDamping(21.);
            a.setDuration(a.settlingDuration());
            // SAFETY: scalar values for a scalar key path.
            unsafe {
                a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
                a.setToValue(Some(&NSNumber::numberWithDouble(shift)));
            }
            self.roll
                .addAnimation_forKey(&a, Some(ns_string!("position.y")));
        }
    }
    fn measure(&self, lyrics: &Lyrics) -> Vec<Row> {
        let pt = self.stage.verse();
        let cell = NSTextFieldCell::new(self.window.mtm());
        cell.setFont(Some(&typeface(pt, Type::Strong)));
        cell.setWraps(true);
        // Cells keep a small margin that text layers do not have.
        let room = frame(0., 0., self.stage.words().w - 4., 4000.);
        let mut top = 0.;
        let mut rows = Vec::with_capacity(lyrics.lines.len());
        for line in &lyrics.lines {
            let text = if line.text.is_empty() {
                "♪"
            } else {
                line.text.as_str()
            };
            cell.setStringValue(&NSString::from_str(text));
            let height = (cell.cellSizeForBounds(room).height + pt * 0.2).ceil();
            rows.push(Row {
                text: text.into(),
                top,
                height,
                layer: None,
            });
            top += height + (pt * 0.42).round();
        }
        rows
    }
    fn hover(&self, point: Option<(f64, f64)>, words: &Words) {
        let spot = point
            .and_then(|(x, y)| self.stage.hit(&self.view.borrow(), words, x, y))
            .and_then(|(_, b)| b);
        let old = self.lit.replace(spot.clone());
        if old != spot {
            light(&self.glow, old.as_ref(), spot.as_ref(), motion_reduced())
        }
    }
    /// The cover flies between its small place and the middle of the screen.
    fn fly(&self, open: bool) {
        let art = self.stage.art();
        let left = self.stage.left(self.lyrics.get());
        let (cx, cy) = (
            left + self.stage.width() / 2.,
            self.stage.base + self.stage.height() / 2.,
        );
        let (x, y) = (
            left + art.x + art.w / 2.,
            self.stage.base + art.y + art.h / 2.,
        );
        let k = self.origin.w / art.w;
        let dx = self.origin.x + self.origin.w / 2. - cx - k * (x - cx);
        let dy = self.origin.y + self.origin.h / 2. - cy - k * (y - cy);
        for (key, far, near) in [
            (ns_string!("transform.scale"), k, 1.),
            (ns_string!("transform.translation.x"), dx, 0.),
            (ns_string!("transform.translation.y"), dy, 0.),
        ] {
            if open {
                spring_animation(&self.column, key, far, near)
            } else {
                hold(&self.column, key, near, far)
            }
        }
        let fades: [&CALayer; 5] = [
            &self.back,
            &self.chrome,
            &self.panel,
            &self.verse,
            &self.note,
        ];
        for layer in fades {
            let key = ns_string!("opacity");
            if !open {
                hold(layer, key, layer.opacity().into(), 0.)
            } else {
                number_animation(layer, key, 0., layer.opacity().into(), 0.34)
            }
        }
    }
}
/// Goes to a value and stays there until the window disappears.
fn hold(layer: &CALayer, key: &NSString, from: f64, to: f64) {
    let a = CABasicAnimation::animationWithKeyPath(Some(key));
    // SAFETY: used only for scalar properties, and a system constant.
    unsafe {
        a.setFromValue(Some(&NSNumber::numberWithDouble(from)));
        a.setToValue(Some(&NSNumber::numberWithDouble(to)));
        a.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(
            kCAMediaTimingFunctionEaseInEaseOut,
        )));
        a.setFillMode(kCAFillModeForwards);
    }
    a.setRemovedOnCompletion(false);
    a.setDuration(LEAVE);
    layer.addAnimation_forKey(&a, Some(key));
}

/// Small player above the lock screen. Its own switch, off by default.
pub(super) struct Card {
    window: Retained<Board>,
    host: Retained<CALayer>,
    tiles: RefCell<Vec<Tile>>,
    cover: Cover,
    glow: Retained<CALayer>,
    lit: RefCell<Option<Box2>>,
    face: RefCell<Option<Face>>,
    scale: f64,
}
const CARD: NSSize = NSSize::new(380., 128.);
impl Card {
    fn new(mtm: MainThreadMarker, screen: &NSScreen) -> Self {
        let area = screen.frame();
        let place = NSRect::new(
            NSPoint::new(
                area.origin.x + ((area.size.width - CARD.width) / 2.).round(),
                area.origin.y + (area.size.height * 0.24).round(),
            ),
            CARD,
        );
        let scene = Scene::make(mtm, CARD, true);
        scene.setAccessibilityLabel(Some(ns_string!("Nox player")));
        let window = board(mtm, place, &scene);
        let all = frame(0., 0., CARD.width, CARD.height);
        let clear = glass::allowed();
        if clear && let Some(content) = window.contentView() {
            let pane = glass::pane(mtm, all, 28.);
            content.addSubview_positioned_relativeTo(&pane, NSWindowOrderingMode::Below, None);
        }
        let host = scene.layer().expect("layer");
        host.setCornerRadius(28.);
        host.setBackgroundColor(Some(
            &color(if clear { "00000059" } else { "000000" }).CGColor(),
        ));
        host.setBorderColor(Some(&color("FFFFFF24").CGColor()));
        host.setBorderWidth(1.);
        let sheet = CALayer::layer();
        sheet.setFrame(all);
        host.addSublayer(&sheet);
        let cover = Cover::new(&scene::COVER, scene::COVER_RADIUS, false);
        host.addSublayer(&cover.stand);
        let glow = CALayer::layer();
        glow.setOpacity(0.);
        glow.setBackgroundColor(Some(&color("FFFFFF26").CGColor()));
        host.addSublayer(&glow);
        window.orderFrontRegardless();
        skylight::raise(&window);
        if !motion_reduced() {
            number_animation(&host, ns_string!("opacity"), 0., 1., 0.4);
            spring_animation(&host, ns_string!("transform.translation.y"), -18., 0.);
        }
        Self {
            window,
            host: sheet,
            tiles: RefCell::default(),
            cover,
            glow,
            lit: RefCell::new(None),
            face: RefCell::new(None),
            scale: screen.backingScaleFactor(),
        }
    }
    fn update(&self, face: Face, m: &media::Transport) {
        let reduced = motion_reduced();
        // The same card as in the notch, without its tabs.
        let nodes = scene::draw(CARD.width, &face).split_off(scene::HEADER);
        still(|| {
            let mut tiles = self.tiles.borrow_mut();
            sync(&self.host, &mut tiles, nodes, self.scale, reduced);
            dye(&tiles, m.accent());
            let turn = if reduced { Turn::Still } else { m.turn.get() };
            self.cover.show(m.cover.borrow().as_deref(), turn);
        });
        self.face.replace(Some(face));
    }
    fn hover(&self, point: Option<(f64, f64)>) {
        let spot = point.and_then(|(x, y)| {
            let face = self.face.borrow();
            // The tabs of the notch are not on this card.
            scene::hover(CARD.width, face.as_ref()?, x, y).filter(|b| b.y < 100.)
        });
        let old = self.lit.replace(spot.clone());
        if old != spot {
            light(&self.glow, old.as_ref(), spot.as_ref(), motion_reduced())
        }
    }
}

impl Delegate {
    /// Whether lyrics are on screen right now.
    pub(super) fn reading(&self) -> bool {
        self.singing() || self.ivars().desk.on.get()
    }
    /// The same in the full screen player only.
    fn singing(&self) -> bool {
        let show = self.ivars().show.borrow();
        show.as_ref()
            .is_some_and(|s| s.lyrics.get() && !s.leaving.get())
    }
    /// Every action of a loaded track, from the notch, the player or its keys.
    pub(super) fn play(&self, a: Action) {
        let data = self.ivars();
        match a {
            Action::Player => return self.open_show(),
            Action::Close => return self.close_show(),
            Action::Lyrics => {
                let Some(show) = data.show.borrow().clone() else {
                    return;
                };
                let on = !show.lyrics.get();
                show.lyrics.set(on);
                NSUserDefaults::standardUserDefaults().setBool_forKey(on, ns_string!("Verses"));
                self.verses()
            }
            Action::Allow => {
                NSUserDefaults::standardUserDefaults().setBool_forKey(true, ns_string!("Online"));
                self.verses();
                // Spotify covers wait for the same agreement.
                self.transport(None)
            }
            Action::Volume(percent) => signals::set_level(percent),
            Action::Seek(percent) => {
                // The bar follows the pointer before the player answers.
                if let Some(track) = &mut data.deck.borrow_mut().track {
                    track.position = track.duration * u64::from(percent.min(100)) / 100;
                    track.sampled = controller::now();
                }
                self.transport(Some(a))
            }
            _ => self.transport(Some(a)),
        }
        self.pump()
    }
    fn touched(&self, card: bool, x: f64, y: f64, drag: bool) {
        let data = self.ivars();
        let action = if card {
            let card = data.card.borrow().clone();
            card.and_then(|c| {
                let face = c.face.borrow();
                scene::hit(CARD.width, face.as_ref()?, x, y)
            })
            .filter(|a| !matches!(a, Action::Select(_)))
        } else {
            let show = data.show.borrow().clone().filter(|s| !s.leaving.get());
            show.and_then(|s| {
                let words = data.media.words.borrow();
                s.stage.hit(&s.view.borrow(), &words, x, y)
            })
            .map(|(a, _)| a)
        };
        let Some(action) = action else { return };
        if !drag || matches!(action, Action::Seek(_) | Action::Volume(_)) {
            self.play(action)
        }
    }
    pub(super) fn open_show(&self) {
        let data = self.ivars();
        if data.show.borrow().is_some() || data.deck.borrow().track.is_none() {
            return;
        }
        let small = |r: NSRect| {
            let b = scene::COVER;
            NSRect::new(
                NSPoint::new(r.origin.x + b.x, r.origin.y + b.y),
                NSSize::new(b.w, b.h),
            )
        };
        let locked = data.card.borrow().clone();
        let islands = data.islands.borrow().clone();
        let mouse = NSEvent::mouseLocation();
        let near = |i: &&Retained<Island>| {
            let r = i.ivars().panel.screen().map(|s| s.frame());
            r.is_some_and(|r| {
                (r.origin.x..r.origin.x + r.size.width).contains(&mouse.x)
                    && (r.origin.y..=r.origin.y + r.size.height).contains(&mouse.y)
            })
        };
        let island = islands.iter().find(near).or(islands.first());
        let (window, origin): (Option<Retained<NSScreen>>, _) = match (&locked, island) {
            (Some(card), _) => (card.window.screen(), Some(small(card.window.frame()))),
            (None, Some(island)) => {
                let d = island.ivars();
                let open = d.state.get().expanded() && data.deck.borrow().page == Page::Music;
                (d.panel.screen(), open.then(|| small(d.panel.frame())))
            }
            _ => (None, None),
        };
        let Some(screen) = window.or_else(|| NSScreen::mainScreen(self.mtm())) else {
            return;
        };
        let show = std::rc::Rc::new(Show::new(self.mtm(), &screen, origin));
        data.show.replace(Some(show.clone()));
        let t = controller::now();
        let track = data.deck.borrow().track.clone();
        if let Some(track) = track {
            show.update(&track, &data.media, t, true)
        }
        if locked.is_some() {
            show.window.orderFrontRegardless();
            skylight::raise(&show.window);
        } else {
            show.window.makeKeyAndOrderFront(None);
            show.window.makeFirstResponder(Some(&show.scene));
        }
        if !motion_reduced() {
            show.fly(true)
        }
        // The notch closes under the player.
        for island in &islands {
            island.send(Event::Exit);
            island.send(Event::Timeout);
        }
        self.sharpen();
        self.verses();
        self.pump()
    }
    pub(super) fn close_show(&self) {
        let Some(show) = self.ivars().show.borrow().clone() else {
            return;
        };
        if show.leaving.replace(true) {
            return;
        }
        show.window.setIgnoresMouseEvents(true);
        if motion_reduced() {
            return self.drop_show();
        }
        show.fly(false);
        // SAFETY: registered selector with one nullable object.
        unsafe { self.performSelector_withObject_afterDelay(sel!(noxCurtain:), None, LEAVE - 0.02) }
    }
    /// Frees the window and the large cover.
    pub(super) fn drop_show(&self) {
        if let Some(show) = self.ivars().show.take() {
            // SAFETY: registered selector. A late one must not close the next player.
            unsafe {
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                    self,
                    sel!(noxCurtain:),
                    None,
                )
            };
            show.window.orderOut(None);
            self.sharpen();
            // The bubbles come back.
            self.schedule(0.)
        }
    }
    pub(super) fn drop_card(&self) {
        if let Some(card) = self.ivars().card.take() {
            card.window.orderOut(None)
        }
    }
    /// Plays the music views with invented content, one step at a time.
    #[cfg(feature = "gallery")]
    pub(super) fn rehearse(&self, name: &str) {
        let data = self.ivars();
        let song = |name: &str, path: &str| {
            let mut track = nox::gallery::track();
            track.name = name.into();
            track.sampled = controller::now();
            data.media.rehearse(path);
            data.deck.borrow_mut().track = Some(track);
        };
        let other = || song("Paper Planets", "docs/assets/samples/tide.jpg");
        let step = data.smoke_stage.get();
        if step == 0 {
            song("Violet Hours", "docs/assets/samples/dusk.jpg");
            data.media
                .words
                .replace(Words::Found(nox::gallery::lyrics()));
            data.deck.borrow_mut().page = Page::Music;
        }
        let islands = data.islands.borrow().clone();
        match (name, step) {
            ("music", 0) | ("tour", 1) => {
                for island in &islands {
                    island.send(Event::Open)
                }
            }
            ("player", 0) | ("tour", 3) => self.open_show(),
            ("lock-player", 0) => self.session(true),
            ("bubbles", 0) => {
                // Three at once: a session in the notch, a stopwatch and music beside it.
                let (mut deck, t) = (data.deck.borrow_mut(), controller::now());
                deck.apply(Action::Start(25), t.saturating_sub(508_000));
                deck.apply(Action::Select(Page::Watch), t);
                deck.apply(Action::Main, t.saturating_sub(48_000));
            }
            ("tour", 2) => other(),
            ("tour", 4) => {
                if let Some(show) = data.show.borrow().clone() {
                    show.lyrics.set(true)
                }
            }
            (name, 0) if name.starts_with("desk-") => {
                let style = name.trim_start_matches("desk-");
                let style = nox::desk::Style::from_name(style).unwrap_or_default();
                self.look(style);
                self.desk(true);
                song("Violet Hours", "docs/assets/samples/dusk.jpg");
                if name == "desk-card" {
                    for island in &islands {
                        island.send(Event::Open)
                    }
                }
            }
            ("tour", 6) => song("Violet Hours", "docs/assets/samples/dusk.jpg"),
            ("tour", 7) => self.close_show(),
            _ => {}
        }
        self.pump();
        data.smoke_stage.set(step + 1);
        if name == "tour" && step < 7 {
            // SAFETY: this gallery-only selector has one nullable object parameter.
            unsafe { self.performSelector_withObject_afterDelay(sel!(noxTour:), None, 2.2) }
        }
    }
    /// Draws the windows of the music. Returns the delay before they change, if any.
    pub(super) fn screens(&self, t: u64, wall: u64) -> Option<u64> {
        let data = self.ivars();
        let (track, lock) = {
            let deck = data.deck.borrow();
            (deck.track.clone(), deck.lock)
        };
        let locked = matches!(lock, Lock::Closing(_) | Lock::Closed);
        let wanted = locked && track.is_some() && settings::on("LockPlayer");
        if !wanted {
            self.drop_card()
        } else if data.card.borrow().is_none()
            && let Some(screen) = NSScreen::mainScreen(self.mtm())
        {
            let card = Card::new(self.mtm(), &screen);
            data.card.replace(Some(std::rc::Rc::new(card)));
        }
        let free = {
            let show = data.show.borrow();
            !locked && show.as_ref().is_none_or(|s| s.leaving.get())
        };
        let desk = self.backdrop(track.as_ref(), free, t);
        let Some(track) = track else {
            self.close_show();
            return desk;
        };
        let card = data.card.borrow().clone();
        if let Some(card) = &card {
            card.update(live(&track, t), &data.media)
        }
        let show = data.show.borrow().clone();
        if let Some(show) = &show {
            show.update(&track, &data.media, t, false)
        }
        if card.is_none() && show.is_none() {
            return desk;
        }
        let words = data.media.words.borrow();
        let lyrics = match &*words {
            Words::Found(l) if self.singing() => Some(l),
            _ => None,
        };
        let next = stage::next(&track, lyrics, t, wall);
        Some(desk.map_or(next, |ms| ms.min(next)))
    }
}
/// The music card of a track, for the notch and the lock screen.
pub(super) fn live(track: &Track, t: u64) -> Face {
    let main = if track.playing { "Pause" } else { "Play" };
    let at = track.at(t);
    let mut f = Face::new(
        Page::Music,
        &track.name,
        &track.artist,
        nox::activity::fraction(at, track.duration),
        ["Previous", main, "Next"],
        MINT,
    );
    f.modes = Some((track.shuffle, track.repeat));
    if track.duration > 0 {
        f.pair = Some(stage::times(track, t));
    }
    f
}
