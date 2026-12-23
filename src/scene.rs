//! Shared drawing and hit geometry. Coordinates are points from the lower left.
use crate::activity::{Action, Page};
pub const INK: &str = "FFFFFF";
pub const DIM: &str = "A3A3AF";
pub const GLOW: &str = "C6B2FF";
pub const MINT: &str = "80EACA";
pub const PEACH: &str = "FFB88C";
pub const LANE: f64 = 134.;
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub page: Page,
    pub title: String,
    pub detail: String,
    pub ratio: f64,
    pub buttons: [&'static str; 3],
    pub color: &'static str,
    pub banner: bool,
    pub badge: String,
}
impl Face {
    pub fn new(
        page: Page,
        title: &str,
        detail: &str,
        ratio: f64,
        buttons: [&'static str; 3],
        color: &'static str,
    ) -> Self {
        Self {
            page,
            title: title.into(),
            detail: detail.into(),
            ratio: ratio.clamp(0., 1.),
            buttons,
            color,
            banner: false,
            badge: String::new(),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Box2 {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl Box2 {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Pill(f64),
    Wave(bool),
    Text(String, f64, bool),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub frame: Box2,
    pub paint: Paint,
    pub color: &'static str,
}
fn pill(x: f64, y: f64, w: f64, h: f64, color: &'static str) -> Node {
    Node {
        frame: Box2 { x, y, w, h },
        color,
        paint: Paint::Pill(h.min(w) / 2.),
    }
}
fn text(x: f64, y: f64, w: f64, value: &str, pt: f64, center: bool, color: &'static str) -> Node {
    let mut t = value
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect::<String>();
    if t.chars().count() == 100 {
        t.push('…')
    }
    Node {
        frame: Box2 {
            x,
            y,
            w,
            h: (pt * 1.35).ceil(),
        },
        color,
        paint: Paint::Text(t, pt, center),
    }
}
fn button(width: f64, i: usize) -> Box2 {
    let w = (width - 64.) / 3.;
    Box2 {
        x: 24. + i as f64 * (w + 8.),
        y: 16.,
        w,
        h: 30.,
    }
}
// Keep the hit targets larger than their glyphs, including on narrow panels.
fn tab(width: f64, i: usize) -> Box2 {
    let w = ((width * 0.5 - 20.) / Page::ALL.len() as f64).min(22.);
    Box2 {
        x: width - 18. - (Page::ALL.len() - i) as f64 * w,
        y: 110.,
        w,
        h: LANE - 110.,
    }
}

#[derive(Default, Clone, Copy)]
pub struct Swipe {
    delta: f64,
    consumed: bool,
}
impl Swipe {
    /// One horizontal gesture selects at most one neighbour. Ignore inertia.
    pub fn update(&mut self, page: Page, dx: f64, dy: f64) -> Option<Action> {
        if self.consumed || !dx.is_finite() || !dy.is_finite() {
            return None;
        }
        if dy.abs() > dx.abs() {
            if dy.abs() > 3. {
                self.consumed = true
            }
            return None;
        }
        self.delta += dx;
        if self.delta.abs() < 32. {
            return None;
        }
        self.consumed = true;
        let pages = Page::ALL;
        let pos = pages.iter().position(|p| *p == page)?;
        let offset = if self.delta < 0. { 1 } else { pages.len() - 1 };
        Some(Action::Select(pages[(pos + offset) % pages.len()]))
    }
}

pub fn hit(width: f64, x: f64, y: f64) -> Option<Action> {
    if width < 240. || y > LANE || !(16.0..width - 16.).contains(&x) {
        return None;
    }
    if let Some((_, page)) = Page::ALL
        .iter()
        .enumerate()
        .find(|(i, _)| tab(width, *i).contains(x, y))
    {
        return Some(Action::Select(*page));
    }
    if y >= 74. {
        return Some(Action::Cycle);
    }
    if y >= 49. {
        return Some(Action::Seek(
            (((x - 26.) / (width - 52.)).clamp(0., 1.) * 100.).round() as u8,
        ));
    }
    [Action::Prev, Action::Main, Action::Next]
        .into_iter()
        .enumerate()
        .find(|(i, _)| button(width, *i).contains(x, y))
        .map(|(_, a)| a)
}
pub fn draw(width: f64, face: &Face) -> Vec<Node> {
    let mut n = Vec::with_capacity(19);
    let c = face.color;
    if width < 240. {
        return vec![text(14., 55., width - 28., &face.title, 15., true, INK)];
    }
    let banner = face.banner;
    let dy = if banner { -24. } else { 0. };
    let label = if banner { "NOX" } else { face.page.name() };
    n.push(text(
        26.,
        114. + dy,
        tab(width, 0).x - 26.,
        &label.to_uppercase(),
        10.,
        false,
        c,
    ));
    if !banner {
        for (i, p) in Page::ALL.iter().enumerate() {
            let target = tab(width, i);
            let active = *p == face.page;
            let w = if active { 14. } else { 5. };
            n.push(pill(
                target.x + (target.w - w) / 2.,
                118.,
                w,
                5.,
                if active { c } else { "55555F" },
            ));
        }
    }
    let music = face.page == Page::Music && !banner && width >= 300.;
    let dx = if music { 51. } else { 0. };
    if music {
        let mut backing = pill(26., 69., 42., 42., "15302B");
        backing.paint = Paint::Pill(10.);
        n.push(backing);
        for (i, h) in [9., 19., 25., 14., 8.].into_iter().enumerate() {
            let mut bar = pill(33.5 + i as f64 * 6., 90. - h / 2., 3., h, MINT);
            bar.paint = Paint::Wave(face.buttons[1] == "Pause");
            n.push(bar);
        }
    }
    let big = if matches!(face.page, Page::Focus | Page::Watch | Page::Home) && !banner {
        21.
    } else {
        18.
    };
    n.push(text(
        25. + dx,
        85. + dy,
        width - 50. - dx,
        &face.title,
        big,
        false,
        INK,
    ));
    n.push(text(
        26. + dx,
        69. + dy,
        width - 52. - dx,
        &face.detail,
        12.,
        false,
        DIM,
    ));
    let y = 58. + dy;
    n.push(pill(26., y, width - 52., 3., "303037"));
    n.push(pill(26., y, ((width - 52.) * face.ratio).max(0.01), 3., c));
    if !banner {
        for (i, title) in face.buttons.iter().enumerate() {
            let b = button(width, i);
            n.push(pill(b.x, b.y, b.w, b.h, if i == 1 { c } else { "222227" }));
            n.push(text(
                b.x,
                b.y + 7.,
                b.w,
                title,
                12.,
                true,
                if i == 1 { "101015" } else { INK },
            ));
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hitboxes_follow_drawing() {
        for width in [260., 320., 368., 410.] {
            for (i, act) in [Action::Prev, Action::Main, Action::Next]
                .into_iter()
                .enumerate()
            {
                let b = button(width, i);
                assert_eq!(hit(width, b.x + b.w / 2., b.y + 3.), Some(act));
            }
            assert_eq!(hit(width, width / 2., 60.), Some(Action::Seek(50)));
            assert_eq!(hit(width, width / 2., 115.), Some(Action::Cycle));
            assert_eq!(hit(width, width / 2., 150.), None);
            assert_eq!(hit(width, 1., 85.), None);
        }
    }
    #[test]
    fn direct_selection_matches_every_marker() {
        for width in [240., 260., 368., 426.] {
            for page in Page::ALL {
                let face = Face::new(page, "", "", 0., [""; 3], MINT);
                let nodes = draw(width, &face);
                for (i, p) in Page::ALL.iter().enumerate() {
                    let b = &nodes[i + 1].frame;
                    assert_eq!(
                        hit(width, b.x + b.w / 2., b.y + b.h / 2.),
                        Some(Action::Select(*p))
                    );
                    assert_eq!(b.w > 5., *p == page);
                    assert!(nodes[0].frame.x + nodes[0].frame.w <= b.x);
                }
            }
        }
    }
    #[test]
    fn swipes_wrap_once_and_reject_vertical_motion() {
        let mut swipe = Swipe::default();
        assert_eq!(swipe.update(Page::Agenda, -20., 0.), None);
        assert_eq!(
            swipe.update(Page::Agenda, -12., 1.),
            Some(Action::Select(Page::Home))
        );
        assert_eq!(swipe.update(Page::Home, -100., 0.), None);
        assert_eq!(
            Swipe::default().update(Page::Home, 45., 0.),
            Some(Action::Select(Page::Agenda))
        );
        let mut vertical = Swipe::default();
        assert_eq!(vertical.update(Page::Music, 3., 30.), None);
        assert_eq!(vertical.update(Page::Music, 70., 0.), None);
    }
    #[test]
    fn labels_and_progress_stay_inside() {
        for width in [172., 260., 368.] {
            let mut f = Face::new(Page::Music, "A", "B", 1.3, ["Back", "Pause", "Next"], MINT);
            for b in [true, false] {
                f.banner = b;
                for n in draw(width, &f) {
                    let r = n.frame;
                    assert!(r.x >= 0. && r.x + r.w <= width && r.y >= 0. && r.y + r.h <= LANE);
                }
            }
        }
    }
}
