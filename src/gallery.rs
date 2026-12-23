//! Synthetic fixtures for design checks. No system data.
use crate::{
    Layout, Screen, Size,
    activity::{Action, Deck, Page, Track},
    bubble::Row,
    pods::Pods,
    scene::{Face, GLOW, Icon, MINT, PEACH, Stat},
    wing::{self, Wing},
};
/// Invented levels. No real device.
pub fn pods() -> Pods {
    Pods {
        name: "AirPods Pro".into(),
        product: 0x2024,
        apple: true,
        left: Some(82),
        right: Some(79),
        case: Some(18),
        main: None,
    }
}
/// Every kind of resting notch, driven by the real activity queue.
pub fn wings() -> Vec<(&'static str, Wing)> {
    let mut list = Vec::new();
    let mut add = |name, set: &dyn Fn(&mut Deck)| {
        let mut deck = Deck::default();
        set(&mut deck);
        list.extend(wing::current(&deck, 508_000, true).map(|w| (name, w)))
    };
    let play = |d: &mut Deck| {
        d.track = Some(Track {
            playing: true,
            ..Track::default()
        })
    };
    let notice = |d: &mut Deck, title: &str, detail: &str, ratio| {
        d.notice(508_000, title.into(), detail.into(), ratio, 1000)
    };
    add("Verrouillé", &|d| {
        d.session(0, true);
        d.advance(500);
    });
    add("Déverrouillé", &|d| {
        d.session(0, true);
        d.session(508_000, false)
    });
    add("Musique", &play);
    add("Concentration", &|d| d.apply(Action::Start(25), 0));
    add("Musique et minuteur", &|d| {
        d.apply(Action::Start(25), 0);
        play(d)
    });
    add("Chronomètre", &|d| {
        d.apply(Action::Select(Page::Watch), 0);
        d.apply(Action::Main, 340_000)
    });
    add("Bientôt", &|d| {
        d.meeting = Some(("Design review".into(), 748_000))
    });
    add("Volume", &|d| notice(d, "Volume", "Speakers", 0.68));
    add("Muet", &|d| notice(d, "Muted", "Speakers", 0.));
    add("En charge", &|d| notice(d, "Power", "72% · Charging", 0.72));
    add("Chargé", &|d| notice(d, "Power", "100% · Plugged in", 1.));
    add("Sur batterie", &|d| {
        notice(d, "Power", "18% · Battery", 0.18)
    });
    list
}
/// A resting notch with its bubbles, all with invented content.
pub struct Detached {
    pub name: &'static str,
    pub layout: Layout,
    pub row: Row,
    /// 1 once the bubbles stand still, less while they leave the notch.
    pub out: f64,
}
pub fn bubbles() -> Vec<Detached> {
    let screen = |inset, gap| {
        let size = Size { w: 1512., h: 982. };
        let screen = Screen {
            x: 0.,
            top: 982.,
            size,
            inset,
            gap,
            scale: 2.,
        };
        screen.layout(true)
    };
    let real = screen(32., Some((664., 848.)));
    let plain = screen(0., None);
    let now = 508_000;
    let make = |name, layout: Option<Layout>, out, set: &dyn Fn(&mut Deck)| {
        let mut deck = Deck::default();
        set(&mut deck);
        let layout = layout?;
        Some(Detached {
            name,
            layout,
            row: Row::new(&deck, now, &layout, true, true),
            out,
        })
    };
    let clocks = |d: &mut Deck| {
        d.apply(Action::Start(25), 0);
        d.apply(Action::Select(Page::Watch), 0);
        d.apply(Action::Main, 460_000)
    };
    let three = |d: &mut Deck| {
        clocks(d);
        d.track = Some(Track {
            playing: true,
            ..Track::default()
        })
    };
    let louder = |d: &mut Deck| {
        three(d);
        d.notice(now, "Volume".into(), "Speakers".into(), 0.68, 1000)
    };
    [
        make("Une bulle", real, 1., &clocks),
        make("Deux bulles", real, 1., &three),
        make("Deux bulles, encoche virtuelle", plain, 1., &three),
        make("Volume, les bulles suivent", real, 1., &louder),
        make("La bulle s’étire", real, 0.62, &three),
        make("Le col s’amincit", real, 0.84, &three),
    ]
    .into_iter()
    .flatten()
    .collect()
}
pub fn scenes() -> Vec<(&'static str, Face)> {
    let with = |mut f: Face, a: &str, b: &str| {
        f.pair = Some((a.into(), b.into()));
        f
    };
    let mut home = Face::new(
        Page::Home,
        "09:41",
        "Wednesday, 23 December",
        0.,
        ["Stopwatch", "Focus 25m", "Music"],
        GLOW,
    );
    home.stats = vec![Stat::battery(72, false)];
    home.stats.extend(pods().summary());
    let mut system = Face::new(
        Page::System,
        "CPU 24%",
        "RAM 7.3/16 GB · ↓1.2 MB/s ↑80 KB/s",
        0.24,
        ["Today", "Stopwatch", "Focus"],
        MINT,
    );
    system.stats = vec![
        Stat::gauge(Icon::Chip, "CPU", "24%".into(), 0.24),
        Stat::gauge(Icon::Memory, "RAM", "7.3 GB".into(), 7.3 / 16.),
        Stat::pair(
            Icon::Traffic,
            "NET",
            "↓ 1.2 MB/s".into(),
            "↑ 80 KB/s".into(),
        ),
        Stat::battery(72, false),
    ];
    let mut task = Face::new(
        Page::Home,
        "File transfer",
        "Local event   ·   64%",
        0.64,
        ["Stopwatch", "Focus 25m", "Music"],
        MINT,
    );
    task.task = true;
    task.icon = Icon::Transfer;
    vec![
        ("Accueil", home),
        (
            "Musique",
            with(
                Face::new(
                    Page::Music,
                    "Violet Hours",
                    "Elio",
                    86. / 228.,
                    ["Previous", "Pause", "Next"],
                    MINT,
                ),
                "01:26",
                "03:48",
            ),
        ),
        (
            "Concentration",
            with(
                Face::new(
                    Page::Focus,
                    "16:32",
                    "25 minute session",
                    508. / 1500.,
                    ["Reset", "Pause", "+1 min"],
                    GLOW,
                ),
                "ENDS",
                "09:57",
            ),
        ),
        (
            "Chronomètre",
            with(
                Face::new(
                    Page::Watch,
                    "02:48",
                    "Elapsed time",
                    0.8,
                    ["Reset", "Pause", "Focus"],
                    PEACH,
                ),
                "SINCE",
                "09:38",
            ),
        ),
        (
            "Agenda",
            with(
                Face::new(
                    Page::Agenda,
                    "Design review",
                    "In 12 min",
                    0.8,
                    ["Today", "Schedule", "Focus"],
                    PEACH,
                ),
                "Dec",
                "23",
            ),
        ),
        (
            "Fichiers",
            Face::alert(
                "Drop on File Shelf",
                "Keep a reference · Originals stay in place",
                1.,
            ),
        ),
        ("AirPods", Face::pods(&pods(), true)),
        (
            "Batterie faible",
            Face::alert("Low battery", "9% · Battery", 0.09),
        ),
        ("Système", system),
        ("Transfert", task),
        (
            "Minuteur",
            Face::new(
                Page::Focus,
                "25:00",
                "25 minute session",
                0.,
                ["Reset", "Start", "+1 min"],
                GLOW,
            ),
        ),
        (
            "Sans musique",
            Face::new(
                Page::Music,
                "Nothing playing",
                "Choose a player in the Nox menu",
                0.,
                ["Today", "Connect", "Focus"],
                MINT,
            ),
        ),
    ]
}
