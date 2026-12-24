//! Timed lyrics. Text from a player or a server is data: bounded, never code.
use crate::activity::Track;

const LINES: usize = 400;
const WIDTH: usize = 200;
/// Largest reply accepted from the server.
pub const REPLY: usize = 262_144;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at: u64,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub synced: bool,
}
/// What the lyrics column knows about the current track.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Words {
    /// Nothing is sent before the user agrees.
    #[default]
    Ask,
    Searching,
    Found(Lyrics),
    Instrumental,
    Missing,
    Offline,
}
impl Words {
    /// Heading and explanation shown instead of lines.
    pub fn message(&self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Ask => (
                "Show lyrics?",
                "Nox looks them up on lrclib.net. The title, artist and length of each song are sent, nothing else.",
            ),
            Self::Searching => ("Looking for lyrics…", ""),
            Self::Instrumental => ("Instrumental", "Sit back and listen."),
            Self::Missing => ("No lyrics for this one", "Nobody has added them yet."),
            Self::Offline => (
                "Lyrics are out of reach",
                "Check the connection. Nox tries again with the next song.",
            ),
            Self::Found(_) => return None,
        })
    }
}

fn clean(text: &str) -> String {
    let line: String = text.chars().filter(|c| !c.is_control()).collect();
    line.trim().chars().take(WIDTH).collect()
}
/// `mm:ss`, `mm:ss.xx` or `mm:ss.xxx`.
fn stamp(tag: &str) -> Option<u64> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, part) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let digits = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then_some(());
    digits(minutes)?;
    digits(seconds)?;
    if !part.is_empty() {
        digits(part)?;
    }
    let m = minutes.parse::<u64>().ok().filter(|m| *m < 600)?;
    let s = seconds.parse::<u64>().ok().filter(|s| *s < 60)?;
    let ms = match part.len() {
        0 => 0,
        n @ 1..=3 => part.parse::<u64>().ok()? * [100, 10, 1][n - 1],
        _ => return None,
    };
    Some((m * 60 + s) * 1000 + ms)
}

impl Lyrics {
    /// LRC text. Several stamps on a line repeat it.
    pub fn lrc(text: &str) -> Option<Self> {
        let mut lines = Vec::new();
        let mut offset = 0i64;
        for raw in text.lines() {
            let mut rest = raw.trim();
            let mut stamps = Vec::new();
            while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                if let Some(at) = stamp(tag) {
                    stamps.push(at)
                } else if let Some(shift) = tag.strip_prefix("offset:") {
                    offset = shift
                        .trim()
                        .parse::<i64>()
                        .unwrap_or(0)
                        .clamp(-10_000, 10_000)
                } else {
                    // Song details, or bracketed words that belong to the line.
                    break;
                }
                rest = after.trim_start();
            }
            let text = clean(rest);
            for at in stamps.into_iter().take(LINES.saturating_sub(lines.len())) {
                lines.push(Line {
                    at,
                    text: text.clone(),
                })
            }
        }
        // A positive offset shows lines earlier.
        for line in &mut lines {
            line.at = line.at.saturating_add_signed(-offset)
        }
        lines.sort_by_key(|l| l.at);
        // One pause is enough.
        lines.dedup_by(|b, a| a.text.is_empty() && b.text.is_empty());
        lines.iter().any(|l| !l.text.is_empty()).then_some(Self {
            lines,
            synced: true,
        })
    }
    pub fn plain(text: &str) -> Option<Self> {
        let mut lines: Vec<_> = text
            .split(['\n', '\r'])
            .map(clean)
            .take(LINES)
            .map(|text| Line { at: 0, text })
            .collect();
        lines.dedup_by(|b, a| a.text.is_empty() && b.text.is_empty());
        lines.iter().any(|l| !l.text.is_empty()).then_some(Self {
            lines,
            synced: false,
        })
    }
    /// Line sung at a position. Unsynced text follows the progress of the song.
    pub fn current(&self, at: u64, duration: u64) -> Option<usize> {
        if self.lines.is_empty() {
            return None;
        }
        if self.synced {
            return self.lines.partition_point(|l| l.at <= at).checked_sub(1);
        }
        let last = self.lines.len() - 1;
        let part = crate::activity::fraction(at, duration);
        Some((part * last as f64) as usize)
    }
    /// Time left before the next line.
    pub fn next(&self, at: u64) -> Option<u64> {
        if !self.synced {
            return None;
        }
        self.lines
            .get(self.lines.partition_point(|l| l.at <= at))
            .map(|l| l.at - at)
    }
}

