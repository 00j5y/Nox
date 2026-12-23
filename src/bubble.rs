//! Two small round bubbles beside the resting notch, one more activity in each.
//! Horizontal distances start at the camera and grow outwards on both sides.
use crate::{
    Layout,
    activity::{Deck, Lock, Page},
    icon::{Icon, Step},
    scene::{Box2, GLOW, MINT, Node, PEACH, Paint, TRACK, icon, shape},
    wing::{self, Mark, Wing},
};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Meeting,
    Focus,
    Watch,
    Music,
    Progress,
}
impl Live {
    fn clock(self) -> bool {
        matches!(self, Live::Focus | Live::Watch)
    }
    /// Card opened by a click.
    pub fn page(self) -> Page {
        match self {
            Live::Meeting => Page::Agenda,
            Live::Focus => Page::Focus,
            Live::Watch => Page::Watch,
            Live::Music => Page::Music,
            Live::Progress => Page::Home,
        }
    }
    /// Spoken name. It never holds a value, a title or a file name.
    pub fn name(self) -> &'static str {
        match self {
            Live::Progress => "Progress",
            _ => self.page().name(),
        }
    }
    fn side(self) -> Side {
        match self {
            Live::Meeting | Live::Focus | Live::Watch => Side::Left,
            Live::Music | Live::Progress => Side::Right,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}
impl Side {
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];
    /// Direction away from the camera.
    pub fn sign(self) -> f64 {
        match self {
            Side::Left => -1.,
            Side::Right => 1.,
        }
    }
}

/// What runs now, first things first. Same order as `Deck::compact`.
pub fn running(deck: &Deck, now: u64) -> Vec<Live> {
    let music = deck.track.as_ref().is_some_and(|t| t.playing);
    let meeting = deck
        .meeting
        .as_ref()
        .is_some_and(|(_, t)| *t > now && *t - now <= 300_000);
    [
        (meeting, Live::Meeting),
        (music && deck.prefer_music, Live::Music),
        (deck.focus.running(), Live::Focus),
        (deck.watch.running(), Live::Watch),
        (music && !deck.prefer_music, Live::Music),
        (deck.jobs.visible(now).is_some(), Live::Progress),
    ]
    .into_iter()
    .filter_map(|(on, live)| on.then_some(live))
    .collect()
}

/// Second and third activities, left then right. The first one keeps the notch.
/// A single clock with music needs no bubble: both share the notch, or music
/// keeps it alone when it goes before timers.
fn split(list: &[Live]) -> [Option<Live>; 2] {
    let mut sides = [None; 2];
    if list.len() == 2 && list.contains(&Live::Music) && list.iter().any(|l| l.clock()) {
        return sides;
    }
    for &live in list.iter().skip(1).take(2) {
        let wanted = live.side() as usize;
        let free = if sides[wanted].is_none() {
            wanted
        } else {
            1 - wanted
        };
        sides[free] = Some(live);
    }
    sides
}

/// One sign on a black disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubble {
    pub live: Live,
    pub mark: Mark,
    pub color: &'static str,
}
impl Bubble {
    fn new(live: Live, deck: &Deck, now: u64) -> Self {
        let (mark, color) = match live {
            Live::Meeting => (Mark::Icon(Icon::Calendar), PEACH),
            Live::Focus => (wing::session(deck, now), GLOW),
            Live::Watch => (wing::lap(deck, now), PEACH),
            Live::Music => (Mark::Cover, MINT),
            Live::Progress => {
                let ratio = deck.jobs.visible(now).map_or(0., |j| j.ratio());
                (Mark::Ring(Icon::Transfer, ratio), MINT)
            }
        };
        Self { live, mark, color }
    }
    /// Boxes from the lower left corner of the square around the disc.
    pub fn draw(&self, size: f64) -> Vec<Node> {
        let (middle, c) = (size / 2., self.color);
        match self.mark {
            Mark::Ring(sign, ratio) => {
                let edge = (size * 0.15).round();
                let w = size - 2. * edge;
                let ring = |paint, tint| shape(edge, edge, w, w, paint, tint);
                let stroke = w * 0.12;
                vec![
                    ring(Paint::Ring(1., stroke), TRACK),
                    ring(Paint::Ring(ratio.clamp(0., 1.), stroke), c),
                    icon(middle, middle, w * 0.53, sign, c),
                ]
            }
            Mark::Cover => {
                let b = cover(size);
                vec![
                    shape(
                        b.x,
                        b.y,
                        b.w,
                        b.h,
                        Paint::Blend(b.w / 2., "0F2622"),
                        "2C6A5B",
                    ),
                    icon(middle, middle, b.w * 0.6, Icon::Note, c),
                ]
            }
            Mark::Icon(sign) => vec![icon(middle, middle, size * 0.54, sign, c)],
            Mark::None | Mark::Lock(_) => Vec::new(),
        }
    }
}
/// Where the app draws the round album picture.
pub fn cover(size: f64) -> Box2 {
    let edge = (size * 0.12).round();
    Box2 {
        x: edge,
        y: edge,
        w: size - 2. * edge,
        h: size - 2. * edge,
    }
}

