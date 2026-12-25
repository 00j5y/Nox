//! The coding assistants Nox can follow, and all that differs between them.
//! What follows a task, a file or a message is the same code for each.
use std::ffi::OsString;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Assistant {
    Claude,
    Codex,
    Antigravity,
}
/// One assistant, for the user, for its own files and for the settings of Nox.
pub struct Facts {
    pub name: &'static str,
    /// Spoken while it works.
    pub working: &'static str,
    /// After `--hook` in the command, and in each message to the app.
    pub word: &'static str,
    /// What says when a turn starts and ends. Nothing else is asked for.
    pub events: &'static [&'static str],
    /// Whether the start is told again before each call to the model.
    pub repeats: bool,
    /// The key of its file that holds these events.
    pub root: &'static str,
    /// Whether that key is an entry for Nox alone, whose events hold the hooks
    /// themselves. Otherwise all share it, and each hook comes in a group.
    pub named: bool,
    /// What its shell runs, before the place of Nox and after it. Changing one
    /// byte would disown the hooks that users already have.
    pub command: [&'static str; 2],
    /// Whether a hook keeps its place in the file: an approval can depend on it,
    /// or the user can have put more around it. Connecting then moves nothing:
    /// it corrects and adds, but never removes.
    pub placed: bool,
    /// How long the hook may last once started, in milliseconds.
    pub limit: u64,
    /// The file that holds its hooks, from the folder of the user.
    pub file: &'static str,
    /// Whether Nox may make the folder of that file.
    pub make: bool,
    /// What the file held before the last change, in the folder of Nox.
    pub copy: &'static str,
    /// Said once its hooks are in the file.
    pub added: &'static str,
    /// The installed app that gives its icon, the first one found.
    pub apps: &'static [&'static str],
    /// The variable where an app that runs it leaves its mark. Its hooks get it too.
    pub mark: Option<&'static str>,
    /// Setting: follow it.
    pub on: &'static str,
    /// Setting: show the prompt.
    pub prompt: &'static str,
}
const CLAUDE: Facts = Facts {
    name: "Claude Code",
    working: "Claude Code, working",
    word: "claude",
    events: &[
        "UserPromptSubmit",
        "Stop",
        "StopFailure",
        "Interrupt",
        "SessionEnd",
    ],
    repeats: false,
    root: "hooks",
    named: false,
    // The shell stays until the end: a copy of Nox that is damaged or killed
    // would otherwise answer with its own code and words, and one code blocks
    // the prompt.
    command: ["exec >/dev/null 2>&1; test ! -x ", " --hook claude; exit 0"],
    placed: false,
    limit: 150,
    file: ".claude/settings.json",
    make: true,
    copy: "claude-settings-backup.json",
    added: "Connected",
    apps: &["com.anthropic.claudefordesktop"],
    mark: Some("CLAUDE_CODE_ENTRYPOINT"),
    on: "ClaudeCode",
    prompt: "ClaudePrompt",
};
const CODEX: Facts = Facts {
    name: "Codex",
    working: "Codex, working",
    word: "codex",
    events: &["UserPromptSubmit", "Stop", "Interrupt", "SessionEnd"],
    repeats: false,
    root: "hooks",
    named: false,
    // The same for Codex, which runs it in the login shell of the user: only
    // words that they all read alike, so no `exec` for the output.
    command: ["test ! -x ", " --hook codex >/dev/null 2>&1; exit 0"],
    placed: true,
    limit: 150,
    file: ".codex/hooks.json",
    make: false,
    copy: "codex-hooks-backup.json",
    // Nox cannot know whether the user approved them, and never asks.
    added: "Hooks added. They need your approval in Codex.",
    apps: &["com.openai.codex"],
    mark: Some("CODEX_INTERNAL_ORIGINATOR_OVERRIDE"),
    on: "Codex",
    prompt: "CodexPrompt",
};
const ANTIGRAVITY: Facts = Facts {
    name: "Antigravity",
    working: "Antigravity, working",
    word: "antigravity",
    events: &["PreInvocation", "Stop"],
    repeats: true,
    root: "nox",
    named: true,
    // It reads JSON and waits before each call to the model. The shell answers
    // first and alone, "nothing to say", whatever then happens to Nox.
    command: [
        "printf '{}'; exec >/dev/null 2>&1; test ! -x ",
        " --hook antigravity; exit 0",
    ],
    placed: true,
    // The shell and the start of Nox count too, for 150 in all.
    limit: 100,
    file: ".gemini/config/hooks.json",
    make: false,
    copy: "antigravity-hooks-backup.json",
    added: "Connected",
    apps: &["com.google.antigravity", "com.google.antigravity-ide"],
    mark: None,
    on: "Antigravity",
    prompt: "AntigravityPrompt",
};
impl Assistant {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Antigravity];
    pub fn facts(self) -> &'static Facts {
        match self {
            Self::Claude => &CLAUDE,
            Self::Codex => &CODEX,
            Self::Antigravity => &ANTIGRAVITY,
        }
    }
    /// From its word, written exactly.
    pub fn of(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|who| who.facts().word == word)
    }
}

