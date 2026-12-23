//! Earphone levels, read once when a device arrives and again when the Today
//! card opens. The system profiler runs outside Nox and leaves no memory behind.
use super::*;
use nox::{
    activity::NoticeKind,
    pods::{Pods, connected},
    scene::Stat,
};
use std::{
    io::Read,
    process::{Command, Stdio},
    time::Duration,
};

#[derive(Default)]
pub(super) struct Ears {
    pub(super) pods: RefCell<Option<Pods>>,
    pub(super) here: Cell<bool>,
    busy: Cell<bool>,
    read: Cell<u64>,
    /// The output change that comes with a device is not news of its own.
    quiet: Cell<u64>,
}
impl Ears {
    pub(super) fn summary(&self) -> Option<Stat> {
        if !self.here.get() {
            return None;
        }
        self.pods.borrow().as_ref()?.summary()
    }
    pub(super) fn quiet(&self) -> bool {
        self.quiet.get() > controller::now()
    }
}
const LIMIT: u64 = 1 << 20;
const FRESH: u64 = 60_000;

fn report() -> Option<String> {
    let mut child = Command::new("/usr/sbin/system_profiler")
        .args(["-json", "SPBluetoothDataType"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut raw = Vec::new();
    let done = child
        .stdout
        .take()
        .map(|out| out.take(LIMIT + 1).read_to_end(&mut raw));
    if !matches!(done, Some(Ok(_))) || raw.len() as u64 > LIMIT {
        let _ = child.kill();
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    String::from_utf8(raw).ok()
}
fn find(name: &str) -> Option<Pods> {
    let mut all = connected(&report()?);
    let i = all.iter().position(|p| p.name == name).or(
        // Core Audio and Bluetooth can disagree on the name of the only device.
        (all.len() == 1).then_some(0),
    )?;
    Some(all.swap_remove(i))
}
impl Delegate {
    pub(super) fn arrive(&self, name: String) {
        let ears = &self.ivars().ears;
        ears.quiet.set(controller::now().saturating_add(8000));
        self.levels(name, true)
    }
    pub(super) fn leave(&self, name: String) {
        let ears = &self.ivars().ears;
        ears.quiet.set(controller::now().saturating_add(3000));
        ears.here.set(false);
        let known = ears.pods.borrow().as_ref().is_some_and(|p| p.name == name);
        if !known {
            ears.pods.replace(Some(Pods {
                name,
                ..Pods::default()
            }));
        }
        self.ears_card(false, 2200)
    }
    /// Quiet update for the Today card.
    pub(super) fn listen_again(&self) {
        let ears = &self.ivars().ears;
        if ears.read.get() != 0 && ears.read.get() + FRESH > controller::now() {
            return;
        }
        if let Some(name) = self.ivars().sources.borrow().earphones() {
            self.levels(name, false)
        }
    }
    pub(super) fn ears_card(&self, here: bool, ms: u64) {
        let ears = &self.ivars().ears;
        let Some(name) = ears.pods.borrow().as_ref().map(|p| p.name.clone()) else {
            return;
        };
        self.ivars().deck.borrow_mut().notify(
            NoticeKind::Pods,
            controller::now(),
            name,
            String::new(),
            f64::from(u8::from(here)),
            ms,
        );
        self.pump()
    }
    fn levels(&self, name: String, show: bool) {
        if self.ivars().ears.busy.replace(true) {
            return;
        }
        let work = move || {
            // Levels follow the connection by a second or two.
            let mut found = None;
            for turn in 0..if show { 4 } else { 1 } {
                if turn > 0 {
                    std::thread::sleep(Duration::from_millis(1200))
                }
                found = find(&name);
                if found.is_some() {
                    break;
                }
            }
            dispatch2::DispatchQueue::main().exec_async(move || {
                controller::with_owner(|d| {
                    let ears = &d.ivars().ears;
                    ears.busy.set(false);
                    ears.read.set(controller::now());
                    let here = d.ivars().sources.borrow().has(&name);
                    ears.here.set(here);
                    if !here {
                        return;
                    }
                    let unknown = || Pods {
                        name: name.clone(),
                        ..Pods::default()
                    };
                    ears.pods.replace(Some(found.unwrap_or_else(unknown)));
                    if show {
                        d.ears_card(true, 3800)
                    } else {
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
