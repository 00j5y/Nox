//! Coding assistant sessions, told by hooks. Everything received is hostile
//! until read: bounded, strict, and unable to trigger anything but a display.
use crate::assistant::{Assistant, Source};
use crate::json::{self, Node, Value};

/// The largest event read. A prompt can carry whole pasted files.
pub const INPUT: usize = 4 << 20;
/// The largest message between the messenger and the app.
pub const MESSAGE: usize = 1024;
/// Characters kept from a prompt.
pub const WORDS: usize = 160;
const SESSIONS: usize = 8;
/// A turn whose end was never told is forgotten after two hours.
const EXPIRY: u64 = 2 * 60 * 60 * 1000;
const HEAD: &str = "nox-agent 2 ";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// A prompt was sent, with its words when they may be shown.
    Start(Option<String>),
    Done,
    Failed,
    /// Interrupted or closed. Nothing to announce.
    Gone,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    pub source: Source,
    pub session: String,
    pub step: Step,
}

impl Event {
    /// Reads what a hook of this assistant receives. Folders, answers and error
    /// details are dropped here, and so is the prompt unless `words` is set.
    pub fn read(source: impl Into<Source>, raw: &[u8], words: bool) -> Option<Self> {
        let source = source.into();
        let who = source.who;
        if raw.len() > INPUT {
            return None;
        }
        let root = json::parse(std::str::from_utf8(raw).ok()?)?;
        if who == Assistant::Antigravity {
            return Self::conversation(source, &root, words);
        }
        // A helper of the assistant has turns of its own, in the same session.
        let set = |key: &str| root.get(key).is_some_and(|v| v.value != Value::Null);
        let event = root.get("hook_event_name")?.text()?;
        if set("agent_id") || !who.facts().events.contains(&event) {
            return None;
        }
        let step = match event {
            "UserPromptSubmit" => {
                Step::Start(words.then(|| clean(root.get("prompt")?.text()?)).flatten())
            }
            "Stop" if waits(root.get("background_tasks")) => return None,
            "Stop" => Step::Done,
            "StopFailure" => Step::Failed,
            "Interrupt" | "SessionEnd" => Step::Gone,
            _ => return None,
        };
        Self::new(source, root.get("session_id")?.text()?, step)
    }
    /// The same for Antigravity, which has names of its own for all of it.
    fn conversation(source: Source, root: &Node, words: bool) -> Option<Self> {
        let text = |key: &str| root.get(key).and_then(Node::text);
        let session = text("conversationId")?;
        // A helper has a conversation of its own, and names the one it works for.
        // An older version says nothing about it.
        if root.get("rootConversationId").is_some() && text("rootConversationId") != Some(session) {
            return None;
        }
        let busy = |idle: &Node| matches!(idle.value, Value::Bool(false));
        let step = match text("hookEventName")? {
            // Before each call to the model: the first one starts the turn.
            "PreInvocation" => Step::Start(words.then(|| clean(text("lastUserInput")?)).flatten()),
            "Stop" => match text("terminationReason") {
                Some("USER_CANCELED") => Step::Gone,
                Some("ERROR") => Step::Failed,
                // Commands or helpers still run in the background.
                _ if root.get("fullyIdle").is_some_and(busy) => return None,
                _ => Step::Done,
            },
            _ => return None,
        };
        Self::new(source, session, step)
    }
    pub fn new(source: impl Into<Source>, session: &str, step: Step) -> Option<Self> {
        let legal = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
        ((1..=64).contains(&session.len()) && session.bytes().all(legal)).then(|| Self {
            source: source.into(),
            session: session.into(),
            step,
        })
    }
    /// The message sent to the app, never longer than `MESSAGE`.
    pub fn message(&self) -> String {
        let (step, words) = match &self.step {
            Step::Start(words) => ("start", words.as_deref()),
            Step::Done => ("done", None),
            Step::Failed => ("failed", None),
            Step::Gone => ("gone", None),
        };
        let words = words.map(|w| format!(" {w}")).unwrap_or_default();
        let source = self.source.words();
        format!("{HEAD}{source} {step} {}{words}", self.session)
    }
    /// Reads a message back, trusting none of it.
    pub fn open(raw: &[u8]) -> Option<Self> {
        if raw.len() > MESSAGE {
            return None;
        }
        let rest = std::str::from_utf8(raw).ok()?.strip_prefix(HEAD)?;
        let (source, rest) = rest.split_once(' ')?;
        let (step, rest) = rest.split_once(' ')?;
        let (session, words) = match rest.split_once(' ') {
            Some((session, words)) => (session, Some(words)),
            None => (rest, None),
        };
        let step = match (step, words) {
            ("start", words) => Step::Start(words.and_then(clean)),
            ("done", None) => Step::Done,
            ("failed", None) => Step::Failed,
            ("gone", None) => Step::Gone,
            _ => return None,
        };
        Self::new(Source::of(source)?, session, step)
    }
}

/// Whether the turn only paused: an agent still works in the background and
/// will wake the session up. A server left running is not work.
fn waits(tasks: Option<&Node>) -> bool {
    let is = |task: &Node, key: &str, any: &[&str]| {
        let text = task.get(key).and_then(Node::text);
        text.is_some_and(|t| any.contains(&t))
    };
    tasks.and_then(Node::list).is_some_and(|tasks| {
        tasks.iter().any(|task| {
            is(task, "type", &["subagent", "workflow"])
                && !is(
                    task,
                    "status",
                    &["completed", "failed", "killed", "stopped"],
                )
        })
    })
}