/// An app that runs assistants for the user. Only the name and the icon of a
/// task come from it: hooks, settings and sessions stay with the assistant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    T3Code,
    OpenBot,
}
/// One of these apps, for the user and in each message.
pub struct Host {
    pub name: &'static str,
    /// Spoken while a task runs.
    pub working: &'static str,
    /// After the one of the assistant in the message. The mark itself never leaves.
    pub word: &'static str,
    /// The mark it leaves on each assistant it runs, to the letter.
    pub marks: &'static [(Assistant, &'static str)],
    /// The installed app that gives its icon, the first one found.
    pub apps: &'static [&'static str],
}
const T3_CODE: Host = Host {
    name: "T3 Code",
    working: "T3 Code, working",
    word: "t3code",
    marks: &[
        (Assistant::Claude, "t3-code"),
        (Assistant::Codex, "T3 Code"),
    ],
    apps: &["com.t3tools.t3code"],
};
const OPENBOT: Host = Host {
    name: "OpenBot",
    working: "OpenBot, working",
    word: "openbot",
    marks: &[(Assistant::Claude, "openbot")],
    apps: &["app.openbot.desktop"],
};
impl Origin {
    pub const ALL: [Self; 2] = [Self::T3Code, Self::OpenBot];
    pub fn facts(self) -> &'static Host {
        match self {
            Self::T3Code => &T3_CODE,
            Self::OpenBot => &OPENBOT,
        }
    }
}

