//! The few lines that Claude Code needs in its settings to call Nox, added to
//! and removed from the text of the user. Every other byte stays as it was.
use crate::agent::EVENTS;
use crate::json::{self, Entry, Node};
use std::ops::Range;

/// Why a settings file is left alone. Never holds a word of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Not strict JSON.
    Format,
    /// Valid, but the hooks are not where or what they should be.
    Shape,
    Size,
    /// Missing rights, another owner, or not an ordinary file.
    Access,
    /// Nothing changes before the file is safe elsewhere.
    Copy,
    /// Somebody else wrote it at the same time.
    Changed,
}
impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Format => "This file is not strict JSON. Nox left it as it was.",
            Refusal::Shape => "The hooks of this file have another form. Nox left it as it was.",
            Refusal::Size => "This file is too large. Nox left it as it was.",
            Refusal::Access => "Nox cannot change this file. Nothing was written.",
            Refusal::Copy => "Nox could not keep a copy of this file. Nothing was written.",
            Refusal::Changed => "This file changed just now. Nothing was written, try again.",
        }
    }
}
type Edit<T> = Result<T, Refusal>;

/// The shell stays until the end: a copy of Nox that is damaged or killed would
/// otherwise answer with its own code and words, and one code blocks the prompt.
const HEAD: &str = "exec >/dev/null 2>&1; test ! -x ";
const MIDDLE: &str = " || ";
const END: &str = " --hook claude; exit 0";
/// More than this in one file never came from Nox.
const MANY: usize = 100;

/// What Claude Code runs. Always a success that says nothing, even once Nox has
/// moved away or cannot start.
pub fn command(app: &str) -> String {
    let app = shell(app);
    format!("{HEAD}{app}{MIDDLE}{app}{END}")
}
/// One word for `sh`, whatever it holds.
fn shell(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}
/// Only the exact form above, for any place Nox has been in.
fn ours(command: &str) -> bool {
    let app = || {
        let pair = command.strip_prefix(HEAD)?.strip_suffix(END)?;
        let app = pair.get(..pair.len().checked_sub(MIDDLE.len())? / 2)?;
        let bare = app.strip_prefix('\'')?.strip_suffix('\'')?;
        Some(bare.replace(r"'\''", "'"))
    };
    app().is_some_and(|app| app.starts_with('/') && self::command(&app) == command)
}

/// Adds one hook to each event. Nothing changes when they are already there.
pub fn connect(source: &str, app: &str) -> Edit<String> {
    let command = command(app);
    let source = if blank(source) {
        source.to_owned()
    } else {
        if complete(source, &command)? {
            return Ok(source.into());
        }
        // From another place, or only some of them: start again.
        disconnect(source)?
    };
    let text = add(&source, &command)?;
    // Never write what could not be read back.
    if complete(&text, &command)? {
        Ok(text)
    } else {
        Err(Refusal::Shape)
    }
}
/// Removes every hook of Nox, wherever the user moved it.
pub fn disconnect(source: &str) -> Edit<String> {
    if blank(source) {
        return Ok(source.into());
    }
    let root = json::parse(source).ok_or(Refusal::Format)?;
    let Some(first) = find(&root)?.first().map(|place| place.command.to_owned()) else {
        return Ok(source.into());
    };
    // Nothing but what Nox writes in an empty file: empty again.
    let rest = cut(source, root.start..root.end);
    if add(&rest, &first).is_ok_and(|text| text == source) {
        return Ok(rest);
    }
    let mut text = source.to_owned();
    for _ in 0..MANY {
        let root = json::parse(&text).ok_or(Refusal::Format)?;
        let Some(range) = find(&root)?.first().map(|place| place.range(&text, &root)) else {
            return Ok(text);
        };
        text = cut(&text, range);
    }
    Err(Refusal::Shape)
}
/// Whether each event calls the copy of Nox found at this path.
pub fn connected(source: &str, app: &str) -> Edit<bool> {
    if blank(source) {
        return Ok(false);
    }
    complete(source, &command(app))
}

/// Whether a hook of Nox is left, even from another place or without the others.
pub fn left(source: &str) -> Edit<bool> {
    if blank(source) {
        return Ok(false);
    }
    let root = json::parse(source).ok_or(Refusal::Format)?;
    Ok(!find(&root)?.is_empty())
}

