//! The guide of the first launch: what it asks, what each answer changes and
//! where everything stands. Coordinates are points from the lower left.
use crate::{
    Layout, Size, gallery,
    scene::{
        Align, Box2, DIM, FAINT, Face, Font, GLOW, INK, Icon, MINT, Node, PEACH, Paint, Type, icon,
        pill, shape, text,
    },
};

/// One thing the user can turn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Music,
    Spotify,
    Online,
    LockPlayer,
    Claude,
    Calendar,
    Jobs,
    Pods,
    Power,
    Volume,
    Shelf,
    Login,
    Instant,
    Glass,
    Saver,
}
pub struct Choice {
    pub pick: Pick,
    pub icon: Icon,
    pub title: &'static str,
    pub lines: [&'static str; 2],
}
const fn choice(
    pick: Pick,
    icon: Icon,
    title: &'static str,
    first: &'static str,
    second: &'static str,
) -> Choice {
    Choice {
        pick,
        icon,
        title,
        lines: [first, second],
    }
}
pub struct Question {
    pub title: &'static str,
    pub detail: &'static str,
    pub color: &'static str,
    pub choices: &'static [Choice],
}
pub const QUESTIONS: [Question; 4] = [
    Question {
        title: "What do you listen to?",
        detail: "The track plays beside the camera, one click from full screen.",
        color: GLOW,
        choices: &[
            choice(
                Pick::Music,
                Icon::Note,
                "Apple Music",
                "Track, artwork",
                "and controls",
            ),
            choice(
                Pick::Spotify,
                Icon::Pulse,
                "Spotify",
                "Track, progress",
                "and controls",
            ),
            choice(
                Pick::Online,
                Icon::Words,
                "Lyrics online",
                "Sends title, artist and",
                "length to lrclib.net",
            ),
            choice(
                Pick::LockPlayer,
                Icon::Lock,
                "Lock screen",
                "The track, visible",
                "while your Mac is locked",
            ),
        ],
    },
    Question {
        title: "What should Nox keep an eye on?",
        detail: "All of this stays on your Mac.",
        color: PEACH,
        choices: &[
            choice(
                Pick::Claude,
                Icon::Prompt,
                "Claude Code",
                "See when a task runs",
                "and when it ends",
            ),
            choice(
                Pick::Calendar,
                Icon::Calendar,
                "Calendar",
                "Your next event,",
                "read only",
            ),
            choice(
                Pick::Jobs,
                Icon::Transfer,
                "Other apps",
                "Progress they report",
                "on this Mac",
            ),
        ],
    },
    Question {
        title: "What may pop up by the camera?",
        detail: "Short alerts, gone after a few seconds.",
        color: MINT,
        choices: &[
            choice(
                Pick::Pods,
                Icon::Pods,
                "AirPods",
                "Battery levels",
                "when they connect",
            ),
            choice(
                Pick::Power,
                Icon::Bolt,
                "Charging",
                "Power adapter",
                "and low battery",
            ),
            choice(
                Pick::Volume,
                Icon::Speaker,
                "Volume",
                "Level, mute",
                "and sound output",
            ),
            choice(
                Pick::Shelf,
                Icon::Tray,
                "File shelf",
                "Drop files on the notch,",
                "find them there later",
            ),
        ],
    },
    Question {
        title: "How should Nox behave?",
        detail: "You can change any of this later in Settings.",
        color: GLOW,
        choices: &[
            choice(
                Pick::Login,
                Icon::Sun,
                "Open at login",
                "Ready as soon as",
                "your Mac starts",
            ),
            choice(
                Pick::Instant,
                Icon::Stopwatch,
                "No delay",
                "Opens the moment",
                "you point at it",
            ),
            choice(
                Pick::Glass,
                Icon::Spark,
                "Clear glass",
                "The desktop shows",
                "through open cards",
            ),
            choice(
                Pick::Saver,
                Icon::Battery,
                "Energy saver",
                "Fewer live updates,",
                "still sound bars",
            ),
        ],
    },
];
impl Pick {
    pub fn all() -> impl Iterator<Item = &'static Choice> {
        QUESTIONS.iter().flat_map(|q| q.choices)
    }
    /// The setting behind a choice, and whether the key says no.
    /// A player and Claude Code go through their own connection.
    pub fn key(self) -> Option<(&'static str, bool)> {
        Some(match self {
            Pick::Music | Pick::Spotify | Pick::Claude => return None,
            Pick::Online => ("Online", false),
            Pick::LockPlayer => ("LockPlayer", false),
            Pick::Calendar => ("CalendarAtLaunch", false),
            Pick::Jobs => ("LocalEvents", false),
            Pick::Pods => ("NoBluetooth", true),
            Pick::Power => ("NoPower", true),
            Pick::Volume => ("NoVolume", true),
            Pick::Shelf => ("NoDrop", true),
            Pick::Login => ("Login", false),
            Pick::Instant => ("Instant", false),
            Pick::Glass => ("NoGlass", true),
            Pick::Saver => ("SavePower", false),
        })
    }
    /// What the notch shows while the user looks at this choice.
    pub fn demo(self) -> Face {
        let name = match self {
            Pick::Music | Pick::Spotify | Pick::Online | Pick::LockPlayer => "Musique",
            Pick::Claude => "Claude Code",
            Pick::Calendar => "Agenda",
            Pick::Jobs => "Transfert",
            Pick::Pods => "AirPods",
            Pick::Power => return Face::alert("Power", "72% · Charging", 0.72),
            Pick::Volume => "Volume",
            Pick::Shelf => "Fichiers",
            Pick::Login | Pick::Instant | Pick::Glass | Pick::Saver => "Accueil",
        };
        let mut scenes = gallery::scenes();
        let i = scenes.iter().position(|(n, _)| *n == name).unwrap_or(0);
        scenes.swap_remove(i).1
    }
}

