//! The part of `--smoke` that follows Claude Code: a real hook through the real
//! socket, then the hooks added to a file and removed from it. Invented text
//! only. Never opens the settings of Claude Code, never changes those of Nox.
use super::claude::{folder, keep, listen, user};
use super::*;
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
            d.ivars().claude.replace(Some(host));
            true
        }
        // Another Nox is open: it keeps its socket and hears nothing from here.
        Err(e) if e.kind() == ErrorKind::AddrInUse => false,
        Err(e) => panic!("cannot listen to the hooks: {e}"),
    };
    thread::spawn(move || {
        let done = path().and_then(|app| {
            edit(&app)?;
            if free {
                follow(&app)
            } else {
                Ok("skipped, another Nox listens".into())
            }
        });
        dispatch2::DispatchQueue::main().exec_async(|| {
            println!("NOX_SMOKE_HOOKS {}", done.expect("Claude Code hooks"));
            controller::with_owner(|d| {
                d.ivars().claude.take();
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
fn follow(app: &str) -> Result<String> {
    let line = hooks::command(app);
    let runs = |d: &Deck| d.agents.visible(controller::now()).is_some();
    // Only said when a known task ends.
    let over = |d: &Deck| {
        let said = d.banner.as_ref();
        said.is_some_and(|b| b.kind == NoticeKind::Agent)
    };
    let start = hook(&line, "UserPromptSubmit")?;
    seen(runs, "start", start)?;
    let end = hook(&line, "Stop")?;
    seen(over, "end", end)?;
    Ok(format!("start {start:.0?}, end {end:.0?}"))
}
/// Runs the line written in the settings, the way Claude Code does.
fn hook(line: &str, event: &str) -> Result<Duration> {
    let begin = Instant::now();
    let mut child = Command::new("/bin/sh")
        .args(["-c", line])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let text = format!(
        r#"{{"session_id":"smoke","hook_event_name":"{event}","prompt":"Paint the fence"}}"#
    );
    // Closed at once: the hook reads up to the end.
    let input = child.stdin.take();
    input.map_or(Ok(()), |mut input| input.write_all(text.as_bytes()))?;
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
    if !out.status.success() || !out.stdout.is_empty() || !out.stderr.is_empty() {
        return Err(Error::other("a hook must succeed without a word"));
    }
    Ok(time)
}
/// Looks at the display for two seconds at most.
fn seen(check: fn(&Deck) -> bool, step: &str, time: Duration) -> Result<()> {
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
fn edit(app: &str) -> Result<()> {
    let folder = std::env::temp_dir().join(format!("nox-smoke-{}", std::process::id()));
    // Fails if the name is taken: only what was made here is removed.
    DirBuilder::new().mode(0o700).create(&folder)?;
    let done = there_and_back(&folder.join("settings.json"), app);
    fs::remove_dir_all(&folder)?;
    done
}
fn there_and_back(file: &Path, app: &str) -> Result<()> {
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
        let right = hooks::connected(&text, app) == Ok(on) && (on || text == TEXT);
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
    let connect = |text: &str| hooks::connect(text, app);
    patch::change(file, &copy, user(), keep, connect).map_err(said)?;
    check(true)?;
    copied(TEXT)?;
    let text = fs::read_to_string(file)?;
    patch::change(file, &copy, user(), keep, hooks::disconnect).map_err(said)?;
    check(false)?;
    copied(&text)
}
