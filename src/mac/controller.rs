use super::*;
use nox::timing::{Display, meeting_deadline, next_update};
use nox::{
    activity::{NoticeKind, duration, fraction},
    scene::{self, Face, GLOW, MINT, PEACH},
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
                        i.send(Event::Open);
                        return
                    }
                    let p=event.locationInWindow();
                    if let Some(action)=scene::hit(self.frame().size.width,p.x,p.y){d.act(action)}
                }
            });
        }
    }
);

impl Canvas {
    pub(super) fn make(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        // SAFETY: Standard designated initializer, no added instance variables.
        let view: Retained<Self> = unsafe { msg_send![Self::alloc(mtm),initWithFrame:frame] };
        view.setAccessibilityElement(true);
        view.setAccessibilityRole(Some(unsafe { NSAccessibilityButtonRole }));
        view.setAccessibilityLabel(Some(ns_string!("Nox · Show activity")));
        view.setAccessibilityHelp(Some(ns_string!("Use the Nox menu for controls.")));
        view
    }
}

fn date(fmt: &NSString) -> String {
    let formatter = NSDateFormatter::new();
    formatter.setDateFormat(Some(fmt));
    formatter.stringFromDate(&NSDate::date()).to_string()
}

fn face(deck: &Deck, t: u64, notice: bool, media: &media::Transport) -> Face {
    use Page::*;
    if notice && let Some(b) = &deck.banner {
        let mut f = Face::new(Home, &b.title, &b.detail, b.ratio, [""; 3], MINT);
        f.banner = true;
        return f;
    }
    match deck.page {
        Home if let Some(j) = deck.jobs.visible(t) => Face::new(
            Home,
            j.title(),
            &format!("Local event   ·   {}%", j.percent),
            j.ratio(),
            deck.controls(),
            MINT,
        ),
        Home => Face::new(
            Home,
            &date(ns_string!("HH:mm")),
            &date(ns_string!("EEEE, d MMMM")),
            0.,
            deck.controls(),
            GLOW,
        ),
        Focus
            if deck
                .banner
                .as_ref()
                .is_some_and(|b| b.kind == NoticeKind::Timer) =>
        {
            Face::new(
                Focus,
                "Time’s up",
                "Session complete",
                1.,
                deck.controls(),
                MINT,
            )
        }
        Focus => Face::new(
            Focus,
            &duration(deck.remaining(t).div_ceil(1000) * 1000),
            &format!("{} minute session", deck.length / 60_000),
            fraction(deck.focus.value(t), deck.length),
            deck.controls(),
            GLOW,
        ),
        Watch => Face::new(
            Watch,
            &duration(deck.watch.value(t)),
            "Elapsed time",
            fraction(deck.watch.value(t) % 60_000, 60_000),
            deck.controls(),
            PEACH,
        ),
        Music => {
            if let Some(track) = &deck.track {
                Face::new(
                    Music,
                    &track.name,
                    &format!(
                        "{}   ·   {} / {}",
                        track.artist,
                        duration(track.at(t)),
                        duration(track.duration)
                    ),
                    fraction(track.at(t), track.duration),
                    deck.controls(),
                    MINT,
                )
            } else {
                Face::new(
                    Music,
                    "Nothing playing",
                    if media.status.get().is_empty() {
                        "Choose a player in the Nox menu"
                    } else {
                        media.status.get()
                    },
                    0.,
                    deck.controls(),
                    MINT,
                )
            }
        }
        Agenda => {
            if let Some((title, ts)) = &deck.meeting {
                let left = ts.saturating_sub(t);
                Face::new(
                    Agenda,
                    if settings::on("Redact") {
                        "Upcoming event"
                    } else {
                        title
                    },
                    &format!("In {} min", left.div_ceil(60_000)),
                    1. - fraction(left, 3_600_000),
                    deck.controls(),
                    PEACH,
                )
            } else {
                Face::new(
                    Agenda,
                    "Your day",
                    "Open the schedule to load events",
                    0.,
                    deck.controls(),
                    PEACH,
                )
            }
        }
        System => {
            let (title, details, value) = if settings::on("NoStats") {
                ("System".into(), "Sampling disabled".into(), 0.)
            } else {
                monitor::sample()
            };
            let title = signals::power_label()
                .map(|p| format!("{title}  ·  {p}"))
                .unwrap_or(title);
            Face::new(System, &title, &details, value, deck.controls(), MINT)
        }
    }
}

fn badge(deck: &Deck, t: u64) -> String {
    match deck.compact(t) {
        Some(Page::Focus) => duration(deck.remaining(t).div_ceil(1000) * 1000),
        Some(Page::Watch) => duration(deck.watch.value(t)),
        Some(Page::Music) => "Playing".into(),
        Some(Page::Agenda) => "Soon".into(),
        _ => deck
            .jobs
            .visible(t)
            .map_or_else(String::new, |j| format!("{}%", j.percent)),
    }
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
        if deck.page == Page::Music {
            if deck.track.is_some()
                && matches!(
                    a,
                    Action::Prev | Action::Main | Action::Next | Action::Seek(_)
                )
            {
                drop(deck);
                self.transport(Some(a));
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
        deck.advance(t);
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
        let mut compact_visible = false;
        let badges = !settings::on("NoBadge");
        let value = if badges {
            badge(&deck, t)
        } else {
            String::new()
        };
        let mut active = false;
        let reduced = motion_reduced();
        let mut regular = None;
        for island in data.islands.borrow().iter() {
            let d = island.ivars();
            let Some(surface) = &d.surface else { continue };
            let hud = deck.banner.is_some();
            island.send(if hud { Event::ShowHud } else { Event::ClearHud });
            let state = d.state.get();
            let open = state.expanded();
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            compact_visible |= !open && surface.supports_badge();
            if surface.compact(&value, open) && !open {
                d.resize(false)
            }
            match state {
                State::Expanded | State::Leaving => {
                    active = true;
                    let card = regular.get_or_insert_with(|| face(&deck, t, false, &data.media));
                    if let Some(canvas) = &d.canvas {
                        canvas.setAccessibilityLabel(Some(&NSString::from_str(&format!(
                            "Nox · {} · {} · {}",
                            deck.page.name(),
                            card.title,
                            card.detail
                        ))));
                    }
                    surface.cover(card, &data.media, reduced);
                    surface.paint(Some(card), reduced);
                }
                State::Dragging => {
                    let mut target = Face::new(
                        Page::Home,
                        "Drop on File Shelf",
                        "Keep a reference · Originals stay in place",
                        1.,
                        [""; 3],
                        GLOW,
                    );
                    target.banner = true;
                    surface.paint(Some(&target), reduced)
                }
                State::Hud => surface.paint(Some(&face(&deck, t, true, &data.media)), reduced),
                _ if !d.closing.get() => surface.paint(None, reduced),
                _ => {}
            }
            CATransaction::commit();
        }
        let display = Display {
            card: active,
            badge: compact_visible && badges,
            stats: !settings::on("NoStats"),
            saving: settings::on("SavePower"),
        };
        let deadline = next_update(&deck, t, wall, display);
        if let Some(d) = deadline {
            self.schedule(d.saturating_sub(now()).max(10) as f64 / 1000.)
        }
    }
}
