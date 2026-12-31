//! All inputs are snapshots. Timestamps are injected milliseconds, never ticks.
use crate::{
    State,
    agent::{self, Agents, Event},
    assistant::{Assistant, Source},
    desk::Style,
};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Focus,
    Watch,
    Music,
    System,
    Agenda,
}
impl Page {
    pub const ALL: [Self; 6] = [
        Self::Home,
        Self::Focus,
        Self::Watch,
        Self::Music,
        Self::System,
        Self::Agenda,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Today",
            Self::Focus => "Focus",
            Self::Watch => "Stopwatch",
            Self::Music => "Music",
            Self::System => "System",
            Self::Agenda => "Calendar",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Prev,
    Main,
    Next,
    Cycle,
    Seek(u8),
    Select(Page),
    /// Opens Today on the local progress, even while an assistant works.
    Progress,
    Start(u64),
    Shuffle,
    Repeat,
    /// Opens the full screen player.
    Player,
    Lyrics,
    Volume(u8),
    /// Agrees to look up lyrics online.
    Allow,
    Close,
    /// The tab of the music card: opens it, and puts the lyrics on the desktop or takes them away.
    Desk,
    /// How the lyrics look on the desktop.
    Look(Style),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Clock {
    elapsed: u64,
    since: Option<u64>,
}
impl Clock {
    pub fn value(self, now: u64) -> u64 {
        self.elapsed
            .saturating_add(self.since.map_or(0, |t| now.saturating_sub(t)))
    }
    pub fn running(self) -> bool {
        self.since.is_some()
    }
    pub fn toggle(&mut self, now: u64) {
        self.elapsed = self.value(now);
        self.since = if self.running() { None } else { Some(now) };
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Status,
    Local,
    /// Earphones that arrive or leave.
    Pods,
    /// A coding assistant that ends its turn.
    Agent(Source),
    Timer,
}
#[derive(Clone, Debug)]
pub struct Banner {
    pub kind: NoticeKind,
    pub title: String,
    pub detail: String,
    pub ratio: f64,
    pub until: u64,
}
#[derive(Default, Debug, Clone)]
pub struct Track {
    pub name: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub duration: u64,
    pub position: u64,
    pub sampled: u64,
    pub shuffle: bool,
    pub repeat: Repeat,
}
impl Track {
    pub fn at(&self, now: u64) -> u64 {
        let delta = if self.playing {
            now.saturating_sub(self.sampled)
        } else {
            0
        };
        self.position.saturating_add(delta).min(self.duration)
    }
}
/// The padlock beside the camera. Times are the end of each short movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    #[default]
    Off,
    Closing(u64),
    Closed,
    Opening(u64),
}
#[derive(Debug)]
pub struct Deck {
    pub lock: Lock,
    pub jobs: crate::jobs::Jobs,
    pub agents: Agents,
    /// The local progress goes first in Today, as its bubble asked.
    pub local: bool,
    pub page: Page,
    pub focus: Clock,
    pub watch: Clock,
    pub length: u64,
    pub banner: Option<Banner>,
    pub track: Option<Track>,
    pub prefer_music: bool,
    pub meeting: Option<(String, u64)>,
}
impl Default for Deck {
    fn default() -> Self {
        Self {
            lock: Lock::Off,
            jobs: Default::default(),
            agents: Agents::default(),
            local: false,
            page: Page::Home,
            focus: Clock::default(),
            watch: Clock::default(),
            length: 25 * 60_000,
            banner: None,
            track: None,
            prefer_music: false,
            meeting: None,
        }
    }
}
pub fn duration(ms: u64) -> String {
    let t = ms / 1000;
    if t < 3600 {
        format!("{:02}:{:02}", t / 60, t % 60)
    } else {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}
pub fn fraction(n: u64, d: u64) -> f64 {
    if d == 0 {
        0.
    } else {
        (n.min(d) as f64) / (d as f64)
    }
}

impl Deck {
    pub fn controls(&self) -> [&'static str; 3] {
        match self.page {
            Page::Home => ["Stopwatch", "Focus 25m", "Music"],
            Page::Focus => [
                "Reset",
                if self.focus.running() {
                    "Pause"
                } else {
                    "Start"
                },
                "+1 min",
            ],
            Page::Watch => [
                "Reset",
                if self.watch.running() {
                    "Pause"
                } else {
                    "Start"
                },
                "Focus",
            ],
            Page::Music => self
                .track
                .as_ref()
                .map_or(["Today", "Connect", "Focus"], |t| {
                    ["Previous", if t.playing { "Pause" } else { "Play" }, "Next"]
                }),
            Page::Agenda => ["Today", "Schedule", "Focus"],
            Page::System => ["Today", "Stopwatch", "Focus"],
        }
    }
    pub fn remaining(&self, now: u64) -> u64 {
        self.length.saturating_sub(self.focus.value(now))
    }
    pub fn notice(&mut self, now: u64, title: String, detail: String, ratio: f64, ms: u64) {
        self.notify(NoticeKind::Status, now, title, detail, ratio, ms)
    }
    pub fn notify(
        &mut self,
        kind: NoticeKind,
        now: u64,
        title: String,
        detail: String,
        ratio: f64,
        ms: u64,
    ) {
        if kind != NoticeKind::Timer
            && self
                .banner
                .as_ref()
                .is_some_and(|b| b.kind == NoticeKind::Timer && b.until > now)
        {
            return;
        }
        self.banner = Some(Banner {
            kind,
            title,
            detail,
            ratio: ratio.clamp(0., 1.),
            until: now.saturating_add(ms),
        });
    }
    /// The local progress, when it is what Today shows.
    pub fn job(&self, now: u64) -> Option<crate::jobs::Job> {
        let first = self.local || self.agents.visible(now).is_none();
        self.jobs.visible(now).filter(|_| first)
    }
    /// The pointer opens the notch from rest: the card shows what the notch
    /// shows. Coming back to a card before it closes changes nothing.
    pub fn enter(&mut self, from: State, event: crate::Event) {
        let shown = matches!(from, State::Expanded | State::Leaving);
        let by_hand = event != crate::Event::Open;
        if by_hand && !shown && from.next(event) == State::Expanded {
            self.local = false
        }
    }
    /// Applies what a coding assistant tells. A known turn that ends is
    /// announced, without a word of its answer or of its error.
    pub fn agent(&mut self, event: Event, now: u64) {
        let (end, detail) = match event.step {
            agent::Step::Failed => ("stopped", "An error ended the turn"),
            _ => ("is done", ""),
        };
        if let Some(source) = self.agents.update(event, now)
            && self.lock == Lock::Off
        {
            self.notify(
                NoticeKind::Agent(source),
                now,
                format!("{} {end}", source.name()),
                detail.into(),
                0.,
                4000,
            )
        }
    }
    /// Follows a coding assistant from now on, or drops all that shows of it.
    pub fn follow(&mut self, who: Assistant, on: bool) {
        self.agents.follow(who, on);
        let its = |b: &Banner| matches!(b.kind, NoticeKind::Agent(source) if source.who == who);
        if !on && self.banner.as_ref().is_some_and(its) {
            self.banner = None
        }
    }
    /// Follows the session. A second message of the same kind changes nothing.
    pub fn session(&mut self, now: u64, locked: bool) {
        self.agents.veil(locked);
        let shut = matches!(self.lock, Lock::Closing(_) | Lock::Closed);
        if locked && !shut {
            self.lock = Lock::Closing(now.saturating_add(260))
        } else if !locked && shut {
            self.lock = Lock::Opening(now.saturating_add(1700))
        }
    }
    pub fn advance(&mut self, now: u64) {
        self.lock = match self.lock {
            Lock::Closing(end) if end <= now => Lock::Closed,
            Lock::Opening(end) if end <= now => Lock::Off,
            other => other,
        };
        if self.lock != Lock::Off
            && self
                .banner
                .as_ref()
                .is_some_and(|b| b.kind != NoticeKind::Timer)
        {
            self.banner = None;
        }
        self.local &= self.jobs.visible(now).is_some();
        if let Some(track) = &mut self.track
            && track.playing
            && track.duration > 0
            && track.at(now) >= track.duration
        {
            track.playing = false;
            track.position = track.duration;
        }
        if self.banner.as_ref().is_some_and(|b| b.until <= now) {
            self.banner = None;
        }
        if self.focus.running() && self.remaining(now) == 0 {
            self.focus = Clock::default();
            self.notify(
                NoticeKind::Timer,
                now,
                "Time’s up".into(),
                "Take a moment to breathe.".into(),
                1.,
                4200,
            );
        }
    }
    pub fn compact(&self, now: u64) -> Option<Page> {
        let music = self.track.as_ref().is_some_and(|t| t.playing);
        if self
            .meeting
            .as_ref()
            .is_some_and(|(_, t)| *t > now && *t - now <= 300_000)
        {
            return Some(Page::Agenda);
        }
        if self.prefer_music && music {
            return Some(Page::Music);
        }
        if self.focus.running() {
            Some(Page::Focus)
        } else if self.watch.running() {
            Some(Page::Watch)
        } else if self.agents.visible(now).is_some() {
            Some(Page::Home)
        } else if music {
            Some(Page::Music)
        } else {
            None
        }
    }
    pub fn deadline(&self, now: u64) -> Option<u64> {
        let meeting = self.meeting.as_ref().and_then(|(_, t)| {
            if *t > now.saturating_add(300_000) {
                Some(*t - 300_000)
            } else if *t > now {
                Some(*t)
            } else {
                None
            }
        });
        let lock = match self.lock {
            Lock::Closing(end) | Lock::Opening(end) => Some(end),
            _ => None,
        };
        [
            lock,
            self.banner.as_ref().map(|b| b.until),
            self.focus
                .running()
                .then(|| now.saturating_add(self.remaining(now))),
            meeting,
            self.jobs.deadline(now),
            self.agents.deadline(now),
            self.track
                .as_ref()
                .filter(|tr| tr.playing && tr.duration > 0)
                .map(|tr| {
                    tr.sampled
                        .saturating_add(tr.duration.saturating_sub(tr.position))
                }),
        ]
        .into_iter()
        .flatten()
        .min()
    }
    pub fn apply(&mut self, action: Action, now: u64) {
        self.advance(now);
        self.banner = None;
        self.local = action == Action::Progress;
        use Action::*;
        use Page::*;
        match (self.page, action) {
            (_, Select(p)) => self.page = p,
            (_, Progress) => self.page = Home,
            (_, Cycle) => {
                self.page = Page::ALL
                    .iter()
                    .copied()
                    .cycle()
                    .skip_while(|p| *p != self.page)
                    .nth(1)
                    .unwrap_or_default()
            }
            (_, Start(minutes)) => {
                self.length = minutes.clamp(1, 180) * 60_000;
                self.focus = Clock::default();
                self.focus.toggle(now);
                self.page = Focus;
            }
            (Home, Main) => self.apply(Start(25), now),
            (Home, Prev) => self.page = Watch,
            (Home, Next) => self.page = Music,
            (Focus, Main) => self.focus.toggle(now),
            (Focus, Prev) => self.focus = Clock::default(),
            (Focus, Next) => self.length = (self.length + 60_000).min(180 * 60_000),
            (Watch, Prev) => self.watch = Clock::default(),
            (Watch, Main) => self.watch.toggle(now),
            (Watch, Next) => self.page = Focus,
            (
                _,
                Shuffle | Repeat | Player | Lyrics | Volume(_) | Allow | Close | Seek(_) | Desk
                | Look(_),
            ) => {}
            (_, Prev) => self.page = Home,
            (_, Next) => self.page = Focus,
            (_, Main) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::Assistant::{Antigravity, Claude, Codex};
    use Action::*;
    #[test]
    fn controls_follow_the_current_activity() {
        let mut d = Deck::default();
        d.apply(Start(1), 0);
        assert_eq!(d.controls()[1], "Pause");
        d.apply(Main, 400);
        assert_eq!(d.controls()[1], "Start");
        d.apply(Select(Page::Music), 900);
        assert_eq!(d.controls()[1], "Connect");
        d.track = Some(Track {
            playing: true,
            ..Default::default()
        });
        assert_eq!(d.controls(), ["Previous", "Pause", "Next"]);
    }
    #[test]
    fn suspend_and_resume() {
        let mut d = Deck::default();
        d.apply(Start(5), 40);
        d.apply(Main, 5040);
        assert_eq!(d.remaining(90_000), 295_000);
        d.apply(Main, 90_000);
        assert_eq!(d.deadline(95_000), Some(385_000));
        d.advance(390_000);
        assert!(!d.focus.running());
        assert!(d.banner.is_some());
        d.advance(400_000);
        assert!(d.deadline(400_000).is_none());
    }
    #[test]
    fn simultaneous() {
        let mut d = Deck::default();
        d.apply(Select(Page::Watch), 0);
        d.apply(Main, 0);
        d.apply(Start(1), 1000);
        assert_eq!(d.compact(2000), Some(Page::Focus));
        d.advance(70_000);
        assert_eq!(d.compact(70_000), Some(Page::Watch));
        assert_eq!(d.watch.value(70_000), 70_000);
    }
    #[test]
    fn timer_completion_outlasts_audio_and_progress_notices() {
        let mut d = Deck::default();
        d.apply(Start(1), 0);
        d.advance(60_000);
        d.notice(60_200, "Volume".into(), String::new(), 0.5, 1450);
        d.notify(
            NoticeKind::Local,
            60_300,
            "Done".into(),
            String::new(),
            1.,
            2600,
        );
        assert_eq!(d.banner.as_ref().unwrap().kind, NoticeKind::Timer);
        assert_eq!(d.deadline(60_300), Some(64_200));
        d.notice(64_200, "Muted".into(), String::new(), 0., 1450);
        assert_eq!(d.banner.as_ref().unwrap().kind, NoticeKind::Status);
    }
    #[test]
    fn notices_coalesce() {
        let mut d = Deck::default();
        for n in 0..100 {
            d.notice(n, "Volume".into(), n.to_string(), 2., 1200);
        }
        d.advance(1200);
        assert_eq!(d.banner.as_ref().unwrap().detail, "99");
        assert_eq!(d.deadline(1200), Some(1299));
        d.advance(1299);
        assert!(d.banner.is_none());
    }
    #[test]
    fn music_priority_and_seek() {
        let mut d = Deck::default();
        d.apply(Start(10), 100);
        d.track = Some(Track {
            playing: true,
            duration: 10_000,
            sampled: 100,
            position: 500,
            ..Default::default()
        });
        assert_eq!(d.compact(101), Some(Page::Focus));
        d.prefer_music = true;
        assert_eq!(d.compact(101), Some(Page::Music));
        let t = d.track.unwrap();
        assert_eq!(t.at(101), 501);
        assert_eq!(t.at(40_000), 10_000);
        assert_eq!(fraction(4, 0), 0.);
    }
    #[test]
    fn stop_stale_playback_without_polling() {
        let mut d = Deck {
            track: Some(Track {
                playing: true,
                duration: 5000,
                position: 4500,
                sampled: 3000,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(d.deadline(3000), Some(3500));
        d.advance(3500);
        assert_eq!(d.deadline(3500), None);
        assert_eq!(d.compact(3500), None);
        assert_eq!(d.track.unwrap().at(5000), 5000);
    }
    #[test]
    fn calendar_wakeup() {
        let d = Deck {
            meeting: Some(("Lunch".into(), 400_000)),
            ..Default::default()
        };
        assert_eq!(d.deadline(0), Some(100_000));
        assert_eq!(d.compact(100_000), Some(Page::Agenda));
        assert_eq!(d.deadline(105_000), Some(400_000));
        assert_eq!(d.deadline(400_000), None);
    }
    #[test]
    fn padlock_closes_then_opens_once_and_hides_notices() {
        let mut d = Deck::default();
        d.session(0, false);
        assert_eq!(d.lock, Lock::Off);
        d.session(0, true);
        d.session(100, true);
        assert_eq!(d.deadline(100), Some(260));
        d.advance(260);
        assert_eq!((d.lock, d.deadline(260)), (Lock::Closed, None));
        d.notice(300, "Volume".into(), String::new(), 0.5, 1450);
        d.advance(300);
        assert!(d.banner.is_none());
        d.session(5000, false);
        assert_eq!(d.lock, Lock::Opening(6700));
        d.session(5100, true);
        assert_eq!(d.lock, Lock::Closing(5360));
        d.session(5200, false);
        d.advance(6900);
        assert_eq!(d.lock, Lock::Off);
    }
    #[test]
    fn wrap_and_bounds() {
        let mut d = Deck::default();
        for _ in Page::ALL {
            d.apply(Cycle, 0);
        }
        assert_eq!(d.page, Page::Home);
        d.apply(Start(u64::MAX), 0);
        d.apply(Next, 1);
        assert_eq!(d.length, 10_800_000);
        assert_eq!(duration(d.length), "3:00:00");
    }
    fn agent(d: &mut Deck, step: agent::Step, now: u64) {
        d.follow(Claude, true);
        d.agent(Event::new(Claude, "a", step).unwrap(), now)
    }
    fn prompt() -> agent::Step {
        agent::Step::Start(Some("Private prompt".into()))
    }
    #[test]
    fn an_assistant_comes_after_clocks_and_before_music() {
        let mut d = Deck::default();
        agent(&mut d, prompt(), 0);
        d.track = Some(Track {
            playing: true,
            ..Default::default()
        });
        assert_eq!(d.compact(1), Some(Page::Home));
        d.prefer_music = true;
        assert_eq!(d.compact(1), Some(Page::Music));
        d.prefer_music = false;
        d.apply(Start(5), 1);
        assert_eq!(d.compact(2), Some(Page::Focus));
    }
    #[test]
    fn only_a_known_end_is_announced_and_never_over_the_timer() {
        let mut d = Deck::default();
        agent(&mut d, agent::Step::Done, 0);
        assert!(d.banner.is_none());
        for (step, title) in [
            (agent::Step::Done, "Claude Code is done"),
            (agent::Step::Failed, "Claude Code stopped"),
        ] {
            agent(&mut d, prompt(), 0);
            agent(&mut d, step, 10);
            let banner = d.banner.take().unwrap();
            assert_eq!((banner.title.as_str(), banner.until), (title, 4010));
        }
        agent(&mut d, prompt(), 0);
        agent(&mut d, agent::Step::Gone, 10);
        assert!(d.banner.is_none());
        d.notify(
            NoticeKind::Timer,
            10,
            "Time’s up".into(),
            String::new(),
            1.,
            4200,
        );
        agent(&mut d, prompt(), 20);
        agent(&mut d, agent::Step::Done, 30);
        assert_eq!(d.banner.unwrap().title, "Time’s up");
    }
    #[test]
    fn turning_one_assistant_off_leaves_the_other() {
        let mut d = Deck::default();
        let turn = |d: &mut Deck, who, step, now| d.agent(Event::new(who, "a", step).unwrap(), now);
        // Nothing before the user asks, even if the message comes.
        turn(&mut d, Codex, prompt(), 0);
        assert!(d.agents.visible(0).is_none());
        for (off, other) in [
            (Claude, Codex),
            (Codex, Claude),
            (Antigravity, Codex),
            (Claude, Antigravity),
        ] {
            for who in [off, other] {
                d.follow(who, true);
                turn(&mut d, who, prompt(), 0);
            }
            turn(&mut d, other, agent::Step::Done, 1);
            let title = d.banner.clone().unwrap().title;
            assert_eq!(title, format!("{} is done", other.facts().name));
            turn(&mut d, other, prompt(), 2);
            d.follow(off, false);
            assert_eq!(d.banner.as_ref().unwrap().title, title);
            assert_eq!(d.agents.visible(2).unwrap().who(), other);
            d.follow(other, false);
            assert!(d.banner.is_none() && d.agents.visible(2).is_none());
        }
    }
    /// Two turns at once, one started from an app and one in a terminal.
    #[test]
    fn each_turn_keeps_the_name_of_the_app_that_started_it() {
        use crate::{assistant::Origin, bubble, wing};
        for (who, from, stopped) in [
            (Claude, Origin::T3Code, "T3 Code stopped"),
            (Codex, Origin::T3Code, "T3 Code stopped"),
            (Claude, Origin::OpenBot, "OpenBot stopped"),
        ] {
            let plain = Source::from(who);
            let from = Some(from);
            let app = Source { who, from };
            let mut d = Deck::default();
            d.follow(who, true);
            let turn = |d: &mut Deck, source: Source, id: &str, step, now| {
                d.agent(Event::new(source, id, step).unwrap(), now);
            };
            let shown = |d: &Deck, source: Source| {
                assert_eq!(d.agents.visible(9).unwrap().source(), source);
                let wing = wing::current(d, 9, true).unwrap();
                assert_eq!(wing.mark, wing::Mark::App(source));
            };
            let said = |d: &mut Deck, source: Source| {
                let banner = d.banner.take().unwrap();
                assert_eq!(banner.kind, NoticeKind::Agent(source));
                assert_eq!(banner.title, format!("{} is done", source.name()));
            };
            for (first, last) in [(plain, app), (app, plain)] {
                turn(&mut d, first, "a", prompt(), 0);
                turn(&mut d, last, "b", prompt(), 1);
                shown(&d, last);
                turn(&mut d, last, "b", agent::Step::Done, 2);
                said(&mut d, last);
                shown(&d, first);
                turn(&mut d, first, "a", agent::Step::Done, 3);
                said(&mut d, first);
                // The same session, taken up again elsewhere. Its end changes nothing.
                turn(&mut d, first, "a", prompt(), 4);
                turn(&mut d, last, "a", prompt(), 5);
                shown(&d, last);
                turn(&mut d, first, "a", agent::Step::Done, 6);
                said(&mut d, last);
                assert!(d.agents.visible(9).is_none());
            }
            // It still belongs to its assistant: turned off, all of it goes.
            turn(&mut d, app, "a", prompt(), 7);
            turn(&mut d, app, "a", agent::Step::Failed, 7);
            assert_eq!(d.banner.as_ref().unwrap().title, stopped);
            turn(&mut d, app, "a", prompt(), 8);
            shown(&d, app);
            d.follow(who, false);
            assert!(d.banner.is_none() && d.agents.visible(9).is_none());
            // Beside the notch and in a bubble, nothing moves.
            let mark = |source| {
                let mut d = Deck::default();
                d.follow(who, true);
                d.agents.show_words(who, true);
                turn(&mut d, source, "a", prompt(), 0);
                let wing = wing::current(&d, 9, true).unwrap();
                let size = crate::Size { w: 196., h: 32. };
                let bubble = bubble::Bubble {
                    live: bubble::Live::Agent,
                    mark: wing.mark,
                    color: wing.color,
                };
                assert_eq!(bubble.name(), source.working());
                (
                    (wing.side(), wing.draw(size)),
                    (bubble.width(33.), bubble.draw(33.)),
                )
            };
            assert_eq!(mark(plain), mark(app));
        }
    }
    /// The same assistant in OpenBot, in T3 Code and in a terminal.
    #[test]
    fn three_turns_at_once_end_under_their_own_names() {
        use crate::{assistant::Origin, wing};
        let source = |from| Source { who: Claude, from };
        let all = [
            (source(Some(Origin::OpenBot)), "a", "OpenBot is done"),
            (source(Some(Origin::T3Code)), "b", "T3 Code is done"),
            (source(None), "c", "Claude Code is done"),
        ];
        // Each in turn is the last to start, then all end, that one first.
        for first in 0..all.len() {
            let mut d = Deck::default();
            d.follow(Claude, true);
            let mut turns = all;
            turns.rotate_left(first);
            for (source, id, _) in turns.into_iter().rev() {
                d.agent(Event::new(source, id, prompt()).unwrap(), 0);
            }
            for (source, id, title) in turns {
                assert_eq!(d.agents.visible(1).unwrap().source(), source);
                let wing = wing::current(&d, 1, true).unwrap();
                assert_eq!(wing.mark, wing::Mark::App(source));
                d.agent(Event::new(source, id, agent::Step::Done).unwrap(), 1);
                let banner = d.banner.take().unwrap();
                assert_eq!(banner.kind, NoticeKind::Agent(source));
                assert_eq!(banner.title, title);
            }
            assert!(d.agents.visible(1).is_none());
        }
    }
    /// Before each call to the model, all along the turn.
    #[test]
    fn a_turn_that_says_it_again_changes_nothing_on_screen() {
        use crate::wing::current;
        let mut d = Deck::default();
        d.follow(Antigravity, true);
        d.agents.show_words(Antigravity, true);
        let turn = |d: &mut Deck, step, now| {
            d.agent(Event::new(Antigravity, "a", step).unwrap(), now);
        };
        turn(&mut d, prompt(), 0);
        let first = current(&d, 0, true);
        assert!(first.is_some() && d.banner.is_none());
        for now in 1..1_000 {
            turn(&mut d, prompt(), now);
            assert_eq!(current(&d, now, true), first);
            assert!(d.banner.is_none());
        }
        turn(&mut d, agent::Step::Done, 1_000);
        let title = |d: &Deck| d.banner.clone().map(|b| b.title);
        assert_eq!(title(&d).as_deref(), Some("Antigravity is done"));
        // A canceled one leaves without a word.
        d.banner = None;
        turn(&mut d, prompt(), 2_000);
        turn(&mut d, agent::Step::Gone, 2_001);
        assert!(d.banner.is_none() && d.agents.visible(2_001).is_none());
        turn(&mut d, prompt(), 3_000);
        turn(&mut d, agent::Step::Failed, 3_001);
        assert!(title(&d).unwrap().starts_with("Antigravity "));
        assert_ne!(title(&d).as_deref(), Some("Antigravity is done"));
    }
    #[test]
    fn a_locked_session_shows_and_announces_nothing_of_an_assistant() {
        use crate::wing::{Mark, Tail, current};
        // Before, during and after the lock, up to the end of each movement.
        for (end, told) in [
            (5, true),
            (150, false),
            (5_000, false),
            (9_500, false),
            (12_000, true),
        ] {
            let mut d = Deck::default();
            d.agents.show_words(Claude, true);
            agent(&mut d, prompt(), 0);
            let mut shown = false;
            for now in (0..14_000).step_by(50) {
                if now == 100 {
                    d.session(now, true)
                }
                if now == 9_000 {
                    d.session(now, false)
                }
                if now == end / 50 * 50 {
                    agent(&mut d, agent::Step::Done, now)
                }
                d.advance(now);
                shown |= d.banner.is_some();
                if d.lock != Lock::Off {
                    assert!(d.banner.is_none());
                    let wing = current(&d, now, true).unwrap();
                    assert!(matches!(wing.mark, Mark::Lock(_)) && wing.tail == Tail::None);
                }
                if now >= 100 {
                    assert!(!format!("{d:?}").contains("Private"), "{now}");
                }
            }
            assert_eq!(shown, told, "{end}");
        }
    }
}