/// The hooks of this copy of Nox alone, as a whole settings file, to be added
/// by hand where Nox does not write.
pub fn lines(app: &str) -> Edit<String> {
    connect("{}\n", app)
}

/// Where Nox stands: what the user chose, and what the file says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    /// Nothing to undo.
    Out,
    /// Nox listens and the file calls it.
    On,
    /// Nox listens, but the file does not call this copy.
    Missing,
    /// Nox listens to a file it cannot read. The lines may be there.
    Unsure,
    /// The file calls this copy, which does not listen.
    Ready,
    /// The same with only some hooks, or those of another place.
    Left,
}
impl Link {
    /// From the choice, the text of the file and where Nox is, if it can stay.
    pub fn of(on: bool, text: Edit<&str>, app: Option<&str>) -> Self {
        let ready = text.and_then(|t| app.map_or(Ok(false), |app| connected(t, app)));
        match (on, ready) {
            (true, Ok(true)) => Link::On,
            (true, Ok(false)) => Link::Missing,
            (true, Err(_)) => Link::Unsure,
            (false, Ok(true)) => Link::Ready,
            (false, _) if text.and_then(left) == Ok(true) => Link::Left,
            (false, _) => Link::Out,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Link::Out => "Shows its icon while it works",
            Link::On => "Connected",
            Link::Missing => "Its hooks are missing. Disconnect, then connect.",
            Link::Unsure => "On, but Nox cannot check its hooks",
            Link::Ready | Link::Left => "Off. Its hooks are in the file.",
        }
    }
}

fn blank(source: &str) -> bool {
    source.bytes().all(space)
}
fn space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}
fn cut(source: &str, range: Range<usize>) -> String {
    [&source[..range.start], &source[range.end..]].concat()
}
fn complete(source: &str, command: &str) -> Edit<bool> {
    let root = json::parse(source).ok_or(Refusal::Format)?;
    let found = find(&root)?;
    Ok(found.len() == EVENTS.len()
        && EVENTS.iter().all(|event| {
            let mut all = found.iter();
            all.any(|place| place.event.key == *event && place.command == command)
        }))
}
/// The entry of this key. Twice the same key says nothing certain.
fn only<'a>(map: &'a [Entry], key: &str) -> Edit<Option<&'a Entry>> {
    let mut all = map.iter().filter(|e| e.key == key);
    let first = all.next();
    if all.next().is_some() {
        return Err(Refusal::Shape);
    }
    Ok(first)
}
/// The entry that holds the hooks, and the events in it.
fn events(root: &Node) -> Edit<Option<(&Entry, &[Entry])>> {
    let entry = only(root.map().ok_or(Refusal::Shape)?, "hooks")?;
    let Some(entry) = entry else { return Ok(None) };
    let events = entry.node.map().ok_or(Refusal::Shape)?;
    for name in EVENTS {
        if only(events, name)?.is_some_and(|e| e.node.list().is_none()) {
            return Err(Refusal::Shape);
        }
    }
    Ok(Some((entry, events)))
}

