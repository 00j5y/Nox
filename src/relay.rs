//! The private channel between a short-lived hook and the app: a socket in a
//! folder only this user can enter. One small message per connection, one
//! connection read at a time, the others wait in the kernel's own bounded line.
use crate::agent::{Event, INPUT, MESSAGE};
use crate::assistant::Source;
use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

/// A sender that says nothing is dropped after this.
const PATIENCE: Duration = Duration::from_millis(150);
/// Whether the process at the other end belongs to the same user.
pub type Trust = fn(&UnixStream) -> bool;
/// Sets how long a read may wait.
type Delay = fn(&UnixStream, Option<Duration>) -> io::Result<()>;

pub fn socket(folder: &Path) -> PathBuf {
    folder.join("agent.sock")
}

/// The listening end, closed and removed when dropped.
pub struct Host {
    path: PathBuf,
    file: (u64, u64),
    closed: Arc<AtomicBool>,
}
impl Host {
    /// Listens in `folder`, created for `user` alone. Every event is given to
    /// `each`, on a thread that sleeps in the kernel between two messages.
    pub fn open(
        folder: &Path,
        user: u32,
        trust: Trust,
        each: impl Fn(Event) + Send + 'static,
    ) -> io::Result<Self> {
        own(folder, user)?;
        let path = socket(folder);
        reclaim(&path, user)?;
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        let file = identity(&path)?;
        let closed = Arc::new(AtomicBool::new(false));
        let host = Self {
            path,
            file,
            closed: closed.clone(),
        };
        thread::Builder::new()
            .name("relay".into())
            .stack_size(256 << 10)
            .spawn(move || serve(&listener, &closed, trust, each))?;
        Ok(host)
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        // Only our own socket, never what another copy of the app opened since.
        if identity(&self.path).is_ok_and(|file| file == self.file) {
            // The thread waits for a visit: this one tells it to leave.
            let _ = UnixStream::connect(&self.path);
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn identity(path: &Path) -> io::Result<(u64, u64)> {
    fs::symlink_metadata(path).map(|m| (m.dev(), m.ino()))
}
/// Makes the folder, or checks that the one found is ours and closed to others.
pub(crate) fn own(folder: &Path, user: u32) -> io::Result<()> {
    match DirBuilder::new().mode(0o700).create(folder) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e),
        _ => {}
    }
    let found = fs::symlink_metadata(folder)?;
    if !found.is_dir() || found.uid() != user {
        return Err(ErrorKind::PermissionDenied.into());
    }
    if found.mode() & 0o777 != 0o700 {
        fs::set_permissions(folder, Permissions::from_mode(0o700))?
    }
    Ok(())
}
/// Removes the socket of a copy that crashed. Anything else is left alone.
fn reclaim(path: &Path, user: u32) -> io::Result<()> {
    let found = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        found => found?,
    };
    if !found.file_type().is_socket() || found.uid() != user {
        return Err(ErrorKind::AlreadyExists.into());
    }
    match UnixStream::connect(path) {
        Ok(_) => Err(ErrorKind::AddrInUse.into()),
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(path),
        Err(e) => Err(e),
    }
}
fn serve(listener: &UnixListener, closed: &AtomicBool, trust: Trust, each: impl Fn(Event)) {
    let mut failures = 0;
    loop {
        let visit = listener.accept();
        if closed.load(Ordering::Acquire) {
            return;
        }
        match visit {
            Ok((stream, _)) => {
                failures = 0;
                let event = trust(&stream).then(|| hear(&stream)).flatten();
                // The sender leaves before the display takes its time.
                drop(stream);
                if let Some(event) = event {
                    each(event)
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            // Never a busy loop when the system has nothing left to give.
            Err(_) if failures < 5 => {
                failures += 1;
                thread::sleep(Duration::from_secs(1))
            }
            Err(_) => return,
        }
    }
}
/// The message of one connection, complete, short enough and in time.
fn hear(stream: &UnixStream) -> Option<Event> {
    let mut raw = Vec::with_capacity(MESSAGE + 1);
    let end = Instant::now() + PATIENCE;
    until(stream, end, UnixStream::set_read_timeout, &mut raw).then(|| Event::open(&raw))?
}
/// Reads up to the end. False when it is late or longer than a message.
fn until(mut stream: &UnixStream, end: Instant, delay: Delay, raw: &mut Vec<u8>) -> bool {
    let mut part = [0; MESSAGE + 1];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        // macOS refuses a delay once the other end has left. All it sent is
        // here: read that, and never wait without a delay.
        if delay(stream, Some(left)).is_err() && stream.set_nonblocking(true).is_err() {
            return false;
        }
        match stream.read(&mut part) {
            Ok(0) => return true,
            Ok(n) if raw.len() + n <= MESSAGE => raw.extend_from_slice(&part[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            _ => return false,
        }
    }
}

/// The whole work of a hook: reads what it is given, tells the app, and is back
/// within `limit` whatever happens. It never says whether anyone listened.
pub fn tell(
    source: impl Into<Source>,
    input: impl Read + Send + 'static,
    words: impl FnOnce() -> bool + Send + 'static,
    path: PathBuf,
    trust: Trust,
    limit: Duration,
) {
    let end = Instant::now() + limit;
    let source = source.into();
    // On virtual Macs, waiting on a channel ended late and reading a socket
    // did not. Without the two sockets nothing is sent: never an endless wait.
    let Ok((done, wait)) = UnixStream::pair() else {
        return;
    };
    let work = move || {
        let _done = done;
        let mut raw = Vec::new();
        let read = input.take(INPUT as u64 + 1).read_to_end(&mut raw);
        if read.is_ok()
            && let Some(event) = Event::read(source, &raw, words())
        {
            let _ = send(&path, trust, &event);
        }
    };
    if thread::Builder::new().spawn(work).is_ok() {
        // Ends at once when the thread does, since nothing is ever written.
        until(&wait, end, UnixStream::set_read_timeout, &mut Vec::new());
    }
}
fn send(path: &Path, trust: Trust, event: &Event) -> io::Result<()> {
    let mut stream = UnixStream::connect(path)?;
    if !trust(&stream) {
        return Err(ErrorKind::PermissionDenied.into());
    }
    stream.set_write_timeout(Some(PATIENCE))?;
    stream.write_all(event.message().as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    // Stay until the app has looked at who is calling, not a moment more.
    let end = Instant::now() + PATIENCE;
    until(&stream, end, UnixStream::set_read_timeout, &mut Vec::new());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::Step;
    use crate::assistant::{
        Assistant::{Antigravity, Claude, Codex},
        Origin,
    };
    use std::sync::{atomic::AtomicU32, mpsc};

    /// A folder of its own for each test, gone with it.
    struct Place(PathBuf);
    impl Place {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let name = format!(
                "nox-relay-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let place = Self(std::env::temp_dir().join(name));
            let _ = fs::remove_dir_all(&place.0);
            DirBuilder::new().mode(0o700).create(&place.0).unwrap();
            place
        }
        fn user(&self) -> u32 {
            fs::metadata(&self.0).unwrap().uid()
        }
        fn folder(&self) -> PathBuf {
            self.0.join("nox")
        }
        fn open(&self, trust: Trust) -> io::Result<(Host, Events)> {
            let (send, events) = mpsc::channel();
            let each = move |event| drop(send.send(event));
            Ok((
                Host::open(&self.folder(), self.user(), trust, each)?,
                events,
            ))
        }
        fn tell(&self, input: &str, words: bool) -> Duration {
            self.hook(io::Cursor::new(input.to_owned()), words, |_| true)
        }
        fn hook(&self, input: impl Read + Send + 'static, words: bool, trust: Trust) -> Duration {
            let start = Instant::now();
            tell(
                Claude,
                input,
                move || words,
                socket(&self.folder()),
                trust,
                LIMIT,
            );
            start.elapsed()
        }
    }
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    const LIMIT: Duration = Duration::from_millis(200);
    const SOON: Duration = Duration::from_secs(5);
    const QUIET: Duration = Duration::from_millis(100);
    type Events = mpsc::Receiver<Event>;
    const START: &str =
        r#"{"session_id":"s1","hook_event_name":"UserPromptSubmit","prompt":"Plan a trip"}"#;
    const STOP: &str = r#"{"session_id":"s1","hook_event_name":"Stop"}"#;
    fn start(words: Option<&str>) -> Event {
        Event::new(Claude, "s1", Step::Start(words.map(Into::into))).unwrap()
    }
    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o777
    }
    /// What the app makes of these bytes on one connection, known within `wait`.
    fn visit(place: &Place, events: &Events, raw: &[u8], wait: Duration) -> Option<Event> {
        let mut stream = UnixStream::connect(socket(&place.folder())).unwrap();
        let _ = stream.write_all(raw);
        let _ = stream.shutdown(std::net::Shutdown::Write);
        events.recv_timeout(wait).ok()
    }

    #[test]
    fn a_hook_reaches_the_app() {
        let place = Place::new();
        let (host, events) = place.open(|_| true).unwrap();
        assert_eq!(mode(&place.folder()), 0o700);
        assert_eq!(mode(&socket(&place.folder())), 0o600);
        place.tell(START, true);
        assert_eq!(events.recv_timeout(SOON), Ok(start(Some("Plan a trip"))));
        place.tell(START, false);
        assert_eq!(events.recv_timeout(SOON), Ok(start(None)));
        place.tell(STOP, true);
        assert_eq!(
            events.recv_timeout(SOON),
            Ok(Event::new(Claude, "s1", Step::Done).unwrap())
        );
        // Turned off: the socket goes, and so does the thread with its sender.
        drop(host);
        assert!(!socket(&place.folder()).exists());
        assert_eq!(
            events.recv_timeout(SOON),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        place.tell(START, true);
    }
    /// The same words, the same session: only the hook says who calls.
    #[test]
    fn each_hook_speaks_for_its_own_assistant() {
        let place = Place::new();
        let (_host, events) = place.open(|_| true).unwrap();
        for who in [Codex, Claude] {
            let input = io::Cursor::new(START);
            let path = socket(&place.folder());
            tell(who, input, || false, path, |_| true, SOON);
            let event = Event::new(who, "s1", Step::Start(None)).unwrap();
            assert_eq!(events.recv_timeout(SOON), Ok(event));
        }
    }
    /// Only a word that Nox chose arrives, never what was read.
    #[test]
    fn a_hook_says_which_app_started_its_assistant() {
        let place = Place::new();
        let (_host, events) = place.open(|_| true).unwrap();
        for (who, mark, app) in [
            (Claude, "t3-code", Origin::T3Code),
            (Codex, "T3 Code", Origin::T3Code),
            (Claude, "openbot", Origin::OpenBot),
        ] {
            let word = who.facts().word;
            let marked = format!("{word}+{}", app.facts().word);
            for (left, from, sent) in [(mark, Some(app), &*marked), ("private", None, word)] {
                let source = Source::marked(who, |_| Some(left.into()));
                let input = io::Cursor::new(START);
                let path = socket(&place.folder());
                tell(source, input, || false, path, |_| true, SOON);
                let event = Event::new(Source { who, from }, "s1", Step::Start(None)).unwrap();
                assert_eq!(event.message(), format!("nox-agent 2 {sent} start s1"));
                // The word of OpenBot happens to be spelled like its mark.
                assert!(app == Origin::OpenBot && from.is_some() || !sent.contains(left));
                assert_eq!(events.recv_timeout(SOON), Ok(event));
            }
        }
    }
    /// The hook ends its program: what is not sent by then never is.
    #[test]
    fn a_hook_stays_until_its_message_is_read() {
        let place = Place::new();
        own(&place.folder(), place.user()).unwrap();
        let app = UnixListener::bind(socket(&place.folder())).unwrap();
        let read = Arc::new(AtomicBool::new(false));
        let done = read.clone();
        let app = thread::spawn(move || {
            let (stream, _) = app.accept().unwrap();
            let event = hear(&stream);
            // An app that is a little slow to answer.
            thread::sleep(PATIENCE / 5);
            done.store(true, Ordering::Release);
            event
        });
        let path = socket(&place.folder());
        tell(
            Claude,
            io::Cursor::new(START),
            || true,
            path,
            |_| true,
            SOON,
        );
        assert!(read.load(Ordering::Acquire), "it left before the end");
        assert_eq!(app.join().unwrap(), Some(start(Some("Plan a trip"))));
    }
    /// Long before the limit, whether the app has answered or the work has failed.
    #[test]
    fn a_hook_leaves_as_soon_as_its_work_ends() {
        let place = Place::new();
        let (_host, events) = place.open(|_| true).unwrap();
        for fails in [false, true] {
            let since = Instant::now();
            let words = move || !fails || panic!("invented");
            let path = socket(&place.folder());
            tell(Claude, io::Cursor::new(START), words, path, |_| true, SOON);
            assert!(since.elapsed() < SOON / 2, "{fails}");
            let wait = if fails { QUIET } else { SOON };
            assert_eq!(events.recv_timeout(wait).is_ok(), !fails);
        }
    }
    #[test]
    fn a_hook_never_waits_for_the_app() {
        // Nobody there: back at once.
        let place = Place::new();
        assert!(place.tell(START, true) < LIMIT);
        // A frozen app: the message waits in line, the hook does not.
        own(&place.folder(), place.user()).unwrap();
        let frozen = UnixListener::bind(socket(&place.folder())).unwrap();
        assert!(place.tell(START, true) < LIMIT * 3 / 2);
        drop(frozen);
        // A caller that never closes the input.
        let (_open, input) = UnixStream::pair().unwrap();
        assert!(place.hook(input, true, |_| true) < LIMIT * 3 / 2);
    }
    /// Before each call to the model, so with the limit that is really used.
    #[test]
    fn antigravity_is_never_held_up() {
        let limit = Duration::from_millis(Antigravity.facts().limit);
        assert!(limit <= Duration::from_millis(100), "{limit:?}");
        let most = Duration::from_millis(150);
        let input = r#"{"hookEventName":"PreInvocation","conversationId":"s1","lastUserInput":"Plan a trip"}"#;
        let place = Place::new();
        let go = |input: Box<dyn Read + Send>| {
            let start = Instant::now();
            let path = socket(&place.folder());
            tell(Antigravity, input, || true, path, |_| true, limit);
            start.elapsed()
        };
        // The system may end a wait late, never early: one try in time is
        // enough, out of five at most, and none may last.
        let quick = |case: &str, input: &dyn Fn() -> Box<dyn Read + Send>| {
            let mut times = Vec::new();
            while times.len() < 5 && times.iter().all(|time| *time >= most) {
                times.push(go(input()))
            }
            let last = times.iter().max().unwrap();
            let good = times.iter().any(|time| *time < most) && *last <= Duration::from_secs(1);
            assert!(good, "{case}: {times:?}");
        };
        let text =
            |text: &str| -> Box<dyn Read + Send> { Box::new(io::Cursor::new(text.to_owned())) };
        // Closed, then silent.
        quick("closed", &|| text(input));
        own(&place.folder(), place.user()).unwrap();
        let silent = UnixListener::bind(socket(&place.folder())).unwrap();
        quick("silent", &|| text(input));
        drop(silent);
        fs::remove_file(socket(&place.folder())).unwrap();
        // Open: it arrives. Nothing else does, and nothing takes longer.
        let (_host, events) = place.open(|_| true).unwrap();
        go(text(input));
        let step = Step::Start(Some("Plan a trip".into()));
        let event = Event::new(Antigravity, "s1", step).unwrap();
        assert_eq!(events.recv_timeout(SOON), Ok(event));
        let long = " ".repeat(INPUT + 1);
        for (case, raw) in [("empty", ""), ("cut", "{"), ("list", "[]"), ("long", &long)] {
            quick(case, &|| text(raw));
        }
        // An input without an end, and one that nobody closes.
        quick("endless", &|| Box::new(io::repeat(b' ')));
        let (_open, input) = UnixStream::pair().unwrap();
        quick("never closed", &|| Box::new(input.try_clone().unwrap()));
        assert!(events.recv_timeout(QUIET).is_err());
    }
    #[test]
    fn a_hook_tells_nothing_to_someone_else() {
        let place = Place::new();
        let (_host, events) = place.open(|_| true).unwrap();
        place.hook(io::Cursor::new(START), true, |_| false);
        assert!(events.recv_timeout(QUIET).is_err());
        for raw in ["", "{", "[]", &" ".repeat(INPUT + 1)] {
            place.tell(raw, true);
        }
        assert!(events.recv_timeout(QUIET).is_err());
    }
    #[test]
    fn the_app_ignores_strangers_and_bad_messages() {
        let place = Place::new();
        let good = start(Some("Hi"));
        {
            let (_host, events) = place.open(|_| false).unwrap();
            assert_eq!(
                visit(&place, &events, good.message().as_bytes(), QUIET),
                None
            );
        }
        let (_host, events) = place.open(|_| true).unwrap();
        let long = format!("{} {}", good.message(), "a".repeat(MESSAGE));
        let twice = format!("{}\nnox-agent 2 claude done s1", good.message());
        for raw in [b"".as_slice(), b"hello", b"\xff\xfe", long.as_bytes()] {
            assert_eq!(visit(&place, &events, raw, QUIET), None);
        }
        // One message per connection: the rest is only words.
        let one = visit(&place, &events, twice.as_bytes(), SOON).unwrap();
        assert_eq!(one, start(Some("Hi nox-agent 2 claude done s1")));
        // A silent caller holds the line for a moment only.
        let silent = UnixStream::connect(socket(&place.folder())).unwrap();
        let since = Instant::now();
        place.tell(STOP, true);
        assert!(events.recv_timeout(SOON).is_ok() && since.elapsed() >= PATIENCE / 2);
        drop(silent);
        assert_eq!(
            visit(&place, &events, good.message().as_bytes(), SOON),
            Some(good)
        );
    }
    #[test]
    fn reading_stops_at_the_size_of_a_message() {
        for (size, whole) in [(MESSAGE, true), (MESSAGE + 1, false), (MESSAGE * 8, false)] {
            let (mut from, to) = UnixStream::pair().unwrap();
            // Apart: the socket may hold less than the largest one.
            let writer = std::thread::spawn(move || from.write_all(&vec![b'a'; size]));
            let mut raw = Vec::new();
            let end = Instant::now() + SOON;
            let read = until(&to, end, UnixStream::set_read_timeout, &mut raw);
            assert_eq!(read, whole, "{size}");
            assert!(raw.len() <= MESSAGE, "{size}");
            drop(to);
            let _ = writer.join().unwrap();
        }
    }
    #[test]
    fn a_whole_message_is_read_after_its_sender_has_left() {
        // What macOS answers then. Linux never does.
        let refused: Delay = |_, _| Err(ErrorKind::InvalidInput.into());
        for delay in [refused, UnixStream::set_read_timeout] {
            for (size, whole) in [(0, true), (MESSAGE, true), (MESSAGE + 1, false)] {
                let (mut from, to) = UnixStream::pair().unwrap();
                from.write_all(&vec![b'a'; size]).unwrap();
                drop(from);
                let mut raw = Vec::new();
                assert_eq!(until(&to, Instant::now() + SOON, delay, &mut raw), whole);
                assert_eq!(raw.len(), if whole { size } else { 0 });
            }
        }
        // Without a delay, a sender that is still there is not waited for.
        let (mut from, to) = UnixStream::pair().unwrap();
        from.write_all(b"half").unwrap();
        let since = Instant::now();
        assert!(!until(&to, since + SOON, refused, &mut Vec::new()));
        assert!(since.elapsed() < SOON / 2);
    }
    #[test]
    fn a_sender_that_left_the_line_is_still_heard() {
        let place = Place::new();
        let (_host, events) = place.open(|_| true).unwrap();
        let path = socket(&place.folder());
        let silent = [(); 2].map(|_| UnixStream::connect(&path).unwrap());
        let mut hook = UnixStream::connect(&path).unwrap();
        let since = Instant::now();
        hook.write_all(start(Some("Hi")).message().as_bytes())
            .unwrap();
        drop(hook);
        assert_eq!(events.recv_timeout(SOON), Ok(start(Some("Hi"))));
        assert!(since.elapsed() >= PATIENCE, "it waited behind the others");
        drop(silent);
    }
    #[test]
    fn only_a_dead_socket_is_replaced() {
        let place = Place::new();
        // Left by a crash.
        own(&place.folder(), place.user()).unwrap();
        drop(UnixListener::bind(socket(&place.folder())).unwrap());
        assert!(socket(&place.folder()).exists());
        let (host, events) = place.open(|_| true).unwrap();
        // A second copy of the app does not take the place of the first.
        let second = place.open(|_| true);
        assert_eq!(second.err().unwrap().kind(), ErrorKind::AddrInUse);
        place.tell(START, false);
        assert_eq!(events.recv_timeout(SOON), Ok(start(None)));
        drop(host);
        // A link or a file found there is neither followed nor removed.
        let target = place.0.join("target");
        fs::write(&target, "mine").unwrap();
        std::os::unix::fs::symlink(&target, socket(&place.folder())).unwrap();
        assert!(place.open(|_| true).is_err());
        assert_eq!(fs::read_to_string(socket(&place.folder())).unwrap(), "mine");
        fs::remove_file(socket(&place.folder())).unwrap();
        fs::write(socket(&place.folder()), "mine").unwrap();
        assert!(place.open(|_| true).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "mine");
    }
    #[test]
    fn the_folder_must_belong_to_the_user_alone() {
        let place = Place::new();
        let elsewhere = place.0.join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, place.folder()).unwrap();
        assert!(place.open(|_| true).is_err());
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        fs::remove_file(place.folder()).unwrap();
        fs::create_dir(place.folder()).unwrap();
        fs::set_permissions(place.folder(), Permissions::from_mode(0o777)).unwrap();
        assert!(own(&place.folder(), place.user() + 1).is_err());
        let _open = place.open(|_| true).unwrap();
        assert_eq!(mode(&place.folder()), 0o700);
    }
}