/// Address of the lyrics of a track. Only its title, artist and length are sent.
pub fn address(track: &Track) -> Option<String> {
    let encode = |s: &str| {
        let mut out = String::with_capacity(s.len());
        for b in s.bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    out.push(b as char)
                }
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    };
    let (name, artist) = (track.name.trim(), track.artist.trim());
    let seconds = (track.duration + 500) / 1000;
    if name.is_empty() || artist.is_empty() || !(1..=3600).contains(&seconds) {
        return None;
    }
    Some(format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}&duration={seconds}",
        encode(artist),
        encode(name)
    ))
}

/// Reads one server reply. Anything unexpected counts as no lyrics.
pub fn reply(json: &str) -> Words {
    if json.len() > REPLY {
        return Words::Missing;
    }
    let mut found = [None, None];
    let mut instrumental = false;
    let done = object(json, &mut |key, value| match (key, value) {
        ("syncedLyrics", Value::Text(t)) => found[0] = Lyrics::lrc(&t),
        ("plainLyrics", Value::Text(t)) => found[1] = Lyrics::plain(&t),
        ("instrumental", Value::Other("true")) => instrumental = true,
        _ => {}
    });
    let [synced, plain] = found;
    match synced.or(plain) {
        _ if done.is_none() => Words::Missing,
        Some(lyrics) => Words::Found(lyrics),
        None if instrumental => Words::Instrumental,
        None => Words::Missing,
    }
}
enum Value<'a> {
    Text(String),
    Other(&'a str),
}
/// Flat JSON object: strings, numbers, booleans and null. Nesting is refused.
fn object(json: &str, visit: &mut dyn FnMut(&str, Value)) -> Option<()> {
    let mut rest = json.trim_start().strip_prefix('{')?.trim_start();
    if let Some(end) = rest.strip_prefix('}') {
        return end.trim().is_empty().then_some(());
    }
    loop {
        let (key, after) = string(rest)?;
        rest = after.trim_start().strip_prefix(':')?.trim_start();
        if rest.starts_with('"') {
            let (text, after) = string(rest)?;
            visit(&key, Value::Text(text));
            rest = after.trim_start();
        } else {
            let end = rest.find([',', '}'])?;
            let word = rest[..end].trim();
            let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'.');
            if word.is_empty() || !word.bytes().all(plain) {
                return None;
            }
            visit(&key, Value::Other(word));
            rest = &rest[end..];
        }
        if let Some(after) = rest.strip_prefix(',') {
            rest = after.trim_start()
        } else {
            return rest.strip_prefix('}')?.trim().is_empty().then_some(());
        }
    }
}
fn string(json: &str) -> Option<(String, &str)> {
    let body = json.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = body.char_indices();
    let hex = |chars: &mut std::str::CharIndices| {
        let mut n = 0;
        for _ in 0..4 {
            n = n * 16 + chars.next()?.1.to_digit(16)?
        }
        Some(n)
    };
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, &body[i + 1..])),
            '\\' => out.push(match chars.next()?.1 {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'b' | 'f' => ' ',
                c @ ('"' | '\\' | '/') => c,
                'u' => {
                    let first = hex(&mut chars)?;
                    let code = if (0xD800..0xDC00).contains(&first) {
                        if chars.next()?.1 != '\\' || chars.next()?.1 != 'u' {
                            return None;
                        }
                        let second = hex(&mut chars)?
                            .checked_sub(0xDC00)
                            .filter(|n| *n < 0x400)?;
                        0x10000 + ((first - 0xD800) << 10) + second
                    } else {
                        first
                    };
                    char::from_u32(code)?
                }
                _ => return None,
            }),
            c if c.is_control() => return None,
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    // Invented words, written for these tests.
    const LRC: &str = "[ar:Elio]\n[00:12.50]Lanterns over the harbour\n[00:17.1][01:02]Hold the night (softly)\n[00:20.000]\n[00:21]\n[00:24.25]One more window glowing";
    #[test]
    fn stamps_order_repeat_and_pause() {
        let l = Lyrics::lrc(LRC).unwrap();
        let at: Vec<_> = l.lines.iter().map(|l| l.at).collect();
        assert_eq!(at, [12_500, 17_100, 20_000, 24_250, 62_000]);
        assert_eq!(l.current(0, 90_000), None);
        assert_eq!(l.next(0), Some(12_500));
        assert_eq!(l.current(17_099, 90_000), Some(0));
        assert_eq!(l.current(17_100, 90_000), Some(1));
        assert_eq!(l.next(17_100), Some(2900));
        assert_eq!((l.current(80_000, 0), l.next(80_000)), (Some(4), None));
    }
    #[test]
    fn offsets_and_broken_stamps() {
        let l = Lyrics::lrc("[offset:+500]\n[00:10.00]A\n[00:00.10]B").unwrap();
        assert_eq!((l.lines[0].at, l.lines[1].at), (0, 9500));
        for bad in [
            "",
            "[00:61]x",
            "[a:b]x",
            "[-1:10]x",
            "no stamp",
            "[00:10]",
            "[00:1.2345]x",
        ] {
            assert!(Lyrics::lrc(bad).is_none(), "{bad}");
        }
        let many = "[00:01]x\n".repeat(2000);
        assert_eq!(Lyrics::lrc(&many).unwrap().lines.len(), LINES);
        let long = format!("[00:01]{}", "é".repeat(5000));
        assert_eq!(
            Lyrics::lrc(&long).unwrap().lines[0].text.chars().count(),
            WIDTH
        );
    }
    #[test]
    fn plain_text_follows_the_song() {
        let l = Lyrics::plain("one\n\n\n\ntwo\nthree").unwrap();
        assert_eq!(l.lines.len(), 4);
        assert_eq!(l.current(0, 100), Some(0));
        assert_eq!(l.current(100, 100), Some(3));
        assert_eq!(l.next(4), None);
        assert!(Lyrics::plain(" \n ").is_none());
    }
    #[test]
    fn replies_are_read_without_trust() {
        let json = r#"{"id":3,"duration":228.0,"instrumental":false,"plainLyrics":"a\nb","syncedLyrics":"[00:01.00]Caf\u00e9 \ud83c\udf19\n[00:02.00]\"b\""}"#;
        let Words::Found(l) = reply(json) else {
            panic!()
        };
        assert!(l.synced);
        assert_eq!(l.lines[0].text, "Café 🌙");
        assert_eq!(l.lines[1].text, "\"b\"");
        let plain = r#"{ "syncedLyrics" : null , "plainLyrics" : "a" }"#;
        assert!(matches!(reply(plain), Words::Found(l) if !l.synced));
        let none = r#"{"instrumental":true,"plainLyrics":null}"#;
        assert_eq!(reply(none), Words::Instrumental);
        for bad in [
            "",
            "{",
            "[]",
            r#"{"plainLyrics":"a""#,
            r#"{"plainLyrics":"\ud800"}"#,
            r#"{"plainLyrics":"\q"}"#,
            r#"{"a":{"plainLyrics":"x"}}"#,
            r#"{"plainLyrics":"a"} trailing"#,
        ] {
            assert_eq!(reply(bad), Words::Missing, "{bad}");
        }
    }
    #[test]
    fn address_encodes_every_value() {
        let mut t = Track {
            name: "A&b=c d/é\"".into(),
            artist: "#x".into(),
            duration: 227_600,
            ..Track::default()
        };
        assert_eq!(
            address(&t).unwrap(),
            "https://lrclib.net/api/get?artist_name=%23x&track_name=A%26b%3Dc%20d%2F%C3%A9%22&duration=228"
        );
        t.artist.clear();
        assert!(address(&t).is_none());
    }
}