/// One hook of Nox and everything around it.
struct Place<'a> {
    hooks: &'a Entry,
    event: &'a Entry,
    group: &'a Node,
    list: &'a Node,
    hook: &'a Node,
    command: &'a str,
}
/// Skips what has another shape: it is not from Nox and stays untouched.
fn find(root: &Node) -> Edit<Vec<Place<'_>>> {
    let mut found = Vec::new();
    let Some((hooks, events)) = events(root)? else {
        return Ok(found);
    };
    for event in events {
        for group in event.node.list().unwrap_or_default() {
            let map = group.map().unwrap_or_default();
            let Some(Entry { node: list, .. }) = only(map, "hooks")? else {
                continue;
            };
            for hook in list.list().unwrap_or_default() {
                let command = hook.get("command").and_then(Node::text);
                let Some(command) = command.filter(|c| ours(c)) else {
                    continue;
                };
                found.push(Place {
                    hooks,
                    event,
                    group,
                    list,
                    hook,
                    command,
                })
            }
        }
    }
    Ok(found)
}
impl Place<'_> {
    /// The bytes to remove, with each container that was made for this hook.
    /// Those start with a space or a new line. One that already existed was
    /// empty, and got its first value right after the bracket.
    fn range(&self, source: &str, root: &Node) -> Range<usize> {
        let nodes = |node: &Node| -> Vec<Range<usize>> {
            let list = node.list().unwrap_or_default();
            list.iter().map(|n| n.start..n.end).collect()
        };
        let entries = |node: &Node| -> Vec<Range<usize>> {
            let map = node.map().unwrap_or_default();
            map.iter().map(|e| e.start..e.node.end).collect()
        };
        let steps = [
            (nodes(self.list), self.hook.start),
            (nodes(&self.event.node), self.group.start),
            (entries(&self.hooks.node), self.event.start),
            (entries(root), self.hooks.start),
        ];
        for (depth, (all, start)) in steps.into_iter().enumerate() {
            let i = all.iter().position(|r| r.start == start).unwrap_or(0);
            let own = all[i].clone();
            if i > 0 {
                return all[i - 1].end..own.end;
            }
            if let Some(next) = all.get(1) {
                return own.start..next.start;
            }
            // A group without a hook is worth nothing, wherever it came from.
            let bytes = source.as_bytes();
            if depth > 0 && !space(bytes[own.start - 1]) {
                return own;
            }
            if depth == 3 {
                let end = own.end + bytes[own.end..].iter().take_while(|b| space(**b)).count();
                return root.start + 1..end;
            }
        }
        unreachable!("the last step always returns")
    }
}

/// How the user lays out this file.
struct Style {
    /// End of a line, or nothing when the whole file is one line.
    line: Option<&'static str>,
    indent: String,
}
impl Style {
    fn of(source: &str, root: Option<&Node>) -> Self {
        let line = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let first = root.and_then(Node::map).and_then(<[Entry]>::first);
        let one = first.is_some() && !root.is_some_and(|r| source[r.start..r.end].contains('\n'));
        let indent = first.and_then(|e| margin(source, e.start));
        Self {
            line: (!one).then_some(line),
            indent: indent.filter(|i| !i.is_empty()).unwrap_or("  ").into(),
        }
    }
    /// What comes before a value of this depth.
    fn before(&self, margin: &str) -> String {
        match self.line {
            Some(line) => format!("{line}{margin}"),
            None => " ".into(),
        }
    }
    /// A new container with one value, ready to be recognised later.
    fn wrap(&self, open: char, margin: &str, value: &str, close: char) -> String {
        let end = self.line.map_or(String::new(), |l| format!("{l}{margin}"));
        let start = self.before(&format!("{margin}{}", self.indent));
        format!("{open}{start}{value}{end}{close}")
    }
}
/// The white space from the start of the line to this byte, if nothing else is there.
fn margin(source: &str, at: usize) -> Option<&str> {
    let line = source[..at].rfind('\n')? + 1;
    let margin = &source[line..at];
    margin.bytes().all(space).then_some(margin)
}