/// One tidy line from a prompt. None when it holds no words of the person,
/// only a tag added by the assistant.
pub fn clean(text: &str) -> Option<String> {
    let mut line = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = marker(rest) {
            rest = after;
            space(&mut line);
            continue;
        }
        rest = &rest[c.len_utf8()..];
        // The blank of Braille is a space too.
        if c.is_whitespace() || c == '\u{2800}' {
            space(&mut line)
        } else if !hidden(c) {
            line.push(c)
        }
    }
    line.truncate(line.trim_end().len());
    let bare = line.trim_start_matches(|c| c == ' ' || joins(c));
    let tag = bare.strip_prefix('<').is_some_and(|tag| {
        tag.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
            && tag.contains('>')
    });
    (!tag && !bare.is_empty()).then(|| shorten(&line, WORDS))
}
fn space(line: &mut String) {
    if !line.is_empty() && !line.ends_with(' ') {
        line.push(' ')
    }
}
/// What follows the mark around a pasted text, when one starts here.
fn marker(text: &str) -> Option<&str> {
    let tag = text.strip_prefix('<')?;
    let tag = tag.strip_prefix('/').unwrap_or(tag);
    let tag = tag.strip_prefix("pasted_content")?;
    let end = tag.find(['>', '<', '\n'])?;
    let whole = tag[end..].starts_with('>') && (end == 0 || tag.starts_with([' ', '\t']));
    whole.then(|| &tag[end + 1..])
}
/// Characters that draw nothing, or turn the text around them.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{61c}'
                | '\u{200b}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{feff}'
                | '\u{115f}'
                | '\u{1160}'
                | '\u{3164}'
                | '\u{ffa0}'
                | '\u{17b4}'
                | '\u{17b5}'
                | '\u{e0001}'
        )
        || matches!(c, '\u{180b}'..='\u{180f}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fff9}'..='\u{fffb}')
}
/// At most `limit` characters, the last one an ellipsis when some are gone.
pub fn shorten(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.into();
    }
    let head = &text[..cut(text, limit.saturating_sub(1))];
    format!("{}…", head.trim_end())
}
/// Where to stop to keep at most `limit` characters without breaking one that
/// is made of several, like an accent, a flag or a family.
pub fn cut(text: &str, limit: usize) -> usize {
    let hard = text
        .char_indices()
        .nth(limit)
        .map_or(text.len(), |(i, _)| i);
    let mut end = hard;
    while let Some(next) = text[end..].chars().next() {
        let Some(last) = text[..end].chars().next_back() else {
            return hard;
        };
        let flags = text[..end].chars().rev().take_while(|&c| flag(c)).count();
        let whole = last != '\u{200d}' && !joins(next) && !(flag(next) && flags % 2 == 1);
        if whole {
            break;
        }
        end -= last.len_utf8();
    }
    end
}
fn flag(c: char) -> bool {
    matches!(c, '\u{1f1e6}'..='\u{1f1ff}')
}
/// Marks, vowel signs, skin tones and tags that belong to the one before.
fn joins(c: char) -> bool {
    let v = c as u32;
    matches!(v,
        0x300..=0x36f | 0x483..=0x489 | 0x591..=0x5bd | 0x5bf..=0x5c7 | 0x610..=0x61a
        | 0x64b..=0x65f | 0x670 | 0x6d6..=0x6ed | 0xe31 | 0xe34..=0xe3a | 0xe47..=0xe4e
        | 0x1160..=0x11ff | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff | 0x200c | 0x200d
        | 0x20d0..=0x20ff | 0x302a..=0x302f | 0x3099 | 0x309a | 0xfe00..=0xfe0f
        | 0xfe20..=0xfe2f | 0x1f3fb..=0x1f3ff | 0xe0020..=0xe007f | 0xe0100..=0xe01ef)
        // Every Indian script is laid out the same way.
        || matches!(v, 0x900..=0xdff)
            && matches!(v & 0x7f, 0..=3 | 0x3a..=0x3c | 0x3e..=0x4f | 0x55..=0x57 | 0x62 | 0x63)
}

