//! The coding assistants Nox can follow, and all that differs between them.
//! What follows a task, a file or a message is the same code for each.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Assistant {
    Claude,
    Codex,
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
    /// What its shell runs, before the place of Nox and after it. Changing one
    /// byte would disown the hooks that users already have.
    pub command: [&'static str; 2],
    /// Whether it remembers the approval of a hook by its place in the file.
    /// Connecting then moves nothing: it corrects and adds, but never removes.
    pub placed: bool,
    /// The file that holds its hooks, from the folder of the user.
    pub file: &'static str,
    /// Whether Nox may make the folder of that file.
    pub make: bool,
    /// What the file held before the last change, in the folder of Nox.
    pub copy: &'static str,
    /// Said once its hooks are in the file.
    pub added: &'static str,
    /// The installed app that gives its icon.
    pub app: &'static str,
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
    // The shell stays until the end: a copy of Nox that is damaged or killed
    // would otherwise answer with its own code and words, and one code blocks
    // the prompt.
    command: ["exec >/dev/null 2>&1; test ! -x ", " --hook claude; exit 0"],
    placed: false,
    file: ".claude/settings.json",
    make: true,
    copy: "claude-settings-backup.json",
    added: "Connected",
    app: "com.anthropic.claudefordesktop",
    on: "ClaudeCode",
    prompt: "ClaudePrompt",
};
const CODEX: Facts = Facts {
    name: "Codex",
    working: "Codex, working",
    word: "codex",
    events: &["UserPromptSubmit", "Stop", "Interrupt", "SessionEnd"],
    // The same for Codex, which runs it in the login shell of the user: only
    // words that they all read alike, so no `exec` for the output.
    command: ["test ! -x ", " --hook codex >/dev/null 2>&1; exit 0"],
    placed: true,
    file: ".codex/hooks.json",
    make: false,
    copy: "codex-hooks-backup.json",
    // Nox cannot know whether the user approved them, and never asks.
    added: "Hooks added. They need your approval in Codex.",
    app: "com.openai.codex",
    on: "Codex",
    prompt: "CodexPrompt",
};
impl Assistant {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];
    pub fn facts(self) -> &'static Facts {
        match self {
            Self::Claude => &CLAUDE,
            Self::Codex => &CODEX,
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
            |f| f.app,
            |f| f.on,
            |f| f.prompt,
        ];
        for get in all {
            assert_ne!(get(&CLAUDE), get(&CODEX));
        }
        for who in Assistant::ALL {
            assert_eq!(Assistant::of(who.facts().word), Some(who));
        }
        for word in ["", "Codex", "codex ", "claude\n", "gemini"] {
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
