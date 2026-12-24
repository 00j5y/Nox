//! Writes the drawing instructions of the app as JSON, for the live notch of the site.
use nox::{
    Layout, Screen, Size,
    bubble::{Pose, Side, outline, travel},
    gallery,
    icon::Step,
    scene::{self, Box2, Face, Icon, Node, Paint},
    wing::Wing,
};
fn q(s: &str) -> String {
    format!("{s:?}")
}
fn r(v: f64) -> f64 {
    (v * 1000.).round() / 1000.
}
fn node(n: &Node, h: f64) -> String {
    let Box2 { x, y, w, h: tall } = n.frame;
    let kind = match &n.paint {
        Paint::Pill(v) => format!(r#""k":"pill","r":{v}"#),
        Paint::Blend(v, to) => format!(r#""k":"blend","r":{v},"to":{}"#, q(to)),
        Paint::Level => format!(r#""k":"level","r":{}"#, tall / 2.),
        Paint::Wave(_) => format!(r#""k":"wave","r":{}"#, w / 2.),
        Paint::Aura => r#""k":"aura""#.into(),
        Paint::Ring(a, s) => format!(r#""k":"ring","v":{},"s":{s}"#, r(*a)),
        Paint::Dial(a, s) => format!(r#""k":"dial","v":{},"s":{s}"#, r(*a)),
        Paint::Icon(i) => icon(i),
        Paint::Text(t, pt, a, k) => {
            format!(r#""k":"text","t":{},"pt":{pt},"a":"{a:?}","f":"{k:?}""#, q(t))
        }
    };
    // y goes down on a web page
    format!(
        r#"{{"b":[{},{},{},{}],"c":{},{kind}}}"#,
        r(x),
        r(h - y - tall),
        r(w),
        r(tall),
        q(n.color)
    )
}
fn icon(i: &Icon) -> String {
    format!(r#""k":"icon","d":{},"s":{},"solid":{}"#, q(i.data()), i.stroke(), i.solid())
}
fn list(v: Vec<Node>, h: f64) -> String {
    let v: Vec<_> = v.iter().map(|n| node(n, h)).collect();
    format!("[{}]", v.join(","))
}
fn main() {
    let layout: Layout = Screen {
        x: 0.,
        top: 982.,
        size: Size { w: 1512., h: 982. },
        inset: 32.,
        gap: Some((664., 848.)),
        scale: 2.,
    }
    .layout(true)
    .unwrap();
    let (open, closed) = (layout.open, layout.closed);
    let face = |name: &str, f: &Face| {
        let h = if f.banner { open.h - scene::LANE + scene::HUD } else { open.h };
        let badge = f.badge().map_or("null".into(), |(b, round)| {
            format!("[{},{},{},{},{round}]", r(b.x), r(open.h - b.y - b.h), r(b.w), r(b.h))
        });
        format!(
            r#"{}:{{"h":{h},"badge":{badge},"n":{}}}"#,
            q(name),
            list(scene::draw(open.w, f), open.h)
        )
    };
    let faces: Vec<_> = gallery::scenes().iter().map(|(n, f)| face(n, f)).collect();
    let wing = |w: &Wing| format!(r#"{{"side":{},"n":{}}}"#, w.side(), list(w.draw(closed), closed.h));
    let wings: Vec<_> =
        gallery::wings().iter().map(|(n, w)| format!("{}:{}", q(n), wing(w))).collect();
    let bubbles: Vec<_> = gallery::bubbles()
        .iter()
        .filter_map(|d| {
            let spot = d.row.spot?;
            let sides: Vec<_> = Side::BOTH
                .into_iter()
                .zip(&d.row.bubbles)
                .map(|(_, b)| {
                    let Some(b) = b else { return "null".into() };
                    let (size, wide) = (spot.size(), b.width(spot.size()));
                    let frames: Vec<_> = (0..=48)
                        .map(|i| {
                            let pose = Pose { flank: spot.flank, width: wide, out: i as f64 / 48. };
                            let mut v = Vec::new();
                            for s in outline(&spot, pose) {
                                let mut put = |p: &[f64]| {
                                    for c in p.chunks(2) {
                                        v.push(r(spot.flank + c[0]));
                                        v.push(r(spot.depth() - c[1]));
                                    }
                                };
                                match s {
                                    Step::Move(p) | Step::Line(p) => put(&p),
                                    Step::Quad(p) => put(&p),
                                    Step::Cubic(p) => put(&p),
                                    Step::Close => {}
                                }
                            }
                            let v: Vec<_> = v.iter().map(|v| v.to_string()).collect();
                            format!("[{},{}]", r(spot.flank + travel(&spot, pose) + wide / 2.), v.join(","))
                        })
                        .collect();
                    let kinds: String =
                        outline(&spot, Pose { flank: spot.flank, width: wide, out: 0.5 })
                            .iter()
                            .map(|s| match s {
                                Step::Move(_) => 'M',
                                Step::Line(_) => 'L',
                                Step::Quad(_) => 'Q',
                                Step::Cubic(_) => 'C',
                                Step::Close => 'Z',
                            })
                            .collect();
                    format!(
                        r#"{{"size":{size},"kinds":"{kinds}","f":[{}],"n":{}}}"#,
                        frames.join(","),
                        list(b.draw(size), size)
                    )
                })
                .collect();
            let w = d.row.wing.as_ref().map_or("null".into(), wing);
            Some(format!(
                r#"{}:{{"closed":[{},{}],"wing":{w},"sides":[{}]}}"#,
                q(d.name),
                d.layout.closed.w,
                d.layout.closed.h,
                sides.join(",")
            ))
        })
        .collect();
    let icons = [
        ("play", Icon::Play),
        ("pause", Icon::Pause),
        ("bolt", Icon::Bolt),
        ("tray", Icon::Tray),
        ("prompt", Icon::Prompt),
    ]
    .map(|(n, i)| format!(r#""{n}":{{{}}}"#, icon(&i)));
    println!(
        r#"{{"open":[{},{}],"closed":[{},{}],"faces":{{{}}},"wings":{{{}}},"bubbles":{{{}}},"icons":{{{}}}}}"#,
        open.w,
        open.h,
        closed.w,
        closed.h,
        faces.join(","),
        wings.join(","),
        bubbles.join(","),
        icons.join(",")
    );
}
