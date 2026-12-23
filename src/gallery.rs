//! Synthetic fixtures for design checks. No system data.
use crate::{
    activity::Page,
    scene::{Face, GLOW, Icon, MINT, PEACH, Stat},
};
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
        ("Volume", Face::alert("Volume", "AirPods Pro", 0.68)),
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
