use super::*;
use nox::timing::{Display, meeting_deadline, next_bubble, next_update};
use nox::{
    activity::{Lock, NoticeKind, duration, fraction},
    icon::Icon,
    lyrics::Words,
    scene::{self, Face, GLOW, MINT, PEACH, Stat},
    wing,
};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn now() -> u64 {
    // Darwin CLOCK_MONOTONIC includes sleep. Never switch time domains if a
    // system call fails. Music sampling also calls this from a worker queue.
    static LAST: AtomicU64 = AtomicU64::new(0);
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: clock_gettime initializes a valid timespec on success.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, time.as_mut_ptr()) } != 0 {
        return LAST.load(Ordering::Relaxed);
    }
    let time = unsafe { time.assume_init() };
    let ms = (time.tv_sec as u64)
        .saturating_mul(1000)
        .saturating_add(time.tv_nsec as u64 / 1_000_000);
    ms.max(LAST.fetch_max(ms, Ordering::Relaxed))
}
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
thread_local! {
    static OWNER: OnceCell<Retained<Delegate>>=const{OnceCell::new()};
}
pub(super) fn register(owner: Retained<Delegate>) {
    OWNER.with(|o| {
        let _ = o.set(owner);
    })
}
pub(super) fn with_owner(f: impl FnOnce(&Delegate)) {
    OWNER.with(|o| {
        if let Some(d) = o.get() {
            f(d)
        }
    })
}
pub(super) fn repaint() {
    with_owner(|d| d.schedule(0.));
}

/// The resting notch and its bubbles, as the settings allow them.
pub(super) fn row(deck: &Deck, t: u64, layout: &Layout) -> Row {
    let (badges, bubbles) = (!settings::on("NoBadge"), !settings::on("NoBubbles"));
    Row::new(deck, t, layout, badges, bubbles)
}

define_class!(
    // SAFETY: NSView's main-thread requirement is preserved.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind=MainThreadOnly]
    pub(super) struct Canvas;
    unsafe impl NSObjectProtocol for Canvas {}
    impl Canvas{
        #[unsafe(method(acceptsFirstMouse:))]
        fn first(&self,_event:Option<&NSEvent>)->bool{true}
        #[unsafe(method(accessibilityPerformPress))]
        fn press(&self)->bool{
            with_owner(|d|d.peek());
            true
        }
        #[unsafe(method(mouseMoved:))]
        fn moved(&self,event:&NSEvent){
            let p=event.locationInWindow();
            self.point(Some((p.x,p.y)))
        }
        #[unsafe(method(mouseExited:))]
        fn left(&self,_event:&NSEvent){self.point(None)}
        #[unsafe(method(scrollWheel:))]
        fn scroll(&self,event:&NSEvent){
            if event.momentumPhase()!=NSEventPhase::None||!event.hasPreciseScrollingDeltas(){return}
            let Some(window)=self.window() else{return};
            let phase=event.phase();
            with_owner(|d|{
                let list=d.ivars().islands.borrow().clone();
                let Some(i)=list.iter().find(|i|i.ivars().panel.windowNumber()==window.windowNumber())else{return};
                let data=i.ivars();
                if phase.intersects(NSEventPhase::Began|NSEventPhase::Ended|NSEventPhase::Cancelled){
                    data.swipe.set(Default::default())
                }
                if !phase.intersects(NSEventPhase::Began|NSEventPhase::Changed)||!matches!(data.state.get(),State::Expanded|State::Leaving){return}
                let mut swipe=data.swipe.get();
                let page=d.ivars().deck.borrow().page;
                let action=swipe.update(page,event.scrollingDeltaX(),event.scrollingDeltaY());
                data.swipe.set(swipe);
                if let Some(a)=action{d.act(a)}
            });
        }
        #[unsafe(method(mouseDown:))]
        fn click(&self,event:&NSEvent){
            let Some(window)=self.window() else{return};
            with_owner(|d|{
                let list=d.ivars().islands.borrow().clone();
                if let Some(i)=list.iter().find(|i|i.ivars().panel.windowNumber()==window.windowNumber()){
                    if !matches!(i.ivars().state.get(),State::Expanded|State::Leaving){
                        d.ivars().deck.borrow_mut().local=false;
                        i.send(Event::Open);
                        return
                    }
                    if i.ivars().surface.as_ref().is_some_and(Surface::is_short){return}
                    let p=event.locationInWindow();
                    let card=face(&d.ivars().deck.borrow(),now(),false,d.ivars());
                    // A click on the note does more than a swipe to its page.
                    match scene::hit(self.frame().size.width,&card,p.x,p.y){
                        Some(Action::Select(Page::Music))=>d.act(Action::Desk),
                        Some(action)=>d.act(action),
                        None=>{}
                    }
                }
            });
        }
    }
);

