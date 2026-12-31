//! Platform-independent layout in global AppKit points and interaction policy.
#![forbid(unsafe_code)]
pub mod activity;
pub mod desk;
pub mod files;
pub mod guide;
pub mod hooks;
pub mod icon;
pub mod lyrics;
#[cfg(unix)]
pub mod patch;
pub mod pods;
pub mod scene;
pub mod screens;
pub mod stage;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub x: f64,
    pub top: f64,
    pub size: Size,
    pub inset: f64,
    /// Inner edges of the two usable regions, in global points.
    pub gap: Option<(f64, f64)>,
    pub scale: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub center: f64,
    pub top: f64,
    pub closed: Size,
    pub open: Size,
    pub physical: bool,
    /// From the camera to the nearest side of the screen.
    pub reach: f64,
}

impl Screen {
    pub fn layout(self, virtual_notch: bool) -> Option<Layout> {
        let Size { w, h } = self.size;
        let s = self.scale;
        if ![self.x, self.top, w, h, s, self.inset]
            .into_iter()
            .all(f64::is_finite)
            || w < 160.
            || h < 120.
            || s < 1.
            || self.inset < 0.
            || self.inset > h - 80.
        {
            return None;
        }
        let snap = |v: f64| (v * s).round() / s;
        let gap = self.gap.filter(|&(l, r)| {
            self.inset > 0.
                && self.x <= l
                && l < r
                && r <= self.x + w
                && l - self.x >= 12.
                && self.x + w - r >= 12.
        });
        let (center, top, width, height) = match gap {
            Some((l, r)) => (snap((l + r) * 0.5), self.top, r - l + 12., self.inset),
            None if virtual_notch => (snap(self.x + w * 0.5), self.top - self.inset, 104., 22.),
            _ => return None,
        };
        let limit = ((center - self.x).min(self.x + w - center) * s).floor() * 2. / s;
        let closed = Size {
            w: (width * s).ceil() / s,
            h: (height * s).ceil() / s,
        };
        if closed.w > limit {
            return None;
        }
        let open = Size {
            // Room for the widest wing on each side of the camera.
            w: (closed.w + 176.).max(368.).min(limit),
            h: (closed.h + scene::LANE).min(h - (self.top - top)),
        };
        Some(Layout {
            center,
            top: snap(top),
            closed,
            open,
            physical: gap.is_some(),
            reach: limit / 2.,
        })
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    #[default]
    Closed,
    Intro,
    Hud,
    Dragging,
    Hover,
    Expanded,
    Leaving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Launch,
    Peek,
    DragEnter,
    DragExit,
    ShowHud,
    ClearHud,
    Open,
    Enter,
    Exit,
    Timeout,
    ReduceMotion,
    /// The session locks. Nothing private stays on screen.
    Lock,
}

impl State {
    pub fn next(self, event: Event) -> Self {
        use Event::*;
        use State::*;
        match (self, event) {
            (_, Lock) => Closed,
            (_, DragEnter) => Dragging,
            (Dragging, DragExit) => Leaving,
            (Closed, Launch) => Intro,
            (Closed | Hover | Intro, ShowHud) => Hud,
            (Hud, ClearHud) => Closed,
            (_, Open) | (Hud, Enter) => Expanded,
            (Closed, Enter) => Hover,
            (Intro | Leaving, Enter) | (Hover, Timeout) => Expanded,
            (Expanded, Peek) => Leaving,
            (Expanded, Exit) => Leaving,
            (Hover, Exit) | (Leaving | Intro, Timeout) | (Intro, ReduceMotion) => Closed,
            _ => self,
        }
    }

