//! Session-scoped approval per player. Fixed AppleScript commands only.
//! Distributed messages are untrusted hints, never commands or metadata.
use super::*;
use nox::{
    activity::Track,
    media::{Player, artwork},
};
use objc2_core_foundation::*;
use objc2_core_graphics::CGImage;
use objc2_image_io::*;
use std::{
    io::Read,
    process::{Command, Stdio},
};
#[derive(Default)]
pub(super) struct Transport {
    player: Cell<Option<Player>>,
    epoch: Cell<u64>,
    busy: Cell<bool>,
    dirty: Cell<bool>,
    queued: RefCell<std::collections::VecDeque<Action>>,
    pub(super) status: Cell<&'static str>,
    pub(super) cover: RefCell<Option<CFRetained<CGImage>>>,
}
fn hint(p: Player) -> &'static NSString {
    match p {
        Player::Music => ns_string!("com.apple.Music.playerInfo"),
        Player::Spotify => ns_string!("com.spotify.client.PlaybackStateChanged"),
    }
}
pub(super) fn running(p: Player) -> bool {
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(p.id()))
        .count()
        > 0
}
fn script(p: Player, body: &str, art: bool) -> Option<String> {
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
    if art {
        cmd.args(["-s", "s"]);
    }
    let mut child = cmd
        .args(["-e", &source])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let limit = if art { 1_048_640 } else { 4096 };
    let mut raw = Vec::new();
    let result = child.stdout.take()?.take(limit + 1).read_to_end(&mut raw);
    if result.is_err() || raw.len() as u64 > limit {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    String::from_utf8(raw).ok()
}
fn query(p: Player, action: Option<Action>, cover: bool) -> Option<(Track, Option<Vec<u8>>)> {
    let command = match action {
        Some(Action::Prev) => "previous track".into(),
        Some(Action::Main) => "playpause".into(),
        Some(Action::Next) => "next track".into(),
        Some(Action::Seek(percent)) => format!(
            "set player position to ((duration of current track) * {} / {})",
            percent.min(100),
            if p == Player::Spotify { 100000 } else { 100 }
        ),
        _ => String::new(),
    };
    let mul = if p == Player::Spotify { 1 } else { 1000 };
    let body = format!(
        r#"{command}
set sep to ASCII character 31
set stateCode to "0"
if player state is playing then set stateCode to "1"
set trackRef to current track
set ms to round ((duration of trackRef) * {mul})
set pos to round (player position * 1000)
return (ms as text) & sep & (pos as text) & sep & stateCode & sep & (name of trackRef) & sep & (artist of trackRef)"#
    );
    let raw = script(p, &body, false)?;
    let track = p.parse(&raw, controller::now())?;
    let bytes = if cover && p == Player::Music && running(p) {
        script(p, "return raw data of artwork 1 of current track", true).and_then(|v| artwork(&v))
    } else {
        None
    };
    Some((track, bytes))
}
fn thumbnail(bytes: Vec<u8>) -> Option<CFRetained<CGImage>> {
    // SAFETY: ImageIO consumes a CFString -> CFType options dictionary. Limit
    // the decoded thumbnail to 96 pixels. Keep a single result per process.
    unsafe {
        let source = CGImageSource::with_data(&CFData::from_bytes(&bytes), None)?;
        let max = CFNumber::new_i32(96);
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
    pub(super) fn check_player(&self) {
        if self.ivars().media.player.get().is_some_and(|p| !running(p)) {
            self.player(None);
        }
    }
    pub(super) fn player(&self, p: Option<Player>) {
        let m = &self.ivars().media;
        if let Some(old) = m.player.replace(None) {
            // SAFETY: same observer and notification as below.
            unsafe {
                NSWorkspace::sharedWorkspace()
                    .notificationCenter()
                    .removeObserver_name_object(
                        self,
                        Some(NSWorkspaceDidTerminateApplicationNotification),
                        None,
                    );
                NSDistributedNotificationCenter::defaultCenter().removeObserver_name_object(
                    self,
                    Some(hint(old)),
                    None,
                )
            }
        }
        m.epoch.set(m.epoch.get().wrapping_add(1));
        m.dirty.set(false);
        m.queued.borrow_mut().clear();
        self.ivars().deck.borrow_mut().track = None;
        m.cover.take();
        m.status.set("Choose a player in the Nox menu");
        if let Some(p) = p {
            self.ivars().deck.borrow_mut().page = Page::Music;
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
                        );
                    NSDistributedNotificationCenter::defaultCenter()
                        .addObserver_selector_name_object(
                            self,
                            sel!(noxMusicHint:),
                            Some(hint(p)),
                            None,
                        )
                }
                self.transport(None);
            } else {
                m.status.set("Start playback, then connect again")
            }
        }
        self.pump()
    }
    pub(super) fn transport(&self, action: Option<Action>) {
        let m = &self.ivars().media;
        let Some(p) = m.player.get() else { return };
        if m.busy.replace(true) {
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
            m.busy.set(false);
            self.player(None);
            return;
        }
        m.status.set("Connecting…");
        let epoch = m.epoch.get();
        let cover = !settings::on("NoArtwork");
        let work = move || {
            let reply = autoreleasepool(|_| query(p, action, cover));
            dispatch2::DispatchQueue::main().exec_async(move || {
                controller::with_owner(|d| {
                    let m = &d.ivars().media;
                    m.busy.set(false);
                    if epoch == m.epoch.get() {
                        if let Some((track, bytes)) = reply {
                            m.cover.replace(
                                bytes
                                    .filter(|_| !settings::on("NoArtwork"))
                                    .and_then(thumbnail),
                            );
                            d.ivars().deck.borrow_mut().track = Some(track);
                            d.pump();
                        } else {
                            d.player(None);
                            m.status.set("Check playback and Automation access");
                            controller::repaint();
                        }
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
}