/// A turn in progress.
#[derive(Debug, Eq, PartialEq)]
pub struct Task {
    source: Source,
    session: String,
    words: Option<String>,
    expires: u64,
}
impl Task {
    pub fn who(&self) -> Assistant {
        self.source.who
    }
    /// As the turn started.
    pub fn source(&self) -> Source {
        self.source
    }
    pub fn words(&self) -> &str {
        self.words.as_deref().unwrap_or("Working")
    }
}
/// What the user chose for one assistant. Off until they do.
#[derive(Clone, Copy, Default, Debug)]
struct Choice {
    on: bool,
    words: bool,
}
/// The turns in progress, the most recent last.
#[derive(Default, Debug)]
pub struct Agents {
    tasks: Vec<Task>,
    choices: [Choice; Assistant::ALL.len()],
    veiled: bool,
}
impl Agents {
    /// Applies an event. Says whose turn it was when its end can be announced.
    pub fn update(&mut self, event: Event, now: u64) -> Option<Source> {
        let who = event.source.who;
        let choice = self.choices[who as usize];
        // The channel can be open for another one.
        if !choice.on {
            return None;
        }
        self.tasks.retain(|t| t.expires > now);
        let expires = now.saturating_add(EXPIRY);
        let shown = choice.words && !self.veiled;
        let same = |t: &Task| t.who() == who && t.session == event.session;
        let known = self.tasks.iter().position(same);
        let repeats = who.facts().repeats;
        if let Some(index) = known {
            // The same turn goes on, in its place. Some calls come without words.
            if repeats && let Step::Start(words) = event.step {
                let task = &mut self.tasks[index];
                task.expires = expires;
                task.words = words.filter(|_| shown).or(task.words.take());
                return None;
            }
        }
        let before = known.map(|index| self.tasks.remove(index).source);
        let Step::Start(words) = event.step else {
            return before.filter(|_| !self.veiled && event.step != Step::Gone);
        };
        let mine = |t: &&Task| t.who() == who;
        if self.tasks.iter().filter(mine).count() == SESSIONS
            && let Some(oldest) = self.tasks.iter().position(|t| t.who() == who)
        {
            // Two that push each other out would take turns on the screen.
            if repeats {
                return None;
            }
            self.tasks.remove(oldest);
        }
        self.tasks.push(Task {
            source: event.source,
            session: event.session,
            words: words.filter(|_| shown),
            expires,
        });
        None
    }
    /// The turn to show. None at all while the session is locked.
    pub fn visible(&self, now: u64) -> Option<&Task> {
        let mut tasks = self.tasks.iter().rev().filter(|_| !self.veiled);
        tasks.find(|t| t.expires > now)
    }
    /// When the display changes on its own.
    pub fn deadline(&self, now: u64) -> Option<u64> {
        Some(self.visible(now)?.expires)
    }
    /// Follows an assistant from now on, or forgets it. The others stay.
    pub fn follow(&mut self, who: Assistant, on: bool) {
        self.choices[who as usize].on = on;
        if !on {
            self.tasks.retain(|t| t.who() != who)
        }
    }
    /// Whether its prompts may be shown. Turning it off erases them at once.
    pub fn show_words(&mut self, who: Assistant, on: bool) {
        self.choices[who as usize].words = on;
        if !on {
            self.erase(|t| t.who() == who)
        }
    }
    /// A locked session keeps no prompt and announces nothing, even later.
    pub fn veil(&mut self, on: bool) {
        self.veiled = on;
        if on {
            self.erase(|_| true)
        }
    }
    fn erase(&mut self, which: impl Fn(&Task) -> bool) {
        for task in self.tasks.iter_mut().filter(|t| which(t)) {
            task.words = None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PROMPT: &str = r#"{"session_id":"abc123","transcript_path":"/Users/me/.claude/projects/x/00893aaf.jsonl","cwd":"/Users/me/secret","permission_mode":"default","hook_event_name":"UserPromptSubmit","prompt":"Write a function to calculate the factorial of a number"}"#;
    const STOP: &str = r#"{"session_id":"abc123","transcript_path":"~/.claude/x.jsonl","cwd":"/Users/me","permission_mode":"default","hook_event_name":"Stop","stop_hook_active":true,"last_assistant_message":"I've completed the refactoring.","background_tasks":[{"id":"task-001","type":"shell","status":"running","description":"tail logs","command":"tail -f /var/log/syslog"}],"session_crons":[{"id":"cron-001","schedule":"0 9 * * 1-5","recurring":true,"prompt":"check the build"}]}"#;
    const FAILURE: &str = r#"{"session_id":"abc123","cwd":"/Users/me","hook_event_name":"StopFailure","error":"rate_limit","error_details":"429 Too Many Requests","last_assistant_message":"API Error: Rate limit reached"}"#;
    const INTERRUPT: &str = r#"{"session_id":"abc123","cwd":"/Users/me","hook_event_name":"Interrupt","source":"user","reason":"stop"}"#;
    const END: &str = r#"{"session_id":"abc123","cwd":"/Users/me","hook_event_name":"SessionEnd","reason":"other"}"#;
    use crate::assistant::Origin;
    use Assistant::{Antigravity, Claude, Codex};
    fn read(raw: &str) -> Option<Event> {
        Event::read(Claude, raw.as_bytes(), true)
    }
    fn event(session: &str, step: Step) -> Event {
        Event::new(Claude, session, step).unwrap()
    }
    fn start(session: &str, words: &str) -> Event {
        event(session, Step::Start(Some(words.into())))
    }
    fn agents() -> Agents {
        let mut agents = Agents::default();
        agents.follow(Claude, true);
        agents.show_words(Claude, true);
        agents
    }

    #[test]
    fn documented_events_are_read() {
        let words = "Write a function to calculate the factorial of a number";
        for (raw, step) in [
            (PROMPT, Step::Start(Some(words.into()))),
            (STOP, Step::Done),
            (FAILURE, Step::Failed),
            (INTERRUPT, Step::Gone),
            (END, Step::Gone),
        ] {
            assert_eq!(read(raw), Some(event("abc123", step)));
        }
        // Without the option, the words never leave this function.
        let quiet = Event::read(Claude, PROMPT.as_bytes(), false).unwrap();
        assert_eq!(quiet, event("abc123", Step::Start(None)));
        assert_eq!(quiet.message(), "nox-agent 2 claude start abc123");
    }
    #[test]
    fn nothing_but_the_step_and_the_prompt_is_kept() {
        for raw in [PROMPT, STOP, FAILURE, INTERRUPT, END] {
            let message = read(raw).unwrap().message();
            for private in ["Users", "jsonl", "refactoring", "Rate", "429", "syslog"] {
                assert!(!message.contains(private), "{message}");
            }
        }
    }
    /// Nox 0.4 only knows the first words of each message, alone.
    #[test]
    fn the_app_that_started_it_is_never_taken_for_a_prompt() {
        let sources = [
            (Claude, Origin::T3Code, "t3code"),
            (Codex, Origin::T3Code, "t3code"),
            (Claude, Origin::OpenBot, "openbot"),
        ];
        for (who, from, app) in sources {
            let from = Some(from);
            for words in [
                "t3code",
                "+t3code fix it",
                "claude+t3code start b",
                "T3 Code",
                "openbot",
                "+openbot fix it",
                "claude+openbot start b",
                "OpenBot",
            ] {
                let start = Step::Start(Some(words.into()));
                let plain = Event::new(who, "a", start.clone()).unwrap();
                let marked = Event::new(Source { who, from }, "a", start).unwrap();
                let word = who.facts().word;
                let text = format!("nox-agent 2 {word} start a {words}");
                assert_eq!(plain.message(), text);
                assert_eq!(Event::open(text.as_bytes()), Some(plain));
                let text = format!("nox-agent 2 {word}+{app} start a {words}");
                assert_eq!(marked.message(), text);
                assert_eq!(Event::open(text.as_bytes()), Some(marked));
            }
            assert_eq!(Assistant::of(&Source { who, from }.words()), None);
        }
        for (who, from, _) in sources {
            let from = Some(from);
            let step = Step::Start(Some("🎧".repeat(WORDS)));
            let longest = Event::new(Source { who, from }, &"a".repeat(64), step).unwrap();
            assert!(longest.message().len() <= MESSAGE);
            assert_eq!(
                Event::open(longest.message().as_bytes()),
                Some(longest.clone())
            );
        }
    }
    #[test]
    fn unknown_or_broken_events_are_ignored() {
        for raw in [
            "",
            "null",
            "[]",
            "\"Stop\"",
            "{}",
            r#"{"hook_event_name":"Stop"}"#,
            r#"{"session_id":"a"}"#,
            r#"{"session_id":"a","hook_event_name":"PreToolUse"}"#,
            r#"{"session_id":"a","hook_event_name":"stop"}"#,
            r#"{"session_id":"a","hook_event_name":["Stop"]}"#,
            r#"{"session_id":7,"hook_event_name":"Stop"}"#,
            r#"{"session_id":"","hook_event_name":"Stop"}"#,
            r#"{"session_id":"a b","hook_event_name":"Stop"}"#,
            r#"{"session_id":"../a","hook_event_name":"Stop"}"#,
            r#"{"session_id":"a\nb","hook_event_name":"Stop"}"#,
            r#"{"session_id":"é","hook_event_name":"Stop"}"#,
            r#"{"session_id":"a","hook_event_name":"Stop",}"#,
            r#"{"session_id":"a","hook_event_name":"Stop","agent_id":"agent-1"}"#,
            r#"{"session_id":"a","hook_event_name":"UserPromptSubmit","prompt":"x","agent_id":1}"#,
        ] {
            assert_eq!(read(raw), None, "{raw}");
        }
        let long = "a".repeat(65);
        assert!(
            read(&format!(
                r#"{{"session_id":"{long}","hook_event_name":"Stop"}}"#
            ))
            .is_none()
        );
        // A prompt that cannot be read is still a prompt.
        for prompt in [
            "",
            ",\"prompt\":null",
            ",\"prompt\":[1]",
            ",\"prompt\":\"  \"",
        ] {
            let raw =
                format!(r#"{{"session_id":"a","hook_event_name":"UserPromptSubmit"{prompt}}}"#);
            assert_eq!(read(&raw), Some(event("a", Step::Start(None))), "{raw}");
        }
    }
    #[test]
    fn truncated_giant_or_invalid_input_never_panics() {
        for raw in [PROMPT, STOP, FAILURE] {
            for end in 0..raw.len() {
                assert_eq!(Event::read(Claude, &raw.as_bytes()[..end], true), None);
            }
            for at in 0..raw.len() {
                let mut bytes = raw.as_bytes().to_vec();
                bytes[at] = 0xff;
                assert_eq!(Event::read(Claude, &bytes, true), None);
                bytes[at] = b'"';
                let _ = Event::read(Claude, &bytes, true);
            }
        }
        let big = |n: usize| {
            let prompt = "é ".repeat(n);
            format!(
                r#"{{"session_id":"a","hook_event_name":"UserPromptSubmit","prompt":"{prompt}"}}"#
            )
        };
        let Some(Step::Start(Some(words))) = read(&big(500_000)).map(|e| e.step) else {
            panic!("a long prompt is still read")
        };
        assert_eq!(words.chars().count(), WORDS);
        assert_eq!(read(&big(INPUT / 3 + 1)), None);
    }
    #[test]
    fn a_turn_waiting_for_its_agents_is_not_over() {
        let stop = |tasks: &str| {
            read(&format!(
                r#"{{"session_id":"a","hook_event_name":"Stop","background_tasks":{tasks}}}"#
            ))
        };
        for tasks in [
            r#"[{"type":"subagent","status":"running"}]"#,
            r#"[{"type":"shell"},{"type":"workflow","status":"pending"}]"#,
            r#"[{"type":"subagent"}]"#,
        ] {
            assert_eq!(stop(tasks), None, "{tasks}");
        }
        for tasks in [
            "[]",
            "null",
            "3",
            "[4,null,[]]",
            r#"{"type":"subagent"}"#,
            r#"[{"type":"shell","status":"running"},{"type":"monitor","status":"running"}]"#,
            r#"[{"type":"subagent","status":"completed"}]"#,
        ] {
            assert_eq!(stop(tasks), Some(event("a", Step::Done)), "{tasks}");
        }
    }
    #[test]
    fn messages_cross_without_being_trusted() {
        for step in [
            Step::Start(None),
            Step::Start(Some("Fix the été 🎧 test".into())),
            Step::Done,
            Step::Failed,
            Step::Gone,
        ] {
            let event = event("0198-a_B", step);
            assert_eq!(Event::open(event.message().as_bytes()), Some(event));
        }
        let longest = start(&"a".repeat(64), &"🎧".repeat(WORDS));
        assert!(longest.message().len() <= MESSAGE);
        for raw in [
            "",
            "start a",
            "nox-agent 1 start a",
            "nox-agent 3 claude start a",
            "nox-agent 2 start a",
            "nox-agent 2 gemini start a",
            "nox-agent 2 Claude start a",
            "nox-agent 2 Antigravity start a",
            "nox-agent 2 ",
            "nox-agent 2 claude",
            "nox-agent 2 claude ",
            "nox-agent 2 claude done",
            "nox-agent 2 claude done a because",
            "nox-agent 2 claude open a",
            "nox-agent 2 claude start ",
            "nox-agent 2 claude start a/b words",
            "nox-agent 2 claude  start a",
            "nox-agent 2  claude start a",
            "nox-agent 2 claude+gemini start a",
            "nox-agent 2 claude+T3Code start a",
            "nox-agent 2 claude+t3-code start a",
            "nox-agent 2 claude+ start a",
            "nox-agent 2 +t3code start a",
            "nox-agent 2 t3code start a",
            "nox-agent 2 t3code+claude start a",
            "nox-agent 2 claude+t3code+t3code start a",
            "nox-agent 2 claude +t3code start a",
            "nox-agent 2 claude t3code start a",
            "nox-agent 2 claude start+t3code a",
            // Nobody leaves a mark there.
            "nox-agent 2 antigravity+t3code start a",
            "nox-agent 2 codex+openbot start a",
            "nox-agent 2 antigravity+openbot start a",
            "nox-agent 2 claude+OpenBot start a",
            "nox-agent 2 +openbot start a",
            "nox-agent 2 openbot start a",
            "nox-agent 2 openbot+claude start a",
            "nox-agent 2 claude+openbot+openbot start a",
            "nox-agent 2 claude+openbot+t3code start a",
            "nox-agent 2 claude+t3code+openbot start a",
            "nox-agent 2 claude openbot start a",
        ] {
            assert_eq!(Event::open(raw.as_bytes()), None, "{raw}");
        }
        assert_eq!(Event::open(b"nox-agent 2 claude done \xff"), None);
        assert_eq!(
            Event::open(format!("{HEAD}claude start a {}", "x".repeat(MESSAGE)).as_bytes()),
            None
        );
        // Whoever wrote the message, the words are tidied again.
        let raw = format!("{HEAD}claude start a one\n\u{202e}two {}", "x".repeat(300));
        let Some(Step::Start(Some(words))) = Event::open(raw.as_bytes()).map(|e| e.step) else {
            panic!("words are kept")
        };
        assert!(words.starts_with("one two x") && words.chars().count() == WORDS);
        assert_eq!(
            Event::open(b"nox-agent 2 claude start a <tag>x"),
            Some(event("a", Step::Start(None)))
        );
    }

    #[test]
    fn prompts_become_one_tidy_line() {
        for (raw, tidy) in [
            ("Fix the tests", "Fix the tests"),
            ("  Fix\r\n\n\tthe   tests \n", "Fix the tests"),
            ("Fix\u{a0}\u{2028}the\u{3000}tests", "Fix the tests"),
            ("Fix\u{2800}the\u{3164} tests", "Fix the tests"),
            ("a\u{0}b\u{1b}[31mc\u{7f}\u{9b}", "ab[31mc"),
            (
                "\u{202e}abc\u{2066}d\u{2069}\u{200f}\u{feff}\u{200b}",
                "abcd",
            ),
            (
                "Read\n<pasted_content id=\"4f\">\nold log\n</pasted_content id=\"4f\">\nplease",
                "Read old log please",
            ),
            ("<pasted_content>\nhello</pasted_content>", "hello"),
            ("if a < b && c > d", "if a < b && c > d"),
            ("<3 this > that", "<3 this > that"),
            ("x <pasted_contents> y", "x <pasted_contents> y"),
            (
                "cafe\u{301} 👩\u{200d}👩\u{200d}👧",
                "cafe\u{301} 👩\u{200d}👩\u{200d}👧",
            ),
        ] {
            assert_eq!(clean(raw).as_deref(), Some(tidy), "{raw:?}");
            assert_eq!(clean(tidy).as_deref(), Some(tidy), "{raw:?}");
        }
        for raw in [
            "",
            " \n\t",
            "\u{200b}\u{202e}",
            "\u{200d}\u{301}",
            "\u{3164}",
            "\u{1d173}\u{1bca0}",
            "\u{2800}\u{2800}",
            "\u{180e}\u{115f}\u{1160}\u{ffa0}",
            "<pasted_content id=\"1\">\n</pasted_content id=\"1\">",
            "<task-notification>\n<id>4</id>",
            "</tag> x",
            "<!-- note --> x",
            "\n <command-name>/clear</command-name>",
            "<\u{200b}tag>x",
            "\u{3164}<tag>x",
            "\u{1d17a}\u{1bca3}<tag>x",
            "\u{2800}<tag>x",
            "\u{200d}\u{301} <tag>x",
            "<pasted_content id=\"1\">\n<tag a=\"b\">x</tag>",
            "<pasted_<pasted_content>content>x",
            &format!("<tag {}>", "a".repeat(400)),
        ] {
            assert_eq!(clean(raw), None, "{raw:?}");
        }
    }
    /// OpenBot puts what it knows of the user before their message.
    #[test]
    fn what_openbot_adds_to_a_prompt_is_never_shown() {
        let from = Some(Origin::OpenBot);
        let source = Source { who: Claude, from };
        let read = |prompt: &str, words| {
            let prompt = prompt.replace('\n', "\\n");
            let raw = format!(
                r#"{{"session_id":"a","hook_event_name":"UserPromptSubmit","prompt":"{prompt}"}}"#
            );
            let event = Event::read(source, raw.as_bytes(), words).unwrap();
            // As the app gets it.
            assert_eq!(Event::open(event.message().as_bytes()), Some(event.clone()));
            event.message()
        };
        let block = "<openbot_agent_context>\nprivate\n</openbot_agent_context>";
        for words in [true, false] {
            for prompt in [
                block.into(),
                format!("{block}\n\nprivate message"),
                format!("\n {block} private message"),
                format!("{block}{}", "private ".repeat(1 << 16)),
            ] {
                assert_eq!(read(&prompt, words), "nox-agent 2 claude+openbot start a");
            }
        }
        assert_eq!(
            read("Water the plants", true),
            "nox-agent 2 claude+openbot start a Water the plants"
        );
        let long = read(&"a".repeat(1 << 16), true);
        assert_eq!(long.split(' ').next_back().unwrap().chars().count(), WORDS);
        for prompt in ["Water the plants", &"a".repeat(1 << 16)] {
            assert_eq!(read(prompt, false), "nox-agent 2 claude+openbot start a");
        }
    }
    #[test]
    fn a_cut_never_breaks_a_character() {
        for whole in [
            "e\u{301}",
            "👩\u{200d}👩\u{200d}👧\u{200d}👦",
            "👍\u{1f3fd}",
            "❤\u{fe0f}",
            "🇫🇷",
            "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
            "1\u{fe0f}\u{20e3}",
            "क्\u{200d}ष",
        ] {
            let size = whole.chars().count();
            let text = whole.repeat(40);
            for limit in size..text.chars().count() {
                let end = cut(&text, limit);
                assert_eq!(end % whole.len(), 0, "{whole:?} {limit}");
                assert!(text[..end].chars().count() <= limit);
                assert!(
                    limit - text[..end].chars().count() < size,
                    "{whole:?} {limit}"
                );
            }
            let tidy = clean(&whole.repeat(200)).unwrap();
            assert!(tidy.chars().count() <= WORDS);
            assert_eq!(tidy.trim_end_matches('…').len() % whole.len(), 0);
            assert_eq!(clean(&tidy), Some(tidy.clone()));
        }
        // One character made of too many is cut anyway.
        let pile = format!("e{}", "\u{301}".repeat(400));
        assert_eq!(clean(&pile).unwrap().chars().count(), WORDS);
        assert_eq!(cut("abc", 3), 3);
        assert_eq!(cut("abc", 0), 0);
        assert_eq!(shorten("Fix the tests", 9), "Fix the…");
        assert_eq!(shorten("Fix", 3), "Fix");
    }

    #[test]
    fn a_turn_starts_and_ends() {
        let mut agents = agents();
        for (step, told) in [
            (Step::Done, true),
            (Step::Failed, true),
            (Step::Gone, false),
        ] {
            assert!(agents.update(start("a", "one"), 0).is_none());
            assert_eq!(agents.visible(1).unwrap().words(), "one");
            assert_eq!(agents.update(event("a", step.clone()), 5).is_some(), told);
            assert!(agents.visible(5).is_none());
            // Told twice, or without a start, an end shows nothing.
            assert!(agents.update(event("a", step), 6).is_none());
        }
        agents.update(start("a", "one"), 0);
        agents.update(start("a", "two"), 1);
        agents.update(event("a", Step::Gone), 2);
        assert!(agents.visible(2).is_none());
    }
    #[test]
    fn the_latest_of_several_sessions_is_shown() {
        let mut agents = agents();
        agents.update(start("a", "one"), 0);
        agents.update(start("b", "two"), 1);
        assert_eq!(agents.visible(2).unwrap().words(), "two");
        agents.update(start("a", "three"), 3);
        assert_eq!(agents.visible(4).unwrap().words(), "three");
        assert!(agents.update(event("a", Step::Done), 5).is_some());
        assert_eq!(agents.visible(6).unwrap().words(), "two");
        for i in 0..SESSIONS {
            agents.update(start(&format!("s{i}"), "more"), 7);
        }
        assert_eq!(agents.tasks.len(), SESSIONS);
        assert!(agents.update(event("b", Step::Done), 8).is_none());
        assert!(agents.update(event("s0", Step::Done), 8).is_some());
    }
    #[test]
    fn a_lost_turn_expires() {
        let mut agents = agents();
        agents.update(start("a", "one"), 0);
        agents.update(start("b", "two"), 10);
        assert_eq!(agents.deadline(11), Some(EXPIRY + 10));
        assert_eq!(agents.visible(EXPIRY + 9).unwrap().words(), "two");
        assert!(agents.visible(EXPIRY + 10).is_none());
        assert_eq!(agents.deadline(EXPIRY + 10), None);
        assert!(agents.update(event("b", Step::Done), EXPIRY + 10).is_none());
        assert!(agents.tasks.is_empty());
    }
    #[test]
    fn words_are_erased_at_once() {
        let mut agents = agents();
        agents.update(start("a", "one"), 0);
        agents.show_words(Claude, false);
        agents.show_words(Claude, true);
        assert_eq!(agents.visible(1).unwrap().words(), "Working");
        agents.show_words(Claude, false);
        agents.update(start("a", "two"), 2);
        assert_eq!(agents.visible(3).unwrap().words, None);

        agents.show_words(Claude, true);
        agents.update(start("a", "three"), 4);
        agents.update(start("b", "four"), 4);
        agents.veil(true);
        assert!(agents.tasks.iter().all(|t| t.words.is_none()));
        agents.update(start("c", "five"), 5);
        assert!(agents.update(event("b", Step::Done), 6).is_none());
        assert!(agents.visible(6).is_none() && agents.deadline(6).is_none());
        agents.veil(false);
        assert_eq!(agents.visible(7).unwrap().words(), "Working");
        assert_eq!(agents.tasks.len(), 2);
        agents.follow(Claude, false);
        assert!(agents.visible(7).is_none());
    }
    /// The same session in both, as if one had started the other.
    #[test]
    fn two_assistants_never_touch_each_other() {
        let start = |who, id: &str| {
            let words = Some(format!("Private {}", who as usize));
            Event::new(who, id, Step::Start(words)).unwrap()
        };
        let all = |agents: &Agents, who| agents.tasks.iter().filter(|t| t.who() == who).count();
        let pairs = Assistant::ALL.map(|who| Assistant::ALL.map(|other| (who, other)));
        for (who, other) in pairs.into_iter().flatten().filter(|(a, b)| a != b) {
            let mut agents = Agents::default();
            for one in Assistant::ALL {
                agents.follow(one, true);
                agents.show_words(one, true);
            }
            agents.update(start(other, "same"), 0);
            agents.update(start(who, "same"), 0);
            assert_eq!(agents.visible(1).unwrap().who(), who);
            // A crowd only pushes out its own.
            for i in 0..SESSIONS * 2 {
                agents.update(start(who, &format!("s{i}")), 1);
            }
            assert_eq!((all(&agents, who), all(&agents, other)), (SESSIONS, 1));
            // The prompts of one go, those of the other stay.
            agents.show_words(who, false);
            let theirs = format!("Private {}", who as usize);
            assert!(!format!("{agents:?}").contains(&theirs));
            assert!(format!("{agents:?}").contains("Private"));
            agents.update(start(who, "new"), 2);
            assert_eq!(agents.visible(3).unwrap().words(), "Working");
            // Its end is not the end of the other one.
            agents.update(start(who, "same"), 3);
            assert!(
                agents
                    .update(Event::new(who, "same", Step::Done).unwrap(), 4)
                    .is_some()
            );
            assert_eq!(all(&agents, other), 1);
            agents.follow(who, false);
            assert_eq!((all(&agents, who), all(&agents, other)), (0, 1));
            assert_eq!(agents.tasks.len(), 1);
            assert!(agents.update(start(who, "late"), 5).is_none());
            assert_eq!(all(&agents, who), 0);
            assert_eq!(
                agents.visible(6).unwrap().words(),
                format!("Private {}", other as usize)
            );
            // The lock is for all.
            agents.veil(true);
            assert!(!format!("{agents:?}").contains("Private"));
        }
    }
    #[test]
    fn codex_says_four_events_and_its_helpers_none() {
        let read = |event: &str, more: &str| {
            let raw = format!(
                r#"{{"session_id":"s1","turn_id":"t1","cwd":"/","hook_event_name":"{event}","prompt":"Hi"{more}}}"#
            );
            Event::read(Codex, raw.as_bytes(), true).map(|e| (e.source.who, e.step))
        };
        for (event, step) in [
            ("UserPromptSubmit", Some(Step::Start(Some("Hi".into())))),
            ("Stop", Some(Step::Done)),
            ("Interrupt", Some(Step::Gone)),
            ("SessionEnd", Some(Step::Gone)),
            ("StopFailure", None),
            ("SubagentStop", None),
            ("PermissionRequest", None),
            ("SessionStart", None),
        ] {
            assert_eq!(read(event, ""), step.map(|s| (Codex, s)), "{event}");
            assert_eq!(read(event, r#","agent_id":null"#), read(event, ""));
            assert_eq!(
                read(event, r#","agent_id":"a1","agent_type":"worker""#),
                None
            );
        }
    }

    /// The two events of the official page, with all of their fields.
    const BEFORE: &str = r#"{"invocationNum":3,"initialNumSteps":12,"hookEventName":"PreInvocation","cwd":"/Users/me/secret","conversationId":"ec33ebf9-0cba-4100-8142-c61503f6c587","rootConversationId":"ec33ebf9-0cba-4100-8142-c61503f6c587","workspacePaths":["/Users/me/secret"],"transcriptPath":"/Users/me/.gemini/x/transcript.jsonl","artifactDirectoryPath":"/Users/me/.gemini/x","modelName":"a-model","lastUserInput":"Fix the failing unit test"}"#;
    const AFTER: &str = r#"{"executionNum":1,"terminationReason":"NO_TOOL_CALL","error":"","fullyIdle":true,"continuationActive":false,"hookEventName":"Stop","cwd":"/Users/me/secret","conversationId":"ec33ebf9-0cba-4100-8142-c61503f6c587","rootConversationId":"ec33ebf9-0cba-4100-8142-c61503f6c587","workspacePaths":["/Users/me/secret"],"transcriptPath":"/Users/me/.gemini/x/transcript.jsonl","artifactDirectoryPath":"/Users/me/.gemini/x","modelName":"a-model","lastUserInput":"Fix the failing unit test"}"#;
    const ID: &str = "ec33ebf9-0cba-4100-8142-c61503f6c587";
    fn told(raw: &str) -> Option<Step> {
        let event = Event::read(Antigravity, raw.as_bytes(), true)?;
        assert_eq!(event.source, Antigravity.into());
        Some(event.step)
    }
    /// A step of this conversation in Antigravity.
    fn call(id: &str, step: Step) -> Event {
        Event::new(Antigravity, id, step).unwrap()
    }
    fn ask(id: &str, words: &str) -> Event {
        call(id, Step::Start(Some(words.into())))
    }
    fn antigravity() -> Agents {
        let mut agents = Agents::default();
        agents.follow(Antigravity, true);
        agents.show_words(Antigravity, true);
        agents
    }

    #[test]
    fn antigravity_says_two_events_in_its_own_words() {
        let words = Step::Start(Some("Fix the failing unit test".into()));
        let read = |raw: &str, words| Event::read(Antigravity, raw.as_bytes(), words);
        assert_eq!(read(BEFORE, true), Some(call(ID, words)));
        assert_eq!(read(AFTER, true), Some(call(ID, Step::Done)));
        // Without the option, the words never leave this function.
        let quiet = read(BEFORE, false).unwrap();
        assert_eq!(
            quiet.message(),
            format!("nox-agent 2 antigravity start {ID}")
        );
        for raw in [BEFORE, AFTER] {
            let kept = format!("{:?}", read(raw, true));
            for private in ["secret", "transcript", ".gemini", "a-model"] {
                assert!(!kept.contains(private), "{private}");
            }
            // Its events are nothing for the others, and theirs nothing for it.
            for who in [Claude, Codex] {
                assert_eq!(Event::read(who, raw.as_bytes(), true), None);
            }
            for name in [
                "PostInvocation",
                "PreToolUse",
                "SessionStart",
                "stop",
                "UserPromptSubmit",
                "",
            ] {
                let other = raw
                    .replace("\"PreInvocation\"", &format!("\"{name}\""))
                    .replace("\"Stop\"", &format!("\"{name}\""));
                assert_eq!(told(&other), None, "{name}");
            }
        }
        for raw in [PROMPT, STOP] {
            assert_eq!(told(raw), None);
        }
    }
    #[test]
    fn each_end_of_antigravity_has_its_meaning() {
        let stop = |more: &str| {
            told(&format!(
                r#"{{"hookEventName":"Stop","conversationId":"a"{more}}}"#
            ))
        };
        for (reason, idle, busy) in [
            ("USER_CANCELED", Some(Step::Gone), Some(Step::Gone)),
            ("ERROR", Some(Step::Failed), Some(Step::Failed)),
            ("NO_TOOL_CALL", Some(Step::Done), None),
            ("MAX_INVOCATIONS", Some(Step::Done), None),
            ("MAX_FORCED_INVOCATIONS", Some(Step::Done), None),
            ("MAX_TOKEN_BUDGET_EXCEEDED", Some(Step::Done), None),
            ("TERMINAL_STEP_TYPE", Some(Step::Done), None),
            ("TERMINAL_CUSTOM_HOOK", Some(Step::Done), None),
            ("INJECTED_RESPONSE", Some(Step::Done), None),
            ("SOMETHING_NEW", Some(Step::Done), None),
            ("error", Some(Step::Done), None),
        ] {
            let reason = format!(r#","terminationReason":"{reason}""#);
            assert_eq!(stop(&format!(r#"{reason},"fullyIdle":true"#)), idle);
            assert_eq!(stop(&format!(r#"{reason},"fullyIdle":false"#)), busy);
            assert_eq!(stop(&reason), idle);
        }
        // Only a clear "false" keeps a turn alive.
        for more in [
            "",
            r#","terminationReason":null,"fullyIdle":null"#,
            r#","terminationReason":3,"fullyIdle":"false""#,
            r#","fullyIdle":0"#,
            r#","error":"ERROR","fullyIdle":[]"#,
        ] {
            assert_eq!(stop(more), Some(Step::Done), "{more}");
        }
        assert_eq!(stop(r#","fullyIdle":false"#), None);
    }
    #[test]
    fn a_helper_of_antigravity_is_not_a_task() {
        for event in ["PreInvocation", "Stop"] {
            let read = |root: &str| {
                told(&format!(
                    r#"{{"hookEventName":"{event}","conversationId":"a"{root}}}"#
                ))
            };
            // Older versions do not name the main conversation.
            assert!(read("").is_some());
            assert!(read(r#","rootConversationId":"a""#).is_some());
            for root in ["\"b\"", "\"A\"", "\"\"", "null", "1", "[\"a\"]", "true"] {
                let root = format!(r#","rootConversationId":{root}"#);
                assert_eq!(read(&root), None, "{event}{root}");
            }
        }
    }
    #[test]
    fn odd_input_from_antigravity_is_ignored() {
        for raw in [BEFORE, AFTER] {
            for end in 0..raw.len() {
                assert_eq!(told(&raw[..end]), None);
            }
            for at in 0..raw.len() {
                let mut bytes = raw.as_bytes().to_vec();
                bytes[at] = b'"';
                let _ = Event::read(Antigravity, &bytes, true);
                bytes[at] = 0xff;
                assert_eq!(Event::read(Antigravity, &bytes, true), None);
            }
            for (from, to) in [
                (ID, ""),
                (ID, "a b"),
                (ID, "../../x"),
                (ID, "a\\n"),
                (ID, &"a".repeat(65)),
                ("\"conversationId\"", "\"ConversationId\""),
                ("\"conversationId\"", "\"conversation_id\""),
                ("\"hookEventName\"", "\"hook_event_name\""),
            ] {
                assert_eq!(told(&raw.replace(from, to)), None, "{from} {to}");
            }
        }
        for raw in ["", "{}", "[]", "null", "\"Stop\"", "{\"hookEventName\":1}"] {
            assert_eq!(told(raw), None, "{raw}");
        }
        // Words of another shape are no words. The task is still there.
        let said = "\"Fix the failing unit test\"";
        for words in ["null", "7", "[\"a\"]", "\"\"", "\" \\n\\t\"", "{\"a\":1}"] {
            let raw = BEFORE.replace(said, words);
            assert_eq!(told(&raw), Some(Step::Start(None)), "{words}");
        }
        let long = format!("\"{}\"", "é ".repeat(100_000));
        let Some(Step::Start(Some(words))) = told(&BEFORE.replace(said, &long)) else {
            panic!("a long prompt is still read")
        };
        assert_eq!(words.chars().count(), WORDS);
        let long = format!("\"{}\"", "a".repeat(INPUT));
        assert_eq!(told(&BEFORE.replace(said, &long)), None);
    }
    /// It says that it starts before each call to the model.
    #[test]
    fn a_thousand_calls_are_one_task() {
        let mut agents = antigravity();
        agents.follow(Claude, true);
        agents.update(ask("a", "one"), 0);
        agents.update(ask("b", "two"), 1);
        agents.update(Event::new(Claude, "a", Step::Start(None)).unwrap(), 2);
        let order = |agents: &Agents| {
            let name = |t: &Task| (t.source, t.session.clone());
            agents.tasks.iter().map(name).collect::<Vec<_>>()
        };
        let first = order(&agents);
        assert_eq!(first.len(), 3);
        for now in 3..1_003 {
            assert!(
                agents.update(ask("a", "one"), now).is_none(),
                "nothing to announce"
            );
            assert_eq!(order(&agents), first);
            assert_eq!(agents.visible(now).unwrap().who(), Claude);
        }
        // Only its end moved, and it is still one end.
        let ends: Vec<_> = agents.tasks.iter().map(|t| t.expires).collect();
        assert_eq!(ends, [1_002 + EXPIRY, 1 + EXPIRY, 2 + EXPIRY]);
        assert!(agents.update(call("a", Step::Done), 1_003).is_some());
        assert!(agents.update(call("a", Step::Done), 1_004).is_none());
        // A new prompt after the end starts again, and comes first.
        agents.update(ask("a", "three"), 1_005);
        assert_eq!(agents.visible(1_006).unwrap().words(), "three");
        assert_eq!(agents.tasks.len(), 3);
    }
    #[test]
    fn a_long_turn_of_antigravity_never_expires_while_it_calls() {
        let mut agents = antigravity();
        let step = EXPIRY - 1;
        for i in 0..5 {
            agents.update(ask("a", "one"), i * step);
        }
        assert_eq!(agents.deadline(4 * step), Some(4 * step + EXPIRY));
        // Work that goes on in the background adds nothing on its own.
        assert!(agents.visible(4 * step + EXPIRY).is_none());
        assert!(
            agents
                .update(call("a", Step::Done), 4 * step + EXPIRY)
                .is_none()
        );
        assert!(agents.tasks.is_empty());
    }
    #[test]
    fn the_words_of_a_turn_follow_the_last_that_came() {
        let mut agents = antigravity();
        let silent = || call("a", Step::Start(None));
        let words = |agents: &Agents| agents.visible(9).unwrap().words().to_owned();
        agents.update(silent(), 0);
        assert_eq!(words(&agents), "Working");
        for (event, shown) in [
            (ask("a", "one"), "one"),
            (silent(), "one"),
            (ask("a", "two"), "two"),
        ] {
            agents.update(event, 1);
            assert_eq!(words(&agents), shown);
        }
        // Turned off: erased, and the next ones never come in.
        agents.show_words(Antigravity, false);
        agents.update(ask("a", "three"), 2);
        assert!(agents.tasks.iter().all(|t| t.words.is_none()));
        agents.show_words(Antigravity, true);
        agents.update(silent(), 3);
        assert_eq!(words(&agents), "Working");
        // Locked: nothing at all, not even kept. The next call brings them back.
        agents.update(ask("a", "four"), 4);
        agents.veil(true);
        for _ in 0..3 {
            agents.update(ask("a", "five"), 5);
            let kept = format!("{agents:?}");
            assert!(!kept.contains("four") && !kept.contains("five"));
            assert!(agents.visible(5).is_none());
        }
        agents.veil(false);
        assert_eq!(words(&agents), "Working");
        agents.update(ask("a", "six"), 6);
        assert_eq!(words(&agents), "six");
        // An end during the lock is never announced, even later.
        agents.veil(true);
        assert!(agents.update(call("a", Step::Done), 7).is_none());
        agents.veil(false);
        assert!(agents.visible(8).is_none());
        // Not followed: nothing is kept.
        agents.follow(Antigravity, false);
        assert!(agents.update(ask("a", "seven"), 9).is_none());
        assert!(agents.tasks.is_empty());
    }
    /// Two that push each other out would come back at each call.
    #[test]
    fn a_crowd_of_antigravity_waits_for_a_place() {
        let mut agents = antigravity();
        for i in 0..SESSIONS {
            agents.update(ask(&format!("s{i}"), "one"), 0);
        }
        let before = format!("{agents:?}");
        for now in 0..100 {
            assert!(agents.update(ask("late", "two"), now).is_none());
        }
        assert_eq!(format!("{agents:?}"), before);
        assert!(agents.update(call("late", Step::Done), 100).is_none());
        // The others still have their own places.
        agents.follow(Claude, true);
        agents.update(Event::new(Claude, "c", Step::Start(None)).unwrap(), 100);
        assert_eq!(agents.tasks.len(), SESSIONS + 1);
        // One leaves, at its end or when it is lost: the next call gets in.
        assert!(agents.update(call("s3", Step::Done), 101).is_some());
        agents.update(ask("late", "two"), 102);
        assert_eq!(agents.visible(103).unwrap().words(), "two");
        agents.update(ask("later", "three"), 103);
        assert_eq!(agents.visible(103).unwrap().words(), "two");
        agents.update(ask("later", "three"), EXPIRY);
        assert_eq!(agents.visible(EXPIRY).unwrap().words(), "three");
    }
}
