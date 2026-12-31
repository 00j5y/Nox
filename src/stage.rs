//! The full screen player: geometry, drawing and hit areas, without a window.
//! Coordinates are points from the lower left corner of the screen.
use crate::{
    Size,
    activity::{Action, Repeat, Track, fraction},
    lyrics::{Lyrics, Words},
    scene::{
        self, Align, Box2, DIM, Font, INK, Icon, MINT, Node, TRACK, TRANSPORT, Type, icon, pill,
        slide, text,
    },
};

/// Minutes without a leading zero, as players show them.
pub fn time(ms: u64) -> String {
    let t = ms / 1000;
    if t < 3600 {
        format!("{}:{:02}", t / 60, t % 60)
    } else {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    }
}
/// Elapsed and remaining time. Both change on the same second.
/// A track without a length, like a radio, shows neither.
pub fn times(track: &Track, now: u64) -> (String, String) {
    if track.duration == 0 {
        return Default::default();
    }
    let at = track.at(now) / 1000;
    let end = track.duration / 1000;
    let left = time(end.saturating_sub(at) * 1000);
    (time(at * 1000), format!("-{left}"))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub title: String,
    pub artist: String,
    pub times: (String, String),
    pub ratio: f64,
    pub playing: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// Absent when the output has no volume of its own.
    pub volume: Option<f64>,
    pub lyrics: bool,
    pub date: String,
    pub clock: String,
}
impl View {
    pub fn new(track: &Track, now: u64) -> Self {
        Self {
            title: track.name.clone(),
            artist: track.artist.clone(),
            times: times(track, now),
            ratio: fraction(track.at(now), track.duration),
            playing: track.playing,
            shuffle: track.shuffle,
            repeat: track.repeat,
            ..Self::default()
        }
    }
}

const PANEL: f64 = 138.;
const PAD: f64 = 20.;
const CAPTION: f64 = 84.;
const TOP: f64 = 176.;
const ROUND: f64 = 40.;

/// Places of everything on one screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub screen: Size,
    /// Height of the menu bar or of the camera.
    pub inset: f64,
    /// Side of the square cover.
    pub cover: f64,
    /// Lower edge of the column made of cover, title and controls.
    pub base: f64,
    pub tall: bool,
}
impl Stage {
    pub fn new(screen: Size, inset: f64) -> Self {
        let Size { w, h } = screen;
        let tall = h >= 680.;
        let top = inset + if tall { TOP } else { 28. };
        let rest = PANEL + CAPTION;
        let cover = (h - top - rest - 36.)
            .min(h * 0.4)
            .min(w * 0.36)
            .clamp(96., 520.)
            .round();
        let base = ((h - top - rest - cover) * 0.5).max(16.).round();
        Self {
            screen,
            inset,
            cover,
            base,
            tall,
        }
    }
    pub fn width(&self) -> f64 {
        self.cover.clamp(300., 440.).min(self.screen.w - 32.)
    }
    pub fn height(&self) -> f64 {
        PANEL + CAPTION + self.cover
    }
    /// Left edge of the column. It leaves the middle to make room for lyrics.
    pub fn left(&self, lyrics: bool) -> f64 {
        let middle = if lyrics && self.roomy() { 0.28 } else { 0.5 };
        (self.screen.w * middle - self.width() / 2.).round()
    }
    /// Narrow screens keep the column and place no lyrics beside it.
    pub fn roomy(&self) -> bool {
        self.screen.w >= 900.
    }
    /// Relative to the column.
    pub fn art(&self) -> Box2 {
        Box2 {
            x: (self.width() - self.cover) / 2.,
            y: PANEL + CAPTION,
            w: self.cover,
            h: self.cover,
        }
    }
    pub fn radius(&self) -> f64 {
        (self.cover * 0.075).round()
    }
    pub fn panel(&self) -> Box2 {
        Box2 {
            x: 0.,
            y: 0.,
            w: self.width(),
            h: PANEL,
        }
    }
    pub fn words(&self) -> Box2 {
        let x = (self.screen.w * 0.52).round();
        let y = (self.screen.h * 0.08).round();
        Box2 {
            x,
            y,
            w: (self.screen.w * 0.94 - x).round(),
            // Below the clock, which stays in the middle of the screen.
            h: self.screen.h - self.inset - y - if self.tall { TOP } else { 72. },
        }
    }
    /// Size of a line of lyrics, in points.
    pub fn verse(&self) -> f64 {
        (self.screen.h * 0.036).clamp(22., 38.).round()
    }
    fn close(&self) -> Box2 {
        Box2 {
            x: 24.,
            y: self.screen.h - self.inset - 16. - ROUND,
            w: ROUND,
            h: ROUND,
        }
    }
    fn toggle(&self) -> Box2 {
        Box2 {
            x: self.screen.w - 24. - ROUND,
            ..self.close()
        }
    }
    fn allow(&self) -> Box2 {
        let b = self.words();
        Box2 {
            x: b.x,
            y: b.y + b.h / 2. - 98.,
            w: 148.,
            h: 38.,
        }
    }
    fn timeline(&self) -> Box2 {
        Box2 {
            x: PAD + 46.,
            y: 107.,
            w: self.width() - 2. * PAD - 92.,
            h: 6.,
        }
    }
    fn volume(&self) -> Box2 {
        Box2 {
            x: PAD + 28.,
            y: 21.,
            w: self.width() - 2. * PAD - 56.,
            h: 6.,
        }
    }
    fn knob(&self, i: usize) -> Box2 {
        let step = ((self.width() - 2. * PAD) / 5.).min(64.);
        Box2 {
            x: self.width() / 2. + (i as f64 - 2.) * step - 21.,
            y: 45.,
            w: 42.,
            h: 42.,
        }
    }

