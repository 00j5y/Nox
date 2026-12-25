//! The few lines that an assistant needs in its file to call Nox, added to and
//! removed from the text of the user. Every other byte stays as it was.
use crate::assistant::Assistant;
use crate::json::{self, Entry, Node, Value};
use std::ops::Range;
use std::slice;

/// Why a settings file is left alone. Never holds a word of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// Not strict JSON.
    Format,
    /// Valid, but the hooks are not where or what they should be.
    Shape,
    /// The entry with the name of Nox is not from Nox, or not all of it.
    Taken,
    /// The user turned the entry of Nox off in the file.
    Off,
    Size,
    /// Missing rights, another owner, or not an ordinary file.
    Access,
    /// Nothing changes before the file is safe elsewhere.
    Copy,
    /// The assistant never ran here: its folder is not for Nox to make.
    Folder,
    /// Somebody else wrote it at the same time.
    Changed,
}
impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Format => "This file is not strict JSON. Nox left it as it was.",
            Refusal::Shape => "The hooks of this file have another form. Nox left it as it was.",
            Refusal::Taken => {
                "This file has another \"nox\" entry. Nox left it as it was: rename or remove \
                 that entry, then connect."
            }
            Refusal::Off => {
                "The \"nox\" entry of this file is turned off. Nox left it as it was: remove \
                 \"enabled\": false, then connect."
            }
            Refusal::Size => "This file is too large. Nox left it as it was.",
            Refusal::Access => "Nox cannot change this file. Nothing was written.",
            Refusal::Copy => "Nox could not keep a copy of this file. Nothing was written.",
            Refusal::Folder => "This file has no folder yet. Open the app once, then connect.",
            Refusal::Changed => "This file changed just now. Nothing was written, try again.",
        }
    }
}
type Edit<T> = Result<T, Refusal>;

const MIDDLE: &str = " || ";
/// More than this in one file never came from Nox.
const MANY: usize = 100;

/// What the assistant runs. Always a success with nothing to say, even once Nox
/// has moved away or cannot start.
pub fn command(who: Assistant, app: &str) -> String {
    let [head, end] = who.facts().command;
    let app = shell(app);
    format!("{head}{app}{MIDDLE}{app}{end}")
}
/// One word for `sh`, whatever it holds.
fn shell(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}
/// Only the exact form above, for any place Nox has been in.
fn ours(who: Assistant, command: &str) -> bool {
    let [head, end] = who.facts().command;
    let app = || {
        let pair = command.strip_prefix(head)?.strip_suffix(end)?;
        let app = pair.get(..pair.len().checked_sub(MIDDLE.len())? / 2)?;
        let bare = app.strip_prefix('\'')?.strip_suffix('\'')?;
        Some(bare.replace(r"'\''", "'"))
    };
    app().is_some_and(|app| app.starts_with('/') && self::command(who, &app) == command)
}

/// Adds one hook to each event. Nothing changes when they are already there.
pub fn connect(who: Assistant, source: &str, app: &str) -> Edit<String> {
    let command = command(who, app);
    let source = if blank(source) {
        source.to_owned()
    } else {
        if complete(who, source, &command)? {
            return Ok(source.into());
        }
        if who.facts().named && taken(who, source)? {
            return Err(Refusal::Taken);
        }
        // From another place, or only some of them.
        if who.facts().placed {
            mend(who, source, &command)?
        } else {
            disconnect(who, source)?
        }
    };
    let text = add(who, &source, &command)?;
    // Never write what could not be read back.
    if complete(who, &text, &command)? {
        Ok(text)
    } else {
        Err(Refusal::Shape)
    }
}
/// Whether the entry that Nox would use is there without any hook of Nox.
fn taken(who: Assistant, source: &str) -> Edit<bool> {
    let root = json::parse(source).ok_or(Refusal::Format)?;
    Ok(events(who, &root)?.is_some() && find(who, &root)?.is_empty())
}
/// Gives this command to every hook of Nox, each where it already is.
fn mend(who: Assistant, source: &str, command: &str) -> Edit<String> {
    let root = json::parse(source).ok_or(Refusal::Format)?;
    let found = find(who, &root)?;
    if found.len() > MANY {
        return Err(Refusal::Shape);
    }
    let mut text = source.to_owned();
    let mut places: Vec<_> = found.iter().map(|place| place.words.clone()).collect();
    places.sort_by_key(|range| range.start);
    for range in places.into_iter().rev() {
        text.replace_range(range, &json::quote(command))
    }
    Ok(text)
}
/// Removes every hook of Nox, wherever the user moved it.
pub fn disconnect(who: Assistant, source: &str) -> Edit<String> {
    if blank(source) {
        return Ok(source.into());
    }
    let root = json::parse(source).ok_or(Refusal::Format)?;
    let Some(first) = find(who, &root)?
        .first()
        .map(|place| place.command.to_owned())
    else {
        return Ok(source.into());
    };
    // Nothing but what Nox writes in an empty file: empty again.
    let rest = cut(source, root.start..root.end);
    if add(who, &rest, &first).is_ok_and(|text| text == source) {
        return Ok(rest);
    }
    let mut text = source.to_owned();
    for _ in 0..MANY {
        let root = json::parse(&text).ok_or(Refusal::Format)?;
        let Some(range) = find(who, &root)?
            .first()
            .map(|place| place.range(who, &text, &root))
        else {
            return Ok(text);
        };
        text = cut(&text, range);
    }
    Err(Refusal::Shape)
}
/// Whether each event calls the copy of Nox found at this path.
pub fn connected(who: Assistant, source: &str, app: &str) -> Edit<bool> {
    if blank(source) {
        return Ok(false);
    }
    complete(who, source, &command(who, app))
}

