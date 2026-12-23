//! Offline design sheet. Uses the exact vector nodes and layout of the app.
use nox::{
    Screen, Size,
    scene::{self, Face, Paint},
};
use std::fmt::Write;
fn svg(face: Option<&Face>) -> String {
    let layout = Screen {
        x: 0.,
        top: 982.,
        size: Size { w: 1512., h: 982. },
        inset: 32.,
        gap: Some((664., 848.)),
        scale: 2.,
    }
    .layout(true)
    .unwrap();
    let w = layout.open.w;
    let h = layout.open.h;
    let mut s = format!(
        r#"<svg viewBox="-58 0 484 217" xmlns="http://www.w3.org/2000/svg"><g class="island"><path fill="black" d="M0 0Q7 0 7 7V{}Q7 {h} 29 {h}H339Q361 {h} 361 {}V7Q361 0 {w} 0Z"/><g class="body">"#,
        h - 22.,
        h - 22.
    );
    if let Some(face) = face {
        for node in scene::draw(w, face) {
            let b = node.frame;
            let x = b.x;
            let y = h - b.h - b.y;
            let tint = node.color;
            match node.paint {
                Paint::Text(t, pt, center) => {
                    let value = t
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    let (x, anchor) = if center {
                        (x + b.w / 2., "middle")
                    } else {
                        (x, "start")
                    };
                    let weight = if pt > 15. { 600 } else { 500 };
                    write!(s,r##"<text x="{x}" y="{}" fill="#{tint}" font-size="{pt}" font-weight="{weight}" text-anchor="{anchor}">{value}</text>"##,y+pt).unwrap();
                }
                shape => {
                    let (r, class) = match shape {
                        Paint::Pill(r) => (r, ""),
                        _ => (1.5, "pulse"),
                    };
                    write!(s,r##"<rect class="{class}" x="{x}" y="{y}" width="{}" height="{}" rx="{r}" fill="#{tint}" style="--d:{}s"/>"##,b.w,b.h,0.27+(x%5.)*0.058).unwrap();
                }
            }
        }
    } else {
        s.push_str(r##"<g transform="translate(84 106) scale(1 -1)"><path class="orb" fill="#21212B" stroke="#EDEDF7" stroke-width="1.4" d="M11.4 31.57Q12.8 32.1 13.1 30.6Q13.4 29 15 29H21Q22.6 29 22.9 30.6Q23.2 32.1 24.6 31.57A16 16 0 1 0 11.4 31.57Z"/></g><text x="130" y="88" fill="white" font-size="19" font-weight="600">Nox</text><text x="130" y="105" fill="#bababa" font-size="11">Less memory. More magic.</text>"##);
    }
    s.push_str("</g></g></svg>");
    s
}
fn main() {
    let mut cards = String::new();
    let faces = nox::gallery::scenes();
    for (i, (name, f)) in std::iter::once(("Démarrage", None))
        .chain(faces.iter().map(|(n, f)| (*n, Some(f))))
        .enumerate()
    {
        write!(cards,r#"<button aria-label="Rejouer {name}"><span><small>{:02}</small>{name}</span><div class="wall w{}">{}</div></button>"#,i+1,i%4,svg(f)).unwrap();
    }
    println!(
        "{}",
        include_str!("preview.html")
            .replace("<!--cards-->", &cards)
            .replace("<!--demo-->", include_str!("try.js"))
    );
}