    /// Title, times and controls, relative to the column.
    pub fn column(&self, v: &View) -> Vec<Node> {
        let w = self.width();
        let mut n = Vec::with_capacity(24);
        let middle = |pt, kind| Font(pt, Align::Center, kind);
        n.push(text(
            0.,
            PANEL + 41.,
            w,
            &v.title,
            middle(20., Type::Strong),
            INK,
        ));
        n.push(text(
            0.,
            PANEL + 18.,
            w,
            &v.artist,
            middle(15., Type::Body),
            DIM,
        ));
        let b = self.timeline();
        let y = b.y + b.h / 2. - 9.;
        let start = Font(12., Align::Left, Type::Digits);
        n.push(text(PAD, y, 44., &v.times.0, start, DIM));
        let end = Font(12., Align::Right, Type::Digits);
        n.push(text(w - PAD - 44., y, 44., &v.times.1, end, DIM));
        scene::gauge(&mut n, b.x, b.y, b.w, b.h, v.ratio, INK);
        let row = scene::transport(v.playing, v.shuffle, v.repeat, MINT);
        for (i, (glyph, side, tint)) in row.into_iter().enumerate() {
            let k = self.knob(i);
            n.push(icon(
                k.x + k.w / 2.,
                k.y + k.h / 2.,
                side * 1.15,
                glyph,
                tint,
            ));
        }
        let b = self.volume();
        let y = b.y + b.h / 2.;
        let tint = if v.volume.is_some() { DIM } else { TRACK };
        n.push(icon(PAD + 9., y, 17., Icon::Quiet, tint));
        n.push(icon(w - PAD - 9., y, 17., Icon::Speaker, tint));
        let level = v.volume.unwrap_or(0.).clamp(0., 1.);
        scene::gauge(&mut n, b.x, b.y, b.w, b.h, level, INK);
        n
    }
    /// Date, clock and the two round buttons, relative to the screen.
    pub fn chrome(&self, v: &View) -> Vec<Node> {
        let mut n = Vec::with_capacity(8);
        let (w, h) = (self.screen.w, self.screen.h);
        for (b, glyph, on) in [
            (self.close(), Icon::Close, false),
            (self.toggle(), Icon::Words, v.lyrics),
        ] {
            // The lyrics button is lit while the lyrics are on.
            let (back, ink) = if on {
                ("FFFFFFE6", "14121C")
            } else {
                ("FFFFFF24", INK)
            };
            n.push(pill(b.x, b.y, b.w, b.h, back));
            let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
            n.push(icon(x, y, 20., glyph, ink));
        }
        if self.tall {
            let middle = |pt, kind| Font(pt, Align::Center, kind);
            let y = h - self.inset - 62.;
            n.push(text(0., y, w, &v.date, middle(18., Type::Strong), DIM));
            let clock = middle(82., Type::Digits);
            n.push(text(0., y - 106., w, &v.clock, clock, "FFFFFFE6"));
        }
        n
    }
    /// Message in place of the lyrics, relative to the screen.
    pub fn message(&self, words: &Words) -> Vec<Node> {
        let Some((title, detail)) = words.message() else {
            return Vec::new();
        };
        let b = self.words();
        let y = b.y + b.h / 2.;
        let start = |pt, kind| Font(pt, Align::Left, kind);
        let mut n = vec![text(
            b.x,
            y + 22.,
            b.w,
            title,
            start(28., Type::Strong),
            INK,
        )];
        for (i, line) in wrap(detail, 46).into_iter().enumerate() {
            let y = y - 8. - i as f64 * 21.;
            n.push(text(b.x, y, b.w, &line, start(15., Type::Body), DIM));
        }
        if *words == Words::Ask {
            let b = self.allow();
            n.push(pill(b.x, b.y, b.w, b.h, INK));
            let font = Font(14., Align::Center, Type::Strong);
            n.push(text(b.x, b.y + 10., b.w, "Show lyrics", font, "14121C"));
        }
        n
    }

