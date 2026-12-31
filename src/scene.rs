//! Shared drawing and hit geometry. Coordinates are points from the lower left.
pub use crate::icon::Icon;
use crate::{
    activity::{Action, Page, Repeat},
    agent,
    assistant::Source,
    desk::Style,
    pods::Pods,
};
pub const INK: &str = "FFFFFF";
/// Colours with eight digits let the glass through.
pub const DIM: &str = "FFFFFFA6";
pub const GLOW: &str = "C6B2FF";
pub const MINT: &str = "80EACA";
pub const PEACH: &str = "FFB88C";
/// Raised surfaces, then the empty part of a gauge.
const TILE: &str = "FFFFFF17";
const KEY: &str = "FFFFFF21";
pub(crate) const TRACK: &str = "FFFFFF2E";
pub(crate) const FAINT: &str = "FFFFFF80";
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
/// Album cover of the music card, above its timeline.
pub const COVER: Box2 = Box2 {
    x: EDGE,
    y: 67.,
    w: 48.,
    h: 48.,
};
pub const COVER_RADIUS: f64 = 12.;
const COLUMN: f64 = 96.;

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
    /// Two short lines: month and day, elapsed and left, caption and hour.
    pub pair: Option<(String, String)>,
    /// A one-off activity takes the place of the clock on Home.
    pub task: bool,
    /// A coding assistant: the app draws its icon over `badge`.
    pub agent: Option<Source>,
    /// Shuffle and repeat, only while a track is loaded.
    pub modes: Option<(bool, Repeat)>,
    /// The lyrics are on the desktop, in this style.
    pub desk: Option<Desk>,
}
/// What the music card says of the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Desk {
    pub style: Style,
    /// Nothing was ever looked up online: the card offers it.
    pub ask: bool,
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
            agent: None,
            modes: None,
            desk: None,
        }
    }
    /// A short alert below the notch, with an icon and a level when it has one.
    pub fn alert(title: &str, detail: &str, ratio: f64) -> Self {
        let (icon, color) = match title {
            "Volume" => (Icon::Speaker, INK),
            "Output active" => (Icon::Speaker, MINT),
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
    /// A coding assistant at work, with the prompt when it may be shown.
    pub fn agent(source: impl Into<Source>, words: &str, buttons: [&'static str; 3]) -> Self {
        let source = source.into();
        let mut face = Self::new(Page::Home, source.name(), words, 0., buttons, GLOW);
        face.icon = Icon::Prompt;
        face.agent = Some(source);
        face
    }
    /// The end of its turn.
    pub fn turn(source: impl Into<Source>, title: &str, detail: &str) -> Self {
        let mut face = Self::alert(title, detail, 0.);
        face.icon = Icon::Prompt;
        face.color = GLOW;
        face.agent = Some(source.into());
        face
    }
    /// Where the icon of the assistant goes, and the radius of its corners.
    pub fn badge(&self) -> Option<(Box2, f64)> {
        let b = if self.banner {
            Box2 {
                x: EDGE,
                y: LANE - 58.,
                w: 38.,
                h: 38.,
            }
        } else {
            HERO
        };
        let round = b.w * 0.23;
        self.agent.map(|_| (b, round))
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
    /// The whole alert is one thick bar, with its icon and number inside.
    fn volume(&self) -> bool {
        self.banner && matches!(self.title.as_str(), "Volume" | "Muted")
    }
    /// A track is loaded: five controls, a timeline and the way to the player.
    pub fn live(&self) -> bool {
        self.page == Page::Music && self.modes.is_some() && !self.banner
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
    pub(crate) fn contains(&self, x: f64, y: f64) -> bool {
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
/// The sign of an app on its tile, at the size of its real icon.
pub(crate) fn app(b: &Box2, round: f64, color: &'static str) -> [Node; 2] {
    let tile = Paint::Blend(round, "1D1830");
    [shape(b.x, b.y, b.w, b.h, tile, "51457A"), prompt(b, color)]
}
fn prompt(b: &Box2, color: &'static str) -> Node {
    let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
    icon(x, y, b.w * 0.6, Icon::Prompt, color)
}
/// The same sign in a card: the tile is plain there, like all the others.
fn sign(b: &Box2, round: f64, color: &'static str) -> [Node; 2] {
    let tile = Paint::Pill(round);
    [
        shape(b.x, b.y, b.w, b.h, tile, shade(color)),
        prompt(b, color),
    ]
}
/// Bytes from the start that fit in `room`, up to the end of a word when it can
/// be, never inside a character.
fn head(value: &str, pt: f64, room: f64) -> usize {
    let mut used = 0.;
    let count = value.chars().take_while(|c| {
        used += advance(c.encode_utf8(&mut [0; 4]), pt);
        used <= room
    });
    let end = agent::cut(value, count.count());
    match value[..end].rfind(' ') {
        _ if end == value.len() || value[end..].starts_with(' ') => end,
        Some(space) if space * 2 >= end => space,
        _ => end,
    }
}
/// The beginning of a text. An ellipsis says when some words are missing.
pub(crate) fn fit(value: &str, pt: f64, room: f64) -> String {
    if advance(value, pt) <= room {
        return value.into();
    }
    let end = head(value, pt, room - advance("…", pt));
    format!("{}…", value[..end].trim_end())
}
/// The same on two lines at most.
fn wrap(value: &str, pt: f64, room: f64) -> Vec<String> {
    let (first, rest) = value.split_at(head(value, pt, room));
    let mut lines = vec![first.trim_end().into()];
    if !rest.is_empty() {
        lines.push(fit(rest.trim_start(), pt, room))
    }
    lines
}
/// Rough advance of a short label, to place an icon beside it or to cut it.
pub(crate) fn advance(value: &str, pt: f64) -> f64 {
    value
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 't' | 'f' | 'r' | ' ' | '1' => 0.36,
            'm' | 'w' | 'M' | 'W' => 0.86,
            'A'..='Z' | '0'..='9' | '+' => 0.65,
            '…' | '@' => 1.,
            // Other alphabets, then full width characters and pictures.
            '\u{250}'..='\u{10ff}' => 0.75,
            '\u{1100}'..='\u{11ff}'
            | '\u{2600}'..='\u{27bf}'
            | '\u{2e80}'..='\u{ffdc}'
            | '\u{10000}'.. => 1.25,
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
    let x = EDGE + 42.;
    Box2 {
        x,
        y: 52.,
        w: width - 2. * x,
        h: 6.,
    }
}
/// Hit area and hover light of one playback control.
fn knob(width: f64, i: usize) -> Box2 {
    let step = ((width - 2. * EDGE) / 5.).min(58.);
    let w = step.min(36.);
    Box2 {
        x: width / 2. + (i as f64 - 2.) * step - w / 2.,
        y: 8.,
        w,
        h: 36.,
    }
}
/// One choice under the title of the music card.
struct Chip {
    frame: Box2,
    label: &'static str,
    action: Action,
    on: bool,
}
/// The styles around the current one, as many as the card can hold.
fn chips(width: f64, face: &Face) -> Vec<Chip> {
    const GAP: f64 = 5.;
    let Some(Desk { style, ask }) = face.desk.filter(|_| face.live()) else {
        return Vec::new();
    };
    let start = COVER.x + COVER.w + 14.;
    let room = width - EDGE - start - 38.;
    let size = |label: &str| (advance(label, 11.) + 16.).ceil();
    let mut row = Vec::new();
    if ask {
        // The question goes first, then a way through the styles.
        let next = style.next();
        row.push(("Find lyrics online", Action::Allow, true));
        row.push((style.name(), Action::Look(next), false));
        while row.len() > 1 && row.iter().map(|c| size(c.0) + GAP).sum::<f64>() - GAP > room {
            row.pop();
        }
    } else {
        let at = Style::ALL.iter().position(|s| *s == style).unwrap_or(0);
        let (mut from, mut to) = (at, at + 1);
        let mut used = size(style.name());
        // One more on each side in turn, until nothing fits.
        loop {
            let before = (from, to);
            if let Some(s) = Style::ALL.get(to)
                && used + GAP + size(s.name()) <= room
            {
                used += GAP + size(s.name());
                to += 1
            }
            if from > 0 && used + GAP + size(Style::ALL[from - 1].name()) <= room {
                used += GAP + size(Style::ALL[from - 1].name());
                from -= 1
            }
            if before == (from, to) {
                break;
            }
        }
        row.extend((from..to).map(|i| {
            let s = Style::ALL[i];
            (s.name(), Action::Look(s), i == at)
        }))
    }
    let mut x = start;
    row.into_iter()
        .map(|(label, action, on)| {
            let w = size(label).min(room);
            let frame = Box2 {
                x,
                y: 67.,
                w,
                h: 20.,
            };
            x += w + GAP;
            Chip {
                frame,
                label,
                action,
                on,
            }
        })
        .collect()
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
    if face.live() {
        let bar = timeline(width);
        if let Some(c) = chips(width, face).iter().find(|c| c.frame.contains(x, y)) {
            return Some(c.action);
        }
        if y >= 64. {
            return Some(Action::Player);
        }
        if y >= 46. {
            return face
                .pair
                .as_ref()
                .and_then(|_| slide(&bar, x))
                .map(Action::Seek);
        }
        return (0..5)
            .find(|i| knob(width, *i).contains(x, y))
            .map(|i| TRANSPORT[i]);
    }
    if y >= 54. {
        return Some(Action::Cycle);
    }
    [Action::Prev, Action::Main, Action::Next]
        .into_iter()
        .enumerate()
        .find(|(i, _)| button(width, *i).contains(x, y))
        .map(|(_, a)| a)
}

/// Percentage pointed at on a horizontal bar, with a little slack at both ends.
pub(crate) fn slide(bar: &Box2, x: f64) -> Option<u8> {
    let near = x >= bar.x - 8. && x < bar.x + bar.w + 8.;
    near.then(|| (((x - bar.x) / bar.w).clamp(0., 1.) * 100.).round() as u8)
}
/// Control under the pointer, for the hover light.
pub fn hover(width: f64, face: &Face, x: f64, y: f64) -> Option<Box2> {
    if width < 240. || face.banner {
        return None;
    }
    let tabs = (0..Page::ALL.len()).map(|i| tab(width, i));
    let row: Vec<_> = if face.live() {
        (0..5).map(|i| knob(width, i)).collect()
    } else {
        (0..3).map(|i| button(width, i)).collect()
    };
    let presets = (0..3)
        .map(|i| preset(width, i))
        .filter(|_| face.presets(width));
    let chips = chips(width, face).into_iter().map(|c| c.frame);
    tabs.chain(row)
        .chain(presets)
        .chain(chips)
        .find(|b| b.contains(x, y))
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
    let lit = |page| page == Page::Music && face.desk.is_some();
    let t = tab(width, active);
    n.push(shape(
        t.x + 1.,
        t.y + 2.,
        t.w - 2.,
        22.,
        Paint::Pill(8.),
        // The note lights up while the lyrics are on the desktop.
        if lit(face.page) { c } else { shade(c) },
    ));
    for (i, p) in Page::ALL.iter().enumerate() {
        let t = tab(width, i);
        let tint = match (*p == face.page, lit(*p)) {
            (true, true) => NIGHT,
            (true, false) => c,
            (false, true) => MINT,
            (false, false) => FAINT,
        };
        n.push(icon(
            t.x + t.w / 2.,
            t.y + t.h / 2.,
            14.,
            tab_icon(*p),
            tint,
        ));
    }
    match face.page {
        Page::Home if face.agent.is_some() => turn(&mut n, width, face),
        Page::Home if !face.task => clock(&mut n, width, face),
        Page::Home | Page::Focus | Page::Watch => dial(&mut n, width, face),
        Page::Music => player(&mut n, width, face),
        Page::Agenda => event(&mut n, width, face),
        Page::System => stats(&mut n, width, face),
    }
    if face.live() {
        knobs(&mut n, width, face);
        return n;
    }
    for (i, title) in face.buttons.iter().enumerate() {
        let b = button(width, i);
        let main = i == 1;
        n.push(pill(b.x, b.y, b.w, b.h, if main { c } else { KEY }));
        let ink = if main { NIGHT } else { INK };
        let (glyph, title) = control(title);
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
/// One thick bar. The icon and the number stay readable over both parts.
fn loudness(n: &mut Vec<Node>, width: f64, face: &Face) {
    let b = Box2 {
        x: EDGE,
        y: LANE - HUD + 20.,
        w: width - 2. * EDGE,
        h: 36.,
    };
    let muted = face.icon == Icon::Mute;
    let ratio = if muted { 0. } else { face.ratio };
    // The end of the bar is round: it never gets narrower than its height.
    let fill = b.h + (b.w - b.h) * ratio;
    let radius = Paint::Pill(b.h / 2.);
    n.push(shape(b.x, b.y, b.w, b.h, radius, TRACK));
    let tint = if muted { TRACK } else { INK };
    n.push(shape(b.x, b.y, fill, b.h, Paint::Level, tint));
    let ink = if muted { INK } else { NIGHT };
    n.push(icon(
        b.x + b.h / 2. + 1.,
        b.y + b.h / 2.,
        19.,
        face.icon,
        ink,
    ));
    let value = if muted {
        "Muted".to_string()
    } else {
        format!("{:.0}", face.ratio * 100.)
    };
    let over = fill > b.w - 14.;
    n.push(text(
        b.x + b.w - 74.,
        b.y + 7.,
        60.,
        &value,
        Font(16., Align::Right, Type::Digits),
        if over { NIGHT } else { INK },
    ));
}
fn alert(n: &mut Vec<Node>, width: f64, face: &Face) {
    if face.volume() {
        return loudness(n, width, face);
    }
    let c = face.color;
    let level = face.level();
    let y = LANE - if level { 50. } else { 58. };
    if let Some((b, round)) = face.badge() {
        n.extend(sign(&b, round, c))
    } else {
        n.push(shape(EDGE, y, 38., 38., Paint::Pill(12.), shade(c)));
        // A real product keeps its own white, and fills its tile.
        let (side, tint) = match face.icon.symbol() {
            Some(_) => (28., INK),
            None => (21., c),
        };
        n.push(icon(EDGE + 19., y + 19., side, face.icon, tint));
    }
    let x = EDGE + 50.;
    let rings = face.stats.len().min(3) as f64;
    let side = if level { 62. } else { rings * 42. };
    let w = width - EDGE - x - side;
    // Alone, the title stands in the middle of the tile.
    let alone = face.agent.is_some() && face.detail.is_empty();
    let rise = if alone { 8.5 } else { 18. };
    n.push(text(
        x,
        y + rise,
        w,
        &face.title,
        left(15., Type::Strong),
        INK,
    ));
    if !alone {
        n.push(text(x, y + 1., w, &face.detail, left(12., Type::Body), DIM))
    }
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
/// The assistant and what it was asked, on two lines at most.
fn turn(n: &mut Vec<Node>, width: f64, face: &Face) {
    if let Some((b, round)) = face.badge() {
        n.extend(sign(&b, round, face.color))
    }
    let w = width - EDGE - COLUMN;
    let lines = wrap(&face.detail, 12.5, w);
    let two = lines.len() > 1;
    let title = left(18., Type::Strong);
    let top = if two { 95. } else { 88. };
    n.push(text(COLUMN, top, w, &face.title, title, INK));
    for (i, line) in lines.iter().enumerate() {
        let y = top - 19. - 17. * i as f64;
        n.push(text(COLUMN, y, w, line, left(12.5, Type::Body), DIM));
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
    let live = face.live();
    let b = if live { COVER } else { HERO };
    let tile = Paint::Pill(COVER_RADIUS);
    n.push(shape(b.x, b.y, b.w, b.h, tile, shade(c)));
    let (cx, cy) = (b.x + b.w / 2., b.y + b.h / 2.);
    n.push(icon(cx, cy, 24., Icon::Note, c));
    let x = b.x + b.w + 14.;
    let w = width - EDGE - x - if live { 38. } else { 0. };
    let y = if live { 91. } else { 87. };
    n.push(text(x, y, w, &face.title, left(16., Type::Strong), INK));
    let chips = chips(width, face);
    if chips.is_empty() {
        let small = left(12.5, Type::Body);
        n.push(text(x, y - 17., w, &face.detail, small, DIM));
    }
    for chip in &chips {
        let (b, on) = (&chip.frame, chip.on);
        n.push(pill(b.x, b.y, b.w, b.h, if on { c } else { KEY }));
        let font = center(11., Type::Strong);
        let ink = if on { NIGHT } else { INK };
        n.push(text(b.x, b.y + 2.5, b.w, chip.label, font, ink));
    }
    if !live {
        return;
    }
    // Small bars at the end of the title. The app gives them a cover colour.
    let playing = face.buttons[1] == "Pause";
    for (i, h) in [8., 15., 20., 12., 7.].into_iter().enumerate() {
        let x = width - EDGE - 25. + i as f64 * 5.5;
        n.push(shape(x, cy - h / 2., 3., h, Paint::Wave(playing), c));
    }
    if let Some((at, left_over)) = &face.pair {
        let b = timeline(width);
        let y = b.y + b.h / 2. - 8.;
        let start = left(11., Type::Digits);
        n.push(text(EDGE, y, 40., at, start, DIM));
        let end = Font(11., Align::Right, Type::Digits);
        n.push(text(width - EDGE - 40., y, 40., left_over, end, DIM));
        gauge(n, b.x, b.y, b.w, b.h, face.ratio, INK);
    }
}
/// Shuffle, previous, main, next and repeat, bare on the panel.
fn knobs(n: &mut Vec<Node>, width: f64, face: &Face) {
    let Some((shuffle, repeat)) = face.modes else {
        return;
    };
    let row = transport(face.buttons[1] == "Pause", shuffle, repeat, face.color);
    for (i, (glyph, side, tint)) in row.into_iter().enumerate() {
        let b = knob(width, i);
        n.push(icon(b.x + b.w / 2., b.y + b.h / 2., side, glyph, tint));
    }
}
/// Icon, size and colour of the five playback controls.
pub(crate) fn transport(
    playing: bool,
    shuffle: bool,
    repeat: Repeat,
    accent: &'static str,
) -> [(Icon, f64, &'static str); 5] {
    let mode = |on| if on { accent } else { DIM };
    let main = if playing { Icon::Pause } else { Icon::Play };
    let again = if repeat == Repeat::One {
        Icon::Once
    } else {
        Icon::Repeat
    };
    [
        (Icon::Shuffle, 17., mode(shuffle)),
        (Icon::Back, 23., INK),
        (main, 28., INK),
        (Icon::Forward, 23., INK),
        (again, 17., mode(repeat != Repeat::Off)),
    ]
}
pub(crate) const TRANSPORT: [Action; 5] = [
    Action::Shuffle,
    Action::Prev,
    Action::Main,
    Action::Next,
    Action::Repeat,
];
fn event(n: &mut Vec<Node>, width: f64, face: &Face) {
    let c = face.color;
    n.push(shape(
        HERO.x,
        HERO.y,
        HERO.w,
        HERO.h,
        Paint::Pill(13.),
        "1A1A20",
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
        f.pair = Some(("0:01".into(), "-2:59".into()));
        f.modes = Some((true, Repeat::One));
        f
    }
    fn on(style: Style, ask: bool) -> Face {
        Face {
            desk: Some(Desk { style, ask }),
            ..playing()
        }
    }
    #[test]
    fn styles_are_offered_only_with_lyrics_on_the_desktop() {
        assert!(chips(368., &playing()).is_empty());
        for width in [260., 320., 368., 426.] {
            for style in Style::ALL {
                let f = on(style, false);
                let row = chips(width, &f);
                assert_eq!(row.iter().filter(|c| c.on).count(), 1);
                for c in &row {
                    let b = &c.frame;
                    let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
                    assert_eq!(hit(width, &f, x, y), Some(c.action));
                    assert_eq!(hover(width, &f, x, y).as_ref(), Some(b));
                    assert!(draw(width, &f).iter().any(|n| n.frame == *b));
                }
                // The title still opens the player.
                assert_eq!(hit(width, &f, 100., 100.), Some(Action::Player));
                if width >= 368. {
                    assert!(row.len() >= 3, "{width} {}", row.len());
                    let row = chips(width, &on(style, true));
                    let acts: Vec<_> = row.iter().map(|c| c.action).collect();
                    assert_eq!(acts, [Action::Allow, Action::Look(style.next())]);
                }
            }
        }
    }
    #[test]
    fn hitboxes_follow_drawing() {
        for width in [260., 320., 368., 410.] {
            let f = playing();
            let nodes = draw(width, &f);
            for (i, act) in TRANSPORT.into_iter().enumerate() {
                let b = knob(width, i);
                let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
                assert_eq!(hit(width, &f, x, y), Some(act));
                assert_eq!(hover(width, &f, x, y), Some(b));
                let drawn = |n: &Node| {
                    let c = &n.frame;
                    let near = (c.x + c.w / 2. - x).abs() < 0.01;
                    near && matches!(n.paint, Paint::Icon(_)) && c.y < 46.
                };
                assert_eq!(nodes.iter().filter(|n| drawn(n)).count(), 1);
            }
            let quiet = Face {
                modes: None,
                ..f.clone()
            };
            for (i, act) in [Action::Prev, Action::Main, Action::Next]
                .into_iter()
                .enumerate()
            {
                let b = button(width, i);
                let (x, y) = (b.x + b.w / 2., b.y + 3.);
                assert_eq!(hit(width, &quiet, x, y), Some(act));
                assert_eq!(hover(width, &quiet, x, y), Some(b));
            }
            let b = timeline(width);
            let middle = hit(width, &f, b.x + b.w / 2., b.y + 2.);
            let drawn = draw(width, &f).iter().any(|n| n.frame == b);
            assert_eq!(middle, Some(Action::Seek(50)));
            assert!(drawn);
            assert_eq!(hit(width, &f, width / 2., 100.), Some(Action::Player));
            let other = blank(Page::Home);
            let y = 60.;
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
    /// A plain fill everywhere: no diffuse light, no gradient.
    #[test]
    fn cards_and_alerts_have_no_coloured_light() {
        let all = crate::gallery::scenes().into_iter().map(|(_, f)| f);
        for f in all.chain(Page::ALL.map(blank)) {
            for width in [240., 320., 368., 426.] {
                for n in draw(width, &f) {
                    let light = matches!(n.paint, Paint::Aura | Paint::Blend(..));
                    assert!(!light, "{} {n:?}", f.title)
                }
            }
        }
    }
    #[test]
    fn the_main_button_stays_easy_to_read() {
        let light = |hex: &str| {
            let part = |i| {
                let v = u8::from_str_radix(&hex[i..i + 2], 16).expect("hex");
                (f64::from(v) / 255.).powf(2.2)
            };
            0.2126 * part(0) + 0.7152 * part(2) + 0.0722 * part(4)
        };
        for f in Page::ALL.map(blank) {
            let nodes = draw(368., &f);
            let b = button(368., 1);
            let Some(fill) = nodes.iter().find(|n| n.frame == b) else {
                continue;
            };
            assert_eq!(fill.paint, Paint::Pill(b.h / 2.));
            assert_eq!(fill.color, f.color);
            let ratio = (light(fill.color) + 0.05) / (light(NIGHT) + 0.05);
            assert!(ratio > 9., "{} {ratio}", fill.color)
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
        let looks = Style::ALL
            .into_iter()
            .flat_map(|style| [on(style, false), on(style, true)]);
        for mut f in faces.chain([playing(), blank(Page::System)]).chain(looks) {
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
        assert!(Face::alert("Muted", "Speakers", 0.).volume());
        assert!(!Face::alert("Time’s up", "", 1.).level());
        assert!(!Face::alert("Drop on File Shelf", "", 1.).level());
        assert_eq!(Face::alert("Music", "", 0.).icon, Icon::Note);
    }
    #[test]
    fn a_long_prompt_is_cut_between_two_words() {
        assert_eq!(fit("Fix the tests", 12., 300.), "Fix the tests");
        assert_eq!(fit("Fix the settings page", 12., 60.), "Fix the…");
        assert_eq!(fit("A supercalifragilistic word", 12., 60.), "A super…");
        assert_eq!(wrap("Working", 12.5, 200.), ["Working"]);
        let long = "Add a dark theme to the settings page then check every label ".repeat(4);
        for width in [240., 260., 300., 368., 426.] {
            let room = width - EDGE - COLUMN;
            let lines = wrap(long.trim(), 12.5, room);
            assert!(lines.len() == 2 && lines[1].ends_with('…'), "{lines:?}");
            assert!(lines.iter().all(|l| advance(l, 12.5) <= room), "{lines:?}");
            let kept = lines.join(" ");
            assert!(long.starts_with(kept.trim_end_matches('…')), "{kept}");
        }
        for size in 0..60 {
            for text in [
                "é".repeat(size),
                "a ".repeat(size),
                "👍\u{1f3fd}".repeat(size),
            ] {
                for room in [0., 1., 30., 200.] {
                    assert!(wrap(&text, 12., room).len() <= 2);
                }
            }
        }
    }
}
