//! One player at a time, chosen by the user and remembered. Fixed AppleScript commands only.
//! Distributed messages are untrusted hints, never commands. Their title and artist
//! are only shown when Music cannot read its own current track.
use super::*;
use cover::Turn;
use nox::{
    activity::Track,
    desk::Style,
    lyrics::{self, Lyrics, Words},
    media::{Hint, Player, Reply, Step, address, artwork, skip, step},
    stage,
};
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_image_io::*;
use std::{
    io::Read,
    process::{Command, Stdio},
};
/// Title and artist: enough to tell one track from the next.
type Key = (String, String);
fn key(track: &Track) -> Key {
    (track.name.clone(), track.artist.clone())
}
type Picture = RefCell<Option<CFRetained<CGImage>>>;
pub(super) struct Transport {
    player: Cell<Option<Player>>,
    epoch: Cell<u64>,
    busy: Cell<bool>,
    dirty: Cell<bool>,
    /// Title and artist of the last signal from Music.
    told: RefCell<Option<Hint>>,
    /// When the reads started to fail.
    failing: Cell<Option<u64>>,
    queued: RefCell<std::collections::VecDeque<Action>>,
    pub(super) status: Cell<&'static str>,
    pub(super) cover: Picture,
    /// Only loaded while the full screen player or the desktop shows it.
    pub(super) large: Picture,
    pub(super) palette: Cell<Option<[[f64; 3]; 3]>>,
    pub(super) turn: Cell<Turn>,
    /// Track of the current cover. The picture is read once per track.
    drawn: RefCell<Option<Key>>,
    /// Side of the large copy in pixels, or zero.
    wide: Cell<i32>,
    pub(super) words: RefCell<Words>,
    spoken: RefCell<Option<Key>>,
}
impl Default for Transport {
    fn default() -> Self {
        Self {
            player: Cell::new(None),
            epoch: Cell::new(0),
            busy: Cell::new(false),
            dirty: Cell::new(false),
            told: RefCell::default(),
            failing: Cell::new(None),
            queued: RefCell::default(),
            status: Cell::new(""),
            cover: RefCell::default(),
            large: RefCell::default(),
            palette: Cell::new(None),
            turn: Cell::new(Turn::Next),
            drawn: RefCell::default(),
            wide: Cell::new(0),
            words: RefCell::default(),
            spoken: RefCell::default(),
        }
    }
}
impl Transport {
    pub(super) fn accent(&self) -> Option<[f64; 3]> {
        self.palette.get().map(|p| stage::accent(p[0]))
    }
    pub(super) fn forget(&self) {
        self.cover.take();
        self.large.take();
        self.palette.set(None);
        self.drawn.take();
    }
    /// A cover drawn for Nox, for photos.
    #[cfg(feature = "gallery")]
    pub(super) fn rehearse(&self, path: &str) {
        self.wide.set(self.wide.get().max(640));
        self.forget();
        if let Ok(bytes) = std::fs::read(path) {
            self.dress(&bytes)
        }
    }
    fn dress(&self, bytes: &[u8]) {
        let small = thumbnail(bytes, 96);
        self.palette.set(small.as_deref().and_then(sample));
        if self.wide.get() > 0 {
            self.large.replace(thumbnail(bytes, self.wide.get()));
        }
        self.cover.replace(small);
    }
}
fn hint(p: Player) -> &'static NSString {
    match p {
        Player::Music => ns_string!("com.apple.Music.playerInfo"),
        Player::Spotify => ns_string!("com.spotify.client.PlaybackStateChanged"),
    }
}
/// The player to follow each time Nox opens. Only its name is kept.
pub(super) fn chosen() -> Option<Player> {
    let id = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("Player"))?;
    let id = id.to_string();
    [Player::Music, Player::Spotify]
        .into_iter()
        .find(|p| p.id() == id)
}
pub(super) fn running(p: Player) -> bool {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(p.id()))
        .count()
        > 0
}
/// Runs a fixed script. Data comes back in source form when `raw` is set.
fn script(p: Player, body: &str, raw: bool, limit: u64) -> Option<String> {
    let id = p.id();
    let source = format!(
        r#"if application id "{id}" is not running then return ""
with timeout of 4 seconds
tell application id "{id}"
{body}
end tell
end timeout"#
    );
    let mut cmd = Command::new("/usr/bin/osascript");
    if raw {
        cmd.args(["-s", "s"]);
    }
    cmd.args(["-e", &source]);
    String::from_utf8(output(cmd, limit)?).ok()
}
/// Output of a system tool, refused past a limit.
fn output(mut cmd: Command, limit: u64) -> Option<Vec<u8>> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut raw = Vec::new();
    let result = child.stdout.take()?.take(limit + 1).read_to_end(&mut raw);
    if result.is_err() || raw.len() as u64 > limit {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    child.wait().ok()?.success().then_some(raw)
}
/// One HTTPS request by the system curl, without cookies, account or redirect.
/// Returns the status and the body. Only called after the user agreed.
fn fetch(url: &str, limit: usize) -> Option<(u16, Vec<u8>)> {
    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args(["-q", "--silent", "--globoff", "--proto", "=https"])
        .args(["--connect-timeout", "5", "--max-time", "12"])
        .args(["--max-filesize", &limit.to_string()])
        .args(["--write-out", "%{http_code}", "--url", url]);
    let mut raw = output(cmd, limit as u64 + 3)?;
    let code = raw.split_off(raw.len().checked_sub(3)?);
    Some((std::str::from_utf8(&code).ok()?.parse().ok()?, raw))
}
/// Lyrics stored in Apple Music, then the online ones once allowed.
fn words(p: Player, track: &Track, online: bool) -> Words {
    let own = || {
        let body = "set sep to ASCII character 31\n\
            return (name of current track) & sep & (lyrics of current track)";
        let raw = script(p, body, false, 65_536)?;
        let (name, text) = raw.split_once('\u{1f}')?;
        // The player may already be on another track.
        let same = track.name.starts_with(name.trim()) || name.starts_with(&track.name);
        same.then(|| Lyrics::lrc(text).or_else(|| Lyrics::plain(text)))?
    };
    let own = (p == Player::Music).then(own).flatten();
    if own.as_ref().is_some_and(|l| l.synced) || !online {
        return own.map_or(Words::Ask, Words::Found);
    }
    let found = match lyrics::address(track).map(|url| fetch(&url, lyrics::REPLY)) {
        Some(Some((200, body))) => lyrics::reply(&String::from_utf8_lossy(&body)),
        Some(Some((404, _))) | None => Words::Missing,
        Some(_) => Words::Offline,
    };
    match (found, own) {
        (Words::Found(l), _) | (_, Some(l)) => Words::Found(l),
        (other, None) => other,
    }
}
struct Wish {
    action: Option<Action>,
    cover: bool,
    online: bool,
    /// Track whose cover is already here.
    have: Option<Key>,
}
fn query(p: Player, wish: Wish) -> Option<(Reply, Option<Vec<u8>>)> {
    let command = match wish.action {
        Some(Action::Prev) => "previous track".into(),
        Some(Action::Main) => "playpause".into(),
        Some(Action::Next) => "next track".into(),
        Some(Action::Seek(percent)) => format!(
            "set player position to ((duration of current track) * {} / {})",
            percent.min(100),
            if p == Player::Spotify { 100000 } else { 100 }
        ),
        Some(Action::Shuffle) => match p {
            Player::Music => "try\nset shuffle enabled to not shuffle enabled\nend try".into(),
            Player::Spotify => "try\nset shuffling to not shuffling\nend try".into(),
        },
        Some(Action::Repeat) => match p {
            Player::Music => r#"try
if song repeat is off then
set song repeat to all
else if song repeat is all then
set song repeat to one
else
set song repeat to off
end if
end try"#
                .into(),
            Player::Spotify => "try\nset repeating to not repeating\nend try".into(),
        },
        _ => String::new(),
    };
    // A refused command must not hide what plays.
    let command = if command.is_empty() {
        command
    } else {
        format!("try\n{command}\nend try")
    };
    // A live stream has neither mode.
    let modes = match p {
        Player::Music => {
            r#"if shuffle enabled then set mixCode to "1"
if song repeat is all then set againCode to "1"
if song repeat is one then set againCode to "2""#
        }
        Player::Spotify => {
            r#"if shuffling then set mixCode to "1"
if repeating then set againCode to "1""#
        }
    };
    let mul = if p == Player::Spotify { 1 } else { 1000 };
    let body = format!(
        r#"{command}
set sep to ASCII character 31
set stateCode to "2"
if player state is stopped then set stateCode to "0"
if player state is playing then set stateCode to "1"
set mixCode to "0"
set againCode to "0"
try
{modes}
end try
set nameText to ""
set artistText to ""
set ms to 0
set pos to 0
set errText to ""
try
set trackRef to current track
set nameText to name of trackRef
set artistText to artist of trackRef
on error number errNo
set errText to errNo as text
if errNo is not -1728 then return "?" & errText
end try
try
set ms to round ((duration of current track) * {mul})
end try
try
set pos to round (player position * 1000)
end try
return errText & sep & (ms as text) & sep & (pos as text) & sep & stateCode & sep & mixCode & sep & againCode & sep & nameText & sep & artistText"#
    );
    trace("read starts");
    let Some(raw) = script(p, &body, false, 4096) else {
        trace("read failed");
        return None;
    };
    // Trial build only: the error number of `current track`, never a title.
    if let Some(number) = raw.strip_prefix('?') {
        trace(&format!("current track error {}", digits(number)));
        return None;
    }
    trace(&format!("read answered: {} bytes", raw.len()));
    let Some((number, raw)) = raw.split_once('\u{1f}') else {
        trace(if raw.trim().is_empty() {
            "exit: empty answer"
        } else {
            "exit: answer without separator"
        });
        return None;
    };
    if !number.is_empty() {
        trace(&format!("current track error {}", digits(number)));
    }
    let raw = raw.to_string();
    let Some(reply) = p.parse(&raw, controller::now()) else {
        trace(&format!("exit: answer refused, {}", shape(&raw)));
        return None;
    };
    trace(&format!("parsed, {}", shape(&raw)));
    let Reply::Track(track) = &reply else {
        return Some((reply, None));
    };
    let known = wish.have.is_some_and(|k| k == key(track));
    let bytes = if !wish.cover || known || !running(p) {
        None
    } else if p == Player::Music {
        let body = "return raw data of artwork 1 of current track";
        script(p, body, true, 4_194_400).and_then(|v| artwork(&v))
    } else if wish.online {
        // Spotify only gives an address. It needs the same agreement as lyrics.
        script(p, "return artwork url of current track", false, 512)
            .and_then(|v| fetch(address(&v)?, 2_097_152))
            .and_then(|(code, body)| (code == 200).then_some(body))
    } else {
        None
    };
    Some((reply, bytes))
}
/// Trial build only, never for the pull request.
fn digits(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .take(8)
        .collect()
}
/// Trial build only: the fields of an answer. The numbers are the ones the script
/// computes; of the names, only the length.
fn shape(raw: &str) -> String {
    let fields: Vec<_> = raw.trim_end_matches(['\n', '\r']).split('\u{1f}').collect();
    let mut out = format!("{} fields:", fields.len());
    for (i, field) in fields.iter().take(9).enumerate() {
        let number =
            i < 5 && field.len() <= 24 && field.chars().all(|c| "0123456789.,E+- ".contains(c));
        if number {
            out.push_str(&format!(" [{field}]"));
        } else {
            out.push_str(&format!(" length {}", field.chars().count()));
        }
    }
    out
}
/// Trial build only: what one screen shows, written when it changes.
pub(super) fn trace_screen(screen: usize, line: String) {
    static LAST: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut last) = LAST.lock() else { return };
    if last.len() <= screen {
        last.resize(screen + 1, String::new());
    }
    if last[screen] != line {
        trace(&format!("screen {screen}: {line}"));
        last[screen] = line;
    }
}
/// Trial build only: one line in ~/Library/Logs/nox-trial.log, without any title.
pub(super) fn trace(line: &str) {
    use std::io::Write;
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let path = std::path::Path::new(&home).join("Library/Logs/nox-trial.log");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{now} {line}");
    }
}
/// Average colours of a small copy.
fn sample(image: &CGImage) -> Option<[[f64; 3]; 3]> {
    const SIDE: usize = 24;
    let mut pixels = [0u8; SIDE * SIDE * 4];
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: the buffer outlives the context, with SIDE rows of SIDE * 4 bytes.
    let ctx = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            SIDE,
            SIDE,
            8,
            SIDE * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    let side = SIDE as f64;
    let all = NSRect::new(NSPoint::new(0., 0.), NSSize::new(side, side));
    CGContext::draw_image(Some(&ctx), all, Some(image));
    drop(ctx);
    stage::palette(&pixels)
}
fn thumbnail(bytes: &[u8], side: i32) -> Option<CFRetained<CGImage>> {
    // SAFETY: ImageIO consumes a CFString -> CFType options dictionary. The
    // decoded copy never exceeds the given side. Keep one track per process.
    unsafe {
        let source = CGImageSource::with_data(&CFData::from_bytes(bytes), None)?;
        let max = CFNumber::new_i32(side);
        let opts = CFDictionary::<CFString, CFType>::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceThumbnailMaxPixelSize,
            ],
            &[CFBoolean::new(true).as_ref(), max.as_ref()],
        );
        source.thumbnail_at_index(0, Some(opts.as_opaque()))
    }
}
impl Delegate {
    /// Keeps what Music announces, for a track it cannot read. Kept in memory only.
    pub(super) fn announced(&self, note: &NSNotification) {
        if chosen() != Some(Player::Music) {
            trace("signal ignored: Music not chosen");
            return;
        }
        let info = note.userInfo();
        let text = |field: &NSString| {
            let value = info.as_ref()?.objectForKey(field)?;
            let value = value.downcast::<NSString>().ok()?;
            (value.length() <= 1000).then(|| value.to_string())
        };
        let name = text(ns_string!("Name")).unwrap_or_default();
        let artist = text(ns_string!("Artist")).unwrap_or_default();
        let state = match text(ns_string!("Player State")).as_deref() {
            Some("Playing") => "Playing",
            Some("Paused") => "Paused",
            Some("Stopped") => "Stopped",
            _ => "other",
        };
        trace(&format!(
            "signal with name: {}, with artist: {}, state: {state}",
            !name.is_empty(),
            !artist.is_empty()
        ));
        self.ivars().media.told.replace(Hint::new(&name, &artist));
    }
    pub(super) fn check_player(&self) {
        if self.ivars().media.player.get().is_some_and(|p| !running(p)) {
            self.attach(None);
        }
    }
    /// A choice of the user, kept for the next launch.
    pub(super) fn player(&self, p: Option<Player>) {
        let defaults = NSUserDefaults::standardUserDefaults();
        match p {
            // SAFETY: a string is a property list value.
            Some(p) => unsafe {
                let id = NSString::from_str(p.id());
                defaults.setObject_forKey(Some(&id), ns_string!("Player"))
            },
            None => defaults.removeObjectForKey(ns_string!("Player")),
        }
        self.follow();
        self.ivars().media.told.take();
        if p.is_some() {
            self.ivars().deck.borrow_mut().page = Page::Music;
        }
        self.attach(p)
    }
    /// The chosen player tells when it plays, even if it opens after Nox.
    pub(super) fn follow(&self) {
        let center = NSDistributedNotificationCenter::defaultCenter();
        let chosen = chosen();
        for p in [Player::Music, Player::Spotify] {
            // SAFETY: delegate lives for the app lifetime.
            unsafe {
                center.removeObserver_name_object(self, Some(hint(p)), None);
                // AppKit holds these back while Nox is not active, so almost always.
                if chosen == Some(p) {
                    center.addObserver_selector_name_object_suspensionBehavior(
                        self,
                        sel!(noxMusicHint:),
                        Some(hint(p)),
                        None,
                        NSNotificationSuspensionBehavior::DeliverImmediately,
                    )
                }
            }
        }
    }
    /// Connects the chosen player again if it runs. Never opens it.
    pub(super) fn resume(&self) -> bool {
        if self.ivars().media.player.get().is_none()
            && let Some(p) = chosen().filter(|p| running(*p))
        {
            trace("player found again");
            self.attach(Some(p));
            return true;
        }
        false
    }
    fn attach(&self, p: Option<Player>) {
        trace(&format!(
            "attach: player asked: {}, running: {}",
            p.is_some(),
            p.is_some_and(running)
        ));
        let m = &self.ivars().media;
        if m.player.replace(None).is_some() {
            // SAFETY: same observer and notification as below.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .removeObserver_name_object(
                        self,
                        Some(NSWorkspaceDidTerminateApplicationNotification),
                        None,
                    )
            }
        }
        m.epoch.set(m.epoch.get().wrapping_add(1));
        m.dirty.set(false);
        m.failing.set(None);
        m.queued.borrow_mut().clear();
        self.clear_track();
        if p.is_none() {
            m.told.take();
        }
        m.status.set("Choose a player in the Nox menu");
        if let Some(p) = p {
            if running(p) {
                m.player.set(Some(p));
                // SAFETY: delegate lives for the app lifetime. Ignore payload.
                unsafe {
                    NSWorkspace::sharedWorkspace()
                        .notificationCenter()
                        .addObserver_selector_name_object(
                            self,
                            sel!(noxPlayerExit:),
                            Some(NSWorkspaceDidTerminateApplicationNotification),
                            None,
                        )
                }
                self.transport(None);
            } else {
                m.status.set("Press play and Nox follows")
            }
        }
        self.pump()
    }
    fn clear_track(&self) {
        trace("track cleared");
        let m = &self.ivars().media;
        self.ivars().deck.borrow_mut().track = None;
        m.forget();
        m.words.take();
        m.spoken.take();
    }
    pub(super) fn transport(&self, action: Option<Action>) {
        let m = &self.ivars().media;
        let Some(p) = m.player.get() else {
            trace("exit: no player followed");
            return;
        };
        if m.busy.replace(true) {
            trace("read waits for the one in progress");
            if let Some(command) = action {
                let mut queue = m.queued.borrow_mut();
                if matches!(command, Action::Seek(_))
                    && matches!(queue.back(), Some(Action::Seek(_)))
                {
                    queue.pop_back();
                }
                if queue.len() < 8 {
                    queue.push_back(command)
                }
            } else {
                m.dirty.set(true);
            }
            return;
        }
        if !running(p) {
            trace("exit: player not running");
            m.busy.set(false);
            self.attach(None);
            return;
        }
        skip(&mut m.told.borrow_mut(), action);
        m.status.set("Connecting…");
        let epoch = m.epoch.get();
        let wish = Wish {
            action,
            cover: !settings::on("NoArtwork"),
            online: settings::on("Online"),
            // Asked once more for a sharper copy.
            have: if m.wide.get() > 0 && m.large.borrow().is_none() {
                None
            } else {
                m.drawn.borrow().clone()
            },
        };
        let work = move || {
            let reply = autoreleasepool(|_| query(p, wish));
            dispatch2::DispatchQueue::main().exec_async(move || {
                controller::with_owner(|d| {
                    let m = &d.ivars().media;
                    m.busy.set(false);
                    if epoch == m.epoch.get() {
                        let (reply, bytes) = reply.map_or((None, None), |(r, b)| (Some(r), b));
                        let now = controller::now();
                        let failing = m.failing.get();
                        m.failing
                            .set(reply.is_none().then(|| failing.unwrap_or(now)));
                        let next = step(reply, m.told.borrow().as_ref(), failing, now);
                        trace(&match &next {
                            Step::Show(t) => format!(
                                "step: show, playing: {}, with length: {}, with name: {}",
                                t.playing,
                                t.duration > 0,
                                !t.name.is_empty()
                            ),
                            Step::Clear(status) => format!("step: clear, {status}"),
                            Step::Retry(wait) => format!("step: retry in {wait} ms"),
                        });
                        match next {
                            Step::Show(track) => {
                                if m.drawn.borrow().as_ref() != Some(&key(&track)) {
                                    m.turn.set(if action == Some(Action::Prev) {
                                        Turn::Back
                                    } else {
                                        Turn::Next
                                    });
                                    m.forget();
                                }
                                if let Some(bytes) = bytes.filter(|_| !settings::on("NoArtwork")) {
                                    m.dress(&bytes);
                                    m.drawn.replace(Some(key(&track)));
                                }
                                d.ivars().deck.borrow_mut().track = Some(track);
                                d.verses();
                                d.pump();
                            }
                            Step::Clear(status) => {
                                d.clear_track();
                                m.status.set(status);
                                d.pump();
                                controller::repaint();
                            }
                            // One pending read at most.
                            // SAFETY: delegate lives for the app lifetime.
                            Step::Retry(wait) => unsafe {
                                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                                    d,
                                    sel!(noxMusicRead:),
                                    None,
                                );
                                d.performSelector_withObject_afterDelay(
                                    sel!(noxMusicRead:),
                                    None,
                                    wait as f64 / 1000.,
                                )
                            },
                        }
                    } else {
                        trace("exit: answer for an earlier connection, dropped");
                    }
                    let next = m.queued.borrow_mut().pop_front();
                    if next.is_some() {
                        d.transport(next)
                    } else if m.dirty.replace(false) {
                        d.transport(None)
                    }
                })
            });
        };
        dispatch2::DispatchQueue::global_queue(dispatch2::GlobalQueueIdentifier::QualityOfService(
            dispatch2::DispatchQoS::Utility,
        ))
        .exec_async(work);
    }
    /// The full screen player and the desktop show a sharper copy of the cover.
    pub(super) fn sharpen(&self) {
        let data = self.ivars();
        let side = if data.desk.on.get() && data.desk.style() == Style::Stomp {
            1600
        } else if data.show.borrow().is_some() {
            640
        } else {
            0
        };
        let m = &data.media;
        if side == 0 {
            m.large.take();
        }
        if side > m.wide.replace(side) {
            m.large.take();
            self.transport(None)
        }
    }
    /// Looks for the lyrics of the current track, only while they are on screen.
    pub(super) fn verses(&self) {
        let data = self.ivars();
        let m = &data.media;
        let (Some(p), Some(track)) = (m.player.get(), data.deck.borrow().track.clone()) else {
            return;
        };
        if !self.reading() {
            return;
        }
        let online = settings::on("Online");
        let id = key(&track);
        let again = match *m.words.borrow() {
            Words::Ask => online,
            Words::Offline => true,
            _ => false,
        };
        if m.spoken.borrow().as_ref() == Some(&id) && !again {
            return;
        }
        m.spoken.replace(Some(id.clone()));
        m.words.replace(Words::Searching);
        let work = move || {
            let found = autoreleasepool(|_| words(p, &track, online));
            dispatch2::DispatchQueue::main().exec_async(move || {
                controller::with_owner(|d| {
                    let m = &d.ivars().media;
                    // An answer for an older track is dropped.
                    if m.spoken.borrow().as_ref() == Some(&id) {
                        m.words.replace(found);
                        d.pump()
                    }
                })
            });
        };
        dispatch2::DispatchQueue::global_queue(dispatch2::GlobalQueueIdentifier::QualityOfService(
            dispatch2::DispatchQoS::Utility,
        ))
        .exec_async(work);
    }
}
