//! Synthetic fixtures for design checks. No system data.
use crate::{
    Layout, Screen, Size,
    activity::{Action, Deck, Page, Repeat, Track},
    agent::{Event, Step},
    assistant::{
        Assistant::{self, Antigravity, Claude, Codex},
        Origin, Source,
    },
    bubble::Row,
    lyrics::Lyrics,
    pods::Pods,
    scene::{Face, GLOW, Icon, MINT, PEACH, Stat},
    stage::View,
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
    add("En charge", &|d| notice(d, "Power", "72% · Charging", 0.72));
    add("Chargé", &|d| notice(d, "Power", "100% · Plugged in", 1.));
    add("Sur batterie", &|d| {
        notice(d, "Power", "18% · Battery", 0.18)
    });
    add("Claude Code", &|d| ask(d, Claude, true));
    add("Claude Code, sans la demande", &|d| ask(d, Claude, false));
    add("Codex", &|d| ask(d, Codex, true));
    add("Codex, sans la demande", &|d| ask(d, Codex, false));
    add("Claude Code puis Codex", &both);
    add("Antigravity", &|d| ask(d, Antigravity, true));
    add("Antigravity, sans la demande", &|d| {
        ask(d, Antigravity, false)
    });
    add("Claude Code dans T3 Code", &|d| ask(d, T3, true));
    add("Claude Code dans OpenBot", &|d| ask(d, OPENBOT, true));
    list
}
/// Claude Code, started from another app.
pub(crate) const T3: Source = Source {
    who: Claude,
    from: Some(Origin::T3Code),
};
const OPENBOT: Source = Source {
    who: Claude,
    from: Some(Origin::OpenBot),
};
/// Two at work. The last one asked is shown.
fn both(deck: &mut Deck) {
    ask(deck, Claude, true);
    ask(deck, Codex, true)
}
/// A coding assistant at work, with a prompt written for Nox.
fn ask(deck: &mut Deck, source: impl Into<Source>, words: bool) {
    let source = source.into();
    let who = source.who;
    deck.follow(who, true);
    deck.agents.show_words(who, words);
    let step = Step::Start(Some(prompt(who).into()));
    if let Some(event) = Event::new(source, "example", step) {
        deck.agent(event, 0)
    }
}
fn prompt(who: Assistant) -> &'static str {
    match who {
        Claude => {
            "Make the settings page easier to read, then check that every label \
             still fits on a small screen and in the dark theme"
        }
        Codex => "Add a test for an empty list, then run them all",
        Antigravity => "Sort the photos of the garden by season, then name each folder",
    }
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
    let assistant = |d: &mut Deck| {
        clocks(d);
        d.watch = Default::default();
        ask(d, Claude, true)
    };
    let last = |d: &mut Deck| {
        assistant(d);
        ask(d, Codex, true)
    };
    let song = |d: &mut Deck| {
        ask(d, Claude, true);
        d.track = Some(Track {
            playing: true,
            ..Track::default()
        })
    };
    let charging = |d: &mut Deck| {
        three(d);
        d.notice(now, "Power".into(), "72% · Charging".into(), 0.72, 1000)
    };
    [
        make("Une bulle", real, 1., &clocks),
        make("Deux bulles", real, 1., &three),
        make("Deux bulles, encoche virtuelle", plain, 1., &three),
        make("En charge, les bulles suivent", real, 1., &charging),
        make("La bulle s’étire", real, 0.62, &three),
        make("Le col s’amincit", real, 0.84, &three),
        make("Minuteur et Claude Code", real, 1., &assistant),
        make("Claude Code et musique", real, 1., &song),
        make(
            "Claude Code et musique, encoche virtuelle",
            plain,
            1.,
            &song,
        ),
        make("Minuteur, Claude Code puis Codex", real, 1., &last),
    ]
    .into_iter()
    .flatten()
    .collect()
}
/// Words written for Nox. No real song.
pub fn lyrics() -> Lyrics {
    Lyrics::lrc(
        "[00:58]We left the city lights behind\n[01:04]With every window open wide\n\
         [01:11]And violet hours on the line\n[01:18]The radio was keeping time\n\
         [01:25]Hold on, the night is on our side\n[01:33]Hold on, the road is ours tonight\n\
         [01:41]No map, no hurry, only sky\n[01:49]A thousand signals passing by\n\
         [01:57]Hold on, the night is on our side",
    )
    .unwrap_or_default()
}
/// The track of every example, with an invented artist.
pub fn track() -> Track {
    Track {
        name: "Violet Hours".into(),
        artist: "Elio".into(),
        app: "Music".into(),
        playing: true,
        duration: 228_000,
        position: 86_000,
        shuffle: true,
        ..Track::default()
    }
}
/// The full screen player, without and with lyrics.
pub fn view(lyrics: bool) -> View {
    View {
        volume: Some(0.62),
        lyrics,
        date: "Wed 23 December".into(),
        clock: "09:41".into(),
        ..View::new(&track(), 0)
    }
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
    let mut music = with(
        Face::new(
            Page::Music,
            "Violet Hours",
            "Elio",
            86. / 228.,
            ["Previous", "Pause", "Next"],
            MINT,
        ),
        "1:26",
        "-2:22",
    );
    music.modes = Some((true, Repeat::Off));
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
    fn agent(who: impl Into<Source>, words: &str) -> Face {
        Face::agent(who, words, ["Stopwatch", "Focus 25m", "Music"])
    }
    let mut deck = Deck::default();
    both(&mut deck);
    let last = deck.agents.visible(1);
    let last = last.map_or((Claude, ""), |task| (task.who(), task.words()));
    vec![
        ("Accueil", home),
        ("Musique", music),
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
        ("Volume", Face::alert("Volume", "Speakers", 0.74)),
        ("Muet", Face::alert("Muted", "Speakers", 0.)),
        ("Claude Code", agent(Claude, prompt(Claude))),
        ("Claude Code, sans la demande", agent(Claude, "Working")),
        (
            "Claude Code a fini",
            Face::turn(Claude, "Claude Code is done", ""),
        ),
        (
            "Claude Code s’est arrêté",
            Face::turn(Claude, "Claude Code stopped", "An error ended the turn"),
        ),
        ("Codex", agent(Codex, prompt(Codex))),
        ("Codex, sans la demande", agent(Codex, "Working")),
        ("Codex a fini", Face::turn(Codex, "Codex is done", "")),
        ("Claude Code puis Codex", agent(last.0, last.1)),
        ("Antigravity", agent(Antigravity, prompt(Antigravity))),
        (
            "Antigravity, sans la demande",
            agent(Antigravity, "Working"),
        ),
        (
            "Antigravity a fini",
            Face::turn(Antigravity, "Antigravity is done", ""),
        ),
        (
            "Antigravity s’est arrêté",
            Face::turn(
                Antigravity,
                "Antigravity stopped",
                "An error ended the turn",
            ),
        ),
        ("Claude Code dans T3 Code", agent(T3, prompt(Claude))),
        ("T3 Code a fini", Face::turn(T3, "T3 Code is done", "")),
        ("Claude Code dans OpenBot", agent(OPENBOT, prompt(Claude))),
        ("OpenBot a fini", Face::turn(OPENBOT, "OpenBot is done", "")),
    ]
}