    /// The caller cancels an outstanding one-shot whenever the state changes.
    pub fn delay_ms(self) -> Option<u64> {
        match self {
            Self::Intro => Some(1050),
            Self::Hover => Some(120),
            Self::Leaving => Some(220),
            _ => None,
        }
    }
    pub fn expanded(self) -> bool {
        matches!(
            self,
            Self::Dragging | Self::Intro | Self::Hud | Self::Expanded | Self::Leaving
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Event::*;
    use State::*;
    #[test]
    fn drop_stays_open_until_exit() {
        assert_eq!(
            Hover.next(DragEnter).next(Exit).next(Timeout).next(ShowHud),
            Dragging
        );
        assert!(Dragging.expanded());
        assert_eq!(Dragging.next(DragExit).next(Timeout), Closed);
    }
    #[test]
    fn hud_never_interrupts_pointer() {
        assert_eq!(Closed.next(ShowHud).next(ClearHud), Closed);
        assert_eq!(Closed.next(ShowHud).next(Enter).next(ClearHud), Expanded);
        assert_eq!(Expanded.next(ShowHud), Expanded);
    }
    fn screen() -> Screen {
        Screen {
            x: -1728.,
            top: 52.,
            size: Size { w: 1728., h: 1117. },
            inset: 38.,
            gap: Some((-960., -774.)),
            scale: 2.,
        }
    }
    #[test]
    fn a_real_notch_is_as_tall_as_the_camera() {
        // Taller, it would hang over the windows below the menu bar.
        for inset in [24., 32., 38.] {
            let l = Screen { inset, ..screen() }.layout(false).unwrap();
            assert_eq!((l.closed.h, l.open.h), (inset, inset + scene::LANE));
        }
    }
    #[test]
    fn respects_asymmetric_camera_and_negative_origin() {
        let l = screen().layout(false).unwrap();
        assert_eq!((l.center, l.top), (-867., 52.));
        assert!(l.closed.w >= 186. && l.closed.h == 38. && l.physical);
    }
    #[test]
    fn malformed_data_preserves_top_inset() {
        for gap in [
            None,
            Some((-10., -50.)),
            Some((f64::NAN, -800.)),
            Some((0., 60.)),
        ] {
            let s = Screen { gap, ..screen() };
            assert!(s.layout(false).is_none());
            let l = s.layout(true).unwrap();
            assert!(!l.physical);
            assert_eq!(l.top, 14.);
        }
    }
    #[test]
    fn invalid_screen_hidden() {
        for scale in [0., f64::NAN, f64::INFINITY] {
            assert!(Screen { scale, ..screen() }.layout(true).is_none());
        }
    }
    #[test]
    fn virtual_display_is_optional() {
        let s = Screen {
            inset: 0.,
            ..screen()
        };
        assert!(s.layout(false).is_none());
        let l = s.layout(true).unwrap();
        assert_eq!(l.top, s.top);
        assert!(!l.physical);
    }
    #[test]
    fn expansion_is_bounded() {
        for scale in [1., 1.5, 2., 3.] {
            for i in 12..1600 {
                let x = -1728. + i as f64;
                let l = Screen {
                    scale,
                    gap: Some((x, x + 100.)),
                    ..screen()
                }
                .layout(true)
                .unwrap();
                assert!(l.center - l.open.w / 2. >= -1728. && l.center + l.open.w / 2. <= 0.);
                assert!(l.open.w >= l.closed.w && l.open.h >= l.closed.h);
            }
        }
    }
    #[test]
    fn crossing_does_not_expand() {
        assert_eq!(Closed.next(Enter).next(Exit).next(Timeout), Closed);
    }
    #[test]
    fn intro_yields_to_pointer() {
        assert_eq!(Closed.next(Launch).next(Enter).next(Timeout), Expanded);
        assert_eq!(Intro.next(ReduceMotion), Closed);
        assert_eq!(Intro.next(Timeout), Closed);
    }
    #[test]
    fn interruptions_never_leave_timers_armed() {
        let mut s = Closed.next(Enter).next(Timeout);
        for _ in 0..100 {
            s = s.next(Exit).next(Enter);
            assert_eq!(s, Expanded);
            assert_eq!(s.delay_ms(), None);
        }
        assert_eq!(s.next(Exit).next(Timeout).delay_ms(), None);
    }
}
pub mod agenda;
pub mod agent;
pub mod assistant;
pub mod bubble;
pub mod distribution;
pub mod gallery;
pub mod jobs;
pub mod json;
pub mod media;
#[cfg(unix)]
pub mod relay;
pub mod signals;
pub mod timing;
pub mod wing;