/// Who works on a task, and the app that started it when it is a known one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Source {
    pub who: Assistant,
    pub from: Option<Origin>,
}
impl From<Assistant> for Source {
    fn from(who: Assistant) -> Self {
        Self { who, from: None }
    }
}
impl Source {
    /// Between the two words of a message. No word holds it, and no space
    /// either: what comes from the user starts later.
    const LINK: char = '+';
    /// For a hook of `who`. `read` is asked for one variable at most, and
    /// anything but a known mark counts as nothing.
    pub fn marked(who: Assistant, read: impl FnOnce(&str) -> Option<OsString>) -> Self {
        let mark = who.facts().mark.and_then(read);
        let left = |o: &Origin| {
            let mut marks = o.facts().marks.iter();
            marks.any(|(by, text)| *by == who && mark.as_ref().is_some_and(|m| m == text))
        };
        let from = Origin::ALL.into_iter().find(left);
        Self { who, from }
    }
    /// From its words, written exactly.
    pub fn of(words: &str) -> Option<Self> {
        let Some((who, app)) = words.split_once(Self::LINK) else {
            return Assistant::of(words).map(Self::from);
        };
        let who = Assistant::of(who)?;
        let known = |o: &Origin| {
            let host = o.facts();
            host.word == app && host.marks.iter().any(|(by, _)| *by == who)
        };
        let from = Some(Origin::ALL.into_iter().find(known)?);
        Some(Self { who, from })
    }
    pub fn words(self) -> String {
        let who = self.who.facts().word;
        match self.from {
            Some(from) => format!("{who}{}{}", Self::LINK, from.facts().word),
            None => who.into(),
        }
    }
    pub fn name(self) -> &'static str {
        self.from
            .map_or(self.who.facts().name, |from| from.facts().name)
    }
    pub fn working(self) -> &'static str {
        self.from
            .map_or(self.who.facts().working, |from| from.facts().working)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_assistant_takes_the_place_of_another() {
        type Get = fn(&Facts) -> &'static str;
        let all: [Get; 8] = [
            |f| f.name,
            |f| f.word,
            |f| f.file,
            |f| f.copy,
            |f| f.command[1],
            |f| f.apps[0],
            |f| f.on,
            |f| f.prompt,
        ];
        for get in all {
            for (i, who) in Assistant::ALL.iter().enumerate() {
                assert_eq!(*who as usize, i);
                for other in &Assistant::ALL[..i] {
                    assert_ne!(get(who.facts()), get(other.facts()));
                }
            }
        }
        for who in Assistant::ALL {
            assert_eq!(Assistant::of(who.facts().word), Some(who));
        }
        for word in ["", "Codex", "codex ", "claude\n", "gemini", "Antigravity"] {
            assert_eq!(Assistant::of(word), None, "{word:?}");
        }
    }
    #[test]
    fn only_the_exact_mark_of_its_own_assistant_counts() {
        use std::os::unix::ffi::OsStringExt;
        let marks = [
            (
                Assistant::Claude,
                Some("CLAUDE_CODE_ENTRYPOINT"),
                &[("t3-code", Origin::T3Code), ("openbot", Origin::OpenBot)][..],
            ),
            (
                Assistant::Codex,
                Some("CODEX_INTERNAL_ORIGINATOR_OVERRIDE"),
                &[("T3 Code", Origin::T3Code)],
            ),
            (Assistant::Antigravity, None, &[]),
        ];
        for (who, variable, own) in marks {
            // What it asks for, and what it makes of the answer.
            let read = |value: Option<OsString>| {
                let mut asked = Vec::new();
                let source = Source::marked(who, |name| {
                    asked.push(name.to_owned());
                    value
                });
                assert_eq!(asked, Vec::from_iter(variable));
                assert_eq!(source.who, who);
                source.from
            };
            let mut others = vec![
                String::new(),
                " ".into(),
                "cli".into(),
                "t3code".into(),
                // OpenBot with a key of its own, then what it says elsewhere.
                "sdk-ts".into(),
                "OpenBot".into(),
                "openbot/0.1.0".into(),
                "a".repeat(1 << 20),
            ];
            for text in ["t3-code", "T3 Code", "openbot"] {
                if let Some((_, from)) = own.iter().find(|(mark, _)| *mark == text) {
                    assert_eq!(read(Some(text.into())), Some(*from), "{who:?}");
                } else {
                    // The one of another assistant.
                    others.push(text.into())
                }
                others.extend([
                    text.to_uppercase(),
                    text.to_lowercase() + " ",
                    format!(" {text}"),
                    format!("{text} "),
                    format!("{text}\n"),
                    format!("{text}\0"),
                    text.repeat(1 << 17),
                ])
            }
            for text in others {
                let start: String = text.chars().take(20).collect();
                assert_eq!(read(Some(text.into())), None, "{who:?} {start:?}");
            }
            for raw in [
                b"\xff\xfe".as_slice(),
                b"t3-code\xff",
                b"T3 Code\xff",
                b"openbot\xff",
            ] {
                assert_eq!(read(Some(OsString::from_vec(raw.into()))), None);
            }
            assert_eq!(read(None), None);
        }
    }
    #[test]
    fn a_source_has_words_and_a_name_of_its_own() {
        for who in Assistant::ALL {
            let f = who.facts();
            let plain = Source::from(who);
            assert_eq!(plain.words(), f.word);
            assert_eq!((plain.name(), plain.working()), (f.name, f.working));
            assert!(!f.word.contains([Source::LINK, ' ']));
            for (i, from) in Origin::ALL.into_iter().enumerate() {
                assert_eq!(from as usize, i);
                let host = from.facts();
                assert!(!host.word.contains([Source::LINK, ' ']));
                assert!(host.name != f.name && host.apps[0] != f.apps[0]);
                for other in Origin::ALL[..i].iter().map(|o| o.facts()) {
                    assert!(host.name != other.name && host.word != other.word);
                    assert!(host.apps[0] != other.apps[0]);
                    assert!(host.marks.iter().all(|mark| !other.marks.contains(mark)));
                }
                let marked = Source {
                    who,
                    from: Some(from),
                };
                assert_eq!((marked.name(), marked.working()), (host.name, host.working));
                // Only what this app can run is read back.
                let runs = host.marks.iter().any(|(by, _)| *by == who);
                assert_eq!(Source::of(&marked.words()), runs.then_some(marked));
            }
            assert_eq!(Source::of(f.word), Some(plain));
        }
        let f = Origin::T3Code.facts();
        assert_eq!((f.name, f.working), ("T3 Code", "T3 Code, working"));
        assert_eq!((f.word, f.apps), ("t3code", &["com.t3tools.t3code"][..]));
        let f = Origin::OpenBot.facts();
        assert_eq!((f.name, f.working), ("OpenBot", "OpenBot, working"));
        assert_eq!((f.word, f.apps), ("openbot", &["app.openbot.desktop"][..]));
    }
    /// Nox 0.2.0 wrote these on the Mac of its users.
    #[test]
    fn what_is_installed_for_claude_code_keeps_its_place() {
        let f = Assistant::Claude.facts();
        assert_eq!((f.on, f.prompt), ("ClaudeCode", "ClaudePrompt"));
        assert_eq!(f.file, ".claude/settings.json");
        assert_eq!(f.copy, "claude-settings-backup.json");
    }
}
