//! Two small bubbles beside the resting notch, one more activity in each.
//! Horizontal distances start at the camera and grow outwards on both sides.
//! The height of the notch gives every distance around it and the height of a
//! bubble, which gives every size inside the bubble.
use crate::{
    Layout,
    activity::{Action, Deck, Lock, Page},
    icon::{Icon, Step},
    scene::{Box2, GLOW, MINT, Node, PEACH, Paint, app, icon, shape},
    wing::{self, Mark, Wing},
};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    Meeting,
    Focus,
    Watch,
    Agent,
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
            Live::Agent | Live::Progress => Page::Home,
        }
    }
    /// What a click on its bubble does.
    pub fn action(self) -> Action {
        match self {
            Live::Progress => Action::Progress,
            _ => Action::Select(self.page()),
        }
    }
    fn side(self) -> Side {
        match self {
            Live::Meeting | Live::Focus | Live::Watch => Side::Left,
            Live::Agent | Live::Music | Live::Progress => Side::Right,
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
        (deck.agents.visible(now).is_some(), Live::Agent),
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

/// Height of a bubble, as a share of the notch. Both have the same lower edge:
/// the rest stays empty between the bubble and the top of the screen.
const TALL: f64 = 0.9;
/// Width of a bubble with an album cover or the icon of an app. The other ones are discs.
const WIDE: f64 = 1.23;
/// Free space on the centre line of a bubble, between the visible sides, as a
/// share of the notch.
const GAP: f64 = 0.328;
const COVER: f64 = 0.6;
/// Corners of the cover, as a share of its side.
const ROUND: f64 = 0.23;
const DIAL: f64 = 0.355;
/// At least one point, or the light part fades out on a screen without Retina.
const STROKE: f64 = 0.04;
/// The calendar fills most of its box: about 0.37 of the height is visible.
const CALENDAR: f64 = 0.455;
/// Smallest distance to the side of the screen, in points.
const MARGIN: f64 = 2.;

/// One sign on a black shape, a little smaller than the notch.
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
            Live::Agent => {
                let task = deck.agents.visible(now);
                (task.map_or(Mark::None, |t| Mark::App(t.source())), GLOW)
            }
            Live::Music => (Mark::Cover, MINT),
            Live::Progress => {
                let ratio = deck.jobs.visible(now).map_or(0., |j| j.ratio());
                (Mark::Ring(Icon::Transfer, ratio), MINT)
            }
        };
        Self { live, mark, color }
    }
    /// Spoken name. It never holds a value, a title or a file name.
    pub fn name(&self) -> &'static str {
        match (self.live, self.mark) {
            (_, Mark::App(source)) => source.working(),
            (Live::Progress, _) => "Progress",
            _ => self.live.page().name(),
        }
    }
    /// The sign decides, not the side. `size` is the height of the bubble.
    pub fn width(&self, size: f64) -> f64 {
        match self.mark {
            Mark::Cover | Mark::App(_) => size * WIDE,
            _ => size,
        }
    }
    /// Boxes from the lower left corner of a square as tall as the bubble, with
    /// the same centre. A ring has no icon: its colour and its name tell it.
    pub fn draw(&self, size: f64) -> Vec<Node> {
        let (middle, c) = (size / 2., self.color);
        match self.mark {
            Mark::Ring(_, ratio) => {
                let (b, stroke) = (centred(size, size * DIAL), (size * STROKE).max(1.));
                let dial =
                    |ratio, tint| shape(b.x, b.y, b.w, b.h, Paint::Dial(ratio, stroke), tint);
                vec![dial(1., faint(c)), dial(ratio.clamp(0., 1.), c)]
            }
            Mark::Cover => {
                let (b, round) = cover(size);
                vec![
                    shape(b.x, b.y, b.w, b.h, Paint::Blend(round, "0F2622"), "2C6A5B"),
                    icon(middle, middle, b.w * 0.6, Icon::Note, c),
                ]
            }
            Mark::App(_) => {
                let (b, round) = cover(size);
                app(&b, round, c).to_vec()
            }
            Mark::Icon(sign) => vec![icon(middle, middle, size * CALENDAR, sign, c)],
            Mark::None | Mark::Lock(_) => Vec::new(),
        }
    }
}
/// The part of a ring still to come, dark but easy to see on black.
fn faint(color: &str) -> &'static str {
    match color {
        GLOW => "5F567A",
        PEACH => "7A5843",
        _ => "3D7061",
    }
}
fn centred(size: f64, side: f64) -> Box2 {
    let edge = (size - side) / 2.;
    Box2 {
        x: edge,
        y: edge,
        w: side,
        h: side,
    }
}
/// Where the app draws the album picture or an icon, and the radius of its corners.
pub fn cover(size: f64) -> (Box2, f64) {
    let side = size * COVER;
    (centred(size, side), side * ROUND)
}