/// Free space between the notch and a bubble. No window covers it at rest.
const GAP: f64 = 8.;
/// Smallest distance to the side of the screen.
const MARGIN: f64 = 2.;

/// Place of both bubbles around a notch of a given width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// From the camera to the side of the notch.
    pub flank: f64,
    /// Diameter.
    pub size: f64,
    /// From the top of the notch to the centre line.
    pub drop: f64,
    /// Height of the notch.
    pub height: f64,
}
impl Spot {
    /// `side` is the width of a wing. Nothing when the screen is too narrow.
    pub fn new(layout: &Layout, side: f64) -> Option<Self> {
        let closed = layout.closed;
        let spot = Self {
            flank: closed.w / 2. + side,
            size: f64::min(if layout.physical { 26. } else { 20. }, closed.h - 2.),
            drop: closed.h - (closed.h / 2.).round(),
            height: closed.h,
        };
        let fits = spot.flank * 2. <= layout.open.w
            && spot.flank + GAP + spot.size + MARGIN <= layout.reach;
        (fits && spot.size > 0.).then_some(spot)
    }
    /// From the camera to the centre of a detached bubble.
    pub fn center(&self) -> f64 {
        self.flank + GAP + self.size / 2.
    }
    /// Concave corners at the top make the visible body a little narrower.
    pub fn lip(&self) -> f64 {
        (self.height * 0.18).min(7.)
    }
    /// What a point touches: `x` from the camera, `y` down from the top.
    pub fn hit(&self, shown: [bool; 2], x: f64, y: f64) -> Option<Zone> {
        if x.abs() <= self.flank && (0. ..=self.height).contains(&y) {
            return Some(Zone::Notch);
        }
        Side::BOTH.into_iter().find_map(|side| {
            let away = (x - side.sign() * self.center()).hypot(y - self.drop);
            (shown[side as usize] && away <= self.size / 2.).then_some(Zone::Bubble(side))
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Notch,
    Bubble(Side),
}

/// Everything beside the camera at rest on one screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub wing: Option<Wing>,
    /// Left, then right.
    pub bubbles: [Option<Bubble>; 2],
    pub spot: Option<Spot>,
}
impl Row {
    pub fn new(deck: &Deck, now: u64, layout: &Layout, activities: bool, bubbles: bool) -> Self {
        let alone = || Self {
            wing: wing::current(deck, now, activities),
            bubbles: [None; 2],
            spot: None,
        };
        // Behind the padlock nothing tells what is running.
        if deck.lock != Lock::Off || !activities || !bubbles {
            return alone();
        }
        let sides = split(&running(deck, now));
        if sides == [None; 2] {
            return alone();
        }
        // Short news takes the notch. The bubbles stay and follow its width.
        let news = deck.banner.as_ref().and_then(wing::glance);
        let wing = news.or_else(|| wing::activity(deck, now, false));
        let side = wing.as_ref().map_or(0., Wing::side);
        let Some(spot) = Spot::new(layout, side) else {
            return alone();
        };
        Self {
            wing,
            bubbles: sides.map(|s| s.map(|live| Bubble::new(live, deck, now))),
            spot: Some(spot),
        }
    }
    pub fn lives(&self) -> impl Iterator<Item = Live> {
        self.bubbles.iter().flatten().map(|b| b.live)
    }
}

/// `out` goes from 0, inside the notch, to 1, detached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub flank: f64,
    pub out: f64,
}
/// A critically damped movement: it can turn back at any time from the place
/// and the speed on screen, and it never bounces.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    from: Pose,
    to: Pose,
    speed: Pose,
    start: f64,
    rate: f64,
}
/// Decay per second, normal then fast.
const RATES: [f64; 2] = [18., 25.];
/// Time constants before the movement stops for good.
const SETTLED: f64 = 8.;
const FRAMES: usize = 28;
impl Motion {
    pub fn still(at: Pose) -> Self {
        Self {
            from: at,
            to: at,
            speed: Pose { flank: 0., out: 0. },
            start: 0.,
            rate: RATES[0],
        }
    }
    /// Leaves for another place at `time`, in seconds.
    pub fn turn(&self, to: Pose, time: f64, fast: bool) -> Self {
        let (from, speed) = self.state(time);
        Self {
            from,
            to,
            speed,
            start: time,
            rate: RATES[fast as usize],
        }
    }
    pub fn target(&self) -> Pose {
        self.to
    }
    /// Seconds from start to stop. Always under half a second.
    pub fn span(&self) -> f64 {
        SETTLED / self.rate
    }
    /// Seconds still to go at `time`.
    pub fn left(&self, time: f64) -> f64 {
        (self.start + self.span() - time).max(0.)
    }
    pub fn at(&self, time: f64) -> Pose {
        self.state(time).0
    }
    fn state(&self, time: f64) -> (Pose, Pose) {
        let t = (time - self.start).max(0.);
        if t >= self.span() {
            return (self.to, Pose { flank: 0., out: 0. });
        }
        let fade = (-self.rate * t).exp();
        let axis = |from: f64, to: f64, speed: f64| {
            let pull = speed + self.rate * (from - to);
            (
                to + (from - to + pull * t) * fade,
                (speed - self.rate * pull * t) * fade,
            )
        };
        let (flank, a) = axis(self.from.flank, self.to.flank, self.speed.flank);
        let (out, b) = axis(self.from.out, self.to.out, self.speed.out);
        (Pose { flank, out }, Pose { flank: a, out: b })
    }
    /// Evenly spaced poses for a key frame animation, first and last included.
    pub fn poses(&self) -> impl Iterator<Item = Pose> {
        (0..=FRAMES).map(|i| self.at(self.start + self.span() * i as f64 / FRAMES as f64))
    }
}