/// The answers. Nothing is applied before the last click.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Picks(u16);
impl Picks {
    pub fn has(self, p: Pick) -> bool {
        self.0 & 1 << p as u16 != 0
    }
    pub fn set(&mut self, p: Pick, on: bool) {
        let bit = 1 << p as u16;
        if on { self.0 |= bit } else { self.0 &= !bit }
    }
    /// Nox follows one player at a time.
    pub fn toggle(&mut self, p: Pick) {
        let on = !self.has(p);
        self.set(p, on);
        match p {
            Pick::Music if on => self.set(Pick::Spotify, false),
            Pick::Spotify if on => self.set(Pick::Music, false),
            _ => {}
        }
    }
    /// Keys to write, with their new value, only where the answer differs.
    pub fn changes(self, before: Self) -> Vec<(&'static str, bool)> {
        Pick::all()
            .filter(|c| self.has(c.pick) != before.has(c.pick))
            .filter_map(|c| {
                let (key, no) = c.pick.key()?;
                Some((key, self.has(c.pick) != no))
            })
            .collect()
    }
    fn chosen(self) -> impl Iterator<Item = (&'static Choice, &'static str)> {
        QUESTIONS
            .iter()
            .flat_map(|q| q.choices.iter().map(|c| (c, q.color)))
            .filter(move |(c, _)| self.has(c.pick))
    }
    /// What happens after the last click, said before it.
    fn next(self, before: Self) -> [String; 2] {
        let new = |p| self.has(p) && !before.has(p);
        let player = match (new(Pick::Music), new(Pick::Spotify)) {
            (true, _) => Some("Apple Music"),
            (_, true) => Some("Spotify"),
            _ => None,
        };
        let first = match (player, new(Pick::Calendar)) {
            (Some(p), true) => format!("macOS will ask you to allow {p} and your calendar."),
            (Some(p), false) => format!("macOS will ask you to allow {p}."),
            (None, true) => "macOS will ask you to allow your calendar.".into(),
            _ => "Point at the notch to open it.".into(),
        };
        let second = if new(Pick::Claude) {
            "For Claude Code, Nox shows you the file it changes first."
        } else {
            "Everything else is in Settings, in the Nox menu."
        };
        [first, second.into()]
    }
}