/// Place of both bubbles around a notch of a given width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// From the camera to the side of the notch, concave corners included.
    pub flank: f64,
    /// Height of the notch.
    pub height: f64,
}
impl Spot {
    /// `side` is the width of a wing, `widest` the one of the largest bubble.
    /// Nothing when the screen is too narrow.
    pub fn new(layout: &Layout, side: f64, widest: f64) -> Option<Self> {
        let closed = layout.closed;
        let spot = Self {
            flank: closed.w / 2. + side,
            height: closed.h,
        };
        let fits =
            spot.flank * 2. <= layout.open.w && spot.near() + widest + MARGIN <= layout.reach;
        (fits && spot.height > 0.).then_some(spot)
    }
    /// Height of a bubble.
    pub fn size(&self) -> f64 {
        self.height * TALL
    }
    pub fn radius(&self) -> f64 {
        self.size() / 2.
    }
    /// From the top of the screen to the centre line of a bubble.
    pub fn depth(&self) -> f64 {
        self.height - self.radius()
    }
    /// Concave corners at the top make the visible body a little narrower.
    pub fn lip(&self) -> f64 {
        (self.height * 0.18).min(7.)
    }
    /// Between the visible side of the notch and a detached bubble. It is
    /// wider than the concave corner: a bubble at rest never meets the panel
    /// of the notch.
    pub fn gap(&self) -> f64 {
        self.height * GAP
    }
    /// From the camera to the nearest point of a detached bubble.
    pub fn near(&self) -> f64 {
        self.flank - self.lip() + self.gap()
    }
    /// What a point touches: `x` from the camera, `y` down from the top.
    /// `shown` holds the width of each visible bubble. The space around it, above
    /// included, touches nothing.
    pub fn hit(&self, shown: [Option<f64>; 2], x: f64, y: f64) -> Option<Zone> {
        let r = self.radius();
        let bubble = Side::BOTH.into_iter().find(|&side| {
            shown[side as usize].is_some_and(|width| {
                let first = self.near() + r;
                let away = side.sign() * x;
                let middle = away.clamp(first, first + (width - self.size()).max(0.));
                (away - middle).hypot(y - self.depth()) <= r
            })
        });
        if let Some(side) = bubble {
            return Some(Zone::Bubble(side));
        }
        let lip = self.lip();
        let ear = lip * (1. - (y / lip).clamp(0., 1.).sqrt()).powi(2);
        let notch = (0. ..=self.height).contains(&y) && x.abs() <= self.flank - lip + ear;
        notch.then_some(Zone::Notch)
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
        let bubbles = sides.map(|s| s.map(|live| Bubble::new(live, deck, now)));
        let widths = bubbles
            .iter()
            .flatten()
            .map(|b| b.width(layout.closed.h * TALL));
        let Some(spot) = Spot::new(layout, side, widths.fold(0., f64::max)) else {
            return alone();
        };
        Self {
            wing,
            bubbles,
            spot: Some(spot),
        }
    }
    pub fn lives(&self) -> impl Iterator<Item = Live> {
        self.bubbles.iter().flatten().map(|b| b.live)
    }
}

/// `out` goes from 0, inside the notch, to 1, detached.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub flank: f64,
    /// Width of the bubble. A new sign can change it, on the far side only.
    pub width: f64,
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
            speed: Pose::default(),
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
            return (self.to, Pose::default());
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
        let (width, b) = axis(self.from.width, self.to.width, self.speed.width);
        let (out, c) = axis(self.from.out, self.to.out, self.speed.out);
        let speed = Pose {
            flank: a,
            width: b,
            out: c,
        };
        (Pose { flank, width, out }, speed)
    }
    /// Evenly spaced poses for a key frame animation, first and last included.
    pub fn poses(&self) -> impl Iterator<Item = Pose> {
        (0..=FRAMES).map(|i| self.at(self.start + self.span() * i as f64 / FRAMES as f64))
    }
}

/// Nearest and farthest points of the black shape in all these poses, from the
/// camera. The shape itself decides, not the notch that hides a part of it: the
/// notch has round corners at the bottom and a spring of its own.
pub fn strip(spot: &Spot, poses: &[Pose]) -> (f64, f64) {
    let mut ends = (f64::INFINITY, f64::NEG_INFINITY);
    for pose in poses {
        for step in outline(spot, *pose) {
            // A curve never leaves the space between its handles.
            let list = match step {
                Step::Move([x, _]) | Step::Line([x, _]) => [x; 3],
                Step::Quad([a, _, b, _]) => [a, b, b],
                Step::Cubic([a, _, b, _, c, _]) => [a, b, c],
                Step::Close => continue,
            };
            for x in list.map(|x| pose.flank + x) {
                ends = (ends.0.min(x), ends.1.max(x))
            }
        }
    }
    ends
}
/// Frame of a panel that shows a bubble between two distances from the camera,
/// in whole points of the screen, y up. It leaves the space above the bubble.
pub fn window(layout: &Layout, spot: &Spot, side: Side, (near, far): (f64, f64)) -> Box2 {
    let place = |away: f64| layout.center + side.sign() * away;
    let (a, b) = (place(near), place(far));
    let (left, right) = (a.min(b).floor(), a.max(b).ceil());
    let low = layout.top - spot.height;
    let (bottom, top) = (low.floor(), (low + spot.size()).ceil());
    Box2 {
        x: left,
        y: bottom,
        w: right - left,
        h: top - bottom,
    }
}