/// Whether a hook of Nox is left, even from another place or without the others.
pub fn left(who: Assistant, source: &str) -> Edit<bool> {
    if blank(source) {
        return Ok(false);
    }
    let root = json::parse(source).ok_or(Refusal::Format)?;
    Ok(!find(who, &root)?.is_empty())
}

/// The hooks of this copy of Nox alone, as a whole settings file, to be added
/// by hand where Nox does not write.
pub fn lines(who: Assistant, app: &str) -> Edit<String> {
    connect(who, "{}\n", app)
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
    /// Nox listens, but the user turned its entry off in the file.
    Paused,
    /// Nox listens to a file it cannot read. The lines may be there.
    Unsure,
    /// The file calls this copy, which does not listen.
    Ready,
    /// The same with only some hooks, or those of another place.
    Left,
}
impl Link {
    /// From the choice, the text of the file and where Nox is, if it can stay.
    pub fn of(who: Assistant, on: bool, text: Edit<&str>, app: Option<&str>) -> Self {
        let ready = text.and_then(|t| app.map_or(Ok(false), |app| connected(who, t, app)));
        match (on, ready) {
            (true, Ok(true)) => Link::On,
            (true, Ok(false)) => Link::Missing,
            (true, Err(Refusal::Off)) => Link::Paused,
            (true, Err(_)) => Link::Unsure,
            (false, Ok(true)) => Link::Ready,
            (false, _) if text.and_then(|t| left(who, t)) == Ok(true) => Link::Left,
            (false, _) => Link::Out,
        }
    }
    pub fn text(self, who: Assistant) -> &'static str {
        match self {
            Link::Out => "Shows its icon while it works",
            Link::On => who.facts().added,
            // Removing them first would lose the place of each approval.
            Link::Missing if who.facts().placed => "Its hooks are not all there. Connect again.",
            Link::Missing => "Its hooks are missing. Disconnect, then connect.",
            Link::Paused => "Its \"nox\" entry is turned off in the file",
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
fn complete(who: Assistant, source: &str, command: &str) -> Edit<bool> {
    let root = json::parse(source).ok_or(Refusal::Format)?;
    let found = find(who, &root)?;
    if who.facts().named
        && let Some(place) = found.first()
        && !enabled(place.hooks)?
    {
        return Err(Refusal::Off);
    }
    let events = who.facts().events;
    // Twice in one event is harmless: the app only counts a turn once.
    let count = who.facts().placed || found.len() == events.len();
    Ok(count
        && found.iter().all(|place| place.command == command)
        && events.iter().all(|event| {
            let mut all = found.iter();
            all.any(|place| place.event.key == *event && place.command == command)
        }))
}
/// Whether the assistant runs the hooks of this entry. Only the user decides.
fn enabled(entry: &Entry) -> Edit<bool> {
    let only = only(entry.node.map().unwrap_or_default(), "enabled");
    match only.map_err(|_| Refusal::Taken)?.map(|e| &e.node.value) {
        None => Ok(true),
        Some(Value::Bool(on)) => Ok(*on),
        Some(_) => Err(Refusal::Taken),
    }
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
fn events(who: Assistant, root: &Node) -> Edit<Option<(&Entry, &[Entry])>> {
    let facts = who.facts();
    let root = root.map().ok_or(Refusal::Shape)?;
    let read = || {
        let Some(entry) = only(root, facts.root)? else {
            return Ok(None);
        };
        let events = entry.node.map().ok_or(Refusal::Shape)?;
        for name in facts.events {
            if only(events, name)?.is_some_and(|e| e.node.list().is_none()) {
                return Err(Refusal::Shape);
            }
        }
        Ok(Some((entry, events)))
    };
    read().map_err(|why| if facts.named { Refusal::Taken } else { why })
}

/// One hook of Nox and everything around it.
struct Place<'a> {
    hooks: &'a Entry,
    event: &'a Entry,
    /// The hook itself, and the list of the event, where there are no groups.
    group: &'a Node,
    list: &'a Node,
    hook: &'a Node,
    command: &'a str,
    /// Where the command is, quotes included.
    words: Range<usize>,
}
/// Skips what has another shape: it is not from Nox and stays untouched.
fn find(who: Assistant, root: &Node) -> Edit<Vec<Place<'_>>> {
    let mut found = Vec::new();
    let Some((hooks, events)) = events(who, root)? else {
        return Ok(found);
    };
    for event in events {
        for group in event.node.list().unwrap_or_default() {
            let (list, hooks_here) = if who.facts().named {
                (&event.node, slice::from_ref(group))
            } else {
                let map = group.map().unwrap_or_default();
                let Some(Entry { node: list, .. }) = only(map, "hooks")? else {
                    continue;
                };
                (list, list.list().unwrap_or_default())
            };
            for hook in hooks_here {
                let Some(node) = hook.get("command") else {
                    continue;
                };
                let Some(command) = node.text().filter(|c| ours(who, c)) else {
                    continue;
                };
                found.push(Place {
                    hooks,
                    event,
                    group,
                    list,
                    hook,
                    command,
                    words: node.start..node.end,
                })
            }
        }
    }
    Ok(found)
}
impl Place<'_> {
    /// The bytes to remove, with each container that was made for this hook.
    /// Those start with a space or a new line. One that already existed was
    /// empty, and got its first value right after the bracket. An entry of Nox
    /// never was: it goes with all that is left empty in it.
    fn range(&self, who: Assistant, source: &str, root: &Node) -> Range<usize> {
        let named = who.facts().named;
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
        // Without groups, the first two steps are the same one.
        for (depth, (all, start)) in steps.into_iter().enumerate().skip(named.into()) {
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
            if depth > 0 && (depth == 3 || !named) && !space(bytes[own.start - 1]) {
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

fn add(who: Assistant, source: &str, command: &str) -> Edit<String> {
    let mut text = source.to_owned();
    let root = json::parse(source);
    let found = root.as_ref().map_or(Ok(Vec::new()), |r| find(who, r))?;
    for event in who.facts().events {
        if found.iter().any(|place| place.event.key == *event) {
            continue;
        }
        text = insert(who, &text, event, command)?
    }
    Ok(text)
}
/// Adds one group, or one hook without it, to one event, always the last one, in the largest container that exists.
fn insert(who: Assistant, source: &str, event: &str, command: &str) -> Edit<String> {
    let facts = who.facts();
    let mut group = format!(
        r#"{{"type": "command", "command": {}, "timeout": 2}}"#,
        json::quote(command)
    );
    if !facts.named {
        group = format!(r#"{{"hooks": [{group}]}}"#)
    }
    let root = (!blank(source)).then(|| json::parse(source).ok_or(Refusal::Format));
    let root = root.transpose()?;
    let style = Style::of(source, root.as_ref());
    let list = |margin: &str| format!(r#""{event}": {}"#, style.wrap('[', margin, &group, ']'));
    let hooks = |margin: &str| {
        let inner = format!("{margin}{}", style.indent);
        let events = style.wrap('{', margin, &list(&inner), '}');
        format!(r#""{}": {events}"#, facts.root)
    };
    let Some(root) = root else {
        let text = style.wrap('{', "", &hooks(&style.indent), '}');
        return Ok(text + source);
    };
    // The container, its last value, its depth and what goes in.
    type Text<'a> = &'a dyn Fn(&str) -> String;
    let last = |map: &[Entry]| map.last().map(|e| (e.start, e.node.end));
    let (at, last, depth, text): (_, _, _, Text) = match events(who, &root)? {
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

    /// Those that share the entry "hooks" with everybody, in groups.
    const GROUPED: [Assistant; 2] = [Assistant::Claude, Assistant::Codex];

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
        for who in Assistant::ALL {
            for file in files() {
                let on = connect(who, &file, APP).unwrap_or_else(|e| panic!("{e:?} {file:?}"));
                assert_eq!(connected(who, &on, APP), Ok(true), "{on}");
                assert_eq!(connected(who, &file, APP), Ok(false));
                assert_eq!((left(who, &on), left(who, &file)), (Ok(true), Ok(false)));
                assert_eq!(
                    connect(who, &on, APP).as_ref(),
                    Ok(&on),
                    "twice adds nothing"
                );
                assert_eq!(disconnect(who, &on).as_ref(), Ok(&file), "{on}");
                assert_eq!(disconnect(who, &file).as_ref(), Ok(&file));
                // What was there is still there, in the same order, byte for byte.
                let mut rest = on.bytes();
                assert!(file.bytes().all(|b| rest.any(|c| c == b)), "{on}");
            }
        }
    }
    #[test]
    fn a_new_place_replaces_the_old_one() {
        for who in Assistant::ALL {
            for file in files() {
                let old =
                    connect(who, &file, "/Users/me/Downloads/Nox.app/Contents/MacOS/Nox").unwrap();
                assert_eq!(connected(who, &old, APP), Ok(false));
                assert_eq!(left(who, &old), Ok(true));
                let new = connect(who, &old, APP).unwrap();
                assert_eq!(new, connect(who, &file, APP).unwrap());
                assert!(!new.contains("Downloads"));
            }
        }
    }
    #[test]
    fn the_text_follows_the_file() {
        for who in GROUPED {
            let group = |app: &str| {
                let command = json::quote(&command(who, app));
                format!(
                    r#"{{"hooks": [{{"type": "command", "command": {command}, "timeout": 2}}]}}"#
                )
            };
            let g = group(APP);
            let on = connect(who, "{\n\t\"model\": \"opus\"\n}\n", APP).unwrap();
            let start = format!(
                "{{\n\t\"model\": \"opus\",\n\t\"hooks\": {{\n\t\t\"UserPromptSubmit\": [\n\t\t\t{g}\n\t\t],\n\t\t\"Stop\": ["
            );
            assert!(on.starts_with(&start), "{on}");
            assert!(on.ends_with(&format!("{g}\n\t\t]\n\t}}\n}}\n")), "{on}");
            assert!(!connect(who, r#"{"a":1}"#, APP).unwrap().contains('\n'));
            let windows = connect(who, "{\r\n  \"a\": 1\r\n}\r\n", APP).unwrap();
            assert_eq!(
                windows.matches('\n').count(),
                windows.matches("\r\n").count()
            );
        }
    }
    #[test]
    fn disconnecting_leaves_what_the_user_changed_since() {
        for who in GROUPED {
            let on = connect(who, "{\n  \"model\": \"opus\"\n}\n", APP).unwrap();
            // Another tool adds a hook next to ours, and the model changes.
            let theirs = on
                .replacen("\"Stop\": [", &format!("\"Stop\": [\n      {THEIRS},"), 1)
                .replace("opus", "sonnet");
            let off = disconnect(who, &theirs).unwrap();
            assert_eq!(
                off,
                format!(
                    "{{\n  \"model\": \"sonnet\",\n  \"hooks\": {{\n    \"Stop\": [\n      {THEIRS}\n    ]\n  }}\n}}\n"
                )
            );
            // Our hook shares a group, or moved to another event.
            let mine = json::quote(&command(who, APP));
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
                assert_eq!(disconnect(who, &file(before)), Ok(file(after)));
            }
            // Rewritten by another program: valid, and nothing of ours is left.
            let wide = on.replace("{\"", "{\n \"").replace("}]", "}\n ]");
            let off = disconnect(who, &wide).unwrap();
            assert_eq!(off, "{\n  \"model\": \"opus\"\n}\n");
            let alone = connect(who, "{}", APP).unwrap().replacen('{', "{\n  ", 1);
            assert_eq!(disconnect(who, &alone), Ok("{}".into()));
        }
    }
    #[test]
    fn a_missing_event_is_added_again() {
        for who in GROUPED {
            let on = connect(who, "{}\n", APP).unwrap();
            let less = on.replacen("SessionEnd", "Setup", 1);
            assert_eq!(connected(who, &less, APP), Ok(false));
            assert_eq!(left(who, &less), Ok(true));
            let again = connect(who, &less, APP).unwrap();
            if who == Assistant::Claude {
                assert_eq!(again, on);
            } else {
                // Added, and nothing moved, not even the hook of a useless event.
                assert!(again.contains("Setup") && again.contains("SessionEnd"));
                assert_eq!(connected(who, &again, APP), Ok(true));
                assert_eq!(left(who, &disconnect(who, &again).unwrap()), Ok(false));
            }
            // One alone is enough to offer to remove it.
            let hook = format!(
                r#"{{"type":"command","command":"{}"}}"#,
                command(who, "/Nox")
            );
            let one = format!(r#"{{"hooks":{{"Stop":[{{"hooks":[{hook}]}}]}}}}"#);
            assert_eq!(
                (left(who, &one), connected(who, &one, "/Nox")),
                (Ok(true), Ok(false))
            );
            assert_eq!(left(who, &disconnect(who, &one).unwrap()), Ok(false));
        }
    }
    #[test]
    fn anything_doubtful_is_refused() {
        for who in GROUPED {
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
                assert_eq!(connect(who, file, APP), Err(Refusal::Format), "{file}");
                assert_eq!(disconnect(who, file), Err(Refusal::Format), "{file}");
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
                assert_eq!(connect(who, file, APP), Err(Refusal::Shape), "{file}");
                assert_eq!(disconnect(who, file), Err(Refusal::Shape), "{file}");
            }
            let hook = format!(
                r#"{{"hooks":[{{"command":{}}}]}},"#,
                json::quote(&command(who, APP))
            );
            let crowd = format!(r#"{{"hooks":{{"Stop":[{}1]}}}}"#, hook.repeat(MANY + 1));
            assert_eq!(connect(who, &crowd, APP), Err(Refusal::Shape));
        }
    }
    #[test]
    fn a_damaged_file_is_never_made_worse() {
        for who in Assistant::ALL {
            let on = connect(who, "{\n  \"é\": [1, \"😀\"]\n}\n", APP).unwrap();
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
                    if let Ok(new) = connect(who, &text, "/Nox") {
                        assert_eq!(connected(who, &new, "/Nox"), Ok(true));
                        assert!(json::parse(&disconnect(who, &new).unwrap()).is_some() || i == 0);
                        done += 1
                    }
                }
            }
            assert!(done > 100, "{done}");
        }
    }
    #[test]
    fn the_lines_to_paste_are_complete_and_hold_nothing_else() {
        for who in Assistant::ALL {
            for app in [APP, "/a b/l'\u{e9}t\u{e9} \"x\"\\y/Nox", "/new\nline/Nox"] {
                let lines = lines(who, app).unwrap();
                assert_eq!(connected(who, &lines, app), Ok(true));
                // One key, its events, one hook each: taken away, nothing is left.
                let root = json::parse(&lines).unwrap();
                let keys = |node: &Node| -> Vec<String> {
                    node.map().unwrap().iter().map(|e| e.key.clone()).collect()
                };
                assert_eq!(keys(&root), [who.facts().root]);
                assert_eq!(
                    keys(root.get(who.facts().root).unwrap()),
                    who.facts().events
                );
                assert_eq!(find(who, &root).unwrap().len(), who.facts().events.len());
                assert_eq!(disconnect(who, &lines).as_deref(), Ok("{}\n"));
            }
        }
    }
    #[test]
    fn lines_added_by_hand_only_wait_for_the_user() {
        for who in Assistant::ALL {
            let here = Some(APP);
            let state = |text: Edit<&str>, app| {
                (
                    Link::of(who, false, text, app),
                    Link::of(who, true, text, app),
                )
            };
            let lines = lines(who, APP).unwrap();
            // Pasted among other things, by any editor.
            let mixed = connect(who, r#"{"model":"opus","hooks":{"Stop":[]}}"#, APP).unwrap();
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
    }
    #[test]
    fn only_the_exact_command_is_ours() {
        for who in Assistant::ALL {
            for app in ["/Nox", "/a b/N'o x", "/é/$HOME/`x`", "/a || '/b", "/'"] {
                assert!(ours(who, &command(who, app)), "{app}");
            }
        }
        let who = Assistant::Claude;
        let real = command(who, APP);
        for other in [
            "",
            "exec >/dev/null 2>&1; test ! -x  --hook claude; exit 0",
            real.strip_suffix("; exit 0").unwrap(),
            real.strip_prefix("exec >/dev/null 2>&1; ").unwrap(),
            &real.replace("claude", "codex"),
            &real.replacen("Nox'", "Other'", 1),
            &format!("{real}; say done"),
            &format!("cd /; {real}"),
            &command(who, "relative/Nox"),
            "exec >/dev/null 2>&1; test ! -x '/a'b' || '/a'b' --hook claude; exit 0",
            "exec >/dev/null 2>&1; test ! -x /a || /a --hook claude; exit 0",
        ] {
            assert!(!ours(who, other), "{other}");
        }
        let who = Assistant::Codex;
        let real = command(who, APP);
        for other in [
            real.strip_suffix("; exit 0").unwrap(),
            real.strip_suffix(" >/dev/null 2>&1; exit 0").unwrap(),
            &real.replace("codex", "claude"),
            &format!("exec >/dev/null 2>&1; {real}"),
            &format!("{real}; say done"),
            &command(who, "relative/Nox"),
        ] {
            assert!(!ours(who, other), "{other}");
        }
        let who = Assistant::Antigravity;
        let real = command(who, APP);
        for other in [
            real.strip_suffix("; exit 0").unwrap(),
            real.strip_prefix("printf '{}'; ").unwrap(),
            &real.replacen("{}", "{ }", 1),
            &real.replace("antigravity", "claude"),
            &format!("{real}; say done"),
            &command(who, "relative/Nox"),
        ] {
            assert!(!ours(who, other), "{other}");
        }
    }
    /// What Nox 0.2.0 wrote for its users, byte for byte: still connected, with
    /// nothing to write again, and still removed.
    #[test]
    fn the_hooks_of_the_first_version_are_still_ours() {
        let who = Assistant::Claude;
        let hook = r#"{"hooks": [{"type": "command", "command": "exec >/dev/null 2>&1; test ! -x '/Applications/Nox.app/Contents/MacOS/Nox' || '/Applications/Nox.app/Contents/MacOS/Nox' --hook claude; exit 0", "timeout": 2}]}"#;
        let list = |event| format!("    \"{event}\": [\n      {hook}\n    ]");
        let events = [
            "UserPromptSubmit",
            "Stop",
            "StopFailure",
            "Interrupt",
            "SessionEnd",
        ];
        let events = events.map(list).join(",\n");
        let before = "{\n  \"model\": \"opus\"\n}\n";
        let file = format!("{{\n  \"model\": \"opus\",\n  \"hooks\": {{\n{events}\n  }}\n}}\n");
        assert_eq!(connect(who, before, APP).as_ref(), Ok(&file));
        assert_eq!(connect(who, &file, APP).as_ref(), Ok(&file));
        assert_eq!(Link::of(who, true, Ok(&file), Some(APP)), Link::On);
        assert_eq!(disconnect(who, &file).as_deref(), Ok(before));
    }
    #[test]
    fn an_assistant_only_knows_its_own_hooks() {
        let all = Assistant::ALL;
        let pairs = all.into_iter().flat_map(|a| all.map(|b| (a, b)));
        for (who, other) in pairs.filter(|(a, b)| a != b) {
            let theirs = connect(other, "{\n  \"a\": 1\n}\n", APP).unwrap();
            assert_eq!(left(who, &theirs), Ok(false));
            assert_eq!(connected(who, &theirs, APP), Ok(false));
            assert_eq!(disconnect(who, &theirs).as_ref(), Ok(&theirs));
            let both = connect(who, &theirs, APP).unwrap();
            assert_eq!(connected(other, &both, APP), Ok(true));
            assert_eq!(disconnect(who, &both).as_ref(), Ok(&theirs));
        }
    }
    /// Codex remembers an approval by the place of the group in its event.
    #[test]
    fn the_groups_of_others_keep_their_place() {
        let who = Assistant::Codex;
        let other = r#"{"hooks":[{"type":"command","command":"say 2"}]}"#;
        let list = format!("[{THEIRS}, {other}]");
        let file = format!(r#"{{"hooks":{{"Stop":{list},"Interrupt":{list}}}}}"#);
        let groups = |text: &str, event: &str| -> Vec<String> {
            let root = json::parse(text).unwrap();
            let list = root.get("hooks").unwrap().get(event).unwrap();
            let all = list.list().unwrap().iter();
            all.map(|g| text[g.start..g.end].to_owned()).collect()
        };
        // The second time from another place.
        let mut text = file.clone();
        for app in ["/Nox", APP] {
            text = connect(who, &text, app).unwrap();
            for event in ["Stop", "Interrupt"] {
                let all = groups(&text, event);
                assert_eq!(all[..2], [THEIRS, other]);
                assert!(all.len() == 3 && all[2].contains(app), "{text}");
            }
        }
        assert_eq!(disconnect(who, &text), Ok(file));
        // Another tool comes after Nox, which then moves and has lost an event.
        // The user also has one hook of Nox in a group of theirs, and twice.
        let hook = |app: &str| {
            let command = json::quote(&command(who, app));
            format!(r#"{{"type":"command","command":{command},"timeout":2}}"#)
        };
        let say = r#"{"type":"command","command":"say 3"}"#;
        let file = |app: &str| {
            let ours = hook(app);
            format!(
                r#"{{"description":"mine","hooks":{{"Stop":[{THEIRS},{{"hooks":[{ours}]}},{other},{{"hooks":[{ours},{say}]}}],"UserPromptSubmit":[{{"hooks":[{ours}]}},{other}],"Interrupt":[{other}]}}}}"#
            )
        };
        let new = connect(who, &file("/Old/Nox"), APP).unwrap();
        assert_eq!(connected(who, &new, APP), Ok(true));
        assert!(!new.contains("/Old/"));
        for event in ["Stop", "UserPromptSubmit"] {
            let same = file(APP);
            assert_eq!(groups(&new, event), groups(&same, event));
        }
        let all = groups(&new, "Interrupt");
        assert!(all.len() == 2 && all[0] == other, "{new}");
        assert_eq!(groups(&new, "SessionEnd").len(), 1);
        assert_eq!(connect(who, &new, APP).as_ref(), Ok(&new));
        let off = disconnect(who, &new).unwrap();
        assert_eq!(left(who, &off), Ok(false));
        assert_eq!(groups(&off, "Interrupt"), [other]);
        assert_eq!(off.matches("say").count(), new.matches("say").count());
    }
    /// One hook of Nox for Antigravity, as it is written in the file.
    fn direct(app: &str) -> String {
        let command = json::quote(&command(Assistant::Antigravity, app));
        format!(r#"{{"type": "command", "command": {command}, "timeout": 2}}"#)
    }
    /// The form of the official page: a name, its events, then the hooks.
    #[test]
    fn antigravity_gets_one_entry_beside_the_others() {
        let who = Assistant::Antigravity;
        let h = direct(APP);
        let entry = format!(
            "  \"nox\": {{\n    \"PreInvocation\": [\n      {h}\n    ],\n    \"Stop\": [\n      {h}\n    ]\n  }}\n}}\n"
        );
        assert_eq!(connect(who, "\n", APP), Ok(format!("{{\n{entry}")));
        for theirs in [
            r#""lint": {"Stop": [{"type": "command", "command": "nox lint"}]}"#,
            r#""lint": {"enabled": false, "PreToolUse": [{"matcher": "*", "hooks": []}]}"#,
            r#""Nox": {"Stop": []}"#,
            r#""nox-mine": {"PreInvocation": [], "Stop": [ ]}"#,
            r#""hooks": {"nox": {"Stop": 1}}"#,
            r#""hooks": [1, {}], "note": "nox""#,
        ] {
            let file = format!("{{\n  {theirs}\n}}\n");
            let on = connect(who, &file, APP).unwrap();
            assert_eq!(on, format!("{{\n  {theirs},\n{entry}"));
            assert_eq!(connected(who, &on, APP), Ok(true));
            assert_eq!(disconnect(who, &on), Ok(file));
            // On one line, and with the end of a line of Windows.
            for file in [
                format!("{{{theirs}}}"),
                format!("{{\r\n\t{theirs}\r\n}}\r\n"),
            ] {
                let on = connect(who, &file, APP).unwrap();
                assert_eq!(connected(who, &on, APP), Ok(true));
                assert_eq!(disconnect(who, &on), Ok(file));
            }
        }
    }
    #[test]
    fn an_entry_from_someone_else_is_never_replaced_nor_removed() {
        let who = Assistant::Antigravity;
        // Readable, but without a hook of Nox: nothing to remove either.
        let near = direct(APP).replace("exit 0", "exit 1");
        let others = [
            "{}".into(),
            r#"{"Stop": []}"#.into(),
            r#"{"PreInvocation": [], "Stop": []}"#.into(),
            r#"{"enabled": false}"#.into(),
            r#"{"enabled": "maybe", "Stop": []}"#.into(),
            r#"{"Stop": [{"type": "command", "command": "nox -s tests"}]}"#.into(),
            r#"{"PostToolUse": [{"matcher": "*", "hooks": [{"command": "nox"}]}]}"#.into(),
            format!(r#"{{"PreInvocation": [{near}], "Stop": [{near}]}}"#),
        ];
        for entry in &others {
            for name in ["nox", r"n\u006fx"] {
                let file = format!("{{\"a\": 1, \"{name}\": {entry}}}\n");
                assert_eq!(connect(who, &file, APP), Err(Refusal::Taken), "{file}");
                assert_eq!(disconnect(who, &file).as_ref(), Ok(&file));
                assert_eq!(left(who, &file), Ok(false));
                let state = |on| Link::of(who, on, Ok(&file), Some(APP));
                assert_eq!((state(false), state(true)), (Link::Out, Link::Missing));
            }
        }
        // Not a form that Nox can read, even with its hooks somewhere in it.
        let h = direct(APP);
        for file in [
            r#"{"nox": null}"#.into(),
            r#"{"nox": []}"#.into(),
            r#"{"nox": "Stop"}"#.into(),
            r#"{"nox": {"Stop": {}}}"#.into(),
            r#"{"nox": {"PreInvocation": null}}"#.into(),
            r#"{"nox": {"Stop": [], "St\u006fp": []}}"#.into(),
            r#"{"nox": {}, "nox": {}}"#.into(),
            format!(r#"{{"nox": {{"Stop": [{h}]}}, "n\u006fx": {{}}}}"#),
            format!(r#"{{"nox": {{"PreInvocation": [{h}], "Stop": {h}}}}}"#),
        ] {
            let file: String = file;
            assert_eq!(connect(who, &file, APP), Err(Refusal::Taken), "{file}");
            assert_eq!(disconnect(who, &file), Err(Refusal::Taken), "{file}");
        }
        for file in ["[]", "null", "\"nox\"", "3"] {
            assert_eq!(connect(who, file, APP), Err(Refusal::Shape), "{file}");
        }
        for file in ["{", "{} {}", "// mine\n{}", "{\"nox\": {},}", "\u{feff}{}"] {
            assert_eq!(connect(who, file, APP), Err(Refusal::Format), "{file}");
            assert_eq!(disconnect(who, file), Err(Refusal::Format), "{file}");
        }
        let crowd = format!(
            r#"{{"nox": {{"Stop": [{}1]}}}}"#,
            format!("{h},").repeat(MANY + 1)
        );
        assert_eq!(connect(who, &crowd, "/Nox"), Err(Refusal::Shape));
        assert_eq!(disconnect(who, &crowd), Err(Refusal::Shape));
    }
    #[test]
    fn what_the_user_added_to_the_entry_stays() {
        let who = Assistant::Antigravity;
        let say = r#"{"type":"command","command":"say done"}"#;
        let file = |h: &str| {
            [
                format!(
                    "{{\n  \"nox\": {{\n    \"enabled\": true,\n    \"PreInvocation\": [ {h} , {say} ],\n    \"Stop\": [\n      {say},\n      {h}\n    ]\n  }}\n}}\n"
                ),
                format!(
                    r#"{{"nox":{{"PostToolUse":[{say}],"PreInvocation":[{h}],"Stop":[{h}]}}}}"#
                ),
                format!(
                    r#"{{"nox": {{"Stop": [{h}, {say}, {h}], "PreInvocation": [{h}], "note": []}}, "z": 1}}"#
                ),
            ]
        };
        let rest = [
            format!(
                "{{\n  \"nox\": {{\n    \"enabled\": true,\n    \"PreInvocation\": [ {say} ],\n    \"Stop\": [\n      {say}\n    ]\n  }}\n}}\n"
            ),
            format!(r#"{{"nox":{{"PostToolUse":[{say}]}}}}"#),
            format!(r#"{{"nox": {{"Stop": [{say}], "note": []}}, "z": 1}}"#),
        ];
        for ((on, old), rest) in file(&direct(APP))
            .iter()
            .zip(file(&direct("/Old/Nox")))
            .zip(rest)
        {
            assert_eq!(connected(who, on, APP), Ok(true), "{on}");
            assert_eq!(connect(who, on, APP).as_ref(), Ok(on), "nothing to write");
            assert_eq!(disconnect(who, on).as_ref(), Ok(&rest));
            // Nox moved: each hook is corrected where it is, and nothing else.
            assert_eq!(connected(who, &old, APP), Ok(false));
            assert_eq!(left(who, &old), Ok(true));
            assert_eq!(connect(who, &old, APP).as_ref(), Ok(on));
            assert_eq!(disconnect(who, &old).as_ref(), Ok(&rest));
            // What stays is from the user alone now.
            assert_eq!(connect(who, &rest, APP), Err(Refusal::Taken));
        }
        // One event was lost: it comes back last, beside what the user has.
        let h = direct(APP);
        for (stop, full) in [
            ("".into(), format!(r#", "Stop": [ {h}]"#)),
            (r#", "Stop": []"#.into(), format!(r#", "Stop": [{h}]"#)),
            (
                format!(r#", "Stop": [{say}]"#),
                format!(r#", "Stop": [{say}, {h}]"#),
            ),
        ] {
            let stop: String = stop;
            let less = format!(r#"{{"nox": {{"PreInvocation": [{h}]{stop}}}}}"#);
            assert_eq!(connected(who, &less, APP), Ok(false));
            let full = format!(r#"{{"nox": {{"PreInvocation": [{h}]{full}}}}}"#);
            assert_eq!(connect(who, &less, APP), Ok(full));
        }
    }
    /// The entry never comes from the user when a hook of Nox is all it holds.
    #[test]
    fn an_entry_laid_out_by_another_program_leaves_nothing_behind() {
        let who = Assistant::Antigravity;
        let h = direct(APP);
        for (file, rest) in [
            (
                format!(r#"{{"nox":{{"PreInvocation":[{h}],"Stop":[{h}]}}}}"#),
                "{}",
            ),
            (
                format!(r#"{{"a":1,"nox":{{"PreInvocation":[{h}],"Stop":[{h}]}}}}"#),
                r#"{"a":1}"#,
            ),
            (
                format!(r#"{{"nox":{{"Stop":[{h},{h}]}},"a":1}}"#),
                r#"{"a":1}"#,
            ),
            (
                format!(
                    "{{\n    \"nox\": {{\n        \"Stop\": [\n            {h}\n        ]\n    }}\n}}\n"
                ),
                "{}\n",
            ),
        ] {
            assert_eq!(disconnect(who, &file).as_deref(), Ok(rest));
            assert!(connect(who, rest, APP).is_ok());
        }
    }
    #[test]
    fn an_entry_that_the_user_turned_off_stays_off() {
        let who = Assistant::Antigravity;
        let on = connect(who, "\n", APP).unwrap();
        let with = |on: &str, value: &str| {
            on.replacen(
                "\"nox\": {",
                &format!("\"nox\": {{\n    \"enabled\": {value},"),
                1,
            )
        };
        let state = |text: &str, on| Link::of(who, on, Ok(text), Some(APP));
        let same = with(&on, "true");
        assert_eq!(connect(who, &same, APP).as_ref(), Ok(&same));
        assert_eq!(state(&same, true), Link::On);
        for app in [APP, "/Old/Nox"] {
            let off = with(&connect(who, "\n", app).unwrap(), "false");
            assert_eq!(connect(who, &off, APP), Err(Refusal::Off));
            assert_eq!(connected(who, &off, APP), Err(Refusal::Off));
            assert_eq!(state(&off, true), Link::Paused);
            assert_eq!(state(&off, false), Link::Left);
            // Our hooks still go, and the choice of the user still stays.
            assert_eq!(
                disconnect(who, &off).as_deref(),
                Ok("{\n  \"nox\": {\n    \"enabled\": false\n  }\n}\n")
            );
        }
        for odd in ["null", "0", "\"false\"", "false,\n    \"enabled\": true"] {
            let odd = with(&on, odd);
            assert_eq!(connect(who, &odd, APP), Err(Refusal::Taken));
            assert_eq!(state(&odd, true), Link::Unsure);
            assert_eq!(left(who, &disconnect(who, &odd).unwrap()), Ok(false));
        }
        assert_ne!(Link::Paused.text(who), Link::On.text(who));
        // For the others it is only one more word in the file.
        for who in GROUPED {
            let file = r#"{"enabled": false, "hooks": {"enabled": false}}"#;
            assert_eq!(
                connected(who, &connect(who, file, APP).unwrap(), APP),
                Ok(true)
            );
        }
    }
    #[cfg(unix)]
    #[test]
    fn a_real_shell_finds_the_app_and_never_says_a_word() {
        use std::{fs, os::unix::fs::PermissionsExt, process::Command};
        let root = std::env::temp_dir().join(format!("nox-hooks-{}", std::process::id()));
        for who in Assistant::ALL {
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
                    // The command as the assistant reads it back from the file.
                    let text = connect(who, "", app.to_str().unwrap()).unwrap();
                    let root = json::parse(&text).unwrap();
                    let command = find(who, &root).unwrap()[0].command.to_owned();
                    Command::new("/bin/sh")
                        .arg("-c")
                        .arg(command)
                        .output()
                        .unwrap()
                };
                let silent = |state: &str| {
                    let out = run(&app);
                    assert_eq!(out.status.code(), Some(0), "{name}, {state}");
                    // Once, before anything Nox could do wrong.
                    let answer = if who.facts().named { "{}" } else { "" };
                    assert_eq!(out.stdout, answer.as_bytes(), "{name}, {state}");
                    // Codex drops the words of the shell itself after a success.
                    let quiet = out.stderr.is_empty() || who == Assistant::Codex;
                    assert!(quiet, "{name}, {state}");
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
                let said = format!("{}|--hook|{}|", app.display(), who.facts().word);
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
            fs::remove_dir_all(&root).unwrap();
        }
    }
}