/// Centre of the disc from the side of the notch.
pub fn travel(spot: &Spot, out: f64) -> f64 {
    let r = spot.size / 2.;
    let hidden = -spot.lip() - r;
    hidden + (GAP + r - hidden) * out.clamp(0., 1.)
}
/// Black shape of a bubble that leaves the side of the notch, y up from the
/// centre line. Two pieces share a neck that thins out, breaks, then each one
/// takes back its half. The number and order of steps never change.
pub fn outline(spot: &Spot, out: f64) -> [Step; 13] {
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let r = spot.size / 2.;
    let wall = -spot.lip();
    let c = travel(spot, out);
    let near = c - r;
    let reach = near - wall;
    let full = GAP + spot.lip();
    let snap = full * 0.6;
    // Thickness of the neck, then return of its two halves.
    let thin = 1. - (reach / snap).clamp(0., 1.);
    let back = ((reach - snap) / (full - snap)).clamp(0., 1.);
    let neck = r * 0.62 * thin;
    let middle = (wall + near) / 2.;
    // A hair of overlap hides the seam while both halves touch.
    let seam = if neck > 0. { 0.4 } else { 0. };

    // The disc, open towards the notch by an angle that the neck fills.
    let open = PI / 3.;
    let on = |angle: f64| [c + r * angle.cos(), r * angle.sin()];
    let bend = |sweep: f64| 4. / 3. * (sweep / 4.).tan() * r;
    let tip = mix(middle - seam, near, back);
    let stretch = (c - r * open.cos() - tip).max(0.);
    let [ax, ay] = on(PI - open);
    let pull = mix(stretch * 0.45, bend(open), back);
    let (hx, hy) = (ax - pull * open.sin(), ay - pull * open.cos());
    let (tx, ty) = (
        mix(tip + stretch * 0.4, near, back),
        mix(neck, bend(open), back),
    );
    let arc = |from: f64, sweep: f64| {
        let to = from + sweep;
        let (k, [x, y], [u, v]) = (bend(sweep), on(from), on(to));
        Step::Cubic([
            x - k * from.sin(),
            y + k * from.cos(),
            u + k * to.sin(),
            v - k * to.cos(),
            u,
            v,
        ])
    };
    let sweep = (2. * PI - 2. * open) / 3.;
    let start = PI + open;

    // The other half stays on the notch and sinks into it.
    let root = wall - 1.;
    let end = mix(middle + seam, root, back);
    let foot = (neck + r * 0.22) * (1. - back);
    let hook = mix(root, end, 0.35);
    [
        Step::Move([ax, ay]),
        Step::Cubic([hx, hy, tx, ty, tip, neck]),
        Step::Line([tip, -neck]),
        Step::Cubic([tx, -ty, hx, -hy, ax, -ay]),
        arc(start, sweep),
        arc(start + sweep, sweep),
        arc(start + 2. * sweep, sweep),
        Step::Close,
        Step::Move([root, -foot]),
        Step::Cubic([root, -mix(foot, neck, 0.6), hook, -neck, end, -neck]),
        Step::Line([end, neck]),
        Step::Cubic([hook, neck, root, mix(foot, neck, 0.6), root, foot]),
        Step::Close,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Screen, Size,
        activity::{Action, Track},
        jobs::Job,
    };
    const NOW: u64 = 508_000;
    const ALL: [Live; 5] = [
        Live::Meeting,
        Live::Focus,
        Live::Watch,
        Live::Music,
        Live::Progress,
    ];
    /// One bit for each activity, then one for the music preference.
    fn deck(bits: u32) -> Deck {
        let on = |live: Live| bits & (1 << live as u32) != 0;
        let mut d = Deck::default();
        if on(Live::Focus) {
            d.apply(Action::Start(25), 0)
        }
        if on(Live::Watch) {
            d.apply(Action::Select(Page::Watch), 0);
            d.apply(Action::Main, 340_000)
        }
        if on(Live::Music) {
            d.track = Some(Track {
                name: "Private song".into(),
                playing: true,
                ..Track::default()
            })
        }
        if on(Live::Meeting) {
            d.meeting = Some(("Private meeting".into(), NOW + 240_000))
        }
        if on(Live::Progress) {
            d.jobs.update(Job::parse("transfer 64", NOW).unwrap())
        }
        d.prefer_music = bits & 32 != 0;
        d
    }
    fn wide() -> Screen {
        Screen {
            x: 0.,
            top: 982.,
            size: Size { w: 1512., h: 982. },
            inset: 32.,
            gap: Some((664., 848.)),
            scale: 2.,
        }
    }
    /// The three notches of the wing tests, on a large screen.
    fn layouts() -> [Layout; 3] {
        [(104., 22., false), (196., 37., true), (198., 43., true)].map(|(w, h, physical)| {
            let mut l = wide().layout(true).unwrap();
            l.closed = Size { w, h };
            l.open.w = (w + 176.).max(368.);
            l.physical = physical;
            l
        })
    }
    fn row(d: &Deck) -> Row {
        Row::new(d, NOW, &layouts()[1], true, true)
    }

    #[test]
    fn every_combination_shows_three_things_at_most() {
        for bits in 0..64 {
            let d = deck(bits);
            let list = running(&d, NOW);
            assert_eq!(list.len(), (bits & 31).count_ones() as usize);
            for live in ALL {
                let on = bits & (1 << live as u32) != 0;
                assert_eq!(list.iter().filter(|l| **l == live).count(), on as usize);
            }
            // The first one is always the choice of the notch.
            let first = list.iter().find(|l| **l != Live::Progress);
            assert_eq!(first.map(|l| l.page()), d.compact(NOW), "{bits}");
            let mut order = ALL.to_vec();
            if d.prefer_music {
                order.swap(2, 3);
                order.swap(1, 2);
            }
            order.retain(|l| list.contains(l));
            assert_eq!(list, order, "{bits}");

            let row = row(&d);
            let mut side: Vec<_> = row.lives().collect();
            let shared = list.len() == 2
                && list.contains(&Live::Music)
                && (list.contains(&Live::Focus) || list.contains(&Live::Watch));
            let expected = if shared || list.len() < 2 {
                &[]
            } else {
                &list[1..list.len().min(3)]
            };
            assert_eq!(side.len(), expected.len(), "{list:?}");
            side.sort_by_key(|l| list.iter().position(|x| x == l));
            assert_eq!(side, expected);
        }
    }
    #[test]
    fn small_sets_and_the_switch_keep_the_wing_as_it_was() {
        for bits in 0..64 {
            let d = deck(bits);
            let list = running(&d, NOW);
            let plain = Row {
                wing: wing::current(&d, NOW, true),
                bubbles: [None; 2],
                spot: None,
            };
            let row = row(&d);
            if row.bubbles == [None; 2] {
                assert_eq!(row, plain, "{list:?}");
            } else if list.len() > 2 {
                // Music has a place of its own, or waits: a clock keeps its ring.
                let cover = row.wing.as_ref().unwrap().mark == Mark::Cover;
                assert_eq!(cover, list[0] == Live::Music, "{list:?}");
            }
            let l = &layouts()[1];
            assert_eq!(Row::new(&d, NOW, l, true, false), plain);
            let none = Row::new(&d, NOW, l, false, true);
            assert_eq!((none.wing, none.bubbles), (None, [None; 2]));
        }
    }
    #[test]
    fn time_goes_left_and_the_rest_goes_right() {
        use Live::*;
        for (list, sides) in [
            (&[Meeting, Focus][..], [Some(Focus), None]),
            (&[Meeting, Music], [None, Some(Music)]),
            (&[Focus, Progress], [None, Some(Progress)]),
            (&[Focus, Watch, Music], [Some(Watch), Some(Music)]),
            (&[Meeting, Music, Focus], [Some(Focus), Some(Music)]),
            // Same wish: the first one keeps its side, the other one crosses.
            (&[Meeting, Focus, Watch], [Some(Focus), Some(Watch)]),
            (&[Watch, Music, Progress], [Some(Progress), Some(Music)]),
            (&[Focus, Music], [None, None]),
            (&[Music, Watch], [None, None]),
        ] {
            assert_eq!(split(list), sides, "{list:?}");
        }
    }
    #[test]
    fn a_new_value_never_moves_a_bubble() {
        for bits in 0..64 {
            let mut d = deck(bits);
            let sides = |r: Row| r.bubbles.map(|b| b.map(|b| b.live));
            let before = sides(row(&d));
            for later in [1, 999, 9_000, 61_000] {
                if d.jobs.visible(NOW).is_some() {
                    d.jobs.update(Job::parse("build 7", NOW + later).unwrap())
                }
                let l = &layouts()[1];
                let after = sides(Row::new(&d, NOW + later, l, true, true));
                assert_eq!(after, before, "{bits}");
            }
        }
    }
    #[test]
    fn no_bubble_behind_the_padlock() {
        for bits in 0..64 {
            for lock in [
                Lock::Closing(NOW + 260),
                Lock::Closed,
                Lock::Opening(NOW + 1700),
            ] {
                let mut d = deck(bits);
                d.lock = lock;
                d.notice(NOW, "Volume".into(), String::new(), 0.4, 1000);
                for l in layouts() {
                    let row = Row::new(&d, NOW, &l, true, true);
                    assert_eq!((row.bubbles, row.spot), ([None; 2], None));
                    let wing = row.wing.unwrap();
                    assert!(matches!(wing.mark, Mark::Lock(_)));
                    assert!(wing.word.is_empty() && wing.tail == wing::Tail::None);
                }
            }
        }
    }
    #[test]
    fn a_bubble_shows_one_sign_and_no_word() {
        for bits in 0..64 {
            for bubble in row(&deck(bits)).bubbles.into_iter().flatten() {
                for size in [20., 26.] {
                    let nodes = bubble.draw(size);
                    let signs = nodes.iter().filter(|n| matches!(n.paint, Paint::Icon(_)));
                    assert_eq!(signs.count(), 1);
                    for n in &nodes {
                        assert!(!matches!(n.paint, Paint::Text(..)));
                        let b = &n.frame;
                        assert!(b.x > 0. && b.y > 0. && b.x + b.w < size && b.y + b.h < size);
                        assert!((b.x * 2. + b.w - size).abs() < 1e-9, "{b:?}");
                    }
                }
                let name = bubble.live.name();
                assert!(!name.contains("Private") && !name.chars().any(|c| c.is_ascii_digit()));
            }
        }
    }
    #[test]
    fn bubbles_clear_the_notch_and_the_screen() {
        for l in layouts() {
            // 86 is the widest wing.
            for side in [0., 30., 60., 86.] {
                let s = Spot::new(&l, side).unwrap();
                let r = s.size / 2.;
                assert!(s.size.is_finite() && s.size > 0.);
                assert!(s.center() - r >= s.flank + 6.);
                assert!(s.center() + r <= l.reach);
                assert!(s.drop - r >= 1. && s.drop + r <= l.closed.h);
                assert!((s.drop - l.closed.h / 2.).abs() <= 0.5);
            }
        }
        // The notch stays centred: the nearest side of the screen decides.
        for (w, wings) in [(280., false), (284., true), (420., true), (900., true)] {
            let screen = Screen {
                size: Size { w, h: 800. },
                inset: 0.,
                gap: None,
                ..wide()
            };
            let l = screen.layout(true).unwrap();
            assert_eq!(Spot::new(&l, 60.).is_some(), wings, "{w}");
            if let Some(s) = Spot::new(&l, 60.) {
                assert!(s.center() + s.size / 2. <= w / 2.);
            }
        }
    }
    #[test]
    fn without_room_the_wing_is_the_one_from_before() {
        let d = deck(31);
        let screen = Screen {
            size: Size { w: 240., h: 800. },
            inset: 0.,
            gap: None,
            ..wide()
        };
        let row = Row::new(&d, NOW, &screen.layout(true).unwrap(), true, true);
        assert_eq!(row.wing, wing::current(&d, NOW, true));
        assert_eq!((row.bubbles, row.spot), ([None; 2], None));
    }
    #[test]
    fn short_news_pushes_the_bubbles_without_hiding_them() {
        let mut d = deck(14);
        let before = row(&d);
        d.notice(NOW, "Volume".into(), "Speakers".into(), 0.4, 1000);
        let after = row(&d);
        assert_eq!(after.wing.as_ref().unwrap().word, "40%");
        assert_eq!(after.bubbles, before.bubbles);
        assert!(after.spot.unwrap().flank > before.spot.unwrap().flank);
    }
    #[test]
    fn clicks_between_the_notch_and_a_bubble_touch_nothing() {
        for l in layouts() {
            let s = Spot::new(&l, 60.).unwrap();
            let both = [true; 2];
            assert_eq!(s.hit(both, 0., 5.), Some(Zone::Notch));
            for side in Side::BOTH {
                let x = |away: f64| side.sign() * away;
                let bubble = Some(Zone::Bubble(side));
                assert_eq!(s.hit(both, x(s.center()), s.drop), bubble);
                for step in 1..8 {
                    let gap = x(s.flank + f64::from(step));
                    for y in [0., s.drop, s.height] {
                        assert_eq!(s.hit(both, gap, y), None);
                    }
                }
                let r = s.size / 2.;
                assert_eq!(s.hit(both, x(s.center() + r + 0.1), s.drop), None);
                // Corners of the square window around the disc.
                let corner = x(s.center() + r - 0.5);
                assert_eq!(s.hit(both, corner, s.drop + r - 0.5), None);
                let mut shown = both;
                shown[side as usize] = false;
                assert_eq!(s.hit(shown, x(s.center()), s.drop), None);
            }
        }
    }

    fn points(steps: &[Step]) -> Vec<[f64; 2]> {
        steps
            .iter()
            .flat_map(|s| match *s {
                Step::Move(p) | Step::Line(p) => vec![p],
                Step::Quad([a, b, c, d]) => vec![[a, b], [c, d]],
                Step::Cubic([a, b, c, d, e, f]) => vec![[a, b], [c, d], [e, f]],
                Step::Close => vec![],
            })
            .collect()
    }
    #[test]
    fn the_neck_stretches_breaks_and_keeps_its_steps() {
        let kinds = |s: &[Step]| s.iter().map(std::mem::discriminant).collect::<Vec<_>>();
        for l in layouts() {
            let s = Spot::new(&l, 60.).unwrap();
            let (r, wall) = (s.size / 2., -s.lip());
            let reference = kinds(&outline(&s, 0.));
            let mut last = f64::MAX;
            let mut broken = false;
            for i in 0..=500 {
                let out = f64::from(i) / 500.;
                let shape = outline(&s, out);
                assert_eq!(kinds(&shape), reference);
                let all = points(&shape);
                assert!(all.iter().flatten().all(|v| v.is_finite()));
                // It stays inside the strip that the app gives to it.
                assert!(all.iter().all(|p| p[1].abs() <= r * 1.2), "{out}");
                assert!(all.iter().all(|p| p[0] <= GAP + s.size * 1.1));
                let (Step::Line([x, y]), Step::Line([u, v])) = (shape[2], shape[10]) else {
                    panic!()
                };
                assert_eq!(v, -y);
                assert!(v <= last + 1e-9, "the neck only gets thinner");
                last = v;
                if travel(&s, out) - r > wall {
                    // One piece until the neck has no width left, then two.
                    assert_eq!(v > 0., u > x, "{out}");
                    broken |= v == 0.;
                    assert!(!broken || v == 0.);
                }
            }
            assert!(broken);
            // Inside at 0, out of sight behind the body of the notch.
            assert!(travel(&s, 0.) + r <= wall + 1e-9);
            // Apart at 1: a plain disc, and nothing left beyond the notch.
            let end = outline(&s, 1.);
            for p in points(&end[8..]) {
                assert!(p[0] <= wall);
            }
            let center = travel(&s, 1.);
            assert!((s.flank + center - s.center()).abs() < 1e-9);
            for p in points(&end[..8]) {
                assert!(p[0] >= GAP - 1e-9);
                let away = (p[0] - center).hypot(p[1]);
                assert!((r - 1e-9..r * 1.2).contains(&away), "{away}");
            }
        }
    }
    #[test]
    fn a_movement_turns_back_without_a_jump() {
        let (home, away) = (
            Pose {
                flank: 150.,
                out: 0.,
            },
            Pose {
                flank: 150.,
                out: 1.,
            },
        );
        for fast in [false, true] {
            let go = Motion::still(home).turn(away, 10., fast);
            assert!(go.span() < 0.5);
            assert_eq!(go.at(10.), home);
            assert_eq!(go.at(10. + go.span()), away);
            let list: Vec<_> = go.poses().collect();
            assert_eq!((list[0], list[list.len() - 1]), (home, away));
            assert!(list.windows(2).all(|p| p[1].out >= p[0].out));
            // Nothing moves any more once it arrived.
            assert_eq!(go.at(99.), away);
            for i in 0..=20 {
                let time = 10. + go.span() * f64::from(i) / 20.;
                let wider = Pose {
                    flank: 190.,
                    out: 0.,
                };
                let back = go.turn(wider, time, fast);
                let (here, soon) = (go.at(time), back.at(time + 0.001));
                assert_eq!(back.at(time), here);
                assert!((soon.out - here.out).abs() < 0.02);
                assert!((soon.flank - here.flank).abs() < 1.);
                assert_eq!(back.at(time + back.span()), wider);
                for p in back.poses() {
                    assert!(p.out.is_finite() && (-0.1..=1.1).contains(&p.out));
                    assert!((150. ..=190.).contains(&p.flank));
                }
            }
        }
    }
    #[test]
    fn a_movement_turns_back_without_losing_its_speed() {
        let home = Pose {
            flank: 150.,
            out: 0.,
        };
        let away = Pose {
            flank: 190.,
            out: 1.,
        };
        let h = 1e-5;
        for (fast, then) in [(false, false), (false, true), (true, false), (true, true)] {
            let go = Motion::still(home).turn(away, 10., fast);
            for i in 1..=5 {
                let time = 10. + go.span() * f64::from(i) / 10.;
                let back = go.turn(home, time, then);
                let (old, here, new) = (go.at(time - h), go.at(time), back.at(time + h));
                let out = [(here.out - old.out) / h, (new.out - here.out) / h];
                let flank = [(here.flank - old.flank) / h, (new.flank - here.flank) / h];
                // Still on its way out: a stop here would show as a jolt.
                assert!(out[0] > 1. && (out[1] - out[0]).abs() < 0.05);
                assert!(flank[0] > 40. && (flank[1] - flank[0]).abs() < 2.);
            }
        }
    }
    #[test]
    fn a_short_movement_does_not_end_a_longer_one() {
        let at = |out| Pose { flank: 150., out };
        let slow = Motion::still(at(0.)).turn(at(1.), 10., false);
        let quick = Motion::still(at(0.)).turn(at(1.), 10.01, true);
        assert!(slow.left(10.01) > quick.left(10.01));
        assert_eq!(slow.at(10.01 + slow.left(10.01) + 1e-9), at(1.));
        assert_eq!((slow.left(99.), Motion::still(at(1.)).left(10.)), (0., 0.));
    }
}
