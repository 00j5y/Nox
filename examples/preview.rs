//! Offline design sheet. Uses the exact vector nodes and layout of the app.
use nox::{
    Layout, Screen, Size,
    bubble::{Motion, Pose, Side, outline, strip, travel, window},
    gallery::Detached,
    icon::Step,
    scene::{self, Align, DASH, DASHES, Face, Icon, Node, Paint, Type},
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
        r##"<svg viewBox="-58 0 {} {}" xmlns="http://www.w3.org/2000/svg"><clipPath id="c{index}"><path id="o{index}" d="M0 0Q{l} 0 {l} {EAR}V{y}Q{l} {bottom} {} {bottom}H{}Q{r} {bottom} {r} {y}V{EAR}Q{r} 0 {w} 0Z"/></clipPath><g class="island"><use href="#o{index}" fill="black"/><g class="body" clip-path="url(#c{index})">"##,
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
/// The notch at rest between its two bubbles, at any point of their movement.
fn detached(index: usize, scene: &Detached) -> String {
    let closed = scene.layout.closed;
    let side = scene.row.wing.as_ref().map_or(0., Wing::side);
    let (w, h) = (closed.w + 2. * side, closed.h);
    let lip = (h * 0.18).min(7.);
    let radius = (h * 0.44).min(22.);
    let (l, r, b) = (lip, w - lip, h - radius);
    let mut s = format!(
        r##"<svg viewBox="{} 0 480 90" xmlns="http://www.w3.org/2000/svg"><rect x="-200" width="900" height="{}" fill="#fff" opacity=".16"/>"##,
        (w - 480.) / 2.,
        h - 4.,
    );
    let sides = Side::BOTH.into_iter().zip(&scene.row.bubbles);
    for (side, bubble) in sides {
        let (Some(bubble), Some(spot)) = (bubble, scene.row.spot) else {
            continue;
        };
        let at = |x: f64| w / 2. + side.sign() * (spot.flank + x);
        let y = |v: f64| spot.radius() - v;
        let pose = Pose {
            flank: spot.flank,
            width: bubble.width(h),
            out: scene.out,
        };
        let mut d = String::new();
        for step in outline(&spot, pose) {
            match step {
                Step::Move([a, b]) => write!(d, "M{} {}", at(a), y(b)),
                Step::Line([a, b]) => write!(d, "L{} {}", at(a), y(b)),
                Step::Quad([a, b, c, e]) => write!(d, "Q{} {} {} {}", at(a), y(b), at(c), y(e)),
                Step::Cubic([a, b, c, e, f, g]) => {
                    let (a, c, f) = (at(a), at(c), at(f));
                    write!(d, "C{a} {} {c} {} {f} {}", y(b), y(e), y(g))
                }
                Step::Close => write!(d, "Z"),
            }
            .unwrap();
        }
        // The same frame as the panel of the app, at rest or during a movement.
        let near = pose.flank + travel(&spot, pose);
        let ends = if pose.out == 1. {
            (near, near + pose.width)
        } else {
            let go =
                Motion::still(Pose { out: 0., ..pose }).turn(Pose { out: 1., ..pose }, 0., false);
            strip(&spot, &go.poses().collect::<Vec<_>>())
        };
        let panel = window(&scene.layout, side, ends);
        let (x, y) = (
            panel.x - scene.layout.center + w / 2.,
            scene.layout.top - panel.y - panel.h,
        );
        let left = at(travel(&spot, pose) + pose.width / 2.) - h / 2.;
        let id = format!("b{index}{}", side as usize);
        write!(
            s,
            r##"<clipPath id="p{id}"><rect x="{x}" y="{y}" width="{}" height="{}"/></clipPath><g clip-path="url(#p{id})"><path d="{d}" fill="black"/><g transform="translate({left})">"##,
            panel.w, panel.h,
        )
        .unwrap();
        paint(&mut s, bubble.draw(h), h, &id);
        s.push_str("</g></g>");
    }
    write!(
        s,
        r##"<g class="island" style="transform-origin:{}px 0"><path d="M0 0Q{l} 0 {l} {lip}V{b}Q{l} {h} {} {h}H{}Q{r} {h} {r} {b}V{lip}Q{r} 0 {w} 0Z" fill="black"/><g class="body">"##,
        w / 2.,
        l + radius,
        r - radius,
    )
    .unwrap();
    if let Some(wing) = &scene.row.wing {
        paint(&mut s, wing.draw(closed), h, &format!("d{index}"))
    }
    s.push_str("</g></g></svg>");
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
            Paint::Dial(ratio, stroke) => {
                let r = (b.w - stroke) / 2.;
                let (cx, cy) = (x + b.w / 2., y + b.h / 2.);
                let turn = 100. / DASHES as f64;
                let space = turn * (1. - DASH);
                let mut dashes = format!("0 {}", space / 2.);
                for i in 0..DASHES {
                    let start = turn * i as f64 + space / 2.;
                    let long = (ratio * 100. - start).clamp(0., turn * DASH);
                    // A short dash is the last one: nothing follows it.
                    let after = if long < turn * DASH { 200. } else { space };
                    write!(dashes, " {long} {after}").unwrap();
                    if after > space {
                        break;
                    }
                }
                write!(s, r##"<circle class="dial" cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="#{tint}" stroke-width="{stroke}" pathLength="100" stroke-dasharray="{dashes}" transform="rotate(-90 {cx} {cy})"/>"##).unwrap();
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
    let mut bubbles = String::new();
    for (i, scene) in nox::gallery::bubbles().iter().enumerate() {
        let (name, drawing) = (scene.name, detached(i, scene));
        write!(bubbles,r#"<button aria-label="Rejouer {name}"><span>{name}</span><div class="wall w{}">{drawing}</div></button>"#,i%4).unwrap();
    }
    println!(
        "{}",
        include_str!("preview.html")
            .replace("<!--bubbles-->", &bubbles)
            .replace("<!--wings-->", &wings)
            .replace("<!--cards-->", &cards)
            .replace("<!--orb-->", include_str!("orb.txt").trim())
            .replace("<!--demo-->", include_str!("try.js"))
            .replace("<!--play-->", Icon::Play.data())
            .replace("<!--pause-->", Icon::Pause.data())
    );
}
