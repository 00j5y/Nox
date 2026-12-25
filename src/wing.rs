//! What the resting notch shows on each side of the camera. One wing per side,
//! of equal width: the black shape stays centred on the camera.
use crate::{
    Size,
    activity::{Banner, Deck, Lock, NoticeKind, Page, duration, fraction},
    assistant::Source,
    scene::{
        self, Align, Box2, Font, GLOW, INK, Icon, MINT, Node, PEACH, Paint, TRACK, Type, icon,
        pill, shape, text,
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    None,
    Icon(Icon),
    /// Progress around a small icon.
    Ring(Icon, f64),
    /// Album cover. A note stands in until the app draws the picture.
    Cover,
    /// Icon of an app. A drawn sign stands in until the app finds the real one.
    App(Source),
    /// Padlock, open or closed.
    Lock(bool),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Tail {
    None,
    Text(String),
    /// First words of a sentence, already short enough.
    Words(String),
    /// Battery outline with its fill and its percentage.
    Cell(u8),
    Wave,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wing {
    pub mark: Mark,
    pub word: String,
    pub tail: Tail,
    pub color: &'static str,
}
const EDGE: f64 = 17.;
const INNER: f64 = 5.;
const CELL: f64 = 26.;
/// Widest words, so that no wing grows past the widest news.
const WORDS: f64 = 60.;

impl Wing {
    fn new(mark: Mark, word: &str, tail: Tail, color: &'static str) -> Self {
        Self {
            mark,
            word: word.into(),
            tail,
            color,
        }
    }
    /// Two wings with the same key only differ by a value: update in place.
    pub fn same_kind(&self, other: &Self) -> bool {
        use std::mem::discriminant as kind;
        let icon = |m: &Mark| match m {
            Mark::Icon(i) | Mark::Ring(i, _) => Some(*i),
            _ => None,
        };
        kind(&self.mark) == kind(&other.mark)
            && kind(&self.tail) == kind(&other.tail)
            && icon(&self.mark) == icon(&other.mark)
            && self.word.is_empty() == other.word.is_empty()
    }
    /// Room needed on each side, in points.
    pub fn side(&self) -> f64 {
        let mark = match self.mark {
            Mark::None => 0.,
            Mark::Icon(_) | Mark::Lock(_) => 15.,
            Mark::Ring(..) => 18.,
            Mark::Cover | Mark::App(_) => 20.,
        };
        let gap = if mark > 0. { 5. } else { 0. };
        let word = match self.tail {
            _ if self.word.is_empty() => 0.,
            _ => gap + width(&self.word),
        };
        let tail = match &self.tail {
            Tail::None => 0.,
            Tail::Text(t) | Tail::Words(t) => width(t),
            Tail::Cell(p) => width(&format!("{p}%")) + 5. + CELL,
            Tail::Wave => 20.,
        };
        (EDGE + (mark + word).max(tail) + INNER).ceil()
    }
    /// Boxes from the lower left corner of a panel of `closed` plus both wings.
    pub fn draw(&self, closed: Size) -> Vec<Node> {
        let side = self.side();
        let w = closed.w + 2. * side;
        let y = (closed.h / 2.).round();
        let c = self.color;
        let mut n = Vec::with_capacity(8);
        let mut x = EDGE;
        match self.mark {
            Mark::None => {}
            Mark::Icon(i) => {
                n.push(icon(x + 7.5, y, 15., i, c));
                x += 20.;
            }
            Mark::Ring(i, ratio) => {
                let b = |paint, tint| shape(x, y - 9., 18., 18., paint, tint);
                n.push(b(Paint::Ring(1., 2.2), TRACK));
                n.push(b(Paint::Ring(ratio.clamp(0., 1.), 2.2), c));
                n.push(icon(x + 9., y, 9.5, i, c));
                x += 23.;
            }
            Mark::Cover => {
                let b = cover(closed);
                n.push(shape(
                    b.x,
                    b.y,
                    b.w,
                    b.h,
                    Paint::Blend(5., "0F2622"),
                    "2C6A5B",
                ));
                n.push(icon(b.x + b.w / 2., y, b.w * 0.6, Icon::Note, c));
                x += b.w + 5.;
            }
            Mark::App(_) => {
                let b = cover(closed);
                n.extend(scene::app(&b, 5., c));
                x += b.w + 5.;
            }
            Mark::Lock(open) => {
                let part = |i| icon(x + 7.5, y + 0.5, 17., i, c);
                n.push(part(if open { Icon::Loose } else { Icon::Shackle }));
                n.push(part(Icon::Lock));
                x += 20.;
            }
        }
        if !self.word.is_empty() {
            let room = side - INNER - x + 8.;
            n.push(text(x, y - 8., room, &self.word, FONT, INK));
        }
        let end = w - EDGE;
        match &self.tail {
            Tail::None => {}
            Tail::Text(t) => {
                let room = side - EDGE;
                let font = Font(12., Align::Right, Type::Digits);
                n.push(text(end - room, y - 8., room, t, font, c));
            }
            Tail::Words(t) => {
                let room = side - EDGE;
                let font = Font(12., Align::Right, Type::Strong);
                n.push(text(end - room, y - 8., room, t, font, INK));
            }
            Tail::Cell(percent) => {
                let ratio = f64::from((*percent).min(100)) / 100.;
                let x = end - CELL;
                n.push(shape(x, y - 6., 23.5, 12., Paint::Pill(4.), "45454F"));
                n.push(pill(x + 24.5, y - 2., 1.5, 4., "45454F"));
                let fill = (19.5 * ratio).max(3.);
                n.push(shape(x + 2., y - 4., fill, 8., Paint::Pill(2.2), c));
                let room = side - EDGE - CELL - 5.;
                let font = Font(12., Align::Right, Type::Digits);
                let value = format!("{percent}%");
                n.push(text(x - 5. - room, y - 8., room, &value, font, INK));
            }
            Tail::Wave => {
                for (i, h) in [7., 12., 15., 10., 6.].into_iter().enumerate() {
                    let h = f64::min(h, closed.h - 8.);
                    let x = end - 20. + i as f64 * 4.4;
                    n.push(shape(x, y - h / 2., 2.4, h, Paint::Wave(true), c));
                }
            }
        }
        n
    }
}
const FONT: Font = Font(12., Align::Left, Type::Strong);
fn width(value: &str) -> f64 {
    scene::advance(value, 12.) + 4.
}
/// Where the app draws the album picture.
pub fn cover(closed: Size) -> Box2 {
    let side = (closed.h - 8.).min(20.);
    Box2 {
        x: EDGE,
        y: (closed.h / 2.).round() - side / 2.,
        w: side,
        h: side,
    }
}

/// Short news that needs no panel: it lives beside the camera.
pub fn glance(b: &Banner) -> Option<Wing> {
    if b.kind != NoticeKind::Status {
        return None;
    }
    let percent = (b.ratio * 100.).round() as u8;
    Some(match b.title.as_str() {
        "Power" => {
            let state = b.detail.rsplit(" · ").next().unwrap_or_default();
            let (word, color) = match state {
                "Charging" => ("Charging", MINT),
                "Plugged in" if percent >= 100 => ("Charged", MINT),
                "Plugged in" => ("Plugged in", MINT),
                _ => ("On battery", if percent <= 20 { PEACH } else { INK }),
            };
            Wing::new(Mark::None, word, Tail::Cell(percent), color)
        }
        _ => return None,
    })
}

/// The padlock comes first, then short news, then the running activity.
pub fn current(deck: &Deck, now: u64, activities: bool) -> Option<Wing> {
    let lock = |open| Some(Wing::new(Mark::Lock(open), "", Tail::None, INK));
    match deck.lock {
        Lock::Closing(_) => return lock(true),
        Lock::Closed => return lock(false),
        // The shackle jumps up at once, stays open, then the wing folds away.
        Lock::Opening(_) => return lock(true),
        Lock::Off => {}
    }
    if let Some(wing) = deck.banner.as_ref().and_then(glance) {
        return Some(wing);
    }
    if !activities {
        return None;
    }
    let music = deck.track.as_ref().is_some_and(|t| t.playing);
    activity(deck, now, music)
}
pub(crate) fn session(deck: &Deck, now: u64) -> Mark {
    Mark::Ring(Icon::Moon, fraction(deck.focus.value(now), deck.length))
}
pub(crate) fn lap(deck: &Deck, now: u64) -> Mark {
    let turn = fraction(deck.watch.value(now) % 60_000, 60_000);
    Mark::Ring(Icon::Stopwatch, turn)
}
/// The activity that comes first. With `shared`, the album cover takes the
/// place of the ring beside a clock.
pub(crate) fn activity(deck: &Deck, now: u64, shared: bool) -> Option<Wing> {
    let timer = |ring, value: String, color| {
        let mark = if shared { Mark::Cover } else { ring };
        Wing::new(mark, "", Tail::Text(value), color)
    };
    Some(match deck.compact(now) {
        Some(Page::Focus) => timer(
            session(deck, now),
            duration(deck.remaining(now).div_ceil(1000) * 1000),
            GLOW,
        ),
        Some(Page::Watch) => timer(lap(deck, now), duration(deck.watch.value(now)), PEACH),
        Some(Page::Music) => Wing::new(Mark::Cover, "", Tail::Wave, MINT),
        Some(Page::Home) => {
            let task = deck.agents.visible(now)?;
            let words = scene::fit(task.words(), 12., WORDS);
            Wing::new(Mark::App(task.source()), "", Tail::Words(words), GLOW)
        }
        Some(Page::Agenda) => {
            let start = deck.meeting.as_ref().map_or(now, |(_, t)| *t);
            let left = start.saturating_sub(now).div_ceil(60_000);
            let mark = Mark::Icon(Icon::Calendar);
            Wing::new(mark, "", Tail::Text(format!("{left} min")), PEACH)
        }
        _ => {
            let j = deck.jobs.visible(now)?;
            let mark = Mark::Ring(Icon::Transfer, j.ratio());
            Wing::new(mark, "", Tail::Text(format!("{}%", j.percent)), MINT)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Action, Track};
    use crate::assistant::Assistant;
    const NOTCHES: [Size; 3] = [
        Size { w: 104., h: 22. },
        Size { w: 196., h: 37. },
        Size { w: 198., h: 43. },
    ];
    #[test]
    fn wings_never_cover_the_camera_nor_leave_the_shape() {
        for (_, wing) in crate::gallery::wings() {
            for closed in NOTCHES {
                let side = wing.side();
                // Room between the camera and the open panel on a 14 inch screen.
                assert!((30.0..=86.).contains(&side), "{side} {wing:?}");
                for n in wing.draw(closed) {
                    let b = n.frame;
                    let left = b.x >= EDGE - 1.5 && b.x + b.w <= side + 6.;
                    let end = closed.w + 2. * side;
                    let right = b.x >= closed.w + side - 6. && b.x + b.w <= end - EDGE + 1.5;
                    assert!(left || right, "{closed:?} {b:?} {wing:?}");
                    assert!(b.y >= 1. && b.y + b.h <= closed.h, "{closed:?} {b:?}");
                }
            }
        }
    }
    #[test]
    fn padlock_hides_every_private_activity() {
        let mut d = Deck::default();
        d.apply(Action::Start(25), 0);
        d.track = Some(Track {
            playing: true,
            ..Track::default()
        });
        d.session(10, true);
        for now in [10, 400, 90_000] {
            d.advance(now);
            let wing = current(&d, now, true).unwrap();
            assert!(matches!(wing.mark, Mark::Lock(_)));
            assert_eq!((wing.tail, wing.word.as_str()), (Tail::None, ""));
        }
        d.session(100_000, false);
        assert_eq!(current(&d, 100_000, true).unwrap().mark, Mark::Lock(true));
        d.advance(101_700);
        assert_eq!(current(&d, 101_700, true).unwrap().mark, Mark::Cover);
    }
    #[test]
    fn short_news_stays_in_the_wings_and_long_news_does_not() {
        let mut d = Deck::default();
        let mut show = |title: &str, detail: &str, ratio| {
            d.notice(0, title.into(), detail.into(), ratio, 1000);
            current(&d, 0, false)
        };
        assert_eq!(show("Volume", "Speakers", 0.4), None);
        assert_eq!(
            show("Power", "72% · Charging", 0.72).unwrap().word,
            "Charging"
        );
        assert_eq!(
            show("Power", "72% · Battery", 0.72).unwrap().word,
            "On battery"
        );
        assert_eq!(show("Low battery", "9% · Battery", 0.09), None);
        assert_eq!(show("Audio output", "Speakers", 0.4), None);
    }
    #[test]
    fn a_running_clock_updates_in_place() {
        let mut d = Deck::default();
        d.apply(Action::Start(25), 0);
        let a = current(&d, 0, true).unwrap();
        let b = current(&d, 1000, true).unwrap();
        assert!(a != b && a.same_kind(&b) && a.side() == b.side());
        assert!(current(&d, 0, false).is_none());
    }
    #[test]
    fn a_prompt_never_widens_the_notch_past_the_widest_news() {
        let mut d = Deck::default();
        d.follow(Assistant::Claude, true);
        d.agents.show_words(Assistant::Claude, true);
        for prompt in [
            "Hi",
            "Refactor the settings page",
            "Supercalifragilistic",
            "WWWWWWWWWWWWWWWWWWWW",
            "Поправь тесты",
            "設定画面を直してください",
            "👩\u{200d}👩\u{200d}👧\u{200d}👦👩\u{200d}👩\u{200d}👧\u{200d}👦👩\u{200d}👩\u{200d}👧\u{200d}👦",
        ] {
            let step = crate::agent::Step::Start(Some(prompt.into()));
            d.agent(
                crate::agent::Event::new(Assistant::Claude, "a", step).unwrap(),
                0,
            );
            let wing = current(&d, 1, true).unwrap();
            assert!(wing.side() <= 86., "{} {wing:?}", wing.side());
            let Tail::Words(words) = &wing.tail else {
                panic!("{wing:?}")
            };
            assert!(prompt.starts_with(words.trim_end_matches('…')));
            assert!(words != "…", "{prompt}");
            for closed in NOTCHES {
                assert_eq!(wing.draw(closed)[0].frame, cover(closed));
            }
        }
        d.agents.show_words(Assistant::Claude, false);
        let wing = current(&d, 1, true).unwrap();
        assert_eq!(wing.tail, Tail::Words("Working".into()));
    }
}