/// Welcome, the questions, then the summary.
pub const LAST: usize = QUESTIONS.len() + 1;
/// Seconds. The preview of the documentation follows the same times.
pub mod beat {
    /// The night leaves the notch.
    pub const POUR: f64 = 0.95;
    /// Start and length. The night already covers the screen by then.
    pub const SKY: (f64, f64) = (0.6, 0.8);
    /// The orb follows it.
    pub const DROP: f64 = 0.55;
    /// First words of the welcome.
    pub const WORDS: f64 = 1.25;
    /// Between two elements that enter one after the other.
    pub const STEP: f64 = 0.055;
    pub const ENTER: f64 = 0.5;
    pub const LEAVE: f64 = 0.2;
    /// Everything goes back into the notch.
    pub const CLOSE: f64 = 0.75;
    /// Mass 1. The orb is heavier than the rest of Nox.
    pub const SPRING: (f64, f64) = (95., 13.5);
    /// How far a page slides.
    pub const SHIFT: f64 = 46.;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Next,
    Back,
    Later,
    Tile(usize),
}
/// The place of everything on one screen.
#[derive(Clone, Copy, Debug)]
pub struct Guide {
    pub size: Size,
    /// Middle of the camera, then the lower edge of the resting notch.
    pub camera: (f64, f64),
    tile: f64,
    base: f64,
    /// Height below the open notch.
    free: f64,
}
const GAP: f64 = 16.;
const TILE: f64 = 176.;
pub const ROUND: f64 = 24.;
/// Title and detail of a question: the first tile enters after them.
pub const WORDS: usize = 2;
const FOOT: f64 = 44.;
const DOT: f64 = 7.;
const DOTS: f64 = 34.;
/// Footer, tiles and words of a question.
const BLOCK: f64 = FOOT + 40. + TILE + 34. + 22. + 10. + 44.;
/// The last page, from the orb to its second button.
const ENDS: f64 = 448.;
const MOST: f64 = 4.;

