use super::*;
use nox::{
    activity::{duration, fraction},
    scene::{self, Face, GLOW, MINT, PEACH},
};
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn now() -> u64 {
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
        #[unsafe(method(mouseDown:))]
        fn click(&self,event:&NSEvent){
            let point=event.locationInWindow();
            let size=self.frame().size;
            if size.height<scene::LANE{
                with_owner(|d|{
                    if let Some(window)=self.window(){
                        let list=d.ivars().islands.borrow().clone();
                        for i in list{if i.ivars().panel.windowNumber()==window.windowNumber(){i.send(Event::Open)}}
                    }
                });return
            }
            if let Some(action)=scene::hit(size.width,point.x,point.y){with_owner(|d|d.act(action));}
        }
    }
);

impl Canvas {
    pub(super) fn make(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        // SAFETY: Standard designated initializer, no added instance variables.
        unsafe { msg_send![Self::alloc(mtm),initWithFrame:frame] }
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
            ["Stopwatch", "Focus 25m", "Music"],
            MINT,
        ),
        Home => Face::new(
            Home,
            &date(ns_string!("HH:mm")),
            &date(ns_string!("EEEE, d MMMM")),
            0.,
            ["Stopwatch", "Focus 25m", "Music"],
            GLOW,
        ),
        Focus => Face::new(
            Focus,
            &duration(deck.remaining(t).div_ceil(1000) * 1000),
            &format!("{} minute session", deck.length / 60_000),
            fraction(deck.focus.value(t), deck.length),
            [
                "Reset",
                if deck.focus.running() {
                    "Pause"
                } else {
                    "Start"
                },
                "+1 min",
            ],
            GLOW,
        ),
        Watch => Face::new(
            Watch,
            &duration(deck.watch.value(t)),
            "Elapsed time",
            fraction(deck.watch.value(t) % 60_000, 60_000),
            [
                "Reset",
                if deck.watch.running() {
                    "Pause"
                } else {
                    "Start"
                },
                "Focus",
            ],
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
                    [
                        "Previous",
                        if track.playing { "Pause" } else { "Play" },
                        "Next",
                    ],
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
                    ["Today", "Connect", "Focus"],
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
                    ["Today", "Schedule", "Focus"],
                    PEACH,
                )
            } else {
                Face::new(
                    Agenda,
                    "Your day",
                    "Open the schedule to load events",
                    0.,
                    ["Today", "Schedule", "Focus"],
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
            Face::new(
                System,
                &title,
                &details,
                value,
                ["Today", "Stopwatch", "Focus"],
                MINT,
            )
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
        // SAFETY: only cancellation of our private selector.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxPump:),
                None,
            )
        };
        let mut deck = data.deck.borrow_mut();
        deck.meeting = calendar::next_event().map(|(title, s)| (title, s.saturating_mul(1000)));
        deck.advance(t);
        if settings::on("Quiet") && deck.banner.as_ref().is_some_and(|b| b.title == "Time’s up") {
            deck.banner = None;
        }
        let mut deadline = deck.deadline(t);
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
            if surface.compact(&value, open) && !open {
                d.resize(false)
            }
            match state {
                State::Expanded | State::Leaving => {
                    active = true;
                    let card = regular.get_or_insert_with(|| face(&deck, t, false, &data.media));
                    surface.paint(Some(card), reduced);
                    surface.cover(card, &data.media, reduced);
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
                _ => surface.paint(None, reduced),
            }
            CATransaction::commit();
        }
        let visible = !data.islands.borrow().is_empty();
        let ticking =
            visible && badges && matches!(deck.compact(t), Some(Page::Focus | Page::Watch));
        let next = if ticking
            || (active
                && match deck.page {
                    Page::Watch => deck.watch.running(),
                    Page::Focus => deck.focus.running(),
                    Page::Music => deck.track.as_ref().is_some_and(|v| v.playing),
                    _ => false,
                }) {
            Some(1000)
        } else if active {
            match deck.page {
                Page::Home | Page::Agenda => Some(60_000),
                Page::System if !settings::on("NoStats") => Some(2000),
                _ => None,
            }
        } else {
            None
        };
        if let Some(period) = next {
            let period = if settings::on("SavePower") {
                period.max(4000)
            } else {
                period
            };
            let tick = t + period - t % period;
            deadline = Some(deadline.map_or(tick, |d| tick.min(d)))
        }
        if let Some(d) = deadline {
            self.schedule(d.saturating_sub(t).max(10) as f64 / 1000.)
        }
    }
}
