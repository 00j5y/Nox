//! Offline design sheet. Uses the exact vector nodes and layout of the app.
use nox::{
    Layout, Screen, Size,
    scene::{self, Align, Face, Icon, Node, Paint, Type},
    stage::Stage,
    wing::Wing,
};
use std::fmt::Write;
const EAR: f64 = 7.;
fn layout() -> Layout {
    Screen {
        x: 0.,
        top: 982.,
        size: Size { w: 1512., h: 982. },
        inset: 32.,
        gap: Some((664., 848.)),
        scale: 2.,
    }
    .layout(true)
    .unwrap()
}
fn svg(index: usize, face: Option<&Face>) -> String {
    let Size { w, h } = layout().open;
    let bottom = match face {
        Some(f) if f.banner => h - scene::LANE + scene::HUD,
        _ => h,
    };
    let (l, r, y) = (EAR, w - EAR, bottom - 22.);
    let mut s = format!(
        r##"<svg viewBox="-58 0 {} {}" xmlns="http://www.w3.org/2000/svg"><clipPath id="c{index}"><path id="o{index}" d="M0 0Q{l} 0 {l} {EAR}V{y}Q{l} {bottom} {} {bottom}H{}Q{r} {bottom} {r} {y}V{EAR}Q{r} 0 {w} 0Z"/></clipPath><g class="island"><linearGradient id="v{index}" x2="0" y2="1"><stop offset=".34"/><stop offset="1" stop-opacity=".2"/></linearGradient><use href="#o{index}" fill="url(#v{index})"/><g class="body" clip-path="url(#c{index})">"##,
        w + 116.,
        h + 28.,
        l + 22.,
        r - 22.,
    );
    let Some(face) = face else {
        s.push_str(r##"<image class="orb" x="84" y="79" width="36" height="36" href="<!--orb-->"/><text x="130" y="97" fill="white" font-size="19" font-weight="600">Nox</text><text x="130" y="114" fill="#bababa" font-size="11">Less memory. More magic.</text></g></g></svg>"##);
        return s;
    };
    paint(&mut s, scene::draw(w, face), h, &index.to_string());
    s.push_str("</g></g></svg>");
    s
}
/// The notch at rest on a menu bar, with its two wings.
fn rest(index: usize, wing: &Wing) -> String {
    let closed = Size { w: 164., h: 34. };
    let side = wing.side();
    let (w, h) = (closed.w + 2. * side, closed.h);
    let (l, r, b) = (7., w - 7., h - 15.);
    let mut s = format!(
        r##"<svg viewBox="{} 0 368 74" xmlns="http://www.w3.org/2000/svg"><rect x="-200" width="900" height="30" fill="#fff" opacity=".16"/><g class="island" style="transform-origin:{}px 0"><path d="M0 0Q{l} 0 {l} 7V{b}Q{l} {h} {} {h}H{}Q{r} {h} {r} {b}V7Q{r} 0 {w} 0Z" fill="black"/><g class="body">"##,
        (w - 368.) / 2.,
        w / 2.,
        l + 15.,
        r - 15.,
    );
    paint(&mut s, wing.draw(closed), h, &format!("w{index}"));
    s.push_str("</g></g></svg>");
    s
}
/// The full screen player over colours taken from an invented cover.
fn player(lyrics: bool) -> String {
    let screen = Size { w: 1512., h: 982. };
    let stage = Stage::new(screen, 37.);
    let view = nox::gallery::view(lyrics);
    let cover = [
        [214u8, 120, 196, 255],
        [96, 92, 214, 255],
        [246, 190, 160, 255],
    ]
    .concat();
    let hex = |c: [f64; 3]| {
        let [r, g, b] = c.map(|v| (v * 255.) as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let [a, b, c] = nox::stage::palette(&cover).unwrap().map(hex);
    let id = usize::from(lyrics);
    let mut s = format!(
        r##"<svg viewBox="0 0 1512 982" xmlns="http://www.w3.org/2000/svg"><linearGradient id="sa{id}" x2="0" y2="1"><stop stop-color="{a}"/><stop offset="1" stop-color="{c}"/></linearGradient><radialGradient id="sb{id}" cx=".9" cy=".2" r=".8"><stop stop-color="{b}"/><stop offset="1" stop-color="{b}" stop-opacity="0"/></radialGradient><rect width="1512" height="982" fill="url(#sa{id})"/><rect width="1512" height="982" fill="url(#sb{id})"/>"##
    );
    paint(&mut s, stage.chrome(&view), screen.h, &format!("s{id}"));
    let (art, panel) = (stage.art(), stage.panel());
    let height = stage.height();
    write!(s, r##"<g transform="translate({} {})"><linearGradient id="sc{id}" x2="1" y2="1"><stop stop-color="#d678c4"/><stop offset=".6" stop-color="#605cd6"/><stop offset="1" stop-color="#f6bea0"/></linearGradient><rect x="{}" width="{}" height="{}" rx="{}" fill="url(#sc{id})"/><rect y="{}" width="{}" height="{}" rx="30" fill="#ffffff1f" stroke="#ffffff30"/>"##,
        stage.left(lyrics), screen.h - stage.base - height, art.x, art.w, art.h, stage.radius(),
        height - panel.h, panel.w, panel.h).unwrap();
    paint(&mut s, stage.column(&view), height, &format!("t{id}"));
    s.push_str("</g>");
    if lyrics {
        let (b, pt) = (stage.words(), stage.verse());
        let words = nox::gallery::lyrics();
        let now = words.current(86_000, 228_000).unwrap_or(0);
        for (i, line) in words.lines.iter().enumerate() {
            let y = screen.h - b.y - b.h * 0.62 + (i as f64 - now as f64) * pt * 1.9;
            let dim = if i == now { 1. } else { 0.4 };
            write!(s, r##"<text x="{}" y="{y}" fill="#fff" opacity="{dim}" font-size="{pt}" font-weight="700">{}</text>"##, b.x, line.text).unwrap();
        }
    }
    s.push_str("</svg>");
    s
}
fn paint(s: &mut String, nodes: Vec<Node>, h: f64, index: &str) {
    for (i, node) in nodes.into_iter().enumerate() {
        let b = node.frame;
        let x = b.x;
        let y = h - b.h - b.y;
        let tint = node.color;
        let id = format!("g{index}-{i}");
        let area = format!(r#"x="{x}" y="{y}" width="{}" height="{}""#, b.w, b.h);
        match node.paint {
            Paint::Text(t, pt, align, kind) => {
                let value = t
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let (x, anchor) = match align {
                    Align::Left => (x, "start"),
                    Align::Center => (x + b.w / 2., "middle"),
                    Align::Right => (x + b.w, "end"),
                };
                let weight = if kind == Type::Body { 400 } else { 600 };
                let class = if kind == Type::Digits { "digits" } else { "" };
                write!(s, r##"<text class="{class}" x="{x}" y="{}" fill="#{tint}" font-size="{pt}" font-weight="{weight}" text-anchor="{anchor}">{value}</text>"##, y + pt * 0.97).unwrap();
            }
            Paint::Icon(icon) => {
                let k = b.w / 24.;
                let fill = if icon.solid() { tint } else { "0000" };
                write!(s, r##"<path class="icon" transform="translate({x} {y}) scale({k})" d="{}" fill="#{fill}" stroke="#{tint}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"##, icon.data(), icon.stroke()).unwrap();
            }
            Paint::Ring(ratio, stroke) => {
                if ratio < 0.004 {
                    continue;
                }
                let r = (b.w - stroke) / 2.;
                let (cx, cy) = (x + b.w / 2., y + b.h / 2.);
                write!(s, r##"<circle class="ring" cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="#{tint}" stroke-width="{stroke}" stroke-linecap="round" pathLength="100" stroke-dasharray="{} 200" transform="rotate(-90 {cx} {cy})"/>"##, ratio * 100.).unwrap();
            }
            Paint::Aura => {
                write!(s, r##"<radialGradient id="{id}"><stop stop-color="#{tint}"/><stop offset="1" stop-color="#{tint}" stop-opacity="0"/></radialGradient><rect {area} fill="url(#{id})"/>"##).unwrap();
            }
            Paint::Blend(r, to) => {
                write!(s, r##"<linearGradient id="{id}" x2="0" y2="1"><stop stop-color="#{tint}"/><stop offset="1" stop-color="#{to}"/></linearGradient><rect {area} rx="{r}" fill="url(#{id})"/>"##).unwrap();
            }
            Paint::Pill(r) => {
                write!(s, r##"<rect {area} rx="{r}" fill="#{tint}"/>"##).unwrap();
            }
            Paint::Level => {
                write!(
                    s,
                    r##"<rect class="level" {area} rx="{}" fill="#{tint}"/>"##,
                    b.h / 2.
                )
                .unwrap();
            }
            Paint::Wave(_) => {
                write!(
                    s,
                    r##"<rect class="pulse" {area} rx="{}" fill="#{tint}" style="--d:{}s"/>"##,
                    b.w / 2.,
                    0.27 + (x % 5.) * 0.058
                )
                .unwrap();
            }
        }
    }
}
fn main() {
    let mut cards = String::new();
    let faces = nox::gallery::scenes();
    for (i, (name, f)) in std::iter::once(("Démarrage", None))
        .chain(faces.iter().map(|(n, f)| (*n, Some(f))))
        .enumerate()
    {
        write!(cards,r#"<button aria-label="Rejouer {name}"><span><small>{:02}</small>{name}</span><div class="wall w{}">{}</div></button>"#,i+1,i%4,svg(i, f)).unwrap();
    }
    let mut wings = String::new();
    for (i, (name, wing)) in nox::gallery::wings().iter().enumerate() {
        write!(wings,r#"<button aria-label="Rejouer {name}"><span>{name}</span><div class="wall w{}">{}</div></button>"#,i%4,rest(i, wing)).unwrap();
    }
    let mut full = String::new();
    for lyrics in [false, true] {
        write!(full, r#"<div class="full">{}</div>"#, player(lyrics)).unwrap();
    }
    println!(
        "{}",
        include_str!("preview.html")
            .replace("<!--full-->", &full)
            .replace("<!--wings-->", &wings)
            .replace("<!--cards-->", &cards)
            .replace("<!--orb-->", include_str!("orb.txt").trim())
            .replace("<!--demo-->", include_str!("try.js"))
            .replace("<!--play-->", Icon::Play.data())
            .replace("<!--pause-->", Icon::Pause.data())
    );
}