impl Canvas {
    /// Light behind the control under the pointer, only on an open card.
    fn point(&self, p: Option<(f64, f64)>) {
        let Some(window) = self.window() else { return };
        with_owner(|d| {
            let list = d.ivars().islands.borrow().clone();
            let number = window.windowNumber();
            let Some(i) = list
                .iter()
                .find(|i| i.ivars().panel.windowNumber() == number)
            else {
                return;
            };
            let data = i.ivars();
            let Some(surface) = &data.surface else { return };
            let open = matches!(data.state.get(), State::Expanded | State::Leaving);
            let p = p.filter(|_| open && !surface.is_short());
            surface.hover(p, motion_reduced())
        })
    }
    pub(super) fn make(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        // SAFETY: Standard designated initializer, no added instance variables.
        let view: Retained<Self> = unsafe { msg_send![Self::alloc(mtm),initWithFrame:frame] };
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
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        view.setAccessibilityElement(true);
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityButtonRole }));
        view.setAccessibilityLabel(Some(ns_string!("Nox · Show activity")));
        view.setAccessibilityHelp(Some(ns_string!("Use the Nox menu for controls.")));
        view
    }
}

pub(super) fn date(fmt: &NSString, offset: f64) -> String {
    let formatter = NSDateFormatter::new();
    formatter.setDateFormat(Some(fmt));
    formatter
        .stringFromDate(&NSDate::dateWithTimeIntervalSinceNow(offset))
        .to_string()
}
pub(super) fn hour(offset: f64) -> String {
    date(ns_string!("HH:mm"), offset)
}

fn drop_face() -> Face {
    Face::alert(
        "Drop on File Shelf",
        "Keep a reference · Originals stay in place",
        1.,
    )
}

fn face(deck: &Deck, t: u64, notice: bool, app: &AppData) -> Face {
    let mut face = content(deck, t, notice, app);
    if app.desk.on.get() && deck.track.is_some() && !face.banner {
        face.desk = Some(scene::Desk {
            style: app.desk.style(),
            ask: *app.media.words.borrow() == Words::Ask,
        })
    }
    face
}
fn content(deck: &Deck, t: u64, notice: bool, app: &AppData) -> Face {
    use Page::*;
    if notice && let Some(b) = &deck.banner {
        if b.kind == NoticeKind::Pods
            && let Some(pods) = &*app.ears.pods.borrow()
        {
            return Face::pods(pods, app.ears.here.get());
        }
        if let NoticeKind::Agent(source) = b.kind {
            return Face::turn(source, &b.title, &b.detail);
        }
        return Face::alert(&b.title, &b.detail, b.ratio);
    }
    let new = |title: &str, detail: &str, ratio, color| {
        Face::new(deck.page, title, detail, ratio, deck.controls(), color)
    };
    match deck.page {
        Home => {
            if let Some(j) = deck.job(t) {
                let detail = format!("Local event   ·   {}%", j.percent);
                let mut f = new(j.title(), &detail, j.ratio(), MINT);
                f.task = true;
                f.icon = Icon::Transfer;
                return f;
            }
            if let Some(task) = deck.agents.visible(t) {
                return Face::agent(task.source(), task.words(), deck.controls());
            }
            let today = date(ns_string!("EEEE, d MMMM"), 0.);
            let mut f = new(&hour(0.), &today, 0., GLOW);
            f.stats.extend(battery());
            f.stats.extend(app.ears.summary());
            f
        }
        Focus
            if deck
                .banner
                .as_ref()
                .is_some_and(|b| b.kind == NoticeKind::Timer) =>
        {
            let mut f = new("Time’s up", "Session complete", 1., MINT);
            f.icon = Icon::Check;
            f
        }
        Focus => {
            let left = deck.remaining(t);
            let mut f = new(
                &duration(left.div_ceil(1000) * 1000),
                &format!("{} minute session", deck.length / 60_000),
                fraction(deck.focus.value(t), deck.length),
                GLOW,
            );
            if deck.focus.running() {
                f.pair = Some(("ENDS".into(), hour(left as f64 / 1000.)));
            }
            f
        }
        Watch => {
            let value = deck.watch.value(t);
            let mut f = new(
                &duration(value),
                "Elapsed time",
                fraction(value % 60_000, 60_000),
                PEACH,
            );
            if deck.watch.running() {
                f.pair = Some(("SINCE".into(), hour(value as f64 / -1000.)));
            }
            f
        }
        Music => {
            if let Some(track) = &deck.track {
                player::live(track, t)
            } else {
                let status = app.media.status.get();
                let detail = if status.is_empty() {
                    "Choose a player in the Nox menu"
                } else {
                    status
                };
                new("Nothing playing", detail, 0., MINT)
            }
        }
        Agenda => {
            let mut f = if let Some((title, ts)) = &deck.meeting {
                let left = ts.saturating_sub(t);
                let title = if settings::on("Redact") {
                    "Upcoming event"
                } else {
                    title
                };
                let ratio = 1. - fraction(left, 3_600_000);
                let detail = format!("In {} min", left.div_ceil(60_000));
                // Keep a sign of the bar for an event more than an hour away.
                new(title, &detail, ratio.max(0.02), PEACH)
            } else {
                new("Your day", "Open the schedule to load events", 0., PEACH)
            };
            f.pair = Some((date(ns_string!("MMM"), 0.), date(ns_string!("d"), 0.)));
            f
        }
        System => {
            let mut f = if settings::on("NoStats") {
                new("System", "Sampling disabled", 0., MINT)
            } else {
                let now = monitor::sample();
                let mut f = new(&now.title, &now.detail, now.load, MINT);
                f.stats = now.stats;
                f
            };
            f.stats.extend(battery());
            f
        }
    }
}
fn battery() -> Option<Stat> {
    signals::battery().map(|p| Stat::battery(p.percent, p.ac))
}