fn add(source: &str, command: &str) -> Edit<String> {
    let mut text = source.to_owned();
    for event in EVENTS {
        text = insert(&text, event, command)?
    }
    Ok(text)
}
/// Adds one group to one event, in the largest container that exists.
fn insert(source: &str, event: &str, command: &str) -> Edit<String> {
    let group = format!(
        r#"{{"hooks": [{{"type": "command", "command": {}, "timeout": 2}}]}}"#,
        json::quote(command)
    );
    let root = (!blank(source)).then(|| json::parse(source).ok_or(Refusal::Format));
    let root = root.transpose()?;
    let style = Style::of(source, root.as_ref());
    let list = |margin: &str| format!(r#""{event}": {}"#, style.wrap('[', margin, &group, ']'));
    let hooks = |margin: &str| {
        let inner = format!("{margin}{}", style.indent);
        let events = style.wrap('{', margin, &list(&inner), '}');
        format!(r#""hooks": {events}"#)
    };
    let Some(root) = root else {
        let text = style.wrap('{', "", &hooks(&style.indent), '}');
        return Ok(text + source);
    };
    // The container, its last value, its depth and what goes in.
    type Text<'a> = &'a dyn Fn(&str) -> String;
    let last = |map: &[Entry]| map.last().map(|e| (e.start, e.node.end));
    let (at, last, depth, text): (_, _, _, Text) = match events(&root)? {
        None => (root.start, last(root.map().unwrap_or_default()), 1, &hooks),
        Some((entry, events)) => match only(events, event)? {
            None => (entry.node.start, last(events), 2, &list),
            Some(entry) => {
                let last = entry.node.list().and_then(<[Node]>::last);
                let last = last.map(|n| (n.start, n.end));
                (entry.node.start, last, 3, &|_: &str| group.clone())
            }
        },
    };
    let usual = style.indent.repeat(depth);
    let (at, new) = match last {
        None => (at + 1, text(&usual)),
        Some((start, end)) => {
            let margin = margin(source, start).unwrap_or(&usual);
            (end, format!(",{}{}", style.before(margin), text(margin)))
        }
    };
    Ok([&source[..at], &new, &source[at..]].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    const APP: &str = "/Applications/Nox.app/Contents/MacOS/Nox";
    const THEIRS: &str = r#"{"matcher":"","hooks":[{"type":"command","command":"say done"}]}"#;

    /// Files as people write them, from the emptiest to the strangest.
    fn files() -> Vec<String> {
        let mut all: Vec<String> = [
            "",
            "\n",
            " \r\n\t",
            "{}",
            "{}\n",
            "{ }",
            "{\n}\n",
            "\n\n{\r\n\r\n}\r\n",
            r#"{"model":"opus"}"#,
            r#"{ "model" : "opus" }"#,
            r#"{"hooks":{}}"#,
            r#"{"hooks":{ }}"#,
            r#"{ "hooks" : { } , "z" : [ 1 , 2 ] }"#,
            r#"{"hooks":{"Stop":[]}}"#,
            r#"{"hooks":{"Stop":[ ], "SessionEnd":[]}, "a":{"hooks":[]}}"#,
            r#"{"\u0068ooks":{"St\u006fp":[]}}"#,
            r#"{"text":"a \"quote\", a \\ and é \ud83d\ude00 {[,","n":-1.5e+3,"o":null}"#,
            "{\n  \"model\": \"opus\"\n}\n",
            "{\n  \"model\": \"opus\"\n}",
            "{\n    \"hooks\": {},\n    \"model\": \"opus\"\n}\n",
            "{\n\t\"a\": 1,\n\n\n\t\"b\": {\n\t\t\"c\": []\n\t}\n}\n",
            "{\"a\": 1,\n\"b\": 2}\n",
            "{\n\"a\": 1\n   }   ",
        ]
        .map(String::from)
        .into();
        for event in ["Stop", "UserPromptSubmit", "PreToolUse"] {
            all.push(format!(r#"{{"hooks":{{"{event}":[{THEIRS}]}}}}"#));
            all.push(format!(
                r#"{{"hooks":{{"{event}":[ {THEIRS} , {THEIRS} ] }} }}"#
            ));
            all.push(format!(
                "{{\n  \"hooks\": {{\n    \"{event}\": [\n      {THEIRS}\n    ]\n  }},\n  \"z\": 1\n}}\n"
            ));
        }
        let windows: Vec<_> = all.iter().map(|s| s.replace('\n', "\r\n")).collect();
        all.extend(windows.into_iter().map(|s| s.replace("\r\r", "\r")));
        all
    }

    #[test]
    fn connecting_then_disconnecting_gives_back_every_byte() {
        for file in files() {
            let on = connect(&file, APP).unwrap_or_else(|e| panic!("{e:?} {file:?}"));
            assert_eq!(connected(&on, APP), Ok(true), "{on}");
            assert_eq!(connected(&file, APP), Ok(false));
            assert_eq!((left(&on), left(&file)), (Ok(true), Ok(false)));
            assert_eq!(connect(&on, APP).as_ref(), Ok(&on), "twice adds nothing");
            assert_eq!(disconnect(&on).as_ref(), Ok(&file), "{on}");
            assert_eq!(disconnect(&file).as_ref(), Ok(&file));
            // What was there is still there, in the same order, byte for byte.
            let mut rest = on.bytes();
            assert!(file.bytes().all(|b| rest.any(|c| c == b)), "{on}");
        }
    }
    #[test]
    fn a_new_place_replaces_the_old_one() {
        for file in files() {
            let old = connect(&file, "/Users/me/Downloads/Nox.app/Contents/MacOS/Nox").unwrap();
            assert_eq!(connected(&old, APP), Ok(false));
            assert_eq!(left(&old), Ok(true));
            let new = connect(&old, APP).unwrap();
            assert_eq!(new, connect(&file, APP).unwrap());
            assert!(!new.contains("Downloads"));
        }
    }
    #[test]
    fn the_text_follows_the_file() {
        let group = |app: &str| {
            let command = json::quote(&command(app));
            format!(r#"{{"hooks": [{{"type": "command", "command": {command}, "timeout": 2}}]}}"#)
        };
        let g = group(APP);
        let on = connect("{\n\t\"model\": \"opus\"\n}\n", APP).unwrap();
        let start = format!(
            "{{\n\t\"model\": \"opus\",\n\t\"hooks\": {{\n\t\t\"UserPromptSubmit\": [\n\t\t\t{g}\n\t\t],\n\t\t\"Stop\": ["
        );
        assert!(on.starts_with(&start), "{on}");
        assert!(on.ends_with(&format!("{g}\n\t\t]\n\t}}\n}}\n")), "{on}");
        assert!(!connect(r#"{"a":1}"#, APP).unwrap().contains('\n'));
        let windows = connect("{\r\n  \"a\": 1\r\n}\r\n", APP).unwrap();
        assert_eq!(
            windows.matches('\n').count(),
            windows.matches("\r\n").count()
        );
    }
    #[test]
    fn disconnecting_leaves_what_the_user_changed_since() {
        let on = connect("{\n  \"model\": \"opus\"\n}\n", APP).unwrap();
        // Another tool adds a hook next to ours, and the model changes.
        let theirs = on
            .replacen("\"Stop\": [", &format!("\"Stop\": [\n      {THEIRS},"), 1)
            .replace("opus", "sonnet");
        let off = disconnect(&theirs).unwrap();
        assert_eq!(
            off,
            format!(
                "{{\n  \"model\": \"sonnet\",\n  \"hooks\": {{\n    \"Stop\": [\n      {THEIRS}\n    ]\n  }}\n}}\n"
            )
        );
        // Our hook shares a group, or moved to another event.
        let mine = json::quote(&command(APP));
        let hook = format!(r#"{{"command":{mine},"type":"command"}}"#);
        let other = r#"{"type":"command","command":"say done"}"#;
        for (before, after) in [
            (format!("[{hook},{other}]"), format!("[{other}]")),
            (format!("[{other}, {hook}]"), format!("[{other}]")),
            (
                format!("[{other},{hook},{other}]"),
                format!("[{other},{other}]"),
            ),
        ] {
            let file = |list| format!(r#"{{"hooks":{{"Notification":[{{"hooks":{list}}}]}}}}"#);
            assert_eq!(disconnect(&file(before)), Ok(file(after)));
        }
        // Rewritten by another program: valid, and nothing of ours is left.
        let wide = on.replace("{\"", "{\n \"").replace("}]", "}\n ]");
        let off = disconnect(&wide).unwrap();
        assert_eq!(off, "{\n  \"model\": \"opus\"\n}\n");
        let alone = connect("{}", APP).unwrap().replacen('{', "{\n  ", 1);
        assert_eq!(disconnect(&alone), Ok("{}".into()));
    }
    #[test]
    fn a_missing_event_is_added_again() {
        let on = connect("{}\n", APP).unwrap();
        let less = on.replacen("SessionEnd", "Setup", 1);
        assert_eq!(connected(&less, APP), Ok(false));
        assert_eq!(left(&less), Ok(true));
        assert_eq!(connect(&less, APP), Ok(on));
        // One alone is enough to offer to remove it.
        let hook = format!(r#"{{"type":"command","command":"{}"}}"#, command("/Nox"));
        let one = format!(r#"{{"hooks":{{"Stop":[{{"hooks":[{hook}]}}]}}}}"#);
        assert_eq!((left(&one), connected(&one, "/Nox")), (Ok(true), Ok(false)));
        assert_eq!(left(&disconnect(&one).unwrap()), Ok(false));
    }
    #[test]
    fn anything_doubtful_is_refused() {
        let deep = "[".repeat(100) + &"]".repeat(100);
        for file in [
            "{",
            "{\"a\":1,}",
            "// my settings\n{}",
            "{\"a\":1 /* one */}",
            "\u{feff}{}",
            "{} {}",
            "hooks",
            &deep,
        ] {
            assert_eq!(connect(file, APP), Err(Refusal::Format), "{file}");
            assert_eq!(disconnect(file), Err(Refusal::Format), "{file}");
        }
        for file in [
            "[]",
            "null",
            "\"hooks\"",
            r#"{"hooks":[]}"#,
            r#"{"hooks":null}"#,
            r#"{"hooks":{"Stop":{}}}"#,
            r#"{"hooks":{"Stop":null}}"#,
            r#"{"hooks":{},"hooks":{}}"#,
            r#"{"hooks":{},"h\u006foks":{}}"#,
            r#"{"hooks":{"Stop":[],"\u0053top":[]}}"#,
            r#"{"hooks":{"Setup":[{"hooks":[],"hooks":[]}]}}"#,
        ] {
            assert_eq!(connect(file, APP), Err(Refusal::Shape), "{file}");
            assert_eq!(disconnect(file), Err(Refusal::Shape), "{file}");
        }
        let hook = format!(
            r#"{{"hooks":[{{"command":{}}}]}},"#,
            json::quote(&command(APP))
        );
        let crowd = format!(r#"{{"hooks":{{"Stop":[{}1]}}}}"#, hook.repeat(MANY + 1));
        assert_eq!(connect(&crowd, APP), Err(Refusal::Shape));
    }
    #[test]
    fn a_damaged_file_is_never_made_worse() {
        let on = connect("{\n  \"é\": [1, \"😀\"]\n}\n", APP).unwrap();
        let mut done = 0;
        for i in (0..on.len()).step_by(3) {
            for b in [None, Some(b'"'), Some(b']')] {
                let mut bytes = on.clone().into_bytes();
                match b {
                    None => bytes.truncate(i),
                    Some(b) => bytes[i] = b,
                }
                let Ok(text) = String::from_utf8(bytes) else {
                    continue;
                };
                if let Ok(new) = connect(&text, "/Nox") {
                    assert_eq!(connected(&new, "/Nox"), Ok(true));
                    assert!(json::parse(&disconnect(&new).unwrap()).is_some() || i == 0);
                    done += 1
                }
            }
        }
        assert!(done > 100, "{done}");
    }
    #[test]
    fn the_lines_to_paste_are_complete_and_hold_nothing_else() {
        for app in [APP, "/a b/l'\u{e9}t\u{e9} \"x\"\\y/Nox", "/new\nline/Nox"] {
            let lines = lines(app).unwrap();
            assert_eq!(connected(&lines, app), Ok(true));
            // One key, five events, one hook each: taken away, nothing is left.
            let root = json::parse(&lines).unwrap();
            let keys = |node: &Node| -> Vec<String> {
                node.map().unwrap().iter().map(|e| e.key.clone()).collect()
            };
            assert_eq!(keys(&root), ["hooks"]);
            assert_eq!(keys(root.get("hooks").unwrap()), EVENTS);
            assert_eq!(find(&root).unwrap().len(), EVENTS.len());
            assert_eq!(disconnect(&lines).as_deref(), Ok("{}\n"));
        }
    }
    #[test]
    fn lines_added_by_hand_only_wait_for_the_user() {
        let here = Some(APP);
        let state = |text: Edit<&str>, app| (Link::of(false, text, app), Link::of(true, text, app));
        let lines = lines(APP).unwrap();
        // Pasted among other things, by any editor.
        let mixed = connect(r#"{"model":"opus","hooks":{"Stop":[]}}"#, APP).unwrap();
        for text in [&lines, &mixed, &lines.replace(['\n', ' '], " ")] {
            assert_eq!(state(Ok(text), here), (Link::Ready, Link::On));
        }
        // Not there yet, or only for another copy: listening would be useless.
        for text in ["", "{}\n", r#"{"hooks":{"Stop":[]}}"#] {
            assert_eq!(state(Ok(text), here), (Link::Out, Link::Missing));
        }
        assert_eq!(state(Ok(&lines), Some("/Nox")), (Link::Left, Link::Missing));
        assert_eq!(state(Ok(&lines), None), (Link::Left, Link::Missing));
        // Nox cannot read it, the user can: their word is enough.
        let mine = format!("// mine\n{lines}");
        assert_eq!(state(Ok(&mine), here), (Link::Out, Link::Unsure));
        for why in [Refusal::Format, Refusal::Size, Refusal::Access] {
            assert_eq!(state(Err(why), here), (Link::Out, Link::Unsure));
        }
    }
    #[test]
    fn only_the_exact_command_is_ours() {
        for app in ["/Nox", "/a b/N'o x", "/é/$HOME/`x`", "/a || '/b", "/'"] {
            assert!(ours(&command(app)), "{app}");
        }
        let real = command(APP);
        for other in [
            "",
            "exec >/dev/null 2>&1; test ! -x  --hook claude; exit 0",
            real.strip_suffix("; exit 0").unwrap(),
            real.strip_prefix("exec >/dev/null 2>&1; ").unwrap(),
            &real.replace("claude", "codex"),
            &real.replacen("Nox'", "Other'", 1),
            &format!("{real}; say done"),
            &format!("cd /; {real}"),
            &command("relative/Nox"),
            "exec >/dev/null 2>&1; test ! -x '/a'b' || '/a'b' --hook claude; exit 0",
            "exec >/dev/null 2>&1; test ! -x /a || /a --hook claude; exit 0",
        ] {
            assert!(!ours(other), "{other}");
        }
    }
    #[cfg(unix)]
    #[test]
    fn a_real_shell_finds_the_app_and_never_says_a_word() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};
        let root = std::env::temp_dir().join(format!("nox-hooks-{}", std::process::id()));
        for name in [
            "plain",
            "with space",
            "l'été",
            "'",
            "$HOME `id` $(id)",
            "a\"b\\c",
            "* ? [x] ~ # & ; |",
            "new\nline",
            "-n",
            "日本 😀",
        ] {
            let folder = root.join(name);
            fs::create_dir_all(&folder).unwrap();
            let app = folder.join("Nox");
            let run = |app: &std::path::Path| {
                // The command as Claude Code reads it back from the file.
                let text = connect("", app.to_str().unwrap()).unwrap();
                let root = json::parse(&text).unwrap();
                let command = find(&root).unwrap()[0].command.to_owned();
                Command::new("/bin/sh")
                    .arg("-c")
                    .arg(command)
                    .output()
                    .unwrap()
            };
            let silent = |state: &str| {
                let out = run(&app);
                assert_eq!(out.status.code(), Some(0), "{name}, {state}");
                assert!(out.stdout.is_empty(), "{name}, {state}");
                assert!(out.stderr.is_empty(), "{name}, {state}");
            };
            silent("missing");
            let write = |program: &[u8]| {
                fs::write(&app, program).unwrap();
                fs::set_permissions(&app, fs::Permissions::from_mode(0o700)).unwrap()
            };
            let script = b"#!/bin/sh\nprintf '%s|' \"$0\" \"$@\" > \"$0.said\"\n\
                echo out; echo error >&2; exit 2\n";
            write(script);
            fs::set_permissions(&app, fs::Permissions::from_mode(0o600)).unwrap();
            silent("without the right to run");
            assert!(!folder.join("Nox.said").exists(), "{name}");
            write(script);
            silent("noisy failure");
            let said = format!("{}|--hook|claude|", app.display());
            let heard = fs::read_to_string(folder.join("Nox.said"));
            assert_eq!(heard.unwrap(), said);
            // Damaged, cut short, or stopped by the system.
            for program in [
                &b"\x00\xff\x07 not a program"[..],
                b"\x7fELF\x02\x01\x01",
                b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01",
                b"#!/nowhere/sh\n",
                b"#!/bin/sh\nkill -9 $$\n",
                b"#!/bin/sh\nkill -6 $$\n",
            ] {
                write(program);
                silent("cannot run")
            }
        }
        fs::remove_dir_all(root).unwrap();
    }
}
