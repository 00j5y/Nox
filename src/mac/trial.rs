//! The part of `--smoke` that follows each assistant: a real hook through the
//! real socket, then the hooks added to a file and removed from it. Invented text
//! only. Never opens the file of an assistant, never changes the settings of Nox.
use super::assistant::{folder, keep, listen, user};
use super::*;
use nox::assistant::{Origin, Source};
use nox::{activity::NoticeKind, hooks, patch};
use std::fs::{self, DirBuilder, Permissions};
use std::io::{Error, ErrorKind, Result, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Listens like the app does, then waits for the hooks away from the main thread.
pub(super) fn start(d: &Delegate) {
    let folder = folder().expect("a folder for this user");
    let free = match listen(&folder) {
        Ok(host) => {
            d.ivars().hooks.replace(Some(host));
            let mut deck = d.ivars().deck.borrow_mut();
            for who in Assistant::ALL {
                deck.follow(who, true)
            }

            true
        }
        // Another Nox is open: it keeps its socket and hears nothing from here.
        Err(e) if e.kind() == ErrorKind::AddrInUse => false,
        Err(e) => panic!("cannot listen to the hooks: {e}"),
    };
    thread::spawn(move || {
        let done = path().and_then(|app| {
            let mut done = Vec::new();
            for who in Assistant::ALL {
                edit(who, &app)?;
                if free {
                    done.push(follow(who.into(), &app)?)
                }
            }
            // The same, started from each app that leaves its mark.
            for from in Origin::ALL.into_iter().filter(|_| free) {
                for &(who, _) in from.facts().marks {
                    let from = Some(from);
                    done.push(follow(Source { who, from }, &app)?)
                }
            }
            if !free {
                done.push("skipped, another Nox listens".into())
            }
            Ok::<_, Error>(done.join(" | "))
        });
        dispatch2::DispatchQueue::main().exec_async(|| {
            println!(
                "NOX_SMOKE_HOOKS {}",
                done.expect("the hooks of each assistant")
            );
            controller::with_owner(|d| {
                d.ivars().hooks.take();
                // SAFETY: this gallery-only selector has one nullable object parameter.
                unsafe { d.performSelector_withObject_afterDelay(sel!(noxSmoke:), None, 0.) }
            })
        })
    });
}

/// Where this program is, from the root.
fn path() -> Result<String> {
    let path = fs::canonicalize(std::env::current_exe()?)?;
    let text = path.into_os_string().into_string();
    text.map_err(|_| Error::other("a path in UTF-8 is needed"))
}
/// A task starts, shows, ends and is announced. Says how long each hook took.
/// The one that runs before each call also gets, five times, an input that
/// nobody closes: the shortest and the longest time are shown.
fn follow(source: Source, app: &str) -> Result<String> {
    let line = hooks::command(source.who, app);
    let runs = |d: &Deck| {
        let task = d.agents.visible(controller::now());
        task.is_some_and(|t| t.source() == source)
    };
    // Only said when a known task ends.
    let over = |d: &Deck| {
        let said = d.banner.as_ref();
        said.is_some_and(|b| b.kind == NoticeKind::Agent(source))
    };
    let facts = source.who.facts();
    let start = hook(source, &line, facts.events[0], true)?;
    seen(runs, "start", start)?;
    let mut held = String::new();
    if facts.repeats {
        // Only shown: a busy Mac must not fail here.
        let mut times = Vec::new();
        for _ in 0..5 {
            times.push(hook(source, &line, facts.events[0], false)?)
        }
        times.sort();
        held = format!(", held {:.0?} to {:.0?}", times[0], times[4])
    }
    let end = hook(source, &line, "Stop", true)?;
    seen(over, "end", end)?;
    Ok(format!(
        "{}: start {start:.0?}{held}, end {end:.0?}",
        source.words()
    ))
}
/// Runs the line written in the file. Codex would use the login shell of the user.
fn hook(source: Source, line: &str, event: &str, close: bool) -> Result<Duration> {
    let who = source.who;
    let mut shell = Command::new("/bin/sh");
    if let Some(name) = who.facts().mark {
        // Never the one this program may have been given.
        shell.env_remove(name);
        let marks = source.from.iter().flat_map(|from| from.facts().marks);
        shell.envs(
            marks
                .filter(|(by, _)| *by == who)
                .map(|(_, text)| (name, text)),
        );
    }
    let begin = Instant::now();
    let mut child = shell
        .args(["-c", line])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (text, answer) = match who {
        Assistant::Antigravity => (
            format!(
                r#"{{"conversationId":"smoke","hookEventName":"{event}","lastUserInput":"Paint the fence","fullyIdle":true}}"#
            ),
            "{}",
        ),
        Assistant::Claude | Assistant::Codex => (
            format!(
                r#"{{"session_id":"smoke","hook_event_name":"{event}","prompt":"Paint the fence"}}"#
            ),
            "",
        ),
    };
    let mut input = child.stdin.take();
    if let Some(input) = &mut input {
        input.write_all(text.as_bytes())?
    }
    // Closed at once: the hook reads up to the end.
    if close {
        input.take();
    }
    while child.try_wait()?.is_none() {
        if begin.elapsed() > Duration::from_secs(5) {
            child.kill()?;
            child.wait()?;
            return Err(Error::other("a hook did not end"));
        }
        thread::sleep(Duration::from_millis(2))
    }
    let time = begin.elapsed();
    let out = child.wait_with_output()?;
    if !out.status.success() || out.stdout != answer.as_bytes() || !out.stderr.is_empty() {
        return Err(Error::other(
            "a hook must succeed and say nothing of its own",
        ));
    }
    Ok(time)
}
/// Looks at the display for two seconds at most.
fn seen(check: impl Fn(&Deck) -> bool + Sync, step: &str, time: Duration) -> Result<()> {
    for _ in 0..100 {
        let mut yes = false;
        dispatch2::DispatchQueue::main()
            .exec_sync(|| controller::with_owner(|d| yes = check(&d.ivars().deck.borrow())));
        if yes {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20))
    }
    Err(Error::other(format!(
        "the {step} did not show, hook of {time:.0?}"
    )))
}

