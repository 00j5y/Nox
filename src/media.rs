//! The adapter only interpolates known positions. No metadata becomes code.
use crate::activity::{Action, Repeat, Track};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Player {
    Music,
    Spotify,
}
/// What one read of the player says.
#[derive(Debug)]
pub enum Reply {
    Track(Track),
    /// The player answered without a track it can name.
    Unnamed {
        stopped: bool,
        /// Everything else it said, with an empty name.
        rest: Track,
    },
}
/// Title and artist as the player announces them in its own signal. Anyone can
/// post that signal: this text is only ever shown.
#[derive(Debug)]
pub struct Hint {
    name: String,
    artist: String,
}
impl Hint {
    pub fn new(name: &str, artist: &str) -> Option<Self> {
        let name = clean(name);
        let artist = clean(artist);
        (!name.trim().is_empty()).then_some(Self { name, artist })
    }
}
/// A command that changes the track outdates what was announced. Only the next
/// signal can name the new one.
pub fn skip(told: &mut Option<Hint>, command: Option<Action>) {
    if matches!(command, Some(Action::Prev | Action::Next)) {
        *told = None;
    }
}
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(140).collect()
}
/// What Nox does with one read. The player stays followed in every case.
#[derive(Debug)]
pub enum Step {
    Show(Track),
    /// Nothing to show, with the reason.
    Clear(&'static str),
    /// A failed read changes nothing yet. Ask again after these milliseconds.
    Retry(u64),
}
/// How long reads must keep failing before the track leaves the screen.
const PATIENCE: u64 = 1000;
/// `None` is a read that failed: no answer in time, or one that cannot be used.
/// `told` is what the last signal of the player announced.
/// `failing` is when the first of the failures in a row happened.
pub fn step(reply: Option<Reply>, told: Option<&Hint>, failing: Option<u64>, now: u64) -> Step {
    match reply {
        Some(Reply::Track(track)) => Step::Show(track),
        Some(Reply::Unnamed { stopped: true, .. }) => Step::Clear("Press play and Nox follows"),
        Some(Reply::Unnamed { rest, .. }) => match told {
            Some(hint) => Step::Show(Track {
                name: hint.name.clone(),
                artist: hint.artist.clone(),
                ..rest
            }),
            None => Step::Clear("This track cannot be read"),
        },
        // A signal can bring the next read at once: only time counts.
        None => match PATIENCE.checked_sub(now.saturating_sub(failing.unwrap_or(now))) {
            Some(wait) if wait > 0 => Step::Retry(wait),
            _ => Step::Clear("Check playback and Automation access"),
        },
    }
}
impl Player {
    pub fn name(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Spotify => "Spotify",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Music => "com.apple.Music",
            Self::Spotify => "com.spotify.client",
        }
    }
    pub fn parse(self, raw: &str, now: u64) -> Option<Reply> {
        let mut fields = raw.trim_end_matches(['\n', '\r']).split('\u{1f}');
        let ms = |s: &str| {
            s.trim()
                .parse::<u64>()
                .ok()
                .filter(|v| *v <= 7 * 24 * 3600 * 1000)
        };
        let duration = ms(fields.next()?)?;
        let mut position = ms(fields.next()?)?;
        // A radio has no length. Its position still counts.
        if duration > 0 {
            position = position.min(duration);
        }
        let (playing, stopped) = match fields.next()? {
            "0" => (false, true),
            "1" => (true, false),
            "2" => (false, false),
            _ => return None,
        };
        let shuffle = match fields.next()? {
            "1" => true,
            "0" => false,
            _ => return None,
        };
        let repeat = match fields.next()? {
            "0" => Repeat::Off,
            "1" => Repeat::All,
            "2" => Repeat::One,
            _ => return None,
        };
        let name = clean(fields.next()?);
        let artist = clean(fields.next()?);
        if fields.next().is_some() {
            return None;
        }
        let track = Track {
            name,
            artist,
            duration,
            position,
            playing,
            shuffle,
            repeat,
            sampled: now,
            app: self.name().into(),
        };
        if track.name.trim().is_empty() {
            let rest = Track {
                name: String::new(),
                ..track
            };
            return Some(Reply::Unnamed { stopped, rest });
        }
        Some(Reply::Track(track))
    }
}
/// osascript source form for AppleScript data. Unknown formats fall back to
/// the vector equalizer, without writing anything to disk.
pub fn artwork(raw: &str) -> Option<Vec<u8>> {
    let value = raw.trim().strip_prefix("«data ")?.strip_suffix('»')?;
    if !value.is_ascii()
        || value.len() < 20
        || value.len() > 4_194_304
        || !value.len().is_multiple_of(2)
    {
        return None;
    }
    let bytes = (4..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).ok())
        .collect::<Option<Vec<_>>>()?;
    (bytes.starts_with(&[255, 216, 255]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
        .then_some(bytes)
}
/// Cover address given by Spotify. Any other host is refused.
pub fn address(raw: &str) -> Option<&str> {
    let url = raw.trim();
    let id = url.strip_prefix("https://i.scdn.co/image/")?;
    let plain = id.bytes().all(|b| b.is_ascii_alphanumeric());
    (plain && (8..=128).contains(&id.len())).then_some(url)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn track(player: Player, raw: &str) -> Track {
        match player.parse(raw, 23) {
            Some(Reply::Track(t)) => t,
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn a_track_without_length_keeps_its_position() {
        let t = track(Player::Music, "0\x1f5000\x1f1\x1f0\x1f0\x1fRadio\x1f");
        assert_eq!(
            (t.name.as_str(), t.duration, t.position),
            ("Radio", 0, 5000)
        );
    }
    #[test]
    fn a_short_failure_changes_nothing() {
        assert!(matches!(step(None, None, None, 5000), Step::Retry(1000)));
        // A signal right after the first failure is not a second chance lost.
        assert!(matches!(
            step(None, None, Some(5000), 5300),
            Step::Retry(700)
        ));
        assert!(matches!(
            step(None, None, Some(5000), 6000),
            Step::Clear("Check playback and Automation access")
        ));
        for failing in [None, Some(0)] {
            let t = track(Player::Music, "1\x1f0\x1f1\x1f0\x1f0\x1ft\x1fa");
            let next = step(Some(Reply::Track(t)), None, failing, 9000);
            assert!(matches!(next, Step::Show(_)));
        }
    }
    #[test]
    fn an_answer_without_a_name_is_not_a_failure() {
        for (state, said) in [
            ("0", "Press play and Nox follows"),
            ("1", "This track cannot be read"),
            ("2", "This track cannot be read"),
        ] {
            let raw = format!("0\x1f0\x1f{state}\x1f0\x1f0\x1f\x1f\n");
            match step(Player::Music.parse(&raw, 0), None, None, 0) {
                Step::Clear(status) => assert_eq!(status, said, "{state}"),
                other => panic!("{other:?}"),
            }
        }
    }
    #[test]
    fn a_track_music_cannot_read_takes_the_name_from_its_signal() {
        let hint = Hint::new("Lune\n", "A").unwrap();
        for (state, plays) in [("1", true), ("2", false)] {
            let raw = format!("0\x1f4000\x1f{state}\x1f1\x1f0\x1f\x1f\n");
            match step(Player::Music.parse(&raw, 7), Some(&hint), None, 7) {
                Step::Show(t) => assert_eq!(
                    (t.name.as_str(), t.artist.as_str(), t.playing, t.position),
                    ("Lune", "A", plays, 4000)
                ),
                other => panic!("{other:?}"),
            }
        }
        // A stopped player shows nothing, whatever was announced before.
        let raw = "0\x1f0\x1f0\x1f0\x1f0\x1f\x1f";
        assert!(matches!(
            step(Player::Music.parse(raw, 0), Some(&hint), None, 0),
            Step::Clear("Press play and Nox follows")
        ));
        // What the player reads itself wins over the signal.
        let t = track(Player::Music, "1\x1f0\x1f1\x1f0\x1f0\x1fSol\x1fB");
        match step(Some(Reply::Track(t)), Some(&hint), None, 0) {
            Step::Show(t) => assert_eq!(t.name, "Sol"),
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn a_skip_never_shows_the_previous_title() {
        let raw = "0\x1f0\x1f1\x1f0\x1f0\x1f\x1f";
        let read = |told: &Option<Hint>| step(Player::Music.parse(raw, 0), told.as_ref(), None, 0);
        for command in [Action::Prev, Action::Next] {
            let mut told = Hint::new("Lune", "A");
            skip(&mut told, Some(command));
            assert!(matches!(
                read(&told),
                Step::Clear("This track cannot be read")
            ));
        }
        // Other commands leave the same track.
        for command in [None, Some(Action::Main), Some(Action::Seek(5))] {
            let mut told = Hint::new("Lune", "A");
            skip(&mut told, command);
            assert!(matches!(read(&told), Step::Show(_)));
        }
    }
    #[test]
    fn an_announced_name_is_bounded() {
        assert!(Hint::new(" \u{7}", "A").is_none());
        let long = Hint::new(&"é".repeat(500), "x\u{1f}y").unwrap();
        assert_eq!(
            (long.name.chars().count(), long.artist.as_str()),
            (140, "xy")
        );
    }
    #[test]
    fn fields() {
        let t = track(
            Player::Spotify,
            "2000\x1f3000\x1f1\x1f1\x1f2\x1fLune\x1fA\n",
        );
        assert_eq!((t.position, t.at(100), t.playing), (2000, 2000, true));
        assert_eq!((t.shuffle, t.repeat), (true, Repeat::One));
        for v in [
            "",
            "-1\x1f2\x1f1\x1f0\x1f0\x1ft\x1fa",
            "2\x1f0\x1f1\x1f0\x1f0\x1ft\x1fa\x1fb",
            "2\x1f0\x1f1\x1f0\x1f3\x1ft\x1fa",
        ] {
            assert!(Player::Music.parse(v, 0).is_none());
        }
    }
    #[test]
    fn covers_come_from_one_host() {
        let good = "https://i.scdn.co/image/ab67616d0000b273";
        assert_eq!(address(&format!("{good}\n")), Some(good));
        for bad in [
            "",
            "http://i.scdn.co/image/ab67616d0000b273",
            "https://i.scdn.co.example/image/ab67616d0000b273",
            "https://i.scdn.co/image/../ab67616d0000b273",
            "https://i.scdn.co/image/",
        ] {
            assert!(address(bad).is_none())
        }
    }
    #[test]
    fn cover_is_bounded() {
        assert_eq!(artwork("«data PNG 89504E470D0A1A0A»").unwrap().len(), 8);
        for x in ["", "«data JPEGééééééééé»", "«data JPEG0102030405060708»"] {
            assert!(artwork(x).is_none())
        }
    }
}
