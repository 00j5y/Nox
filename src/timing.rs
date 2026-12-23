//! Durations count continuous milliseconds. Wall time is only for calendar dates
//! and the minute shown on the Today card. No periodic idle heartbeat.
use crate::activity::{Deck, Page};

#[derive(Clone, Copy, Default)]
pub struct Display {
    pub card: bool,
    pub badge: bool,
    pub stats: bool,
    pub saving: bool,
}

pub fn meeting_deadline(seconds: u64, wall_ms: u64, now: u64) -> Option<u64> {
    let delta = seconds.checked_mul(1000)?.checked_sub(wall_ms)?;
    if delta == 0 {
        return None;
    }
    now.checked_add(delta)
}

fn next_step(elapsed: u64, interval: u64) -> u64 {
    interval - elapsed % interval
}

pub fn next_update(deck: &Deck, now: u64, wall_ms: u64, display: Display) -> Option<u64> {
    let mut next = deck.deadline(now);
    let mut add = |delay: u64| {
        let time = now.saturating_add(delay);
        next = Some(next.map_or(time, |n| n.min(time)));
    };
    let step = if display.saving { 4000 } else { 1000 };
    // A second screen can still show the badge while a card is open.
    if display.badge {
        match deck.compact(now) {
            Some(Page::Focus) => add(next_step(deck.focus.value(now), step)),
            Some(Page::Watch) => add(next_step(deck.watch.value(now), step)),
            Some(Page::Agenda) => {
                if let Some((_, start)) = &deck.meeting
                    && *start > now
                {
                    add((*start - now - 1) % 60_000 + 1)
                }
            }
            _ => {}
        }
    }
    let page = display.card.then_some(deck.page);
    match page {
        Some(Page::Focus) if deck.focus.running() => add(next_step(deck.focus.value(now), step)),
        Some(Page::Watch) if deck.watch.running() => add(next_step(deck.watch.value(now), step)),
        Some(Page::Music) => {
            if let Some(track) = &deck.track
                && track.playing
                && track.at(now) < track.duration
            {
                add(next_step(track.at(now), step))
            }
        }
        Some(Page::Home) if deck.jobs.visible(now).is_none() => add(next_step(wall_ms, 60_000)),
        Some(Page::Agenda) => {
            if let Some((_, start)) = &deck.meeting
                && *start > now
            {
                add((*start - now - 1) % 60_000 + 1)
            }
        }
        Some(Page::System) if display.stats => add(step.max(2000)),
        _ => {}
    }
    next
}
/// Keep only the earliest pending main-loop callback. A stream of progress
/// messages must never push a timer or the first progress frame into the future.
#[derive(Default, Debug)]
pub struct Wakeup(std::cell::Cell<Option<u64>>);
impl Wakeup {
    pub fn request(&self, at: u64) -> bool {
        if self.0.get().is_some_and(|pending| pending <= at) {
            return false;
        }
        self.0.set(Some(at));
        true
    }
    pub fn clear(&self) {
        self.0.set(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::Action;
    fn open() -> Display {
        Display {
            card: true,
            badge: false,
            stats: true,
            saving: false,
        }
    }
    #[test]
    fn progress_bursts_never_postpone_a_pending_frame() {
        let w = Wakeup::default();
        assert!(w.request(1000));
        assert!(w.request(30));
        for n in 30..200 {
            assert!(!w.request(n))
        }
        assert!(w.request(8));
        assert!(!w.request(30));
        w.clear();
        assert!(w.request(30));
    }
    #[test]
    fn wall_changes_move_calendar_only() {
        let mut d = Deck::default();
        d.apply(Action::Start(15), 400);
        for wall in [1, 60_500, 2_000_000] {
            assert_eq!(next_update(&d, 500, wall, open()), Some(1400));
        }
        assert_eq!(meeting_deadline(60, 12_111, 500), Some(48_389));
        assert_eq!(meeting_deadline(60, 55_000, 500), Some(5500));
        assert_eq!(meeting_deadline(60, 60_000, 500), None);
        assert_eq!(meeting_deadline(u64::MAX, 0, 500), None);
    }
    #[test]
    fn empty_screens_sleep_and_clock_aligns() {
        let mut d = Deck::default();
        assert_eq!(next_update(&d, 1_777, 59_900, Default::default()), None);
        assert_eq!(next_update(&d, 1_777, 59_900, open()), Some(1877));
        d.page = Page::Agenda;
        assert_eq!(next_update(&d, 1777, 0, open()), None);
        d.meeting = Some(("Evening".into(), 180_100));
        assert_eq!(next_update(&d, 1800, 0, open()), Some(60_100));
    }
    #[test]
    fn compact_watch_sleeps_when_hidden() {
        let mut d = Deck {
            page: Page::Watch,
            ..Default::default()
        };
        d.apply(Action::Main, 123);
        d.apply(Action::Main, 423);
        d.apply(Action::Main, 825);
        assert_eq!(next_update(&d, 900, 0, open()), Some(1525));
        assert_eq!(next_update(&d, 900, 0, Default::default()), None);
        d.page = Page::System;
        assert_eq!(next_update(&d, 900, 0, open()), Some(2900));
        assert_eq!(
            next_update(
                &d,
                900,
                0,
                Display {
                    stats: false,
                    ..open()
                }
            ),
            None
        );
        assert_eq!(
            next_update(
                &d,
                900,
                0,
                Display {
                    card: false,
                    badge: true,
                    ..open()
                }
            ),
            Some(1525)
        );
    }
    #[test]
    fn second_screen_badge_remains_live() {
        let mut d = Deck::default();
        d.apply(Action::Start(15), 333);
        d.apply(Action::Select(Page::System), 800);
        assert_eq!(
            next_update(
                &d,
                900,
                0,
                Display {
                    badge: true,
                    ..open()
                }
            ),
            Some(1333)
        );
        assert_eq!(next_update(&d, 900, 0, open()), Some(2900));
    }
    #[test]
    fn energy_saver_never_delays_alarm_after_wake() {
        let mut d = Deck::default();
        d.apply(Action::Start(1), 15);
        let eco = Display {
            saving: true,
            ..open()
        };
        assert_eq!(next_update(&d, 59_988, 0, eco), Some(60_015));
        d.advance(80_000);
        assert_eq!(next_update(&d, 80_000, 0, eco), Some(84_200));
        d.advance(84_200);
        assert_eq!(next_update(&d, 84_200, 0, eco), None);
    }
}
