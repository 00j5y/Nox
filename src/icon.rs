//! Small line icons on a 24 point grid, y down. Vectors only: no image is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Moon,
    Stopwatch,
    Note,
    Pulse,
    Calendar,
    Play,
    Pause,
    Back,
    Forward,
    Reset,
    Plus,
    Chip,
    Memory,
    Traffic,
    Battery,
    Bolt,
    Speaker,
    Mute,
    Headphones,
    Tray,
    Check,
    Transfer,
    Link,
    Clock,
    Spark,
    Lock,
    Shackle,
    Loose,
    Pods,
    Buds,
    Max,
    Case,
    Shuffle,
    Repeat,
    /// Repeat a single track.
    Once,
    Close,
    /// Lyrics.
    Words,
    /// A speaker without waves: the low end of a volume bar.
    Quiet,
    /// A command line: any coding assistant.
    Prompt,
}
/// One drawing step, absolute coordinates. The native and web renderers share it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Move([f64; 2]),
    Line([f64; 2]),
    Quad([f64; 4]),
    Cubic([f64; 6]),
    Close,
}
impl Icon {
    pub const ALL: &[Icon] = &[
        Icon::Sun,
        Icon::Moon,
        Icon::Stopwatch,
        Icon::Note,
        Icon::Pulse,
        Icon::Calendar,
        Icon::Play,
        Icon::Pause,
        Icon::Back,
        Icon::Forward,
        Icon::Reset,
        Icon::Plus,
        Icon::Chip,
        Icon::Memory,
        Icon::Traffic,
        Icon::Battery,
        Icon::Bolt,
        Icon::Speaker,
        Icon::Mute,
        Icon::Headphones,
        Icon::Tray,
        Icon::Check,
        Icon::Transfer,
        Icon::Link,
        Icon::Clock,
        Icon::Spark,
        Icon::Lock,
        Icon::Shackle,
        Icon::Loose,
        Icon::Pods,
        Icon::Buds,
        Icon::Max,
        Icon::Case,
        Icon::Shuffle,
        Icon::Repeat,
        Icon::Once,
        Icon::Close,
        Icon::Words,
        Icon::Quiet,
        Icon::Prompt,
    ];
    /// Solid shapes are filled. The others are stroked with round caps.
    pub fn solid(self) -> bool {
        use Icon::*;
        matches!(
            self,
            Play | Pause | Back | Forward | Bolt | Spark | Lock | Pods | Buds
        )
    }
    /// Line width on the grid. Solid shapes keep a thin one for soft corners.
    pub fn stroke(self) -> f64 {
        if self.solid() { 1.6 } else { 2.1 }
    }
    /// System symbol that shows the real product. Nox draws its own when absent.
    pub fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Icon::Pods => "airpods",
            Icon::Buds => "airpodspro",
            Icon::Max => "airpodsmax",
            Icon::Headphones => "headphones",
            Icon::Case => "airpodspro.chargingcase.wireless.fill",
            _ => return None,
        })
    }
    /// Path data limited to absolute M, L, Q, C and Z.
    pub fn data(self) -> &'static str {
        match self {
            Icon::Sun => {
                "M16.2 12 C16.2 14.32 14.32 16.2 12 16.2 C9.68 16.2 7.8 14.32 7.8 12 C7.8 9.68 9.68 7.8 12 7.8 C14.32 7.8 16.2 9.68 16.2 12 Z M19.6 12 L22 12 M17.37 17.37 L19.07 19.07 M12 19.6 L12 22 M6.63 17.37 L4.93 19.07 M4.4 12 L2 12 M6.63 6.63 L4.93 4.93 M12 4.4 L12 2 M17.37 6.63 L19.07 4.93"
            }
            Icon::Moon => {
                "M20.97 12.78 C20.55 17.53 16.5 21.13 11.74 21 C6.97 20.86 3.14 17.03 3 12.26 C2.87 7.5 6.47 3.45 11.22 3.03 C9.15 5.78 9.44 9.66 11.89 12.11 C14.34 14.56 18.22 14.85 21 12.79 Z"
            }
            Icon::Stopwatch => {
                "M19.7 13.8 C19.7 18.05 16.25 21.5 12 21.5 C7.75 21.5 4.3 18.05 4.3 13.8 C4.3 9.55 7.75 6.1 12 6.1 C16.25 6.1 19.7 9.55 19.7 13.8 Z M9.5 2.5 L14.5 2.5 M12 2.5 L12 6 M12 13.8 L15 10.6"
            }
            Icon::Note => {
                "M9 17.5 L9 5.8 L19.5 3.5 L19.5 15.2 M9 17.5 C9 18.94 7.84 20.1 6.4 20.1 C4.96 20.1 3.8 18.94 3.8 17.5 C3.8 16.06 4.96 14.9 6.4 14.9 C7.84 14.9 9 16.06 9 17.5 Z M19.5 15.2 C19.5 16.64 18.34 17.8 16.9 17.8 C15.46 17.8 14.3 16.64 14.3 15.2 C14.3 13.76 15.46 12.6 16.9 12.6 C18.34 12.6 19.5 13.76 19.5 15.2 Z"
            }
            Icon::Pulse => "M2.5 12.5 L7 12.5 L9.8 5 L14.2 19.5 L16.8 12.5 L21.5 12.5",
            Icon::Calendar => {
                "M7 5 L17 5 Q20.5 5 20.5 8.5 L20.5 17.5 Q20.5 21 17 21 L7 21 Q3.5 21 3.5 17.5 L3.5 8.5 Q3.5 5 7 5 Z M3.5 10.2 L20.5 10.2 M8 2.8 L8 6.8 M16 2.8 L16 6.8"
            }
            Icon::Play => "M8 5.5 L18.5 12 L8 18.5 Z",
            Icon::Pause => {
                "M7.8 5.5 L8.6 5.5 Q9.4 5.5 9.4 6.3 L9.4 17.7 Q9.4 18.5 8.6 18.5 L7.8 18.5 Q7 18.5 7 17.7 L7 6.3 Q7 5.5 7.8 5.5 Z M15.4 5.5 L16.2 5.5 Q17 5.5 17 6.3 L17 17.7 Q17 18.5 16.2 18.5 L15.4 18.5 Q14.6 18.5 14.6 17.7 L14.6 6.3 Q14.6 5.5 15.4 5.5 Z"
            }
            Icon::Back => "M11 7 L3 12 L11 17 Z M20.5 7 L12.5 12 L20.5 17 Z",
            Icon::Forward => "M13 7 L21 12 L13 17 Z M3.5 7 L11.5 12 L3.5 17 Z",
            Icon::Reset => {
                "M5.07 8.5 C6.88 5.36 10.57 3.84 14.07 4.77 C17.57 5.71 20 8.88 20 12.5 C20 16.12 17.57 19.29 14.07 20.23 C10.57 21.16 6.88 19.64 5.07 16.5 M4.2 3.8 L4.6 8.6 L9.4 8.4"
            }
            Icon::Plus => "M12 5 L12 19 M5 12 L19 12",
            Icon::Chip => {
                "M8.5 6 L15.5 6 Q18 6 18 8.5 L18 15.5 Q18 18 15.5 18 L8.5 18 Q6 18 6 15.5 L6 8.5 Q6 6 8.5 6 Z M10.8 10 L13.2 10 Q14 10 14 10.8 L14 13.2 Q14 14 13.2 14 L10.8 14 Q10 14 10 13.2 L10 10.8 Q10 10 10.8 10 Z M9.5 2.5 L9.5 6 M14.5 2.5 L14.5 6 M9.5 18 L9.5 21.5 M14.5 18 L14.5 21.5 M2.5 9.5 L6 9.5 M2.5 14.5 L6 14.5 M18 9.5 L21.5 9.5 M18 14.5 L21.5 14.5"
            }
            Icon::Memory => {
                "M4.5 7 L19.5 7 Q21.5 7 21.5 9 L21.5 13.5 Q21.5 15.5 19.5 15.5 L4.5 15.5 Q2.5 15.5 2.5 13.5 L2.5 9 Q2.5 7 4.5 7 Z M7 10 L7 12.5 M12 10 L12 12.5 M17 10 L17 12.5 M6 15.5 L6 18.5 M10 15.5 L10 18.5 M14 15.5 L14 18.5 M18 15.5 L18 18.5"
            }
            Icon::Traffic => {
                "M7.5 4 L7.5 19.5 M3.5 15.5 L7.5 19.5 L11.5 15.5 M16.5 20 L16.5 4.5 M12.5 8.5 L16.5 4.5 L20.5 8.5"
            }
            Icon::Battery => {
                "M5.3 7.5 L16.2 7.5 Q19 7.5 19 10.3 L19 13.7 Q19 16.5 16.2 16.5 L5.3 16.5 Q2.5 16.5 2.5 13.7 L2.5 10.3 Q2.5 7.5 5.3 7.5 Z M22 10.8 L22 13.2 M6.5 11 L6.5 13 M10 11 L10 13"
            }
            Icon::Bolt => "M13 3 L5.5 13.5 L11 13.5 L10.5 21 L18.5 10 L13 10 Z",
            Icon::Speaker => {
                "M3.5 9.5 L7 9.5 L11.5 5.5 L11.5 18.5 L7 14.5 L3.5 14.5 Z M15.2 9.2 Q17.4 12 15.2 14.8 M18.2 6.4 Q22.4 12 18.2 17.6"
            }
            Icon::Mute => {
                "M3.5 9.5 L7 9.5 L11.5 5.5 L11.5 18.5 L7 14.5 L3.5 14.5 Z M16 9.5 L21 14.5 M21 9.5 L16 14.5"
            }
            Icon::Headphones => {
                "M3.5 16 L3.5 12.5 C3.5 7.81 7.31 4 12 4 C16.69 4 20.5 7.81 20.5 12.5 L20.5 16 M5.3 14 L5.7 14 Q7.5 14 7.5 15.8 L7.5 18.7 Q7.5 20.5 5.7 20.5 L5.3 20.5 Q3.5 20.5 3.5 18.7 L3.5 15.8 Q3.5 14 5.3 14 Z M18.3 14 L18.7 14 Q20.5 14 20.5 15.8 L20.5 18.7 Q20.5 20.5 18.7 20.5 L18.3 20.5 Q16.5 20.5 16.5 18.7 L16.5 15.8 Q16.5 14 18.3 14 Z"
            }
            Icon::Tray => {
                "M3.5 13.5 L8 13.5 L9.5 16.5 L14.5 16.5 L16 13.5 L20.5 13.5 M5.5 8 L3.5 13.5 L3.5 18 Q3.5 20.5 6 20.5 L18 20.5 Q20.5 20.5 20.5 18 L20.5 13.5 L18.5 8 M12 2.8 L12 10.8 M8.8 7.8 L12 11 L15.2 7.8"
            }
            Icon::Check => "M5 12.8 L10 17.8 L19.2 6.8",
            Icon::Transfer => "M12 16 L12 4 M7 9 L12 4 L17 9 M5 20 L19 20",
            Icon::Link => {
                "M10 7.5 L8 7.5 C5.5 7.5 3.5 9.5 3.5 12 C3.5 14.5 5.5 16.5 8 16.5 L10 16.5 M14 7.5 L16 7.5 C18.5 7.5 20.5 9.5 20.5 12 C20.5 14.5 18.5 16.5 16 16.5 L14 16.5 M8.8 12 L15.2 12"
            }
            Icon::Clock => {
                "M21 12 C21 16.97 16.97 21 12 21 C7.03 21 3 16.97 3 12 C3 7.03 7.03 3 12 3 C16.97 3 21 7.03 21 12 Z M12 7 L12 12.3 L15.5 14.4"
            }
            Icon::Spark => "M12 3 Q13 11 21 12 Q13 13 12 21 Q11 13 3 12 Q11 11 12 3 Z",
            Icon::Lock => {
                "M8 10.8 L16 10.8 Q19 10.8 19 13.8 L19 17.8 Q19 20.8 16 20.8 L8 20.8 Q5 20.8 5 17.8 L5 13.8 Q5 10.8 8 10.8 Z"
            }
            Icon::Shackle => {
                "M8 10.6 L8 7.6 C8 5.4 9.8 3.6 12 3.6 C14.2 3.6 16 5.4 16 7.6 L16 10.6"
            }
            Icon::Loose => "M8 10.6 L8 5.8 C8 3.4 9.8 2 12 2 C14.2 2 16 3.4 16 5.8 L16 6.6",
            Icon::Pods => {
                "M7 3.6 C9.6 3.6 10.6 5.4 10.6 7.6 L10.6 19.2 Q10.6 20.4 9.5 20.4 Q8.4 20.4 8.4 19.2 L8.4 11.2 C5.4 12 3.4 10.2 3.4 7.6 C3.4 5.2 5 3.6 7 3.6 Z M17 3.6 C14.4 3.6 13.4 5.4 13.4 7.6 L13.4 19.2 Q13.4 20.4 14.5 20.4 Q15.6 20.4 15.6 19.2 L15.6 11.2 C18.6 12 20.6 10.2 20.6 7.6 C20.6 5.2 19 3.6 17 3.6 Z"
            }
            Icon::Buds => {
                "M7.9 4.2 C9.9 4.2 10.6 5.6 10.6 7.4 L10.6 18.4 Q10.6 19.6 9.5 19.6 Q8.4 19.6 8.4 18.4 L8.4 11.4 Q6.2 11.2 5.8 9 Q5.2 4.6 7.9 4.2 Z M3.7 6.8 Q3 7 3 8.6 Q3.1 10.4 4 10.6 M16.1 4.2 C14.1 4.2 13.4 5.6 13.4 7.4 L13.4 18.4 Q13.4 19.6 14.5 19.6 Q15.6 19.6 15.6 18.4 L15.6 11.4 Q17.8 11.2 18.2 9 Q18.8 4.6 16.1 4.2 Z M20.3 6.8 Q21 7 21 8.6 Q20.9 10.4 20 10.6"
            }
            Icon::Max => {
                "M5.6 12.4 L5.6 9.6 C5.6 5.8 8.4 3.4 12 3.4 C15.6 3.4 18.4 5.8 18.4 9.6 L18.4 12.4 M5.4 12.4 L5.8 12.4 Q8.2 12.4 8.2 14.8 L8.2 18.2 Q8.2 20.6 5.8 20.6 L5.4 20.6 Q3 20.6 3 18.2 L3 14.8 Q3 12.4 5.4 12.4 Z M18.2 12.4 L18.6 12.4 Q21 12.4 21 14.8 L21 18.2 Q21 20.6 18.6 20.6 L18.2 20.6 Q15.8 20.6 15.8 18.2 L15.8 14.8 Q15.8 12.4 18.2 12.4 Z"
            }
            Icon::Shuffle => {
                "M3 7 L6.5 7 C10.5 7 12.5 17 16.5 17 L21 17 M18 14 L21 17 L18 20 M3 17 L6.5 17 C7.9 17 9 16 9.9 14.6 M13.1 9.4 C14 8 15.1 7 16.5 7 L21 7 M18 4 L21 7 L18 10"
            }
            Icon::Repeat => {
                "M4 11 L4 10 Q4 6.5 7.5 6.5 L20 6.5 M17 3.5 L20 6.5 L17 9.5 M20 13 L20 14 Q20 17.5 16.5 17.5 L4 17.5 M7 14.5 L4 17.5 L7 20.5"
            }
            Icon::Once => {
                "M4 11 L4 10 Q4 6.5 7.5 6.5 L20 6.5 M17 3.5 L20 6.5 L17 9.5 M20 13 L20 14 Q20 17.5 16.5 17.5 L4 17.5 M7 14.5 L4 17.5 L7 20.5 M11 10.6 L12.5 9.8 L12.5 14.2"
            }
            Icon::Close => "M6.5 6.5 L17.5 17.5 M17.5 6.5 L6.5 17.5",
            Icon::Words => {
                "M6.5 4 L17.5 4 Q21 4 21 7.5 L21 13.5 Q21 17 17.5 17 L12.5 17 L8 20.8 L8 17 L6.5 17 Q3 17 3 13.5 L3 7.5 Q3 4 6.5 4 Z M8 8.7 L16 8.7 M8 12.4 L13 12.4"
            }
            Icon::Quiet => "M7 9.5 L10.5 9.5 L15 5.5 L15 18.5 L10.5 14.5 L7 14.5 Z",
            Icon::Prompt => "M5.5 6.5 L11 12 L5.5 17.5 M12.8 17.5 L18.5 17.5",
            Icon::Case => {
                "M8.2 5.6 L15.8 5.6 Q20.8 5.6 20.8 10.6 L20.8 13.8 Q20.8 18.8 15.8 18.8 L8.2 18.8 Q3.2 18.8 3.2 13.8 L3.2 10.6 Q3.2 5.6 8.2 5.6 Z M3.4 10.6 L20.6 10.6 M12 13.6 L12 13.8"
            }
        }
    }
    pub fn steps(self) -> impl Iterator<Item = Step> {
        let mut words = self.data().split_ascii_whitespace().peekable();
        std::iter::from_fn(move || {
            let first = words.next()?;
            let (kind, rest) = first.split_at(1);
            let mut v = [0.; 6];
            let count = match kind {
                "M" | "L" => 2,
                "Q" => 4,
                "C" => 6,
                _ => return Some(Step::Close),
            };
            for (i, slot) in v.iter_mut().take(count).enumerate() {
                let word = if i == 0 { rest } else { words.next()? };
                *slot = word.parse().ok()?;
            }
            let [a, b, c, d, ..] = v;
            Some(match kind {
                "M" => Step::Move([a, b]),
                "L" => Step::Line([a, b]),
                "Q" => Step::Quad([a, b, c, d]),
                _ => Step::Cubic(v),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_parses_fully_and_stays_on_its_grid() {
        for icon in Icon::ALL {
            let commands = icon
                .data()
                .chars()
                .filter(char::is_ascii_alphabetic)
                .count();
            let steps: Vec<_> = icon.steps().collect();
            assert_eq!(steps.len(), commands, "{icon:?}");
            assert!(matches!(steps[0], Step::Move(_)));
            for step in steps {
                let inside = |v: &[f64]| v.iter().all(|n| (1.0..=23.0).contains(n));
                assert!(
                    match step {
                        Step::Move(v) | Step::Line(v) => inside(&v),
                        Step::Quad(v) => inside(&v),
                        Step::Cubic(v) => inside(&v),
                        Step::Close => true,
                    },
                    "{icon:?} {step:?}"
                );
            }
        }
    }
}
