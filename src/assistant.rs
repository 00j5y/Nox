//! The coding assistants Nox can follow, and all that differs between them.
//! What follows a task, a file or a message is the same code for each.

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
    /// Nox 0.2.0 wrote these on the Mac of its users.
    #[test]
    fn what_is_installed_for_claude_code_keeps_its_place() {
        let f = Assistant::Claude.facts();
        assert_eq!((f.on, f.prompt), ("ClaudeCode", "ClaudePrompt"));
        assert_eq!(f.file, ".claude/settings.json");
        assert_eq!(f.copy, "claude-settings-backup.json");
    }
}