/// Nearest point of a bubble, from the side of the notch.
pub fn travel(spot: &Spot, pose: Pose) -> f64 {
    let way = spot.gap() + pose.width;
    way * pose.out.clamp(0., 1.) - spot.lip() - pose.width
}
/// Black shape of a bubble that leaves the side of the notch, y up from the
/// centre line. Two pieces share a neck that thins out, breaks, then each one
/// takes back its half. The number and order of steps never change: a disc is
/// a capsule with no length between its round ends.
pub fn outline(spot: &Spot, pose: Pose) -> [Step; 16] {
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let r = spot.radius();
    let wall = -spot.lip();
    let near = travel(spot, pose);
    let long = (pose.width - spot.size()).max(0.);
    let reach = near - wall;
    let full = spot.gap();
    let snap = full * 0.6;
    // Thickness of the neck, then return of its two halves.
    let thin = 1. - (reach / snap).clamp(0., 1.);
    let back = ((reach - snap) / (full - snap)).clamp(0., 1.);
    let neck = r * 0.62 * thin;
    let middle = (wall + near) / 2.;
    // A hair of overlap hides the seam while both halves touch.
    let seam = if neck > 0. { 0.4 } else { 0. };

    // The near end, open towards the notch by an angle that the neck fills.
    let open = PI / 3.;
    let on = |angle: f64| [near + r + r * angle.cos(), r * angle.sin()];
    let bend = |sweep: f64| 4. / 3. * (sweep / 4.).tan() * r;
    let tip = mix(middle - seam, near, back);
    let [ax, ay] = on(PI - open);
    let stretch = (ax - tip).max(0.);
    let pull = mix(stretch * 0.45, bend(open), back);
    let (hx, hy) = (ax - pull * open.sin(), ay - pull * open.cos());
    let (tx, ty) = (
        mix(tip + stretch * 0.4, near, back),
        mix(neck, bend(open), back),
    );
    // `far` moves an arc to the other end of the capsule.
    let arc = |from: f64, sweep: f64, far: f64| {
        let to = from + sweep;
        let (k, [x, y], [u, v]) = (bend(sweep), on(from), on(to));
        Step::Cubic([
            x - k * from.sin() + far,
            y + k * from.cos(),
            u + k * to.sin() + far,
            v - k * to.cos(),
            u + far,
            v,
        ])
    };
    let (side, quarter) = (PI / 2. - open, PI / 2.);

    // The other half stays on the notch and sinks into it, deep enough to clear
    // its round corner.
    let root = wall - r * 0.36;
    let end = mix(middle + seam, root, back);
    let foot = (neck + r * 0.22) * (1. - back);
    let hook = mix(root, end, 0.35);
    [
        Step::Move([ax, ay]),
        Step::Cubic([hx, hy, tx, ty, tip, neck]),
        Step::Line([tip, -neck]),
        Step::Cubic([tx, -ty, hx, -hy, ax, -ay]),
        arc(PI + open, side, 0.),
        Step::Line([near + r + long, -r]),
        arc(PI + quarter, quarter, long),
        arc(0., quarter, long),
        Step::Line([near + r, r]),
        arc(quarter, side, 0.),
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
        activity::Track,
        agent,
        assistant::Assistant,
        jobs::Job,
        scene::{DASH, DASHES},
    };
    const NOW: u64 = 508_000;
    const ALL: [Live; 6] = [
        Live::Meeting,
        Live::Focus,
        Live::Watch,
        Live::Agent,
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
        if on(Live::Agent) {
            d.follow(Assistant::Claude, true);
            d.agents.show_words(Assistant::Claude, true);
            let step = agent::Step::Start(Some("Private prompt".into()));
            d.agent(agent::Event::new(Assistant::Claude, "a", step).unwrap(), 0)
        }
        d.prefer_music = bits & 64 != 0;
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
        for bits in 0..128 {
            let d = deck(bits);
            let list = running(&d, NOW);
            assert_eq!(list.len(), (bits & 63).count_ones() as usize);
            for live in ALL {
                let on = bits & (1 << live as u32) != 0;
                assert_eq!(list.iter().filter(|l| **l == live).count(), on as usize);
            }
            // The first one is always the choice of the notch.
            let first = list.iter().find(|l| **l != Live::Progress);
            assert_eq!(first.map(|l| l.page()), d.compact(NOW), "{bits}");
            let mut order = ALL.to_vec();
            if d.prefer_music {
                order.swap(3, 4);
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
        for bits in 0..128 {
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
    fn a_click_on_a_bubble_opens_what_it_shows() {
        use crate::{Event::*, State};
        for bits in 0..128 {
            for live in row(&deck(bits)).lives().collect::<Vec<_>>() {
                let mut d = deck(bits);
                d.apply(live.action(), NOW);
                assert_eq!(d.page, live.page(), "{bits}");
                if live.page() != Page::Home {
                    continue;
                }
                assert_eq!(d.job(NOW).is_some(), live == Live::Progress, "{bits}");
                // Any other choice gives its place back to the assistant.
                let assistant = d.agents.visible(NOW).is_some();
                d.apply(Action::Select(Page::Home), NOW);
                assert_eq!(d.job(NOW).is_some(), !assistant, "{bits}");
            }
        }
        // So does the pointer, once the card of the bubble has closed.
        for hand in [&[Enter, Timeout][..], &[ShowHud, Enter], &[Launch, Enter]] {
            let mut d = deck(1 << Live::Agent as u32 | 1 << Live::Progress as u32);
            let mut state = State::Closed;
            let mut send = |d: &mut Deck, event| {
                d.enter(state, event);
                state = state.next(event);
                state
            };
            d.apply(Live::Progress.action(), NOW);
            for event in [Open, Peek, Enter, Exit, Enter, Exit] {
                send(&mut d, event);
                assert!(d.job(NOW).is_some(), "{event:?}");
            }
            assert_eq!(send(&mut d, Timeout), State::Closed);
            for event in hand {
                send(&mut d, *event);
            }
            assert_eq!(send(&mut d, Enter), State::Expanded);
            assert!(d.job(NOW).is_none(), "{hand:?}");
        }
        // So does the end of the progress.
        let mut d = deck(1 << Live::Agent as u32 | 1 << Live::Progress as u32);
        d.apply(Live::Progress.action(), NOW);
        d.jobs = Default::default();
        d.advance(NOW);
        assert!(!d.local);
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
            (&[Focus, Agent], [None, Some(Agent)]),
            (&[Agent, Music], [None, Some(Music)]),
            (&[Focus, Agent, Music], [Some(Music), Some(Agent)]),
            (&[Music, Watch, Agent], [Some(Watch), Some(Agent)]),
            (&[Meeting, Agent, Progress], [Some(Progress), Some(Agent)]),
            (&[Focus, Music], [None, None]),
            (&[Music, Watch], [None, None]),
        ] {
            assert_eq!(split(list), sides, "{list:?}");
        }
    }
    #[test]
    fn a_new_value_never_moves_a_bubble() {
        for bits in 0..128 {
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
        for bits in 0..128 {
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
        for bits in 0..128 {
            for bubble in row(&deck(bits)).bubbles.into_iter().flatten() {
                for size in [22., 37., 43.] {
                    let nodes = bubble.draw(size);
                    let signs = nodes.iter().filter(|n| matches!(n.paint, Paint::Icon(_)));
                    // A ring is a sign of its own.
                    let ring = matches!(bubble.mark, Mark::Ring(..));
                    assert_eq!(signs.count(), !ring as usize);
                    for n in &nodes {
                        assert_eq!(matches!(n.paint, Paint::Dial(..)), ring);
                        assert!(!matches!(n.paint, Paint::Text(..)));
                        let b = &n.frame;
                        assert!(b.x > 0. && b.y > 0. && b.x + b.w < size && b.y + b.h < size);
                        assert!((b.x * 2. + b.w - size).abs() < 1e-9, "{b:?}");
                    }
                }
                let name = bubble.name();
                assert!(!name.contains("Private") && !name.chars().any(|c| c.is_ascii_digit()));
            }
        }
    }
    /// The notch gives the gap and the bubble, the bubble gives all the rest.
    #[test]
    fn a_bubble_keeps_its_proportions_on_every_notch() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        for l in layouts() {
            let h = l.closed.h;
            for bits in 0..128 {
                let row = Row::new(&deck(bits), NOW, &l, true, true);
                for b in row.bubbles.into_iter().flatten() {
                    let wide = matches!(b.live, Live::Music | Live::Agent);
                    let (s, tall) = (row.spot.unwrap(), 0.9 * h);
                    let n = b.draw(s.size());
                    assert!(near(b.width(tall), if wide { 1.23 * tall } else { tall }));
                    // From the visible side, not from the concave corner.
                    assert!(near(s.near() - (s.flank - s.lip()), 0.328 * h));
                    assert!(near(s.size(), tall) && near(s.radius() * 2., tall));
                    // The same lower edge as the notch.
                    assert!(near(s.depth() + s.radius(), h));
                    let f = &n[0].frame;
                    match b.mark {
                        Mark::Cover | Mark::App(_) => {
                            assert!(near(f.w, 0.6 * tall) && f.w == f.h);
                            let Paint::Blend(round, _) = n[0].paint else {
                                panic!()
                            };
                            assert!(near(round, 0.23 * f.w));
                            let (place, corner) = cover(s.size());
                            assert!(*f == place && round == corner);
                        }
                        Mark::Ring(_, ratio) => {
                            assert_eq!(n.len(), 2);
                            assert!(near(f.w, 0.355 * tall) && f.w == f.h);
                            assert_eq!(f, &n[1].frame);
                            let stroke = (0.04 * s.size()).max(1.);
                            assert_eq!(n[0].paint, Paint::Dial(1., stroke));
                            assert_eq!(n[1].paint, Paint::Dial(ratio, stroke));
                            assert_eq!(n[1].color, b.color);
                        }
                        _ => unreachable!("a meeting always keeps the notch"),
                    }
                }
            }
            let meeting = Bubble::new(Live::Meeting, &deck(1), NOW).draw(0.9 * h);
            assert_eq!(meeting.len(), 1);
            // The calendar covers 85 % of its box.
            let seen = meeting[0].frame.w * 0.85 / (0.9 * h);
            assert!((0.36..=0.4).contains(&seen));
        }
        assert_eq!((DASHES, DASH), (8, 0.8));
    }
    #[test]
    fn both_parts_of_a_ring_show_on_black() {
        let light = |hex: &str| {
            let c = u32::from_str_radix(hex, 16).unwrap();
            let part = |shift: u32| {
                let v = f64::from((c >> shift) & 255) / 255.;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0) + 0.05
        };
        for color in [GLOW, PEACH, MINT] {
            let dark = light(faint(color));
            assert!(dark / 0.05 >= 3., "{color}");
            assert!(light(color) / dark >= 2.5, "{color}");
        }
    }
    #[test]
    fn bubbles_clear_the_notch_and_the_screen() {
        for l in layouts() {
            let widest = l.closed.h * TALL * WIDE;
            // 86 is the widest wing.
            for side in [0., 30., 60., 86.] {
                let s = Spot::new(&l, side, widest).unwrap();
                let r = s.radius();
                assert!(r.is_finite() && r > 0.);
                assert!(s.near() + widest + MARGIN <= l.reach);
                // The round end stays away from the whole side of the notch,
                // concave corner included.
                for i in 0..=400 {
                    let y = s.height - s.size() * f64::from(i) / 400.;
                    let ear = s.lip() * (1. - (y / s.lip()).min(1.).sqrt()).powi(2);
                    let notch = s.flank - s.lip() + ear;
                    let bubble = s.near() + r - (r * r - (s.depth() - y).powi(2)).max(0.).sqrt();
                    assert!(bubble - notch >= s.gap() - 1e-9, "{y}");
                }
            }
        }
        // The notch stays centred: the nearest side of the screen decides.
        for (w, wings) in [(283., false), (284., true), (420., true), (900., true)] {
            let screen = Screen {
                size: Size { w, h: 800. },
                inset: 0.,
                gap: None,
                ..wide()
            };
            let l = screen.layout(true).unwrap();
            assert_eq!(
                Spot::new(&l, 60., 22. * TALL * WIDE).is_some(),
                wings,
                "{w}"
            );
            if let Some(s) = Spot::new(&l, 60., 22. * TALL * WIDE) {
                assert!(s.near() + 22. * TALL * WIDE <= w / 2.);
            }
        }
    }
    /// So one order of the panels is enough, the bubbles behind the notch.
    #[test]
    fn a_bubble_at_rest_never_meets_the_panel_of_the_notch() {
        for l in layouts() {
            for side in 0..=86 {
                let s = Spot::new(&l, f64::from(side), l.closed.h * TALL * WIDE).unwrap();
                for width in [s.size(), s.size() * WIDE] {
                    let ends = (s.near(), s.near() + width);
                    let [left, right] = Side::BOTH.map(|side| window(&l, &s, side, ends));
                    // One point is left to a notch panel on whole points.
                    assert!(left.x + left.w < l.center - s.flank - 1.);
                    assert!(right.x > l.center + s.flank + 1.);
                }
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
    fn the_widest_news_leaves_room_for_both_bubbles() {
        for l in layouts() {
            for title in [
                "Volume",
                "Bluetooth audio available",
                "File transfer",
                "Low battery",
            ] {
                let mut d = deck(14);
                d.notice(NOW, title.into(), "A long device name".into(), 1., 1000);
                let row = Row::new(&d, NOW, &l, true, true);
                assert_eq!(row.lives().count(), 2, "{title}");
            }
        }
    }
    #[test]
    fn short_news_pushes_the_bubbles_without_hiding_them() {
        let mut d = deck(14);
        let before = row(&d);
        d.notice(NOW, "Power".into(), "72% · Charging".into(), 0.72, 1000);
        let after = row(&d);
        assert_eq!(after.wing.as_ref().unwrap().word, "Charging");
        assert_eq!(after.bubbles, before.bubbles);
        assert!(after.spot.unwrap().flank > before.spot.unwrap().flank);
    }
    #[test]
    fn a_volume_change_opens_its_own_card_and_leaves_the_row_alone() {
        let mut d = deck(14);
        let before = row(&d);
        for title in ["Volume", "Muted"] {
            d.notice(NOW, title.into(), "Speakers".into(), 0.4, 1000);
            // Nothing short to show: the notch opens, and no bubble stands
            // beside an open notch.
            assert_eq!(d.banner.as_ref().and_then(wing::glance), None, "{title}");
            // Once the card is gone, everything is back in the same place.
            assert_eq!(row(&d), before, "{title}");
        }
    }
    #[test]
    fn clicks_between_the_notch_and_a_bubble_touch_nothing() {
        for l in layouts() {
            let (h, size) = (l.closed.h, l.closed.h * TALL);
            for width in [size, size * WIDE] {
                let s = Spot::new(&l, 60., width).unwrap();
                let (both, r, line) = ([Some(width); 2], s.radius(), s.depth());
                assert_eq!(s.hit(both, 0., 5.), Some(Zone::Notch));
                for side in Side::BOTH {
                    let x = |away: f64| side.sign() * away;
                    let bubble = Some(Zone::Bubble(side));
                    let body = s.flank - s.lip();
                    assert_eq!(s.hit(both, x(body - 0.1), line), Some(Zone::Notch));
                    for step in 1..20 {
                        let gap = x(body + s.gap() * f64::from(step) / 20.);
                        assert_eq!(s.hit(both, gap, line), None);
                    }
                    // Both round ends and all that lies between them.
                    for away in [0.1, r, width / 2., width - r, width - 0.1] {
                        assert_eq!(s.hit(both, x(s.near() + away), line), bubble);
                    }
                    for y in [h - size + 0.1, h - 0.1] {
                        assert_eq!(s.hit(both, x(s.near() + width / 2.), y), bubble);
                    }
                    assert_eq!(s.hit(both, x(s.near() + width + 0.1), line), None);
                    // Corners of the square window around the bubble.
                    for y in [h - size + 0.5, h - 0.5] {
                        for away in [0.5, width - 0.5] {
                            assert_eq!(s.hit(both, x(s.near() + away), y), None);
                        }
                    }
                    // The space above the bubble, up to the top of the screen.
                    for step in 0..20 {
                        let y = (h - size) * f64::from(step) / 20.;
                        assert_eq!(s.hit(both, x(s.near() + width / 2.), y), None);
                    }
                    // The visible part of the concave corner is the notch.
                    assert_eq!(s.hit(both, x(s.flank - 0.1), 0.), Some(Zone::Notch));
                    let mut shown = both;
                    shown[side as usize] = None;
                    assert_eq!(s.hit(shown, x(s.near() + r), line), None);
                }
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
    /// Points on the curves, not only their handles.
    fn trace(steps: &[Step]) -> Vec<[f64; 2]> {
        let (mut list, mut at) = (Vec::new(), [0.; 2]);
        for step in steps {
            match *step {
                Step::Move(p) => at = p,
                Step::Line(p) => {
                    list.extend((0..=20).map(|i| {
                        let t = f64::from(i) / 20.;
                        [0, 1].map(|k| at[k] + (p[k] - at[k]) * t)
                    }));
                    at = p
                }
                Step::Cubic([a, b, c, d, e, f]) => {
                    let p = [at, [a, b], [c, d], [e, f]];
                    list.extend((0..=40).map(|i| {
                        let t = f64::from(i) / 40.;
                        let u = 1. - t;
                        let k = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
                        [0, 1].map(|j| (0..4).map(|i| k[i] * p[i][j]).sum())
                    }));
                    at = [e, f]
                }
                Step::Quad(_) => panic!("only cubic curves here"),
                Step::Close => {}
            }
        }
        list
    }
    #[test]
    fn the_neck_stretches_breaks_and_keeps_its_steps() {
        let kinds = |s: &[Step]| s.iter().map(std::mem::discriminant).collect::<Vec<_>>();
        for l in layouts() {
            let (h, size) = (l.closed.h, l.closed.h * TALL);
            let s = Spot::new(&l, 60., size * WIDE).unwrap();
            let (r, wall) = (s.radius(), -s.lip());
            let pose = |width, out| Pose {
                flank: s.flank,
                width,
                out,
            };
            // A disc and a capsule share their steps, to turn into each other.
            let reference = kinds(&outline(&s, pose(size, 0.)));
            for width in [size, size * 1.1, size * WIDE] {
                let mut last = f64::MAX;
                let mut broken = false;
                for i in 0..=500 {
                    let out = f64::from(i) / 500.;
                    let shape = outline(&s, pose(width, out));
                    assert_eq!(kinds(&shape), reference);
                    let all = points(&shape);
                    assert!(all.iter().flatten().all(|v| v.is_finite()));
                    // It stays inside the strip that the app gives to it.
                    let near = travel(&s, pose(width, out));
                    let (first, end) = strip(&s, &[pose(width, out)]);
                    assert!((end - s.flank - near - width).abs() < 1e-9);
                    for p in trace(&shape) {
                        assert!(p[1].abs() <= r + 1e-3, "{out}");
                        assert!(p[0] <= near + width + 1e-3, "{out}");
                        assert!(s.flank + p[0] >= first - 1e-9, "{out}");
                    }
                    let (Step::Line([x, y]), Step::Line([u, v])) = (shape[2], shape[13]) else {
                        panic!()
                    };
                    assert_eq!(v, -y);
                    assert!(v <= last + 1e-9, "the neck only gets thinner");
                    last = v;
                    if near > wall {
                        // One piece until the neck has no width left, then two.
                        assert_eq!(v > 0., u > x, "{out}");
                        broken |= v == 0.;
                        assert!(!broken || v == 0.);
                    }
                }
                assert!(broken);
                // Out of sight at 0, behind the body and its round corners.
                let round = (h * 0.44).min(22.);
                for [x, y] in trace(&outline(&s, pose(width, 0.))) {
                    assert!(x <= wall + 1e-9);
                    // Quadratic corner: across, then up from the bottom.
                    let across = ((wall - x) / round).clamp(0., 1.);
                    let floor = round * (1. - across.sqrt()).powi(2);
                    assert!(r + y >= floor - 0.05, "{x} {y} {floor}");
                }
                // Apart at 1: a plain capsule, and nothing left beyond the notch.
                let end = outline(&s, pose(width, 1.));
                for p in points(&end[11..]) {
                    assert!(p[0] <= wall);
                }
                let near = travel(&s, pose(width, 1.));
                assert!((s.flank + near - s.near()).abs() < 1e-9);
                assert!((near - wall - 0.328 * h).abs() < 1e-9);
                for [x, y] in trace(&end[..11]) {
                    let middle = x.clamp(near + r, near + width - r);
                    let away = (x - middle).hypot(y);
                    assert!((away - r).abs() < r * 0.003, "{away}");
                }
            }
        }
    }
    /// The bubble hangs beside the notch: same lower edge, a visible space above.
    #[test]
    fn a_bubble_never_touches_the_top_of_the_screen() {
        for l in layouts() {
            let floor = l.top - l.closed.h;
            for scale in [1., WIDE] {
                let s = Spot::new(&l, 60., l.closed.h * scale).unwrap();
                let width = s.size() * scale;
                let pose = |out| Pose {
                    flank: s.flank,
                    width,
                    out,
                };
                let edges = |out| {
                    let all = trace(&outline(&s, pose(out)));
                    let up = all.iter().map(|p| l.top - s.depth() + p[1]);
                    up.fold((f64::MAX, f64::MIN), |(a, b), y| (a.min(y), b.max(y)))
                };
                let (low, high) = edges(1.);
                assert!((low - floor).abs() < 0.01, "{low}");
                // Two points at least, on the smallest notch too.
                assert!(high <= l.top - 2., "{high}");
                for side in Side::BOTH {
                    let panel = window(&l, &s, side, (s.near(), s.near() + width));
                    assert!(panel.y <= low && panel.y + panel.h >= high - 1e-9);
                    // On whole points: a part of the space has no window at all.
                    assert!(panel.y + panel.h <= l.top - 2., "{panel:?}");
                    let above = side.sign() * (s.near() + width / 2.);
                    assert_eq!(s.hit([Some(width); 2], above, 1.), None);
                }
                // It leaves the notch without rising or falling.
                for i in 0..=100 {
                    let (bottom, top) = edges(f64::from(i) / 100.);
                    assert!((bottom - low).abs() < 0.01 && (top - high).abs() < 0.01);
                }
            }
        }
    }
    /// The notch hides a bubble behind its body, not under its round corners.
    #[test]
    fn a_moving_bubble_is_never_cut_by_its_panel() {
        for l in layouts() {
            let h = l.closed.h * TALL;
            let s = Spot::new(&l, 60., h * WIDE).unwrap();
            let (wall, round) = (-s.lip(), (s.height * 0.44).min(22.));
            let hidden = |x: f64, y: f64| {
                let across = ((wall - x) / round).clamp(0., 1.);
                x <= wall && s.radius() + y >= round * (1. - across.sqrt()).powi(2) - 0.05
            };
            let mut deep = 0;
            let mut check = |go: &Motion| {
                let poses: Vec<_> = go.poses().collect();
                let ends = strip(&s, &poses);
                let panels = Side::BOTH.map(|side| (side, window(&l, &s, side, ends)));
                for pose in &poses {
                    for [x, y] in trace(&outline(&s, *pose)) {
                        let seen = !hidden(x, y);
                        deep += (seen && x < wall - 2.) as usize;
                        for (side, panel) in &panels {
                            let away = l.center + side.sign() * (pose.flank + x);
                            let up = l.top - s.depth() + y;
                            let inside = (panel.x..=panel.x + panel.w).contains(&away)
                                && (panel.y - 1e-3..=panel.y + panel.h + 1e-3).contains(&up);
                            assert!(inside || !seen, "cut in sight: {side:?} {pose:?} {x} {y}");
                            // The notch can be late after a turn and show more.
                            assert!(inside, "cut: {side:?} {pose:?} {x} {y}");
                        }
                    }
                }
            };
            for (from, to) in [(h, h), (h * WIDE, h * WIDE), (h, h * WIDE), (h * WIDE, h)] {
                for wider in [0., 30.] {
                    let at = |width, flank, out| Pose { flank, width, out };
                    let home = at(from, s.flank, 0.);
                    let away = at(to, s.flank + wider, 1.);
                    for (home, away) in [(home, away), (away, home)] {
                        let go = Motion::still(home).turn(away, 10., false);
                        check(&go);
                        for part in [0.1, 0.25, 0.5] {
                            check(&go.turn(home, 10. + go.span() * part, true));
                        }
                    }
                }
            }
            assert!(deep > 0, "a bubble shows under the round corner");
        }
    }
    #[test]
    fn a_new_sign_keeps_the_near_side_in_place() {
        for l in layouts() {
            let h = l.closed.h * TALL;
            let s = Spot::new(&l, 60., h * WIDE).unwrap();
            let at = |width| Pose {
                flank: s.flank,
                width,
                out: 1.,
            };
            for (from, to) in [(h, h * WIDE), (h * WIDE, h)] {
                let go = Motion::still(at(from)).turn(at(to), 10., false);
                let mut last = from;
                for p in go.poses() {
                    assert!((p.flank + travel(&s, p) - s.near()).abs() < 1e-9);
                    assert!((p.width - last).abs() < h * 0.05, "no jump");
                    assert!((h..=h * WIDE).contains(&p.width));
                    last = p.width;
                }
                assert_eq!(last, to);
            }
        }
    }
    #[test]
    fn a_movement_turns_back_without_a_jump() {
        let (home, away) = (
            Pose {
                flank: 150.,
                width: 37.,
                out: 0.,
            },
            Pose {
                flank: 150.,
                width: 37.,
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
                    width: 45.,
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
                    assert!((37. ..=45.).contains(&p.width));
                }
            }
        }
    }
    #[test]
    fn a_movement_turns_back_without_losing_its_speed() {
        let home = Pose {
            flank: 150.,
            width: 37.,
            out: 0.,
        };
        let away = Pose {
            flank: 190.,
            width: 45.,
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
        let at = |out| Pose {
            flank: 150.,
            width: 37.,
            out,
        };
        let slow = Motion::still(at(0.)).turn(at(1.), 10., false);
        let quick = Motion::still(at(0.)).turn(at(1.), 10.01, true);
        assert!(slow.left(10.01) > quick.left(10.01));
        assert_eq!(slow.at(10.01 + slow.left(10.01) + 1e-9), at(1.));
        assert_eq!((slow.left(99.), Motion::still(at(1.)).left(10.)), (0., 0.));
    }
    #[test]
    fn an_assistant_only_adds_its_own_bubble() {
        let bit = 1 << Live::Agent as u32;
        for bits in (0..128).filter(|bits| bits & bit == 0) {
            let without = running(&deck(bits), NOW);
            let mut with = running(&deck(bits | bit), NOW);
            with.retain(|l| *l != Live::Agent);
            assert_eq!(with, without, "{bits}");
        }
        // A clock and music alone still share the notch.
        let shared = row(&deck(0b10010));
        assert_eq!(
            (shared.wing.unwrap().mark, shared.spot),
            (Mark::Cover, None)
        );
        // The icon stands exactly where a cover would, on both shapes.
        let l = &layouts()[1];
        let place = |bits| {
            let row = Row::new(&deck(bits), NOW, l, true, true);
            let bubble = row.bubbles[1].unwrap();
            let size = row.spot.unwrap().size();
            (bubble.width(size), bubble.draw(size)[0].frame.clone())
        };
        assert_eq!(place(0b1001), place(0b10001));
        let mark = |bits| {
            wing::current(&deck(bits), NOW, true)
                .unwrap()
                .draw(l.closed)[0]
                .frame
                .clone()
        };
        assert_eq!(mark(0b1000), mark(0b10000));
    }
}