impl Guide {
    /// None when the screen has no room: the settings stay available.
    pub fn new(size: Size, camera: f64, notch: &Layout) -> Option<Self> {
        let free = size.h - notch.open.h;
        let tile = ((size.w - 80. - (MOST - 1.) * GAP) / MOST)
            .min(232.)
            .floor();
        (tile >= 176. && free >= ENDS + 2.).then(|| Self {
            size,
            camera: (camera, size.h - notch.closed.h),
            tile,
            base: ((free - BLOCK) * 0.54).floor(),
            free,
        })
    }
    fn middle(&self) -> f64 {
        (self.size.w / 2.).round()
    }
    /// Centre and size of the orb: large at both ends, then the current dot.
    pub fn orb(&self, step: usize) -> (f64, f64, f64) {
        // Middle of the room left below the open notch.
        let y = |below: f64, all: f64| ((self.free - all) * 0.5 + below).round();
        match step {
            0 => (self.middle(), y(328., 402.), 148.),
            LAST => (self.middle(), y(386., ENDS), 124.),
            n => {
                let (x, y) = self.dot(n);
                (x, y, 30.)
            }
        }
    }
    fn dot(&self, question: usize) -> (f64, f64) {
        let i = question as f64 - (QUESTIONS.len() as f64 + 1.) / 2.;
        (self.middle() + i * DOTS, self.base + FOOT / 2.)
    }
    pub fn tile(&self, step: usize, i: usize) -> Box2 {
        let n = question(step).map_or(1, |q| q.choices.len()) as f64;
        let row = n * self.tile + (n - 1.) * GAP;
        Box2 {
            x: (self.middle() - row / 2.).round() + i as f64 * (self.tile + GAP),
            y: self.base + FOOT + 40.,
            w: self.tile,
            h: TILE,
        }
    }
    /// Buttons of a step with their words.
    pub fn buttons(
        &self,
        step: usize,
        picks: Picks,
        before: Picks,
    ) -> Vec<(Press, Box2, &'static str)> {
        let place = |x: f64, y: f64, w: f64| Box2 { x, y, w, h: FOOT };
        let (m, half) = (self.middle(), (MOST * self.tile + (MOST - 1.) * GAP) / 2.);
        match step {
            0 => {
                let y = self.orb(0).1 - 278.;
                vec![
                    (Press::Next, place(m - 84., y, 168.), "Begin"),
                    (Press::Later, place(m - 84., y - 50., 168.), "Set up later"),
                ]
            }
            LAST => {
                let y = self.orb(LAST).1 - 336.;
                let asks = [Pick::Music, Pick::Spotify, Pick::Calendar, Pick::Claude]
                    .into_iter()
                    .any(|p| picks.has(p) && !before.has(p));
                let go = if asks { "Connect" } else { "Start" };
                vec![
                    (Press::Next, place(m - 84., y, 168.), go),
                    (Press::Back, place(m - 84., y - 50., 168.), "Back"),
                ]
            }
            _ => vec![
                (Press::Back, place(m - half, self.base, 96.), "Back"),
                (
                    Press::Next,
                    place(m + half - 132., self.base, 132.),
                    "Continue",
                ),
            ],
        }
    }
    pub fn hit(&self, step: usize, x: f64, y: f64) -> Option<Press> {
        let tiles = question(step).map_or(0, |q| q.choices.len());
        if let Some(i) = (0..tiles).find(|i| self.tile(step, *i).contains(x, y)) {
            return Some(Press::Tile(i));
        }
        self.buttons(step, Picks::default(), Picks::default())
            .into_iter()
            .find(|(_, b, _)| b.contains(x, y))
            .map(|(p, ..)| p)
    }
    /// Words and buttons of a step, in the order they enter.
    pub fn words(&self, step: usize, picks: Picks, before: Picks) -> Vec<Node> {
        let w = self.size.w;
        let line = |y, value: &str, pt, kind, color| {
            text(0., y, w, value, Font(pt, Align::Center, kind), color)
        };
        let mut n = Vec::new();
        match step {
            0 => {
                let y = self.orb(0).1;
                n.push(line(y - 156., "Meet Nox", 44., Type::Strong, INK));
                let detail = "Four quick questions, then the notch is yours.";
                n.push(line(y - 190., detail, 17., Type::Body, DIM));
            }
            LAST => {
                let y = self.orb(LAST).1;
                n.push(line(y - 132., "Nox is ready", 40., Type::Strong, INK));
                let [first, second] = picks.next(before);
                n.push(line(y - 251., &first, 15., Type::Body, INK));
                n.push(line(y - 275., &second, 15., Type::Body, DIM));
                n.extend(self.chips(picks, y - 190.));
            }
            _ => {
                let Some(q) = question(step) else { return n };
                let top = self.base + BLOCK;
                n.push(line(top - 44., q.title, 32., Type::Strong, INK));
                n.push(line(top - 78., q.detail, 15., Type::Body, DIM));
            }
        }
        for (press, b, name) in self.buttons(step, picks, before) {
            let main = press == Press::Next;
            if main {
                n.push(pill(b.x, b.y, b.w, b.h, INK));
            }
            let (ink, kind) = if main {
                ("14121C", Type::Strong)
            } else {
                (FAINT, Type::Body)
            };
            let font = Font(15., Align::Center, kind);
            n.push(text(b.x, b.y + 10., b.w, name, font, ink));
        }
        n
    }
    /// When each of these nodes enters, as a number of beats. A button and its
    /// label move as one. The tiles come after the title and its detail.
    pub fn order(step: usize, nodes: &[Node]) -> Vec<usize> {
        let tiles = question(step).map_or(0, |q| q.choices.len());
        let (mut beat, mut last) = (0, None);
        nodes
            .iter()
            .map(|n| {
                let starts = match (last.replace(&n.paint), &n.paint) {
                    (None, _) => false,
                    (Some(Paint::Pill(..)), Paint::Text(..)) => false,
                    (_, Paint::Text(..) | Paint::Pill(..)) => true,
                    _ => false,
                };
                beat += usize::from(starts);
                if beat < WORDS { beat } else { beat + tiles }
            })
            .collect()
    }
    /// The answers in one row, each with the colour of its question.
    fn chips(&self, picks: Picks, y: f64) -> Vec<Node> {
        let list: Vec<_> = picks.chosen().collect();
        let step = 48.;
        let left = self.middle() - (list.len() as f64 - 1.) * step / 2.;
        let chip = |(i, (c, color)): (usize, (&Choice, &'static str))| {
            let x = left + i as f64 * step;
            let lock = (c.icon == Icon::Lock).then(|| icon(x, y, 19., Icon::Shackle, "14121C"));
            [
                pill(x - 19., y - 19., 38., 38., color),
                icon(x, y, 19., c.icon, "14121C"),
            ]
            .into_iter()
            .chain(lock)
        };
        list.into_iter().enumerate().flat_map(chip).collect()
    }
    /// The path of the orb. The dots stay while the pages change.
    pub fn dots(&self, step: usize) -> Vec<Node> {
        if question(step).is_none() {
            return Vec::new();
        }
        (1..=QUESTIONS.len())
            .map(|i| {
                let (x, y) = self.dot(i);
                let color = if i < step { GLOW } else { "FFFFFF4D" };
                pill(x - DOT / 2., y - DOT / 2., DOT, DOT, color)
            })
            .collect()
    }
    /// One answer, from the lower left of its own tile.
    pub fn face(&self, step: usize, i: usize, on: bool) -> Vec<Node> {
        let Some((q, c)) = question(step).and_then(|q| Some((q, q.choices.get(i)?))) else {
            return Vec::new();
        };
        let (w, x) = (self.tile, self.tile / 2.);
        let round = Paint::Pill(ROUND);
        let line = |y, value, pt, kind, color| {
            text(10., y, w - 20., value, Font(pt, Align::Center, kind), color)
        };
        let cy = TILE - 54.;
        let disc = if on { q.color } else { "FFFFFF1C" };
        let ink = if on { "14121C" } else { INK };
        let mut n = vec![
            shape(
                0.,
                0.,
                w,
                TILE,
                round,
                if on { "FFFFFF21" } else { "FFFFFF12" },
            ),
            pill(x - 27., cy - 27., 54., 54., disc),
            icon(x, cy, 26., c.icon, if on { "14121C" } else { INK }),
            line(TILE - 114., c.title, 16., Type::Strong, INK),
            line(TILE - 137., c.lines[0], 12.5, Type::Body, DIM),
            line(TILE - 154., c.lines[1], 12.5, Type::Body, DIM),
            pill(
                w - 34.,
                TILE - 34.,
                20.,
                20.,
                if on { q.color } else { "FFFFFF1F" },
            ),
            icon(
                w - 24.,
                TILE - 24.,
                12.,
                Icon::Check,
                if on { "14121C" } else { "FFFFFF00" },
            ),
        ];
        if c.icon == Icon::Lock {
            n.push(icon(x, cy, 26., Icon::Shackle, ink));
        }
        n
    }
    /// The edge of a tile, brighter once chosen.
    pub fn edge(step: usize, on: bool) -> &'static str {
        match question(step).map(|q| q.color) {
            _ if !on => "FFFFFF1C",
            Some(MINT) => "80EACA99",
            Some(PEACH) => "FFB88C99",
            _ => "C6B2FF99",
        }
    }
    /// What the notch shows when a question arrives: an answer already given,
    /// or the first one.
    pub fn opening(step: usize, picks: Picks) -> Option<usize> {
        let q = question(step)?;
        let chosen = q.choices.iter().position(|c| picks.has(c.pick));
        Some(chosen.unwrap_or(0))
    }
}
pub fn question(step: usize) -> Option<&'static Question> {
    QUESTIONS.get(step.checked_sub(1)?)
}
/// Side of the drawing below. Layers scale it: nothing is an image.
pub const ORB: f64 = 148.;
/// The orb of the logo, to clip to a circle: a dark sphere with a silver rim
/// and the notch cut at the top.
pub fn mark() -> [Node; 6] {
    let (d, rim) = (ORB, 1.8);
    let disc = |by: f64, to, color| {
        let side = d - 2. * by;
        shape(by, by, side, side, Paint::Blend(side / 2., to), color)
    };
    let light = |x: f64, y: f64, side: f64, color| {
        let r = side / 2.;
        shape(d * x - r, d * y - r, side, side, Paint::Aura, color)
    };
    let cut = |by: f64, color| {
        let (w, h, r) = (d * 0.35 - 2. * by, d * 0.098 - by, d * 0.05 - by);
        shape((d - w) / 2., d - h, w, h + d * 0.1, Paint::Pill(r), color)
    };
    [
        disc(0., "4A465C", "F1EFFF"),
        disc(rim, "08070B", "15141C"),
        light(0.27, 0.93, d * 1.05, "DCD8FF99"),
        light(0.84, 0.08, d * 0.8, "9C94CC4D"),
        cut(0., "F1EFFF"),
        cut(rim, "07060C"),
    ]
}
/// Fixed places, the same sky every time: x, y, size and phase from 0 to 1.
pub fn stars(size: Size) -> impl Iterator<Item = (f64, f64, f64, f64)> {
    // Low discrepancy sequences: no two stars on top of each other.
    let part = |i: f64, k: f64| (i * k).fract();
    (1..=44).map(f64::from).map(move |i| {
        let deep = part(i, 0.618_034);
        (
            size.w * part(i, 0.754_877_666),
            size.h * part(i, 0.569_840_29),
            1.2 + 1.5 * deep * deep,
            part(i, 0.413_9),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Screen, scene::advance};
    fn guide(w: f64, h: f64) -> Option<Guide> {
        let gap = Some((w / 2. - 92., w / 2. + 92.));
        let screen = Screen {
            x: 0.,
            top: h,
            size: Size { w, h },
            inset: 32.,
            gap,
            scale: 2.,
        };
        Guide::new(screen.size, w / 2., &screen.layout(true)?)
    }
    const SCREENS: [(f64, f64); 5] = [
        (1024., 640.),
        (1280., 800.),
        (1512., 982.),
        (1728., 1117.),
        (3440., 1440.),
    ];
    #[test]
    fn every_step_stays_below_the_open_notch() {
        for (w, h) in SCREENS {
            let g = guide(w, h).expect("room");
            let top = h - 32. - crate::scene::LANE;
            for step in 0..=LAST {
                let mut all = Picks::default();
                Pick::all().for_each(|c| all.set(c.pick, true));
                let tiles = question(step).map_or(0, |q| q.choices.len());
                let boxes: Vec<_> = (0..tiles).map(|i| g.tile(step, i)).collect();
                for b in g
                    .words(step, all, Picks::default())
                    .iter()
                    .map(|n| &n.frame)
                    .chain(&boxes)
                {
                    assert!(b.y >= 0. && b.y + b.h <= top, "{w} {step} {b:?}");
                    assert!(b.x >= 0. && b.x + b.w <= w, "{w} {step} {b:?}");
                }
                let (_, y, d) = g.orb(step);
                assert!(y + d / 2. <= top && y - d / 2. > 0.);
            }
        }
        assert!(guide(1000., 500.).is_none());
        assert!(guide(700., 900.).is_none());
    }
    #[test]
    fn no_word_is_cut() {
        for (w, h) in SCREENS {
            let g = guide(w, h).expect("room");
            for step in 1..LAST {
                for i in 0..question(step).map_or(0, |q| q.choices.len()) {
                    for n in g.face(step, i, true) {
                        if let Paint::Text(t, pt, ..) = &n.paint {
                            assert!(advance(t, *pt) <= n.frame.w, "{t}")
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn nothing_changes_until_an_answer_differs() {
        let mut before = Picks::default();
        for p in [
            Pick::Pods,
            Pick::Power,
            Pick::Volume,
            Pick::Shelf,
            Pick::Glass,
        ] {
            before.set(p, true)
        }
        assert!(before.changes(before).is_empty());
        let mut now = before;
        now.toggle(Pick::Volume);
        now.toggle(Pick::Calendar);
        now.toggle(Pick::Music);
        now.toggle(Pick::Claude);
        // Connections do not go through a plain key.
        assert_eq!(
            now.changes(before),
            [("CalendarAtLaunch", true), ("NoVolume", true)]
        );
        assert_eq!(
            before.changes(now),
            [("CalendarAtLaunch", false), ("NoVolume", false)]
        );
    }
    #[test]
    fn one_player_at_a_time() {
        let mut p = Picks::default();
        p.toggle(Pick::Music);
        p.toggle(Pick::Spotify);
        assert!(p.has(Pick::Spotify) && !p.has(Pick::Music));
        p.toggle(Pick::Spotify);
        assert_eq!(p, Picks::default());
    }
    #[test]
    fn the_last_page_says_what_macos_will_ask() {
        let none = Picks::default();
        let mut p = none;
        assert!(p.next(none)[0].starts_with("Point at"));
        p.toggle(Pick::Spotify);
        p.toggle(Pick::Calendar);
        p.toggle(Pick::Claude);
        let [first, second] = p.next(none);
        assert_eq!(
            first,
            "macOS will ask you to allow Spotify and your calendar."
        );
        assert!(second.contains("Claude Code"));
        // Already connected: nothing new to say.
        assert!(p.next(p)[0].starts_with("Point at"));
        let g = guide(1512., 982.).expect("room");
        assert_eq!(g.buttons(LAST, p, none)[0].2, "Connect");
        assert_eq!(g.buttons(LAST, p, p)[0].2, "Start");
    }
    #[test]
    fn clicks_find_tiles_and_buttons() {
        let g = guide(1512., 982.).expect("room");
        for step in 0..=LAST {
            for (press, b, _) in g.buttons(step, Picks::default(), Picks::default()) {
                assert_eq!(g.hit(step, b.x + b.w / 2., b.y + b.h / 2.), Some(press));
            }
            for i in 0..question(step).map_or(0, |q| q.choices.len()) {
                let b = g.tile(step, i);
                assert_eq!(g.hit(step, b.x + 9., b.y + 9.), Some(Press::Tile(i)));
            }
        }
        assert_eq!(g.hit(1, 2., 2.), None);
    }
    #[test]
    fn a_tile_keeps_the_same_layers_when_it_changes() {
        let g = guide(1512., 982.).expect("room");
        let (off, on) = (g.face(1, 0, false), g.face(1, 0, true));
        assert_eq!(off.len(), on.len());
        assert!(off.iter().zip(&on).all(|(a, b)| a.frame == b.frame));
    }
    #[test]
    fn a_button_enters_with_its_label() {
        let g = guide(1512., 982.).expect("room");
        let p = Picks::default();
        for step in 0..=LAST {
            let n = g.words(step, p, p);
            let order = Guide::order(step, &n);
            assert_eq!(order[..2], [0, 1]);
            let buttons = g.buttons(step, p, p);
            let next = buttons.iter().find(|(press, ..)| *press == Press::Next);
            let (_, b, name) = next.expect("a main button");
            let i = n.iter().position(|n| n.frame == *b).expect("its fill");
            // The native guide finds it as the last fill of the page.
            let fill = |n: &Node| matches!(n.paint, Paint::Pill(_));
            assert_eq!(n.iter().rposition(fill), Some(i));
            assert!(matches!(&n[i + 1].paint, Paint::Text(t, ..) if t == name));
            assert_eq!(order[i], order[i + 1]);
            assert!(question(step).is_none_or(|q| order[i] >= WORDS + q.choices.len()));
        }
    }
    #[test]
    fn every_answer_of_the_last_page_enters_with_its_sign() {
        let g = guide(1512., 982.).expect("room");
        let mut all = Picks::default();
        Pick::all().for_each(|c| all.set(c.pick, true));
        let n = g.words(LAST, all, Picks::default());
        let order = Guide::order(LAST, &n);
        let mut beats = Vec::new();
        for (i, node) in n.iter().enumerate() {
            if matches!(node.paint, Paint::Icon(_)) {
                assert_eq!(order[i], order[i - 1]);
                beats.push(order[i]);
            }
        }
        beats.dedup();
        assert_eq!(beats.len(), all.chosen().count());
    }
    #[test]
    fn no_page_has_a_coloured_light() {
        let mut all = Picks::default();
        Pick::all().for_each(|c| all.set(c.pick, true));
        let g = guide(1512., 982.).expect("room");
        for step in 0..=LAST {
            let mut nodes = g.dots(step);
            for picks in [Picks::default(), all] {
                nodes.extend(g.words(step, picks, Picks::default()))
            }
            for i in 0..question(step).map_or(0, |q| q.choices.len()) {
                nodes.extend(g.face(step, i, false));
                nodes.extend(g.face(step, i, true))
            }
            for n in nodes {
                let light = matches!(n.paint, Paint::Aura | Paint::Blend(..));
                assert!(!light, "{step} {n:?}")
            }
        }
        // The logo keeps its own light.
        assert!(mark().iter().any(|n| matches!(n.paint, Paint::Aura)));
    }
    #[test]
    fn stars_stay_on_the_screen() {
        let size = Size { w: 1512., h: 982. };
        assert!(stars(size).all(|(x, y, d, _)| x < size.w && y < size.h && d < 2.8));
        assert_eq!(stars(size).count(), 44);
    }
}
