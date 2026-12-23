//! Shared drawing and hit geometry. Coordinates are points from the lower left.
pub use crate::icon::Icon;
use crate::{
    activity::{Action, Page},
    pods::Pods,
};
pub const INK: &str = "FFFFFF";
pub const DIM: &str = "A3A3AF";
pub const GLOW: &str = "C6B2FF";
pub const MINT: &str = "80EACA";
pub const PEACH: &str = "FFB88C";
/// Raised surfaces, then the empty part of a gauge.
const TILE: &str = "18181E";
const KEY: &str = "212128";
pub(crate) const TRACK: &str = "2B2B34";
pub(crate) const FAINT: &str = "7C7C88";
/// Text and icons over an accent.
const NIGHT: &str = "14121C";
pub const LANE: f64 = 152.;
/// Part of the lane used by a short alert.
pub const HUD: f64 = 78.;
const EDGE: f64 = 24.;
/// Album cover, ring or day tile of the current card.
pub const HERO: Box2 = Box2 {
    x: EDGE,
    y: 60.,
    w: 56.,
    h: 56.,
};
const COLUMN: f64 = 96.;

/// Darker companion of an accent, for gradients.
pub(crate) fn depth(accent: &str) -> &'static str {
    match accent {
        MINT => "3FB79C",
        PEACH => "F0835C",
        _ => "9676F2",
    }
}
/// Nearly black tint of an accent, for icon tiles.
fn shade(accent: &str) -> &'static str {
    match accent {
        MINT => "132A25",
        PEACH => "33221A",
        _ => "262036",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub icon: Icon,
    pub label: &'static str,
    pub value: String,
    /// Second value, shown instead of a gauge.
    pub other: Option<String>,
    pub ratio: f64,
    pub color: &'static str,
}
impl Stat {
    pub fn gauge(icon: Icon, label: &'static str, value: String, ratio: f64) -> Self {
        Self {
            icon,
            label,
            value,
            other: None,
            ratio: ratio.clamp(0., 1.),
            color: if ratio >= 0.85 { PEACH } else { MINT },
        }
    }
    pub fn pair(icon: Icon, label: &'static str, value: String, other: String) -> Self {
        Self {
            icon,
            label,
            value,
            other: Some(other),
            ratio: 0.,
            color: GLOW,
        }
    }
    pub fn battery(percent: u8, power: bool) -> Self {
        Self {
            icon: if power { Icon::Bolt } else { Icon::Battery },
            label: "POWER",
            value: format!("{percent}%"),
            other: None,
            ratio: f64::from(percent.min(100)) / 100.,
            color: if percent <= 20 && !power { PEACH } else { MINT },
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub page: Page,
    pub title: String,
    pub detail: String,
    pub ratio: f64,
    pub buttons: [&'static str; 3],
    pub color: &'static str,
    pub banner: bool,
    pub icon: Icon,
    /// Gauges of the system card. Home shows the first one as a ring.
    pub stats: Vec<Stat>,
    /// Two short lines: month and day, elapsed and total, caption and hour.
    pub pair: Option<(String, String)>,
    /// A one-off activity takes the place of the clock on Home.
    pub task: bool,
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
            icon: tab_icon(page),
            stats: Vec::new(),
            pair: None,
            task: false,
        }
    }
    /// A short alert below the notch, with an icon and a level when it has one.
    pub fn alert(title: &str, detail: &str, ratio: f64) -> Self {
        let (icon, color) = match title {
            "Volume" | "Output active" => (Icon::Speaker, MINT),
            "Muted" => (Icon::Mute, PEACH),
            "Audio output" | "Bluetooth audio available" | "Bluetooth audio removed" => {
                (Icon::Headphones, MINT)
            }
            "Power" => (Icon::Bolt, MINT),
            "Low battery" => (Icon::Battery, PEACH),
            "Time’s up" => (Icon::Check, GLOW),
            "Drop on File Shelf" => (Icon::Tray, GLOW),
            _ => match Page::ALL.iter().find(|p| p.name() == title) {
                Some(page) => (tab_icon(*page), GLOW),
                None => (Icon::Transfer, MINT),
            },
        };
        let mut face = Self::new(Page::Home, title, detail, ratio, [""; 3], color);
        face.banner = true;
        face.icon = icon;
        face
    }
    /// Earphones that arrive or leave, with one ring for each level.
    pub fn pods(pods: &Pods, here: bool) -> Self {
        let mut face = Self::alert(
            &pods.name,
            if here { "Connected" } else { "Disconnected" },
            0.,
        );
        face.icon = pods.icon();
        if here {
            face.stats = pods.levels();
        } else {
            face.color = GLOW;
        }
        face
    }
    /// Only quantities get a gauge, never a yes or no.
    fn level(&self) -> bool {
        use Icon::*;
        self.ratio > 0.
            && match self.icon {
                Speaker | Bolt | Battery | Transfer => true,
                Headphones => self.title == "Audio output",
                _ => false,
            }
    }
    fn seekable(&self, width: f64) -> bool {
        self.page == Page::Music && self.pair.is_some() && width >= 300.
    }
    fn presets(&self, width: f64) -> bool {
        self.page == Page::Focus && self.buttons[1] == "Start" && width >= 350.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Body,
    Strong,
    /// Rounded, with fixed-width digits: a running clock never shifts.
    Digits,
}
pub const DASHES: usize = 8;
/// Drawn part of a dash. The rest is space, half of it on each side.
pub const DASH: f64 = 0.8;
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    /// Flat shape with a corner radius.
    Pill(f64),
    /// Same shape, filled from the top colour down to a second one.
    Blend(f64, &'static str),
    /// Filled part of a level. Grows from its left edge.
    Level,
    /// Soft light, fading to nothing at the edge of its box.
    Aura,
    Ring(f64, f64),
    /// Same values as a ring, cut into `DASHES` equal dashes from the top.
    Dial(f64, f64),
    Icon(Icon),
    Wave(bool),
    Text(String, f64, Align, Type),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub frame: Box2,
    pub paint: Paint,
    pub color: &'static str,
}
pub(crate) fn shape(x: f64, y: f64, w: f64, h: f64, paint: Paint, color: &'static str) -> Node {
    Node {
        frame: Box2 { x, y, w, h },
        paint,
        color,
    }
}
pub(crate) fn pill(x: f64, y: f64, w: f64, h: f64, color: &'static str) -> Node {
    shape(x, y, w, h, Paint::Pill(h.min(w) / 2.), color)
}
pub(crate) fn icon(cx: f64, cy: f64, side: f64, icon: Icon, color: &'static str) -> Node {
    let half = side / 2.;
    shape(cx - half, cy - half, side, side, Paint::Icon(icon), color)
}
pub(crate) fn gauge(
    n: &mut Vec<Node>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    ratio: f64,
    color: &'static str,
) {
    n.push(pill(x, y, w, h, TRACK));
    n.push(shape(x, y, (w * ratio).max(0.01), h, Paint::Level, color));
}
fn ring(n: &mut Vec<Node>, b: &Box2, stroke: f64, ratio: f64, color: &'static str) {
    n.push(shape(b.x, b.y, b.w, b.h, Paint::Ring(1., stroke), TRACK));
    n.push(shape(b.x, b.y, b.w, b.h, Paint::Ring(ratio, stroke), color));
}
pub(crate) struct Font(pub f64, pub Align, pub Type);
const fn left(pt: f64, kind: Type) -> Font {
    Font(pt, Align::Left, kind)
}
const fn center(pt: f64, kind: Type) -> Font {
    Font(pt, Align::Center, kind)
}
pub(crate) fn text(x: f64, y: f64, w: f64, value: &str, font: Font, color: &'static str) -> Node {
    let mut t = value
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect::<String>();
    if t.chars().count() == 100 {
        t.push('…')
    }
    let Font(pt, align, kind) = font;
    let h = (pt * 1.35).ceil();
    shape(x, y, w, h, Paint::Text(t, pt, align, kind), color)
}
/// Rough advance of a short Latin label, only to centre an icon beside it.
pub(crate) fn advance(value: &str, pt: f64) -> f64 {
    value
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 't' | 'f' | 'r' | ' ' | '1' => 0.36,
            'm' | 'w' | 'M' | 'W' => 0.86,
            'A'..='Z' | '0'..='9' | '+' => 0.65,
            _ => 0.565,
        })
        .sum::<f64>()
        * pt
}
fn button(width: f64, i: usize) -> Box2 {
    let w = (width - 2. * EDGE - 16.) / 3.;
    Box2 {
        x: EDGE + i as f64 * (w + 8.),
        y: 16.,
        w,
        h: 32.,
    }
}
// Keep the hit targets larger than their glyphs, including on narrow panels.
fn tab(width: f64, i: usize) -> Box2 {
    let w = ((width * 0.5 - 20.) / Page::ALL.len() as f64).min(25.);
    Box2 {
        x: width - 19. - (Page::ALL.len() - i) as f64 * w,
        y: 122.,
        w,
        h: 26.,
    }
}
const PRESETS: [&str; 3] = ["15", "25", "50"];
fn preset(width: f64, i: usize) -> Box2 {
    Box2 {
        x: width - EDGE - 122. + i as f64 * 42.,
        y: 80.,
        w: 38.,
        h: 28.,
    }
}
fn timeline(width: f64) -> Box2 {
    let x = COLUMN + 42.;
    Box2 {
        x,
        y: 65.5,
        w: width - EDGE - 42. - x,
        h: 4.,
    }
}
fn tab_icon(page: Page) -> Icon {
    match page {
        Page::Home => Icon::Sun,
        Page::Focus => Icon::Moon,
        Page::Watch => Icon::Stopwatch,
        Page::Music => Icon::Note,
        Page::System => Icon::Pulse,
        Page::Agenda => Icon::Calendar,
    }
}
/// Icon and wording of a control. The menu keeps the full title.
fn control(title: &'static str) -> (Option<Icon>, &'static str) {
    let icon = match title {
        "Today" => Icon::Sun,
        "Focus" => Icon::Moon,
        "Focus 25m" => return (Some(Icon::Moon), "25 min"),
        "Stopwatch" => Icon::Stopwatch,
        "Music" => Icon::Note,
        "Schedule" => Icon::Calendar,
        "Connect" => Icon::Link,
        "Start" => Icon::Play,
        "Play" => return (Some(Icon::Play), ""),
        "Pause" => Icon::Pause,
        "Reset" => Icon::Reset,
        "Previous" => return (Some(Icon::Back), ""),
        "Next" => return (Some(Icon::Forward), ""),
        "+1 min" => return (Some(Icon::Plus), "1 min"),
        _ => return (None, title),
    };
    (Some(icon), title)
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

pub fn hit(width: f64, face: &Face, x: f64, y: f64) -> Option<Action> {
    if width < 240. || face.banner || y > LANE || !(16.0..width - 16.).contains(&x) {
        return None;
    }
    if let Some((_, page)) = Page::ALL
        .iter()
        .enumerate()
        .find(|(i, _)| tab(width, *i).contains(x, y))
    {
        return Some(Action::Select(*page));
    }
    if face.presets(width)
        && let Some(i) = (0..3).find(|i| preset(width, *i).contains(x, y))
    {
        return Some(Action::Start([15, 25, 50][i]));
    }
    if y >= 54. {
        let bar = timeline(width);
        if face.seekable(width) && y < 78. && x >= bar.x - 6. && x < bar.x + bar.w + 6. {
            let part = ((x - bar.x) / bar.w).clamp(0., 1.);
            return Some(Action::Seek((part * 100.).round() as u8));
        }
        return Some(Action::Cycle);
    }
    [Action::Prev, Action::Main, Action::Next]
        .into_iter()
        .enumerate()
        .find(|(i, _)| button(width, *i).contains(x, y))
        .map(|(_, a)| a)
}

/// Nodes before this index belong to the header and stay still between cards.
pub const HEADER: usize = 8;

pub fn draw(width: f64, face: &Face) -> Vec<Node> {
    use Type::*;
    let mut n = Vec::with_capacity(32);
    if width < 240. {
        let y = if face.banner { LANE - 46. } else { 70. };
        return vec![text(
            14.,
            y,
            width - 28.,
            &face.title,
            center(15., Strong),
            INK,
        )];
    }
    if face.banner {
        alert(&mut n, width, face);
        return n;
    }
    let c = face.color;
    let label = face.page.name().to_uppercase();
    let first = tab(width, 0).x;
    n.push(text(
        EDGE + 1.,
        127.,
        first - EDGE - 5.,
        &label,
        left(10.5, Strong),
        c,
    ));
    let active = Page::ALL.iter().position(|p| *p == face.page).unwrap_or(0);
    let t = tab(width, active);
    n.push(shape(
        t.x + 1.,
        t.y + 2.,
        t.w - 2.,
        22.,
        Paint::Pill(8.),
        shade(c),
    ));
    for (i, p) in Page::ALL.iter().enumerate() {
        let t = tab(width, i);
        let tint = if *p == face.page { c } else { FAINT };
        n.push(icon(
            t.x + t.w / 2.,
            t.y + t.h / 2.,
            14.,
            tab_icon(*p),
            tint,
        ));
    }
    let halo = shape(8., 34., 196., 112., Paint::Aura, shade(c));
    match face.page {
        Page::Home if !face.task => {
            n.push(halo);
            clock(&mut n, width, face)
        }
        Page::Home | Page::Focus | Page::Watch => {
            n.push(halo);
            dial(&mut n, width, face)
        }
        Page::Music => {
            n.push(halo);
            player(&mut n, width, face)
        }
        Page::Agenda => {
            n.push(halo);
            event(&mut n, width, face)
        }
        Page::System => stats(&mut n, width, face),
    }
    let bare = face.buttons == ["Previous", "Pause", "Next"]
        || face.buttons == ["Previous", "Play", "Next"];
    for (i, title) in face.buttons.iter().enumerate() {
        let b = button(width, i);
        let main = i == 1;
        n.push(if main {
            shape(b.x, b.y, b.w, b.h, Paint::Blend(b.h / 2., depth(c)), c)
        } else {
            pill(b.x, b.y, b.w, b.h, KEY)
        });
        let ink = if main { NIGHT } else { INK };
        let (glyph, title) = control(title);
        let title = if bare { "" } else { title };
        let side = if title.is_empty() { 18. } else { 14. };
        let used = advance(title, 12.);
        let gap = if title.is_empty() { 0. } else { 5. };
        let shift = match glyph {
            Some(g) if used + gap + side + 12. <= b.w => {
                let start = b.x + (b.w - used - gap - side) / 2.;
                n.push(icon(
                    start + side / 2.,
                    b.y + b.h / 2.,
                    side,
                    g,
                    if main { NIGHT } else { c },
                ));
                side + gap
            }
            _ => 0.,
        };
        if !title.is_empty() {
            // Centre the label in what the icon leaves, whatever its real width.
            n.push(text(
                b.x + shift,
                b.y + 8.,
                b.w - shift,
                title,
                center(12., Strong),
                ink,
            ));
        }
    }
    n
}
fn alert(n: &mut Vec<Node>, width: f64, face: &Face) {
    let c = face.color;
    let level = face.level();
    let y = LANE - if level { 50. } else { 58. };
    n.push(shape(8., LANE - HUD, 150., HUD, Paint::Aura, shade(c)));
    n.push(shape(EDGE, y, 38., 38., Paint::Pill(12.), shade(c)));
    // A real product keeps its own white, and fills its tile.
    let (side, tint) = match face.icon.symbol() {
        Some(_) => (28., INK),
        None => (21., c),
    };
    n.push(icon(EDGE + 19., y + 19., side, face.icon, tint));
    let x = EDGE + 50.;
    let rings = face.stats.len().min(3) as f64;
    let side = if level { 62. } else { rings * 42. };
    let w = width - EDGE - x - side;
    n.push(text(
        x,
        y + 18.,
        w,
        &face.title,
        left(15., Type::Strong),
        INK,
    ));
    n.push(text(x, y + 1., w, &face.detail, left(12., Type::Body), DIM));
    for (i, s) in face.stats.iter().take(3).enumerate() {
        let r = Box2 {
            x: width - EDGE - (rings - i as f64) * 42. + 6.,
            y: LANE - 53.,
            w: 36.,
            h: 36.,
        };
        ring(n, &r, 3.6, s.ratio, s.color);
        let value = s.value.trim_end_matches('%');
        let digits = center(12., Type::Digits);
        n.push(text(r.x, r.y + 9.5, r.w, value, digits, INK));
        let label = center(8.5, Type::Strong);
        n.push(text(r.x, r.y - 14., r.w, s.label, label, DIM));
    }
    if level {
        n.push(text(
            width - EDGE - 64.,
            y + 5.,
            64.,
            &format!("{:.0}%", face.ratio * 100.),
            Font(21., Align::Right, Type::Digits),
            INK,
        ));
        gauge(
            n,
            EDGE,
            LANE - HUD + 14.,
            width - 2. * EDGE,
            5.,
            face.ratio,
            c,
        );
    }
}
fn clock(n: &mut Vec<Node>, width: f64, face: &Face) {
    n.push(text(
        EDGE - 1.,
        57.,
        126.,
        &face.title,
        left(43., Type::Digits),
        INK,
    ));
    // The Mac, then earphones while they are connected.
    let rings = &face.stats[..face.stats.len().min(if width >= 350. { 2 } else { 0 })];
    let d = if rings.len() == 2 { 40. } else { 46. };
    let x = EDGE + 142.;
    let side = rings.len() as f64 * (d + 7.);
    let w = width - EDGE - x - side;
    n.push(pill(x - 14., 71., 1.5, 35., TRACK));
    let (day, date) = face.detail.split_once(", ").unwrap_or((&face.detail, ""));
    let day_pt = if rings.len() == 2 { 14. } else { 15. };
    n.push(text(x, 88., w, day, left(day_pt, Type::Strong), INK));
    n.push(text(x, 70., w, date, left(day_pt - 2.5, Type::Body), DIM));
    for (i, b) in rings.iter().enumerate() {
        let r = Box2 {
            x: width - EDGE - (rings.len() - i) as f64 * (d + 7.) + 7.,
            y: 88. - d / 2.,
            w: d,
            h: d,
        };
        ring(n, &r, 4., b.ratio, b.color);
        let (side, tint) = match b.icon.symbol() {
            Some(_) => (0.4, INK),
            None => (0.29, b.color),
        };
        n.push(icon(r.x + d / 2., r.y + d * 0.67, d * side, b.icon, tint));
        n.push(text(
            r.x,
            r.y + d * 0.16,
            r.w,
            b.value.trim_end_matches('%'),
            center(d * 0.265, Type::Digits),
            INK,
        ));
    }
}
fn dial(n: &mut Vec<Node>, width: f64, face: &Face) {
    let c = face.color;
    ring(n, &HERO, 5., face.ratio, c);
    let (cx, cy) = (HERO.x + HERO.w / 2., HERO.y + HERO.h / 2.);
    n.push(icon(cx, cy, 21., face.icon, c));
    let clock = face.title.starts_with(|c: char| c.is_ascii_digit());
    let side = if face.presets(width) {
        124.
    } else if face.pair.is_some() && width >= 330. {
        66.
    } else {
        0.
    };
    let w = width - EDGE - COLUMN - side;
    let detail = if clock {
        n.push(text(
            COLUMN - 1.,
            73.,
            w,
            &face.title,
            left(35., Type::Digits),
            INK,
        ));
        60.
    } else {
        n.push(text(
            COLUMN,
            87.,
            w,
            &face.title,
            left(18., Type::Strong),
            INK,
        ));
        69.
    };
    n.push(text(
        COLUMN,
        detail,
        w,
        &face.detail,
        left(12., Type::Body),
        DIM,
    ));
    if face.presets(width) {
        for (i, minutes) in PRESETS.into_iter().enumerate() {
            let b = preset(width, i);
            let on = face.detail.starts_with(minutes);
            n.push(shape(
                b.x,
                b.y,
                b.w,
                b.h,
                Paint::Pill(10.),
                if on { shade(c) } else { TILE },
            ));
            n.push(text(
                b.x,
                b.y + 5.,
                b.w,
                minutes,
                center(13., Type::Digits),
                if on { c } else { DIM },
            ));
        }
        let b = preset(width, 0);
        n.push(text(
            b.x,
            60.,
            122.,
            "minutes",
            center(11., Type::Body),
            FAINT,
        ));
    } else if side > 0.
        && let Some((caption, value)) = &face.pair
    {
        let x = width - EDGE - 64.;
        n.push(text(
            x,
            91.,
            64.,
            caption,
            Font(9.5, Align::Right, Type::Strong),
            FAINT,
        ));
        n.push(text(
            x,
            71.,
            64.,
            value,
            Font(15., Align::Right, Type::Digits),
            c,
        ));
    }
}
fn player(n: &mut Vec<Node>, width: f64, face: &Face) {
    let c = face.color;
    n.push(shape(
        HERO.x,
        HERO.y,
        HERO.w,
        HERO.h,
        Paint::Blend(13., "0F2622"),
        "235A4D",
    ));
    let (cx, cy) = (HERO.x + HERO.w / 2., HERO.y + HERO.h / 2.);
    if face.pair.is_some() {
        for (i, h) in [12., 24., 32., 18., 10.].into_iter().enumerate() {
            let x = cx - 16. + i as f64 * 7.;
            let wave = Paint::Wave(face.buttons[1] == "Pause");
            n.push(shape(x, cy - h / 2., 4., h, wave, c));
        }
    } else {
        n.push(icon(cx, cy, 26., Icon::Note, c));
    }
    let w = width - EDGE - COLUMN;
    let seek = face.seekable(width);
    let dy = if seek { 0. } else { -8. };
    n.push(text(
        COLUMN,
        95. + dy,
        w,
        &face.title,
        left(17., Type::Strong),
        INK,
    ));
    n.push(text(
        COLUMN,
        78. + dy,
        w,
        &face.detail,
        left(12.5, Type::Body),
        DIM,
    ));
    if seek && let Some((at, end)) = &face.pair {
        let b = timeline(width);
        n.push(text(COLUMN, 59.5, 40., at, left(11., Type::Digits), DIM));
        n.push(text(
            width - EDGE - 40.,
            59.5,
            40.,
            end,
            Font(11., Align::Right, Type::Digits),
            DIM,
        ));
        gauge(n, b.x, b.y, b.w, b.h, face.ratio, c);
    }
}
fn event(n: &mut Vec<Node>, width: f64, face: &Face) {
    let c = face.color;
    n.push(shape(
        HERO.x,
        HERO.y,
        HERO.w,
        HERO.h,
        Paint::Blend(13., "1A1A20"),
        "2A2A32",
    ));
    if let Some((month, day)) = &face.pair {
        n.push(text(
            HERO.x,
            HERO.y + 37.,
            HERO.w,
            &month.to_uppercase(),
            center(10., Type::Strong),
            c,
        ));
        n.push(text(
            HERO.x,
            HERO.y + 4.,
            HERO.w,
            day,
            center(27., Type::Digits),
            INK,
        ));
    }
    let soon = face.ratio > 0.;
    let w = width - EDGE - COLUMN;
    let dy = if soon { 0. } else { -8. };
    n.push(text(
        COLUMN,
        95. + dy,
        w,
        &face.title,
        left(17., Type::Strong),
        INK,
    ));
    let x = if soon {
        n.push(icon(COLUMN + 6.5, 85.5, 13., Icon::Clock, c));
        COLUMN + 19.
    } else {
        COLUMN
    };
    n.push(text(
        x,
        77. + dy,
        w - (x - COLUMN),
        &face.detail,
        left(12.5, Type::Body),
        if soon { c } else { DIM },
    ));
    if soon {
        gauge(n, COLUMN, 64., w, 4., face.ratio, c);
    }
}
fn stats(n: &mut Vec<Node>, width: f64, face: &Face) {
    let shown = &face.stats[..face.stats.len().min(if width < 340. { 3 } else { 4 })];
    if shown.is_empty() {
        n.push(text(
            EDGE,
            87.,
            width - 2. * EDGE,
            &face.title,
            left(18., Type::Strong),
            INK,
        ));
        n.push(text(
            EDGE,
            69.,
            width - 2. * EDGE,
            &face.detail,
            left(12., Type::Body),
            DIM,
        ));
        return;
    }
    let count = shown.len() as f64;
    let w = (width - 2. * EDGE + 8. - 8. * count) / count;
    for (i, s) in shown.iter().enumerate() {
        let x = EDGE + i as f64 * (w + 8.);
        let inner = w - 18.;
        n.push(shape(x, 58., w, 60., Paint::Pill(13.), TILE));
        n.push(icon(x + 14.5, 106., 12., s.icon, s.color));
        n.push(text(
            x + 24.,
            99.5,
            w - 28.,
            s.label,
            left(9., Type::Strong),
            DIM,
        ));
        if let Some(other) = &s.other {
            for (y, value) in [(81., &s.value), (65., other)] {
                n.push(text(
                    x + 9.,
                    y,
                    w - 12.,
                    value,
                    left(10.5, Type::Digits),
                    INK,
                ));
            }
        } else {
            n.push(text(
                x + 9.,
                75.,
                w - 12.,
                &s.value,
                left(16., Type::Digits),
                INK,
            ));
            gauge(n, x + 9., 66.5, inner, 4., s.ratio, s.color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn blank(page: Page) -> Face {
        Face::new(page, "", "", 0., [""; 3], MINT)
    }
    fn playing() -> Face {
        let mut f = Face::new(
            Page::Music,
            "A",
            "B",
            1.3,
            ["Previous", "Pause", "Next"],
            MINT,
        );
        f.pair = Some(("00:01".into(), "03:00".into()));
        f
    }
    #[test]
    fn hitboxes_follow_drawing() {
        for width in [260., 320., 368., 410.] {
            let f = playing();
            for (i, act) in [Action::Prev, Action::Main, Action::Next]
                .into_iter()
                .enumerate()
            {
                let b = button(width, i);
                assert_eq!(hit(width, &f, b.x + b.w / 2., b.y + 3.), Some(act));
            }
            let b = timeline(width);
            let middle = hit(width, &f, b.x + b.w / 2., b.y + 2.);
            let drawn = draw(width, &f).iter().any(|n| n.frame == b);
            assert_eq!(middle == Some(Action::Seek(50)), drawn);
            assert_eq!(drawn, width >= 300.);
            assert_eq!(hit(width, &f, width / 2., 100.), Some(Action::Cycle));
            let other = blank(Page::Home);
            let y = b.y + 2.;
            assert_eq!(hit(width, &other, width / 2., y), Some(Action::Cycle));
            assert_eq!(hit(width, &f, width / 2., LANE + 1.), None);
            assert_eq!(hit(width, &f, 1., 85.), None);
        }
    }
    #[test]
    fn presets_exist_only_while_the_timer_waits() {
        let mut f = blank(Page::Focus);
        f.buttons[1] = "Start";
        for (i, minutes) in [15, 25, 50].into_iter().enumerate() {
            let b = preset(368., i);
            let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
            assert_eq!(hit(368., &f, x, y), Some(Action::Start(minutes)));
            assert!(draw(368., &f).iter().any(|n| n.frame == b));
            f.buttons[1] = "Pause";
            assert_eq!(hit(368., &f, x, y), Some(Action::Cycle));
            assert!(draw(368., &f).iter().all(|n| n.frame != b));
            f.buttons[1] = "Start";
        }
    }
    #[test]
    fn direct_selection_matches_every_marker() {
        for width in [240., 260., 368., 426.] {
            for page in Page::ALL {
                let f = blank(page);
                let nodes = draw(width, &f);
                let capsule = &nodes[1].frame;
                for (i, p) in Page::ALL.iter().enumerate() {
                    let node = &nodes[i + 2];
                    let b = &node.frame;
                    let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
                    assert_eq!(node.paint, Paint::Icon(tab_icon(*p)));
                    assert_eq!(hit(width, &f, x, y), Some(Action::Select(*p)));
                    assert_eq!(capsule.contains(x, y), *p == page);
                    assert!(nodes[0].frame.x + nodes[0].frame.w <= b.x);
                }
                assert_eq!(HEADER, 2 + Page::ALL.len());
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
        let faces = crate::gallery::scenes().into_iter().map(|(_, f)| f);
        for mut f in faces.chain([playing(), blank(Page::System)]) {
            for width in [172., 240., 260., 300., 368., 426.] {
                for ratio in [0., 0.5, 1.] {
                    f.ratio = ratio;
                    let floor = if f.banner { LANE - HUD } else { 0. };
                    for n in draw(width, &f) {
                        let r = n.frame;
                        assert!(
                            r.x >= 0. && r.w > 0. && r.x + r.w <= width,
                            "{width} {:?} {:?}",
                            f.page,
                            n.paint
                        );
                        assert!(r.y >= floor && r.y + r.h <= LANE, "{r:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn alerts_show_a_level_only_for_quantities() {
        assert!(Face::alert("Volume", "Speakers", 0.4).level());
        assert!(!Face::alert("Muted", "Speakers", 0.).level());
        assert!(!Face::alert("Time’s up", "", 1.).level());
        assert!(!Face::alert("Drop on File Shelf", "", 1.).level());
        assert_eq!(Face::alert("Music", "", 0.).icon, Icon::Note);
    }
}
