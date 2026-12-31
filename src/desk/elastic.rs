//! Blue serif letters that spring in over a sliding yellow sheet.
use super::{Song, draw::*, picto, words::emoji};
use std::ops::Range;

const BLUE: u32 = 0x1405FF;
const YELLOW: u32 = 0xF2DC00;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// One word whose letters grow.
    Giant,
    /// One word on the sheet.
    Sheet,
    /// A few words that share a climbing line.
    Climb,
    /// Words on an arch between asterisks.
    Arch,
    /// A long word on two lines that fill the screen.
    Split,
    /// A long note: letters fall apart, linked by threads.
    Threads,
    /// On a yellow band at the top.
    Band,
}
struct Beat {
    words: Range<usize>,
    kind: Kind,
}
#[derive(Clone, Copy)]
struct Spot {
    word: usize,
    letter: usize,
    pose: Pose,
}

fn beats(song: &Song, line: usize) -> Vec<Beat> {
    use Kind::*;
    let range = song.lines[line].clone();
    let mut out: Vec<Beat> = Vec::new();
    let mut at = range.start;
    while at < range.end {
        let left = range.end - at;
        let size = |n: usize| {
            song.words[at..at + n]
                .iter()
                .map(|w| w.letters())
                .sum::<usize>()
        };
        let word = &song.words[at];
        let before = out.last().map(|b| b.kind);
        let long = word.length();
        let mut choice = Vec::new();
        if word.letters() >= 5 && long > 0.75 {
            choice.push((Threads, 1))
        }
        if word.letters() >= 6 && long > 0.3 {
            choice.push((Split, 1));
            choice.push((Band, 1))
        }
        if left >= 3 && size(3) <= 15 {
            choice.push((Arch, 3))
        }
        if left >= 2 && size(2) <= 13 {
            choice.push((Climb, 2))
        }
        if word.letters() <= 6 {
            choice.extend([(Giant, 1), (Sheet, 1)])
        }
        choice.push((Band, 1));
        // Never the same look twice in a row, unless it is the only one.
        if choice.len() > 1 {
            choice.retain(|c| Some(c.0) != before);
        }
        // A long note keeps its own look.
        let pick = if choice[0].0 == Threads {
            0
        } else {
            (dice(at, 21) * choice.len() as f64) as usize
        };
        let (kind, n) = choice[pick.min(choice.len() - 1)];
        out.push(Beat {
            words: at..at + n,
            kind,
        });
        at += n
    }
    out
}
/// The sheet: which way its yellow side faces, and how far its edge is from the middle.
fn sheet(beat: &Beat) -> (f64, f64) {
    let lean = 12. * (dice(beat.words.start, 23) - 0.5);
    match beat.kind {
        Kind::Giant => (150. + lean, 1.4),
        Kind::Threads => (30. + lean, 1.4),
        Kind::Arch => (-60. + lean, 1.4),
        Kind::Sheet => (90. + lean, -0.12),
        Kind::Climb => (90. - 6. + lean, -0.16),
        Kind::Split => (90. + lean, -1.4),
        Kind::Band => (-90. - 5., 0.02),
    }
}
fn yellow(beat: &Beat) -> bool {
    sheet(beat).1 < 1.
}
/// Where every letter of the first `n` words goes.
fn place(pen: &mut Pen, song: &Song, beat: &Beat, n: usize, burst: f64) -> Vec<Spot> {
    let (w, h) = (pen.w, pen.h);
    let mut spots = Vec::new();
    let first = beat.words.start;
    let runs: Vec<_> = (first..first + n)
        .map(|k| {
            let text = &song.words[k].text;
            pen.run(
                Face::Serif,
                if beat.words.len() > 1 {
                    text
                } else {
                    text.trim_end_matches([',', '.', ';', ':'])
                },
            )
        })
        .collect();
    let space = 0.27;
    let whole = runs.iter().map(|r| r.width + space).sum::<f64>() - space;
    // Middle of each letter along the line, in ems.
    let mut letters = Vec::new();
    let mut from = -whole / 2.;
    for (word, run) in runs.iter().enumerate() {
        for k in 0..run.len() {
            letters.push((first + word, k, from + run.width / 2. + run.middle(k)))
        }
        from += run.width + space
    }
    let count = letters.len().max(1);
    let line = |at: P, size: f64, turn: f64| {
        let pose = Pose::new(at, size, turn);
        move |x: f64| Pose::new(pose.map((x, 0.)), size, turn)
    };
    let mut push = |word, letter, pose| spots.push(Spot { word, letter, pose });
    match beat.kind {
        Kind::Giant => {
            // Letters keep their gaps while they grow.
            let grow = |k: usize| lerp(0.72, 1.5, k as f64 / (count - 1).max(1) as f64);
            let sizes: Vec<_> = (0..count)
                .map(|k| if count < 3 { 1.1 } else { grow(k) })
                .collect();
            let wide: f64 = runs[0]
                .glyphs
                .iter()
                .zip(&sizes)
                .map(|(g, s)| g.w * s)
                .sum();
            let size = (w * 0.8 / wide).min(h * 0.86);
            let mut x = w * 0.5 - wide * size / 2.;
            for (k, glyph) in runs[0].glyphs.iter().enumerate() {
                let own = size * sizes[k];
                x += glyph.w * own / 2.;
                push(first, k, Pose::new((x, h * 0.56 - own * 0.12), own, -2.));
                x += glyph.w * own / 2.
            }
        }
        Kind::Sheet => {
            let size = (w * 0.74 / whole).min(h * 0.5);
            let on = line((w * 0.5, h * 0.66 - size * 0.1), size, -2.);
            for (word, k, x) in letters {
                push(word, k, on(x))
            }
        }
        Kind::Climb => {
            let size = (w * 0.8 / whole).min(h * 0.42);
            let on = line((w * 0.5, h * 0.66 - size * 0.1), size, -6.);
            for (word, k, x) in letters {
                push(word, k, on(x))
            }
        }
        Kind::Band => {
            let size = (w * 0.78 / whole).min(h * 0.27);
            let on = line((w * 0.5, h * 0.33), size, -5.);
            for (word, k, x) in letters {
                push(word, k, on(x))
            }
        }
        Kind::Arch => {
            let size = (w * 0.6 / whole).min(h * 0.24);
            let radius = w * 0.36;
            for (word, k, x) in letters {
                let turn = x * size / radius;
                let at = (
                    w * 0.5 + turn.sin() * radius,
                    h * 0.46 + radius * (1. - turn.cos()),
                );
                push(word, k, Pose::new(at, size, turn.to_degrees()))
            }
        }
        Kind::Split => {
            let cut = count.div_ceil(2);
            let run = &runs[0];
            let wide = |a: usize, b: usize| run.x(b - 1) + run.glyphs[b - 1].w - run.x(a);
            let (top, low) = (wide(0, cut), wide(cut, count));
            let size = (w * 0.88 / top.max(low)).min(h * 0.56);
            for (word, k, _) in letters {
                let (start, y) = if k < cut { (0, 0.28) } else { (cut, 0.74) };
                let x = w * 0.06 + (run.x(k) + run.glyphs[k].w / 2. - run.x(start)) * size;
                push(word, k, Pose::new((x, h * y - size * 0.02), size, -2.))
            }
        }
        Kind::Threads => {
            let size = (w * 0.72 / whole).min(h * 0.3);
            let on = line((w * 0.5, h * 0.52), size, -6.);
            for (n, (word, k, x)) in letters.into_iter().enumerate() {
                let apart = Pose::new(
                    (
                        w * lerp(0.1, 0.9, (n as f64 + 0.5) / count as f64),
                        h * if n % 2 == 0 {
                            0.2 + 0.2 * dice(n, 5)
                        } else {
                            0.68 + 0.16 * dice(n, 6)
                        },
                    ),
                    h * 0.23,
                    44. * (dice(word + n, 8) - 0.5),
                );
                push(word, k, on(x).mix(apart, burst))
            }
        }
    }
    spots
}
/// The part of the screen on the yellow side.
fn cut(w: f64, h: f64, (turn, far): (f64, f64)) -> Vec<Seg> {
    let (ny, nx) = turn.to_radians().sin_cos();
    let half = w.hypot(h) / 2.;
    let far = far * half;
    let long = half * 3.;
    let p = |d: f64, side: f64| (w / 2. + nx * d - ny * side, h / 2. + ny * d + nx * side);
    poly([
        p(far, -long),
        p(far, long),
        p(far.max(0.) + long, long),
        p(far.max(0.) + long, -long),
    ])
}