    /// Control under the pointer and its box, for the hover light.
    pub fn hit(&self, v: &View, words: &Words, x: f64, y: f64) -> Option<(Action, Option<Box2>)> {
        if self.close().contains(x, y) {
            return Some((Action::Close, Some(self.close())));
        }
        if self.toggle().contains(x, y) {
            return Some((Action::Lyrics, Some(self.toggle())));
        }
        if v.lyrics && self.roomy() && *words == Words::Ask {
            let b = self.allow();
            if b.contains(x, y) {
                return Some((Action::Allow, Some(b)));
            }
        }
        let left = self.left(v.lyrics);
        let (x, y) = (x - left, y - self.base);
        for (i, action) in TRANSPORT.into_iter().enumerate() {
            let b = self.knob(i);
            if b.contains(x, y) {
                let light = Box2 {
                    x: b.x + left,
                    y: b.y + self.base,
                    ..b
                };
                return Some((action, Some(light)));
            }
        }
        let near = |b: &Box2| (b.y - 10. ..b.y + b.h + 10.).contains(&y);
        let bar = self.timeline();
        if near(&bar) {
            return slide(&bar, x).map(|p| (Action::Seek(p), None));
        }
        let bar = self.volume();
        if near(&bar) && v.volume.is_some() {
            return slide(&bar, x).map(|p| (Action::Volume(p), None));
        }
        // The cover opens and closes the lyrics too.
        self.art().contains(x, y).then_some((Action::Lyrics, None))
    }
}
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + word.chars().count() < width => {
                line.push(' ');
                line.push_str(word)
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// Milliseconds before the player has something new to draw.
pub fn next(track: &Track, lyrics: Option<&Lyrics>, now: u64, wall_ms: u64) -> u64 {
    let minute = 60_000 - wall_ms % 60_000;
    let at = track.at(now);
    if !track.playing || at >= track.duration {
        return minute;
    }
    let second = 1000 - at % 1000;
    let line = lyrics.and_then(|l| l.next(at)).unwrap_or(second);
    minute.min(second).min(line).max(1)
}

/// The square an app icon really fills, without the empty edge macOS leaves
/// around it: left, top and side. Input: RGBA pixels of a square picture.
pub fn solid(pixels: &[u8], side: usize) -> Option<(usize, usize, usize)> {
    let (mut left, mut top, mut right, mut bottom) = (side, side, 0, 0);
    for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
        // Its shadow is not part of it.
        if p[3] > 200 {
            let (x, y) = (i % side, i / side);
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
    }
    let (w, h) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
    let size = w.min(h);
    // Anything smaller is not an icon drawn on the usual grid.
    (size > 0 && size * 2 >= side).then(|| (left + (w - size) / 2, top + (h - size) / 2, size))
}
/// Three colours of a cover for the background, from bright to deep.
/// Input: RGBA pixels of a small copy.
pub fn palette(pixels: &[u8]) -> Option<[[f64; 3]; 3]> {
    // Hue buckets, weighted by how colourful a pixel is.
    let mut buckets = [([0.; 3], 0.); 12];
    let mut all = ([0.; 3], 0.);
    for p in pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 127) {
        let c = [p[0], p[1], p[2]].map(|v| f64::from(v) / 255.);
        let max = c[0].max(c[1]).max(c[2]);
        let min = c[0].min(c[1]).min(c[2]);
        let span = max - min;
        let put = |slot: &mut ([f64; 3], f64), weight: f64| {
            for (sum, v) in slot.0.iter_mut().zip(c) {
                *sum += v * weight
            }
            slot.1 += weight;
        };
        put(&mut all, 1.);
        if span > 0.08 {
            let sector = if max == c[0] {
                (c[1] - c[2]) / span
            } else if max == c[1] {
                2. + (c[2] - c[0]) / span
            } else {
                4. + (c[0] - c[1]) / span
            };
            let hue = (sector.rem_euclid(6.) * 2.) as usize % 12;
            put(&mut buckets[hue], span * (0.3 + max));
        }
    }
    if all.1 == 0. {
        return None;
    }
    let mean = |(sum, n): ([f64; 3], f64)| sum.map(|v| v / n);
    buckets.sort_by(|a, b| b.1.total_cmp(&a.1));
    let colourful = |i: usize| buckets[i].1 > all.1 * 0.02;
    let first = if colourful(0) {
        mean(buckets[0])
    } else {
        mean(all)
    };
    let second = if colourful(1) {
        mean(buckets[1])
    } else {
        mean(all)
    };
    // White text must stay readable on every colour.
    Some([lit(first, 0.42), lit(second, 0.3), lit(first, 0.09)])
}
/// Same hue at a given brightness.
fn lit(c: [f64; 3], target: f64) -> [f64; 3] {
    let now = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if now < 0.004 {
        return [target * 0.8; 3];
    }
    let k = target / now;
    // Too saturated to reach the target: finish with a little white.
    let c = c.map(|v| v * k);
    let over = c[0].max(c[1]).max(c[2]);
    if over <= 1. {
        return c;
    }
    c.map(|v| (v / over).clamp(0., 1.))
}
/// Light version of the main colour, for small bars on black.
pub fn accent(main: [f64; 3]) -> [f64; 3] {
    let max = main[0].max(main[1]).max(main[2]).max(0.01);
    main.map(|v| 0.25 + 0.75 * v / max)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCREENS: [Size; 6] = [
        Size { w: 1024., h: 640. },
        Size { w: 1280., h: 800. },
        Size { w: 1512., h: 982. },
        Size { w: 2560., h: 1440. },
        Size { w: 3440., h: 1440. },
        Size { w: 800., h: 600. },
    ];
    fn view() -> View {
        let track = Track {
            name: "Violet Hours".into(),
            artist: "Elio".into(),
            playing: true,
            duration: 228_000,
            position: 86_400,
            ..Track::default()
        };
        let mut v = View::new(&track, 0);
        v.volume = Some(0.6);
        v.date = "Wed 23 December".into();
        v.clock = "09:41".into();
        v
    }
    #[test]
    fn a_track_without_length_shows_no_time() {
        let radio = Track {
            name: "Radio".into(),
            position: 5000,
            playing: true,
            ..Track::default()
        };
        let view = View::new(&radio, 2000);
        assert_eq!((view.title.as_str(), view.ratio), ("Radio", 0.));
        assert_eq!(view.times, (String::new(), String::new()));
    }
    #[test]
    fn an_app_icon_is_cut_to_its_body() {
        const SIDE: usize = 32;
        let draw = |body: std::ops::Range<usize>, rows: std::ops::Range<usize>| {
            let mut pixels = vec![0u8; SIDE * SIDE * 4];
            for y in 0..SIDE {
                for x in 0..SIDE {
                    let inside = body.contains(&x) && rows.contains(&y);
                    // Around it, a soft shadow.
                    pixels[(y * SIDE + x) * 4 + 3] = if inside { 255 } else { 60 };
                }
            }
            pixels
        };
        assert_eq!(solid(&draw(3..29, 3..29), SIDE), Some((3, 3, 26)));
        assert_eq!(solid(&draw(0..32, 0..32), SIDE), Some((0, 0, 32)));
        // Not square: the middle, never beyond the picture.
        assert_eq!(solid(&draw(2..30, 6..26), SIDE), Some((6, 6, 20)));
        // Empty, or too small to be worth it: the neutral sign stays.
        assert_eq!(solid(&draw(0..0, 0..0), SIDE), None);
        assert_eq!(solid(&draw(10..20, 10..20), SIDE), None);
        assert_eq!(solid(&[], 0), None);
    }
    #[test]
    fn everything_stays_on_screen_and_nothing_overlaps() {
        for screen in SCREENS {
            for inset in [0., 24., 37.] {
                let s = Stage::new(screen, inset);
                let art = s.art();
                assert!(
                    s.base >= 0. && s.base + s.height() <= screen.h - inset,
                    "{s:?}"
                );
                for lyrics in [false, true] {
                    let left = s.left(lyrics);
                    assert!(left >= 0. && left + s.width() <= screen.w);
                    if lyrics && s.roomy() {
                        assert!(left + s.width().max(s.cover) < s.words().x);
                    }
                }
                for n in s.column(&view()) {
                    let b = n.frame;
                    assert!(b.x >= 0. && b.x + b.w <= s.width(), "{b:?}");
                    assert!(b.y >= 0. && b.y + b.h <= art.y, "{b:?}");
                }
                let words = Words::Ask;
                for n in s.chrome(&view()).into_iter().chain(s.message(&words)) {
                    let b = n.frame;
                    assert!(b.x >= 0. && b.x + b.w <= screen.w, "{b:?}");
                    assert!(b.y >= 0. && b.y + b.h <= screen.h - inset, "{b:?}");
                }
                if s.tall {
                    let clock = s.chrome(&view()).pop().unwrap().frame;
                    assert!(clock.y >= s.base + s.height(), "{s:?} {clock:?}");
                }
            }
        }
    }
    #[test]
    fn controls_follow_the_column() {
        let s = Stage::new(SCREENS[2], 37.);
        let mut v = view();
        for lyrics in [false, true] {
            v.lyrics = lyrics;
            let left = s.left(lyrics);
            let at = |b: &Box2| (left + b.x + b.w / 2., s.base + b.y + b.h / 2.);
            let press = |(x, y)| s.hit(&v, &Words::Missing, x, y).map(|(a, _)| a);
            for (i, action) in TRANSPORT.into_iter().enumerate() {
                assert_eq!(press(at(&s.knob(i))), Some(action));
            }
            assert_eq!(press(at(&s.timeline())), Some(Action::Seek(50)));
            assert_eq!(press(at(&s.volume())), Some(Action::Volume(50)));
            assert_eq!(press(at(&s.art())), Some(Action::Lyrics));
            assert_eq!(press((3., 3.)), None);
        }
        let b = s.allow();
        let (x, y) = (b.x + 9., b.y);
        let hit = |words| s.hit(&v, &words, x, y).map(|(a, _)| a);
        assert_eq!(hit(Words::Ask), Some(Action::Allow));
        assert_eq!(hit(Words::Missing), None);
        v.volume = None;
        let bar = s.volume();
        let (x, y) = (s.left(true) + bar.x + 9., s.base + bar.y);
        assert!(s.hit(&v, &Words::Ask, x, y).is_none());
    }
    #[test]
    fn both_times_change_together() {
        let mut t = Track {
            duration: 187_700,
            position: 126_999,
            ..Track::default()
        };
        assert_eq!(times(&t, 0), ("2:06".into(), "-1:01".into()));
        t.position = 127_000;
        assert_eq!(times(&t, 0), ("2:07".into(), "-1:00".into()));
        assert_eq!(time(3_723_000), "1:02:03");
    }
    #[test]
    fn wakes_for_the_next_second_line_or_minute() {
        let mut t = Track {
            duration: 60_000,
            position: 1200,
            playing: true,
            ..Track::default()
        };
        let l = Lyrics::lrc("[00:01.50]a\n[00:09]b").unwrap();
        assert_eq!(next(&t, None, 0, 0), 800);
        assert_eq!(next(&t, Some(&l), 0, 0), 300);
        assert_eq!(next(&t, Some(&l), 0, 59_900), 100);
        t.playing = false;
        assert_eq!(next(&t, Some(&l), 0, 20_000), 40_000);
    }
    #[test]
    fn background_keeps_the_hue_and_stays_dark_enough() {
        let fill = |c: [u8; 4]| c.repeat(64);
        let [main, _, deep] = palette(&fill([250, 80, 20, 255])).unwrap();
        assert!(main[0] > main[1] && main[1] > main[2]);
        assert!(deep[0] < main[0]);
        for c in [[255, 255, 255, 255], [0, 0, 0, 255], [255, 255, 0, 255]] {
            for [r, g, b] in palette(&fill(c)).unwrap() {
                assert!(0.2126 * r + 0.7152 * g + 0.0722 * b <= 0.43);
            }
        }
        assert!(palette(&fill([1, 2, 3, 0])).is_none());
        assert!(palette(&[]).is_none());
        assert!(accent(main).iter().all(|v| (0.2..=1.).contains(v)));
    }
}