/// Adds the hooks to a new file and removes them: same bytes, same rights, and
/// each time a copy of what the file held, beside it and never in its real place.
fn edit(who: Assistant, app: &str) -> Result<()> {
    let folder = std::env::temp_dir().join(format!("nox-smoke-{}", std::process::id()));
    // Fails if the name is taken: only what was made here is removed.
    DirBuilder::new().mode(0o700).create(&folder)?;
    let done = there_and_back(who, &folder.join("settings.json"), app);
    fs::remove_dir_all(&folder)?;
    done
}
fn there_and_back(who: Assistant, file: &Path, app: &str) -> Result<()> {
    // For Antigravity, "hooks" is only the entry of someone else.
    const TEXT: &str = "{\r\n\t\"model\": \"invented\",\n  \"hooks\": {\"Stop\": [ ]}\n}";
    const NAME: &str = "local.nox.smoke";
    const RIGHT: &str = "everyone allow read";
    fs::write(file, TEXT)?;
    fs::set_permissions(file, Permissions::from_mode(0o640))?;
    let run = |tool: &str, words: &[&str]| {
        let out = Command::new(tool).args(words).arg(file).output()?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let failed = || Error::other(format!("{tool} failed"));
        out.status.success().then_some(text).ok_or_else(failed)
    };
    run("/usr/bin/xattr", &["-w", NAME, "kept"])?;
    run("/bin/chmod", &["+a", RIGHT])?;
    let check = |on: bool| {
        let list = run("/bin/ls", &["-l@e"])?;
        let mode = fs::metadata(file)?.permissions().mode() & 0o7777;
        let kept = list.contains(NAME) && list.contains(RIGHT) && mode == 0o640;
        let text = fs::read_to_string(file)?;
        let right = hooks::connected(who, &text, app) == Ok(on) && (on || text == TEXT);
        let wrong = || Error::other(format!("rights kept: {kept}, text right: {right}"));
        (kept && right).then_some(()).ok_or_else(wrong)
    };
    let copy = file.with_file_name("Nox").join("copy.json");
    let copied = |text: &str| {
        let list = Command::new("/bin/ls").arg("-le").arg(&copy).output()?;
        let open = String::from_utf8_lossy(&list.stdout).contains(RIGHT);
        let mode = fs::metadata(&copy)?.permissions().mode() & 0o7777;
        let closed = list.status.success() && !open && mode == 0o600;
        let same = fs::read(&copy)? == text.as_bytes();
        let wrong = || Error::other(format!("copy closed: {closed}, same bytes: {same}"));
        (closed && same).then_some(()).ok_or_else(wrong)
    };
    let said = |why: hooks::Refusal| Error::other(why.text());
    check(false)?;
    let connect = |text: &str| hooks::connect(who, text, app);
    patch::change(file, &copy, user(), who.facts().make, keep, connect).map_err(said)?;
    check(true)?;
    copied(TEXT)?;
    let text = fs::read_to_string(file)?;
    let disconnect = |text: &str| hooks::disconnect(who, text);
    patch::change(file, &copy, user(), who.facts().make, keep, disconnect).map_err(said)?;
    check(false)?;
    copied(&text)
}
