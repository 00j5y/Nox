//! Synthetic fixtures for design checks. No system data.
use crate::{
    activity::Page,
    scene::{Face, GLOW, MINT, PEACH},
};
pub fn scenes() -> Vec<(&'static str, Face)> {
    let mut drop = Face::new(
        Page::Home,
        "Drop on File Shelf",
        "Keep a reference · Originals stay in place",
        1.,
        [""; 3],
        GLOW,
    );
    let mut volume = Face::new(
        Page::Home,
        "Volume  68%",
        "AirPods Pro",
        0.68,
        [""; 3],
        MINT,
    );
    drop.banner = true;
    volume.banner = true;
    vec![
        (
            "Accueil",
            Face::new(
                Page::Home,
                "09:41",
                "Wednesday, 23 December",
                0.,
                ["Stopwatch", "Focus 25m", "Music"],
                GLOW,
            ),
        ),
        (
            "Musique",
            Face::new(
                Page::Music,
                "Violet Hours",
                "Elio   ·   01:26 / 03:48",
                86. / 228.,
                ["Previous", "Pause", "Next"],
                MINT,
            ),
        ),
        (
            "Concentration",
            Face::new(
                Page::Focus,
                "16:32",
                "25 minute session",
                508. / 1500.,
                ["Reset", "Pause", "+1 min"],
                GLOW,
            ),
        ),
        (
            "Chronomètre",
            Face::new(
                Page::Watch,
                "02:48",
                "Elapsed time",
                0.8,
                ["Reset", "Pause", "Focus"],
                PEACH,
            ),
        ),
        (
            "Agenda",
            Face::new(
                Page::Agenda,
                "Design review",
                "In 12 min",
                0.8,
                ["Today", "Schedule", "Focus"],
                PEACH,
            ),
        ),
        ("Fichiers", drop),
        ("Volume", volume),
        (
            "Système",
            Face::new(
                Page::System,
                "CPU 24%  ·  72% · Battery",
                "RAM 7.3/16 GB · ↓1.2 MB/s ↑80 KB/s",
                0.24,
                ["Today", "Stopwatch", "Focus"],
                MINT,
            ),
        ),
        (
            "Transfert",
            Face::new(
                Page::Home,
                "File transfer",
                "Local event   ·   64%",
                0.64,
                ["Stopwatch", "Focus 25m", "Music"],
                MINT,
            ),
        ),
    ]
}