pub fn draw(pen: &mut Pen, song: &Song, word: Option<usize>, t: f64) -> (Back, Option<Cast>) {
    let (w, h) = (pen.w, pen.h);
    let sway = |speed: f64| (t * speed).sin();
    let back = Back::fade((0., 0.), 0xE9D3C4, (w * 0.2, h), 0xD3D48A)
        .blob(
            (w * (0.7 + 0.08 * sway(0.4)), h * 0.95),
            (w * 0.5, h * 0.6),
            0x93C968,
            0.95,
        )
        .blob(
            (w * 0.15, h * (0.6 + 0.08 * sway(0.33))),
            (w * 0.4, h * 0.45),
            0xE3D79A,
            0.8,
        )
        .blob((w * 0.8, h * 0.05), (w * 0.6, h * 0.4), 0xEBD8D0, 0.8);
    let Some(now) = word else {
        return (back, None);
    };
    let line = song.words[now].line;
    let mut all = Vec::new();
    if line > 0 {
        all.extend(beats(song, line - 1).pop())
    }
    all.extend(beats(song, line));
    let k = all.iter().position(|b| b.words.contains(&now)).unwrap_or(0);
    let beat = &all[k];
    let old = k.checked_sub(1).map(|k| &all[k]);
    let start = song.words[beat.words.start].at;
    let age = t - start;

    // The sheet turns the short way round.
    let to = sheet(beat);
    let mut from = old.map_or((to.0, 1.4), sheet);
    from.0 += ((to.0 - from.0) / 360.).round() * 360.;
    let moved = ease((age + 0.05) / 0.36);
    let edge = (lerp(from.0, to.0, moved), lerp(from.1, to.1, moved));
    let below = old.is_none_or(|o| !yellow(o));
    if !below {
        pen.shape(1, cut(w, h, edge), Fill::Flat(YELLOW), 1.)
    }
    if let Some(old) = old.filter(|_| age < 0.26) {
        leave(pen, song, old, age)
    }
    if below {
        pen.shape(1, cut(w, h, edge), Fill::Flat(YELLOW), 1.)
    }

    let n = now - beat.words.start + 1;
    let own = &song.words[now];
    let burst = if beat.kind == Kind::Threads {
        ease((age / own.length() - 0.52) / 0.16)
    } else {
        0.
    };
    let mut spots = place(pen, song, beat, n, burst);
    if n > 1 {
        // Earlier words make room.
        let before = place(pen, song, beat, n - 1, 0.);
        let k = out((t - own.at) / 0.26);
        for (spot, old) in spots.iter_mut().zip(before) {
            spot.pose = old.pose.mix(spot.pose, k)
        }
    }
    if beat.kind == Kind::Threads {
        threads(pen, &spots, burst)
    }
    if beat.kind == Kind::Arch {
        for (k, (x, y, size)) in [(0.22, 0.2, 0.34), (0.27, 0.78, 0.2), (0.79, 0.74, 0.36)]
            .into_iter()
            .enumerate()
        {
            let grown = spring((age - k as f64 * 0.05) / 0.35);
            let path = picto::asterisk((w * x, h * y), h * size * grown, age * 0.35 + k as f64);
            pen.shape(20 + k as u64, path, Fill::Flat(BLUE), 1.)
        }
    }
    if beat.kind == Kind::Giant
        && let Some(icon) = emoji(&own.text).and_then(picto::path)
    {
        let size = h * 0.17 * spring((age - 0.12) / 0.3);
        let icon = trace(icon, |p| (w * 0.86 + p.0 * size, h * 0.16 + p.1 * size));
        pen.shape(30, icon, Fill::Flat(BLUE), unit(age * 8.))
    }
    // Three dots while a note lasts. The words shrink a little when they need room.
    let dots = own.length() > 0.8 && burst <= 0.;
    let dot = |pose: Pose, k: u32| pose.map((0.42 + 0.2 * f64::from(k), 0.31));
    if dots && let (Some(first), Some(last)) = (spots.first(), spots.last()) {
        let hold = (first.pose.at.0 - first.pose.size * 0.4, last.pose.at.1);
        let right = dot(last.pose, 2).0 + last.pose.size * 0.1;
        let fit = ((w * 0.97 - hold.0) / (right - hold.0)).min(1.);
        let fit = lerp(1., fit, ease((t - own.at - 0.35) / 0.3));
        for Spot { pose, .. } in &mut spots {
            pose.at = point(hold, pose.at, fit);
            pose.size *= fit
        }
    }
    letters(pen, song, &spots, |spot| {
        let word = &song.words[spot.word];
        let step = (word.length() * 0.62 / word.text.chars().count().max(1) as f64).min(0.075);
        let age = (t - word.at - spot.letter as f64 * step) / 0.24;
        (unit(age * 1.5), 0.55 + 0.45 * spring(age), age)
    });
    if dots && let Some(last) = spots.last() {
        for k in 0..3 {
            let age = (t - own.at - 0.5 - 0.12 * f64::from(k)) / 0.15;
            let r = last.pose.size * 0.062;
            let path = oval(dot(last.pose, k), r, r);
            pen.shape(40 + u64::from(k), path, Fill::Flat(BLUE), unit(age))
        }
    }
    (back, None)
}
fn letters(pen: &mut Pen, song: &Song, spots: &[Spot], show: impl Fn(&Spot) -> (f64, f64, f64)) {
    let mut whole = Vec::new();
    for spot in spots {
        let run = pen.run(Face::Serif, &song.words[spot.word].text);
        let (seen, grown, age) = show(spot);
        let Some(glyph) = run.glyphs.get(spot.letter).filter(|_| seen > 0.) else {
            continue;
        };
        let pose = Pose {
            size: spot.pose.size * grown,
            ..spot.pose
        };
        let path = trace(&glyph.path, |p| pose.map((p.0 - glyph.w / 2., p.1 + 0.33)));
        if age >= 1. {
            whole.extend(path)
        } else {
            // The ink is still wet.
            let color = mix(0x9A6AB0, BLUE, age);
            pen.shape(
                100 + spot.word as u64 * 32 + spot.letter as u64,
                path,
                Fill::Flat(color),
                seen,
            )
        }
    }
    pen.shape(50, whole, Fill::Flat(BLUE), 1.)
}
/// The words before fall from their line.
fn leave(pen: &mut Pen, song: &Song, beat: &Beat, age: f64) {
    let burst = if beat.kind == Kind::Threads { 1. } else { 0. };
    let spots = place(pen, song, beat, beat.words.len(), burst);
    let k = unit(age / 0.26);
    for (n, spot) in spots.iter().enumerate() {
        let run = pen.run(Face::Serif, &song.words[spot.word].text);
        let Some(glyph) = run.glyphs.get(spot.letter) else {
            continue;
        };
        let mut pose = spot.pose;
        pose.at.1 += pen.h * k * k * (0.25 + 0.5 * dice(n, 31));
        pose.turn += k * k * 150. * (dice(n, 32) - 0.5);
        let path = trace(&glyph.path, |p| pose.map((p.0 - glyph.w / 2., p.1 + 0.33)));
        let color = mix(BLUE, 0x7A4FD0, k);
        pen.shape(
            5000 + spot.word as u64 * 32 + n as u64,
            path,
            Fill::Flat(color),
            (1. - k).powi(2),
        )
    }
}
/// Fine curves between neighbours, with their positions beside them.
fn threads(pen: &mut Pen, spots: &[Spot], burst: f64) {
    if burst <= 0. {
        return;
    }
    let h = pen.h;
    let mut path = Vec::new();
    for pair in spots.windows(2) {
        let (a, b) = (pair[0].pose.at, pair[1].pose.at);
        let gap = (b.1 - a.1).signum() * h * 0.075;
        let (a, b) = ((a.0, a.1 + gap), (b.0, b.1 - gap));
        for bow in [0.25, 0.6] {
            path.push(Seg::Move(a));
            path.push(Seg::Cubic(
                (a.0, lerp(a.1, b.1, bow)),
                (b.0, lerp(b.1, a.1, bow)),
                b,
            ))
        }
    }
    pen.line(60, path, 0x2B2430, h * 0.0011, 0.65 * burst);
    let mut notes = Vec::new();
    for spot in spots {
        let (x, y) = spot.pose.at;
        let run = pen.run(Face::Heavy, &format!("x {x:.0}  y {y:.0}"));
        let pose = Pose::new((x, y - h * 0.105), h * 0.011, 0.);
        for (k, glyph) in run.glyphs.iter().enumerate() {
            let x = run.x(k) - run.width / 2.;
            notes.extend(trace(&glyph.path, |p| pose.map((x + p.0, p.1))))
        }
    }
    pen.shape(61, notes, Fill::Flat(0x2B2430), 0.6 * burst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{activity::Track, lyrics::Lyrics};
    #[test]
    fn two_long_quick_words_in_a_row_both_get_a_look() {
        let lyrics = Lyrics::lrc("[00:01.00]everything everything\n[00:01.50]end");
        let song = Song::new(&Track::default(), lyrics.as_ref());
        let looks: Vec<_> = beats(&song, 0).iter().map(|b| b.kind).collect();
        assert!(looks == [Kind::Band, Kind::Band]);
    }
}
