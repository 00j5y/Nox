
pub struct Event {
    pub start: u64,
    pub end: u64,
    pub all_day: bool,
    pub title: String,
    pub when: String,
    pub link: Option<(&'static str, String)>,
}

pub fn title(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| !matches!(c,'\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| {
            if c.is_control() || c.is_whitespace() {
                ' '
            } else {
                c
            }
        })
        .take(180)
        .collect();
    if clean.trim().is_empty() {
        "Untitled event".into()
    } else {
        clean.trim().to_owned()
    }
}

// Only literal HTTPS authorities and known join routes. Never open arbitrary
// invite URLs, custom schemes, credentials, ports or lookalike domains.
pub fn meeting(text: &str) -> Option<(&'static str, String)> {
    text.split_whitespace().find_map(|word| {
        let raw = word.trim_matches(['<', '>', '(', ')', '"', ',', '.']);
        if raw.len() > 4096
            || !raw.is_ascii()
            || raw.contains('\\')
            || raw.bytes().any(|b| b.is_ascii_control())
        {
            return None;
        }
        let (host, path) = raw.strip_prefix("https://")?.split_once('/')?;
        let route = path.split(['?', '#']).next()?;
        if route.is_empty()
            || route.split('/').any(|p| matches!(p, "." | ".."))
            || route.to_ascii_lowercase().contains("%2e")
        {
            return None;
        }
        let nonempty = |prefix| route.strip_prefix(prefix).is_some_and(|id| !id.is_empty());
        let service = match host {
            "meet.google.com"
                if route.contains('-')
                    && route
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-') =>
            {
                "Meet"
            }
            "teams.microsoft.com" | "teams.live.com"
                if nonempty("l/meetup-join/") || nonempty("meet/") =>
            {
                "Teams"
            }
            "facetime.apple.com" if route == "join" => "FaceTime",
            h if (h == "zoom.us"
                || h.strip_suffix(".zoom.us").is_some_and(|label| {
                    !label.is_empty()
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                }))
                && (nonempty("j/") || nonempty("my/") || nonempty("wc/join/")) =>
            {
                "Zoom"
            }
            _ => return None,
        };
        Some((service, raw.to_owned()))
    })
}

pub fn upcoming(events: &[Event], now: u64) -> Option<&Event> {
    events.iter().find(|e| !e.all_day && e.start > now)
}

pub fn countdown(event: &Event, now: u64) -> (String, u64) {
    let left = event.start.saturating_sub(now);
    let minutes = left.div_ceil(60);
    let time = if minutes >= 60 {
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    };
    (
        format!("In {time} · {}", event.title),
        left.saturating_sub(1) % 60 + 1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(start: u64, all_day: bool) -> Event {
        Event {
            start,
            end: start + 60,
            all_day,
            title: "Design".into(),
            link: None,
            when: "Today".into(),
        }
    }

    #[test]
    fn upcoming_skips_started_and_all_day_events() {
        let events = [
            event(100, false),
            event(101, true),
            event(130, false),
            event(150, false),
        ];
        assert_eq!(upcoming(&events, 100).unwrap().start, 130);
        assert_eq!(upcoming(&events, 130).unwrap().start, 150);
        assert!(upcoming(&events, 150).is_none());
        assert!(upcoming(&[], 0).is_none());
    }

    #[test]
    fn countdown_rounds_up_and_targets_the_next_change() {
        let e = event(4000, false);
        for (now, label, delay) in [
            (400, "1 h 00 min", 60),
            (3939, "2 min", 1),
            (3940, "1 min", 60),
            (3999, "1 min", 1),
        ] {
            assert_eq!(countdown(&e, now), (format!("In {label} · Design"), delay));
        }
    }

    #[test]
    fn extracts_known_meetings_without_losing_parameters() {
        for (url, service) in [
            ("https://us02web.zoom.us/j/123?pwd=example&lang=en", "Zoom"),
            ("https://zoom.us/my/example", "Zoom"),
            ("https://meet.google.com/abc-defg-hij", "Meet"),
            (
                "https://teams.microsoft.com/l/meetup-join/19%3asample/0?context=%7B%7D",
                "Teams",
            ),
            ("https://teams.live.com/meet/123", "Teams"),
            ("https://facetime.apple.com/join#v=1", "FaceTime"),
        ] {
            assert_eq!(
                meeting(&format!("Join here:\n<{url}>.")),
                Some((service, url.into()))
            );
        }
    }

    #[test]
    fn ignores_unrecognized_or_ambiguous_destinations() {
        for s in [
            "file:///tmp/test",
            "http://zoom.us/j/1",
            "zoommtg://zoom.us/j/2",
            "https://zoom.us.example.org/j/1",
            "https://notzoom.us/j/1",
            "https://zoom.us@host.test/j/1",
            "https://example.test@zoom.us/j/1",
            "https://zoom.us:8080/j/1",
            "https://zoom.us/j/../redirect",
            "https://zoom.us/j/%2E%2e/example",
            "https://meet.google.com/redirect",
            "https://zoom.us/j/",
            "https://zoom.us/j/test\\path",
            "https://teams.microsoft.com/l/other/123",
        ] {
            assert!(meeting(s).is_none(), "{s}");
        }
        assert!(meeting(&format!("https://zoom.us/j/{}", "a".repeat(4096))).is_none());
    }

    #[test]
    fn sanitizes_one_line_titles_by_unicode_scalar() {
        assert_eq!(title(" \n\t "), "Untitled event");
        assert_eq!(title("Design\n\u{202e}review"), "Design review");
        assert_eq!(title(&"é".repeat(181)), "é".repeat(180));
    }
}