impl Delegate {
    pub(super) fn act(&self, a: Action) {
        let t = now();
        let data = self.ivars();
        let mut deck = data.deck.borrow_mut();
        if (deck.page, a) == (Page::Agenda, Action::Main) {
            drop(deck);
            calendar::show(self.mtm());
            return;
        }
        if let Action::Look(style) = a {
            drop(deck);
            return self.look(style);
        }
        if a == Action::Desk {
            let here = deck.page == Page::Music;
            let song = deck.track.is_some();
            drop(deck);
            if !here {
                self.act(Action::Select(Page::Music))
            }
            // From another page, a note already lit only opens its card.
            let on = data.desk.on.get();
            if song && !(on && !here) {
                self.desk(!on)
            }
            return;
        }
        if deck.page == Page::Music {
            if deck.track.is_some()
                && matches!(
                    a,
                    Action::Prev
                        | Action::Main
                        | Action::Next
                        | Action::Seek(_)
                        | Action::Shuffle
                        | Action::Repeat
                        | Action::Player
                        | Action::Allow
                )
            {
                drop(deck);
                self.play(a);
                return;
            }
            if a == Action::Main {
                drop(deck);
                self.preferences_at(3);
                return;
            }
        }
        if matches!(a, Action::Seek(_)) {
            return;
        }
        let a = match (deck.page, a) {
            (Page::System, Action::Main) => Action::Select(Page::Watch),
            _ => a,
        };
        deck.apply(a, t);
        let sync = deck.page == Page::Music;
        drop(deck);
        if sync {
            self.transport(None)
        }
        self.pump();
    }
    pub(super) fn schedule(&self, seconds: f64) {
        let at = now().saturating_add((seconds * 1000.).round() as u64);
        if !self.ivars().wakeup.request(at) {
            return;
        }
        // SAFETY: registered single-argument selector on main run loop.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxPump:),
                None,
            );
            self.performSelector_withObject_afterDelay(sel!(noxPump:), None, seconds);
        }
    }
    pub(super) fn pump(&self) {
        let t = now();
        let data = self.ivars();
        data.wakeup.clear();
        // SAFETY: only cancellation of our private selector.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxPump:),
                None,
            )
        };
        let mut deck = data.deck.borrow_mut();
        let wall = wall_ms();
        deck.meeting = calendar::next_event()
            .and_then(|(title, s)| Some((title, meeting_deadline(s, wall, t)?)));
        let opening = matches!(deck.lock, Lock::Opening(_));
        deck.advance(t);
        let lock = deck.lock;
        if opening && lock == Lock::Off {
            self.lower(0.9)
        }
        if settings::on("Quiet")
            && deck
                .banner
                .as_ref()
                .is_some_and(|b| b.kind == NoticeKind::Timer)
        {
            deck.banner = None;
        }
        let buttons = deck.controls();
        if data.controls.replace(Some((deck.page, buttons))) != Some((deck.page, buttons))
            && let Some(menu) = data.status.get().and_then(|s| s.menu(self.mtm()))
        {
            for (index, title) in buttons.iter().enumerate() {
                if let Some(item) = menu.itemAtIndex(6 + index as isize) {
                    item.setTitle(&NSString::from_str(&format!(
                        "{}  ·  {}",
                        deck.page.name(),
                        title
                    )));
                }
            }
        }
        let mut resting = false;
        let badges = !settings::on("NoBadge");
        let glance = deck.banner.as_ref().and_then(wing::glance);
        let mut active = false;
        let mut lives = Vec::new();
        let reduced = motion_reduced();
        let mut regular = None;
        // The full screen player shows nothing but music, on every screen.
        let watching = data.show.borrow().is_some();
        for (screen, island) in data.islands.borrow().iter().enumerate() {
            let d = island.ivars();
            let Some(surface) = &d.surface else { continue };
            // Short news stays beside the camera when the screen has room for it.
            let short = glance.as_ref().is_some_and(|w| surface.fits(w));
            let hud = deck.banner.is_some() && !short && lock == Lock::Off;
            island.send(if hud { Event::ShowHud } else { Event::ClearHud });
            let state = d.state.get();
            let open = state.expanded();
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            resting |= !open;
            let row = row(&deck, t, &d.layout);
            if surface.wings(row.wing.clone(), open, &data.media, reduced, false) && !open {
                island.settle(reduced)
            }
            if island.bubbles((!watching).then_some(&row), &data.media, reduced) {
                lives.extend(row.lives())
            }
            // Trial build only: kinds and sizes, never a title.
            media::trace_screen(
                screen,
                format!(
                    "track {}, state {state:?}, open {open}, locked {}, badges {badges}, \
                     bubbles {}, wing {}, fits {}, music bubble {}, width {} of {}",
                    deck.track.as_ref().map_or("none", |t| if t.playing {
                        "playing"
                    } else {
                        "paused"
                    }),
                    lock != Lock::Off,
                    !settings::on("NoBubbles"),
                    row.wing.as_ref().map_or("none", |w| match w.mark {
                        nox::wing::Mark::Cover => "cover",
                        nox::wing::Mark::Lock(_) => "lock",
                        _ => "other",
                    }),
                    row.wing.as_ref().is_none_or(|w| surface.fits(w)),
                    row.bubbles
                        .iter()
                        .flatten()
                        .any(|b| b.live == nox::bubble::Live::Music),
                    d.panel.frame().size.width,
                    surface.rest().w,
                ),
            );
            match state {
                // A cancelled drop leaves with the card it came with.
                State::Leaving if surface.is_short() => surface.paint(Some(&drop_face()), reduced),
                State::Expanded | State::Leaving => {
                    active = true;
                    let card = regular.get_or_insert_with(|| face(&deck, t, false, data));
                    if let Some(canvas) = &d.canvas {
                        let name = if let Some(who) = card.agent {
                            // Never the prompt, which could be read aloud.
                            format!("Nox · {}", who.working())
                        } else {
                            format!(
                                "Nox · {} · {} · {}",
                                deck.page.name(),
                                card.title,
                                card.detail
                            )
                        };
                        canvas.setAccessibilityLabel(Some(&NSString::from_str(&name)));
                    }
                    surface.cover(card, &data.media, reduced);
                    surface.paint(Some(card), reduced);
                }
                State::Dragging => surface.paint(Some(&drop_face()), reduced),
                State::Hud => surface.paint(Some(&face(&deck, t, true, data)), reduced),
                _ if !d.closing.get() => surface.paint(None, reduced),
                _ => {}
            }
            CATransaction::commit();
        }
        let display = Display {
            card: active,
            badge: resting && badges,
            stats: !settings::on("NoStats"),
            saving: settings::on("SavePower"),
        };
        let deadline = next_update(&deck, t, wall, display)
            .into_iter()
            .chain(next_bubble(&deck, t, lives.into_iter(), display.saving))
            .min();
        drop(deck);
        let screens = self.screens(t, wall).map(|ms| t + ms);
        if let Some(d) = deadline.into_iter().chain(screens).min() {
            self.schedule(d.saturating_sub(now()).max(10) as f64 / 1000.)
        }
    }
}
