use super::*;
use nox::{activity::NoticeKind, jobs::Job};
fn name() -> &'static NSString {
    ns_string!("local.nox.activity.v1")
}
pub(super) fn post() {
    let args: Vec<_> = std::env::args_os().skip(2).collect();
    let value = args
        .iter()
        .map(|s| s.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    if args.len() != 2 || Job::parse(&value, 0).is_none() {
        eprintln!("Usage: Nox --activity download|transfer|build|agent|brightness|keyboard 0..100");
        std::process::exit(2)
    }
    // SAFETY: publish only a validated ASCII category and percent. No files or names.
    unsafe {
        NSDistributedNotificationCenter::defaultCenter()
            .postNotificationName_object(name(), Some(&NSString::from_str(&value)))
    }
}
impl Delegate {
    pub(super) fn jobs(&self) {
        let center = NSDistributedNotificationCenter::defaultCenter();
        // SAFETY: one main-thread observer. Accept no selector or text from senders.
        unsafe {
            center.removeObserver_name_object(self, Some(name()), None);
            if settings::on("LocalEvents") {
                center.addObserver_selector_name_object(
                    self,
                    sel!(noxLocalProgress:),
                    Some(name()),
                    None,
                );
            }
        }
        let mut deck = self.ivars().deck.borrow_mut();
        deck.jobs = Default::default();
        if deck
            .banner
            .as_ref()
            .is_some_and(|b| b.kind == NoticeKind::Local)
        {
            deck.banner = None;
        }
        drop(deck);
        controller::repaint();
    }
    pub(super) fn progress(&self, n: &NSNotification) {
        if !settings::on("LocalEvents") {
            return;
        }
        let Some(object) = n.object() else { return };
        let Some(raw) = object
            .downcast_ref::<NSString>()
            .filter(|v| v.len_utf16() <= 18)
        else {
            return;
        };
        let now = controller::now();
        let Some(j) = Job::parse(&raw.to_string(), now) else {
            return;
        };
        let mut deck = self.ivars().deck.borrow_mut();
        if j.kind < 4 {
            deck.jobs.update(j);
        }
        if j.kind >= 4 || j.percent == 100 {
            deck.notify(
                NoticeKind::Local,
                now,
                j.title().into(),
                format!("Local event  ·  {}%", j.percent),
                j.ratio(),
                j.expires - now,
            );
        }
        drop(deck);
        self.schedule(0.03);
    }
}
