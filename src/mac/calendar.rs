//! Optional agenda for macOS 14+. All UI and cache access is on the main thread.
use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, Bool, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_event_kit::*;
use objc2_foundation::*;
use std::{
    cell::{Cell, OnceCell, RefCell},
    ptr::NonNull,
    sync::{Arc, Weak},
    time::{SystemTime, UNIX_EPOCH},
};

use super::{
    surface,
    ui::{self, Ink, rect},
};
use model::{Event, countdown, meeting, upcoming};
use nox::agenda as model;

thread_local! {
    static AGENDA: RefCell<Option<Retained<NoxAgenda>>> = const { RefCell::new(None) };
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn access() -> EKAuthorizationStatus {
    #[cfg(feature = "gallery")]
    if STAGED.get() {
        return EKAuthorizationStatus::FullAccess;
    }
    // SAFETY: static, non-prompting query for the events entity.
    unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) }
}

fn configured() -> bool {
    #[cfg(feature = "gallery")]
    if STAGED.get() {
        return true;
    }
    NSBundle::mainBundle()
        .objectForInfoDictionaryKey(ns_string!("NSCalendarsFullAccessUsageDescription"))
        .is_some_and(|v| {
            v.downcast_ref::<NSString>()
                .is_some_and(|s| !s.to_string().trim().is_empty())
        })
}

fn owner(mtm: MainThreadMarker) -> Retained<NoxAgenda> {
    AGENDA.with_borrow(Clone::clone).unwrap_or_else(|| {
        let owner = NoxAgenda::new(mtm);
        AGENDA.replace(Some(owner.clone()));
        owner
    })
}
#[cfg(feature = "gallery")]
thread_local! {
    static STAGED: Cell<bool> = const { Cell::new(false) };
}
/// Photo studio only: invented events, no access to the real calendar.
#[cfg(feature = "gallery")]
pub(super) fn sample(mtm: MainThreadMarker) {
    STAGED.set(true);
    let owner = owner(mtm);
    let d = owner.ivars();
    let time = now();
    let event = |from: i64, minutes: u64, title: &str, when: &str, link| {
        let start = time.saturating_add_signed(from * 60);
        Event {
            start,
            end: start + minutes * 60,
            all_day: minutes >= 1440,
            title: title.into(),
            when: when.into(),
            link,
        }
    };
    let link = |s: &'static str| Some((s, "https://example.com".to_owned()));
    d.events.replace(vec![
        event(-300, 1440, "Release week", "Today · All day", None),
        event(-150, 30, "Morning stand-up", "Today · 09:30", None),
        event(-12, 45, "Design review", "Today · 11:45", link("Meet")),
        event(64, 60, "Lunch with Camille", "Today · 13:00", None),
        event(185, 90, "Roadmap workshop", "Today · 15:00", link("Zoom")),
        event(1290, 25, "Coffee chat", "Tomorrow · 09:30", None),
        event(1500, 25, "Retrospective", "Tomorrow · 13:00", None),
    ]);
    d.open.set(true);
    owner.render();
    NSApplication::sharedApplication(mtm).activate();
    owner.window().makeKeyAndOrderFront(None);
}
/// Do not even query EventKit for an unconfigured or disabled module.
pub(super) fn restore(mtm: MainThreadMarker) {
    if !super::settings::on("CalendarAtLaunch") || !configured() {
        return;
    }
    if access() == EKAuthorizationStatus::FullAccess {
        owner(mtm).refresh()
    }
}
/// Present from a menu or settings action. Only the Connect button can prompt.
pub(super) fn show(mtm: MainThreadMarker) {
    let owner = owner(mtm);
    let d = owner.ivars();
    d.open.set(true);
    owner.refresh();
    NSApplication::sharedApplication(mtm).activate();
    owner.window().makeKeyAndOrderFront(None);
    owner.tick();
}

/// The answer of the guide. Prompts only if macOS never asked before.
pub(super) fn ask(mtm: MainThreadMarker) {
    owner(mtm).request()
}

/// Never creates a store, requests permission, or fetches events.
pub(super) fn next_event() -> Option<(String, u64)> {
    let owner = AGENDA.with_borrow(Clone::clone)?;
    let d = owner.ivars();
    if d.events.borrow().is_empty() {
        return None;
    }
    if access() != EKAuthorizationStatus::FullAccess {
        owner.revoke();
        return None;
    }
    upcoming(&d.events.borrow(), now()).map(|e| (e.title.clone(), e.start))
}

pub(super) fn disable() {
    if MainThreadMarker::new().is_none() {
        DispatchQueue::main().exec_async(disable);
        return;
    }
    NSUserDefaults::standardUserDefaults().removeObjectForKey(ns_string!("CalendarAtLaunch"));
    if let Some(owner) = AGENDA.take() {
        let d = owner.ivars();
        d.open.set(false);
        owner.revoke();
        if let Some(window) = d.window.get() {
            window.setDelegate(None);
            window.setContentView(None);
            window.close();
        }
    }
}

type Observer = (
    Retained<NSNotificationCenter>,
    Retained<ProtocolObject<dyn NSObjectProtocol>>,
);

#[derive(Default)]
struct Session {
    // Only weak handles cross queues. Replacing the session invalidates every pending reply.
    id: Arc<()>,
    store: Option<Retained<EKEventStore>>,
    observers: Vec<Observer>,
    busy: bool,
    dirty: bool,
}

impl Drop for Session {
    fn drop(&mut self) {
        for (center, token) in self.observers.drain(..) {
            // SAFETY: the token came from this center's block registration.
            unsafe { center.removeObserver((*token).as_ref()) }
        }
    }
}

fn on_main(id: Weak<()>, action: impl FnOnce(&NoxAgenda) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        let Some(owner) = AGENDA.with_borrow(Clone::clone) else {
            return;
        };
        let current = Arc::downgrade(&owner.ivars().session.borrow().id);
        if id.ptr_eq(&current) {
            action(&owner);
        }
    });
}

struct AgendaData {
    window: OnceCell<Retained<NSWindow>>,
    open: Cell<bool>,
    waiting: Cell<bool>,
    session: RefCell<Session>,
    events: RefCell<Vec<Event>>,
    page: Cell<usize>,
    banner: RefCell<Option<Retained<NSTextField>>>,
    message: Cell<&'static str>,
}

define_class!(
    // SAFETY: AppKit invokes all delegate methods and target-actions on the main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AgendaData]
    struct NoxAgenda;
    unsafe impl NSObjectProtocol for NoxAgenda {}
    unsafe impl NSWindowDelegate for NoxAgenda {
        #[unsafe(method(windowWillClose:))]
        fn closed(&self, _: &NSNotification) {
            let d = self.ivars();
            d.open.set(false);
            self.stop_tick();
            d.banner.take();
            d.events.borrow_mut().iter_mut().for_each(|e| e.link = None);
            if let Some(window)=d.window.get(){window.setContentView(None);}
        }
        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn visibility(&self, _: &NSNotification) {
            self.tick();
        }
    }
    impl NoxAgenda {
        #[unsafe(method(noxCalendarTick:))]
        fn deadline(&self, _: Option<&AnyObject>) { self.tick() }
        #[unsafe(method(noxCalendarConnect:))]
        fn connect(&self, _: &NSButton) { self.request() }
        #[unsafe(method(noxCalendarPage:))]
        fn page(&self, button: &NSButton) {
            let d = self.ivars();
            d.page.set(d.page.get().saturating_add_signed(button.tag()));
            self.render();
        }
        #[unsafe(method(noxCalendarJoin:))]
        fn join(&self, button: &NSButton) { self.open_meeting(button) }
    }
);

impl NoxAgenda {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AgendaData {
            window: OnceCell::new(),
            open: Cell::new(false),
            waiting: Cell::new(false),
            session: RefCell::default(),
            events: RefCell::default(),
            page: Cell::new(0),
            banner: RefCell::default(),
            message: Cell::new(""),
        });
        // SAFETY: initialized NSObject subclass, weak delegate backed by AGENDA.
        unsafe { msg_send![super(this), init] }
    }

    fn window(&self) -> &NSWindow {
        self.ivars().window.get_or_init(|| {
            // SAFETY: Main thread, valid style and content bounds. Disable automatic release below.
            let window = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(self.mtm()),
                    rect(0., 0., W, H),
                    NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                    NSBackingStoreType::Buffered,
                    false,
                )
            };
            // SAFETY: Rust owns the window until disable, including after a close.
            unsafe { window.setReleasedWhenClosed(false) };
            ui::dress(&window);
            window.setTitle(ns_string!("Nox · Calendar"));
            window.center();
            window.setDelegate(Some(ProtocolObject::from_ref(self)));
            window
        })
    }

    fn request(&self) {
        let d = self.ivars();
        if d.waiting.get()
            || !configured()
            || !matches!(
                access(),
                EKAuthorizationStatus::NotDetermined | EKAuthorizationStatus::WriteOnly
            )
        {
            self.refresh();
            return;
        }
        d.waiting.set(true);
        self.render();
        // SAFETY: macOS 14+, explicit Connect action, validated usage string.
        let store = unsafe { EKEventStore::new() };
        let id = Arc::downgrade(&d.session.borrow().id);
        d.session.borrow_mut().store = Some(store.clone());
        let reply = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            let ok = granted.as_bool() && error.is_null();
            on_main(id.clone(), move |owner| {
                owner.ivars().waiting.set(false);
                if ok && access() == EKAuthorizationStatus::FullAccess {
                    owner.refresh();
                } else {
                    owner.revoke();
                }
            });
        });
        // SAFETY: EventKit copies the completion block for asynchronous delivery.
        unsafe { store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&reply)) }
    }

    fn revoke(&self) {
        let d = self.ivars();
        d.waiting.set(false);
        self.stop_tick();
        d.session.take();
        d.events.take();
        d.message.set("");
        d.page.set(0);
        super::controller::repaint();
        if d.open.get() {
            self.render()
        }
    }

    fn observe(&self) {
        let mut session = self.ivars().session.borrow_mut();
        if !session.observers.is_empty() {
            return;
        }
        // SAFETY: retain a store for change notifications while the feature is enabled.
        let store = session
            .store
            .get_or_insert_with(|| unsafe { EKEventStore::new() })
            .clone();
        let id = Arc::downgrade(&session.id);
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| {
            on_main(id.clone(), Self::refresh);
        });
        let center = NSNotificationCenter::defaultCenter();
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: public notification constants. Blocks ignore the argument and
        // marshal work to main even if the notification originated elsewhere.
        unsafe {
            for (source, name, object) in [
                (
                    &center,
                    EKEventStoreChangedNotification,
                    Some(&*store as &AnyObject),
                ),
                (&center, NSCalendarDayChangedNotification, None),
                (&center, NSSystemClockDidChangeNotification, None),
                (&center, NSSystemTimeZoneDidChangeNotification, None),
                (&workspace, NSWorkspaceDidWakeNotification, None),
            ] {
                let token = source.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    object,
                    None,
                    &changed,
                );
                session.observers.push((source.clone(), token));
            }
        }
    }

    fn refresh(&self) {
        let d = self.ivars();
        if d.waiting.get() {
            self.render();
            return;
        }
        if !configured() || access() != EKAuthorizationStatus::FullAccess {
            self.revoke();
            return;
        }
        self.observe();
        if d.open.get() && (d.banner.borrow().is_none() || d.events.borrow().is_empty()) {
            if d.events.borrow().is_empty() {
                d.message.set("Loading schedule…");
            }
            self.render();
        }
        let id = {
            let mut session = d.session.borrow_mut();
            if session.busy {
                session.dirty = true;
                return;
            }
            session.busy = true;
            Arc::downgrade(&session.id)
        };
        let links = d.open.get();
        let queue = DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(
            DispatchQoS::UserInitiated,
        ));
        queue.exec_async(move || {
            if id.upgrade().is_none() {
                return;
            }
            let result = autoreleasepool(|_| read_days(&id, links));
            on_main(id, move |owner| {
                let d = owner.ivars();
                let dirty = {
                    let mut session = d.session.borrow_mut();
                    session.busy = false;
                    std::mem::take(&mut session.dirty)
                };
                if dirty {
                    owner.refresh();
                    return;
                }
                if access() != EKAuthorizationStatus::FullAccess {
                    owner.revoke();
                    return;
                }
                d.message.set(match &result {
                    None => "Calendar unavailable. Reopen to retry.",
                    Some(events) if events.is_empty() => "No events today or tomorrow.",
                    _ => "",
                });
                let mut events = result.unwrap_or_default();
                if !d.open.get() {
                    events.iter_mut().for_each(|e| e.link = None);
                }
                d.events.replace(events);
                super::controller::repaint();
                owner.render();
            });
        });
    }
}

// Use a queue-local store. Never transfer Objective-C objects between threads.
fn read_days(id: &Weak<()>, links: bool) -> Option<Vec<Event>> {
    if access() != EKAuthorizationStatus::FullAccess {
        return None;
    }
    let cal = NSCalendar::currentCalendar();
    let today = cal.startOfDayForDate(&NSDate::date());
    let midnight = |n| {
        cal.dateByAddingUnit_value_toDate_options(
            NSCalendarUnit::Day,
            n,
            &today,
            NSCalendarOptions::empty(),
        )
        .map(|day| cal.startOfDayForDate(&day))
    };
    let tomorrow = midnight(1)?;
    let until = midnight(2)?;
    let clock = NSDateFormatter::new();
    clock.setTimeStyle(NSDateFormatterStyle::ShortStyle);
    // SAFETY: same store creates and consumes the predicate. Bind nullable
    // returns defensively, including missing titles and a failed fetch.
    unsafe {
        let store = EKEventStore::new();
        autoreleasepool(|_| {
            let predicate =
                store.predicateForEventsWithStartDate_endDate_calendars(&today, &until, None);
            let rows: Option<Retained<NSArray<EKEvent>>> =
                msg_send![&store, eventsMatchingPredicate: &*predicate];
            let rows = rows?;
            let mut events = Vec::new();
            let from = today.timeIntervalSince1970() as u64;
            let tomorrow = tomorrow.timeIntervalSince1970() as u64;
            let until = until.timeIntervalSince1970() as u64;
            let current = now();
            for i in 0..rows.count() {
                id.upgrade()?;
                let row = rows.objectAtIndex(i);
                if row.status() == EKEventStatus::Canceled {
                    continue;
                }
                let start_date: Option<Retained<NSDate>> = msg_send![&row, startDate];
                let end_date: Option<Retained<NSDate>> = msg_send![&row, endDate];
                let (Some(start_date), Some(end_date)) = (start_date, end_date) else {
                    continue;
                };
                let start = start_date.timeIntervalSince1970() as u64;
                let end = end_date.timeIntervalSince1970() as u64;
                if end <= from || start >= until || end < start {
                    continue;
                }
                let all_day = row.isAllDay();
                let day = if start >= tomorrow {
                    "Tomorrow"
                } else if start < from && !all_day {
                    "Earlier"
                } else {
                    "Today"
                };
                let when = if all_day {
                    format!("{day} · All day")
                } else {
                    format!("{day} · {}", clock.stringFromDate(&start_date))
                };
                let title: Option<Retained<NSString>> = msg_send![&row, title];
                let title = model::title(&title.map(|s| s.to_string()).unwrap_or_default());
                let link = if links && end > current {
                    row.URL()
                        .and_then(|u| u.absoluteString())
                        .and_then(|s| meeting(&s.to_string()))
                        .or_else(|| row.location().and_then(|s| meeting(&s.to_string())))
                        .or_else(|| row.notes().and_then(|s| meeting(&s.to_string())))
                } else {
                    None
                };
                events.push(Event {
                    start,
                    end,
                    all_day,
                    title,
                    when,
                    link,
                });
            }
            events.sort_by_key(|e| e.start);
            Some(events)
        })
    }
}

const PAGE: usize = 6;
const W: f64 = 520.;
const H: f64 = 520.;

/// "45 min" or "1 h 30".
fn length(seconds: u64) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

impl NoxAgenda {
    fn render(&self) {
        let d = self.ivars();
        if !d.open.get() {
            return;
        }
        let view = ui::glass(self.mtm(), W, H);
        let button = |title: &str, action, tag| {
            // SAFETY: private selectors below take exactly one NSButton sender.
            let b = unsafe {
                NSButton::buttonWithTitle_target_action(
                    &NSString::from_str(title),
                    Some(self),
                    Some(action),
                    self.mtm(),
                )
            };
            b.setTag(tag);
            view.addSubview(&b);
            b
        };
        let banner = ui::header(
            &view,
            ("calendar", ui::RED),
            "Today & tomorrow",
            "",
            rect(24., H - 86., W - 48., 42.),
        );
        d.banner.replace(Some(banner.clone()));
        let status = access();
        let middle = NSPoint::new(W / 2., 236.);
        if !configured() {
            banner.setStringValue(ns_string!("Calendar is not available here."));
            ui::empty(
                &view,
                "calendar.badge.exclamationmark",
                "Open the Nox app",
                "Calendar access needs the Nox application bundle.",
                middle,
            );
        } else if d.waiting.get() {
            banner.setStringValue(ns_string!("Waiting for your decision in macOS…"));
            ui::empty(
                &view,
                "hand.raised",
                "Your choice",
                "Answer the macOS message to continue.",
                middle,
            );
        } else if status != EKAuthorizationStatus::FullAccess {
            banner.setStringValue(ns_string!("Calendar access is off."));
            let can_request = matches!(
                status,
                EKAuthorizationStatus::NotDetermined | EKAuthorizationStatus::WriteOnly
            );
            let (title, detail) = if can_request {
                (
                    "See what comes next",
                    "macOS asks for full access. Nox only reads events, and they stay in \
                     memory on this Mac.",
                )
            } else if status == EKAuthorizationStatus::Restricted {
                (
                    "Access is restricted",
                    "This Mac does not allow apps to read your calendars.",
                )
            } else {
                (
                    "Allow Nox in System Settings",
                    "Privacy & Security, then Calendars. Reopen this window afterwards.",
                )
            };
            ui::empty(&view, "calendar", title, detail, middle);
            if can_request {
                let b = button("Connect Calendar", sel!(noxCalendarConnect:), 0);
                b.setFrame(rect(W / 2. - 84., 112., 168., 32.));
                ui::promote(&b);
            }
        } else {
            let events = d.events.borrow();
            let pages = events.len().div_ceil(PAGE).max(1);
            let page = d.page.get().min(pages - 1);
            d.page.set(page);
            let offset = page * PAGE;
            let time = now();
            let shown = events.len().saturating_sub(offset).min(PAGE);
            let (top, height) = (H - 108., 56.);
            if shown == 0 {
                ui::empty(
                    &view,
                    "sun.max",
                    "Nothing planned",
                    "New events appear here on their own.",
                    middle,
                );
            } else {
                let total = height * shown as f64;
                ui::group(&view, rect(24., top - total, W - 48., total));
            }
            for (i, event) in events.iter().skip(offset).take(PAGE).enumerate() {
                let y = top - height * (i + 1) as f64;
                if i > 0 {
                    ui::line(&view, 40., y + height, W - 80.);
                }
                let past = event.end <= time;
                let live = !event.all_day && event.start <= time && !past;
                let ink = if past { Ink::Soft } else { Ink::Strong };
                let (day, hour) = event.when.split_once(" · ").unwrap_or(("", &event.when));
                ui::text(&view, hour, rect(40., y + 28., 72., 18.), 13., ink);
                ui::text(&view, day, rect(40., y + 11., 72., 15.), 11., Ink::Soft);
                let tint = surface::color(if live {
                    ui::TEAL
                } else if past {
                    ui::GRAY
                } else {
                    ui::VIOLET
                });
                ui::fill(
                    &view,
                    rect(120., y + 12., 3., height - 24.),
                    1.5,
                    &tint,
                    None,
                );
                let join = event.link.as_ref().filter(|_| !past);
                let width = W - 48. - 128. - if join.is_some() { 142. } else { 0. };
                let title = ui::text(
                    &view,
                    &event.title,
                    rect(136., y + 28., width, 18.),
                    13.,
                    ink,
                );
                title.setToolTip(Some(&NSString::from_str(&event.title)));
                let length = length(event.end.saturating_sub(event.start));
                let detail = match (event.all_day, live) {
                    (true, _) => "All day".to_owned(),
                    (_, true) => format!("Now · {length}"),
                    _ => length,
                };
                let frame = rect(136., y + 11., width, 15.);
                ui::text(&view, &detail, frame, 11., Ink::Soft);
                if let Some((service, _)) = join {
                    let b = button(
                        &format!("Join {service}"),
                        sel!(noxCalendarJoin:),
                        (offset + i) as isize,
                    );
                    b.setFrame(rect(W - 24. - 146., y + 13., 136., 30.));
                    ui::decorate(&b, "video.fill", 11.);
                    if live {
                        ui::promote(&b)
                    }
                }
            }
            if pages > 1 {
                let count = ui::text(
                    &view,
                    &format!("{} of {pages}", page + 1),
                    rect(W / 2. - 60., 25., 120., 18.),
                    12.,
                    Ink::Soft,
                );
                count.setAlignment(NSTextAlignment::Center);
                for (step, icon, name, x, enabled) in [
                    (-1, "chevron.left", "Previous", W / 2. - 90., page > 0),
                    (1, "chevron.right", "Next", W / 2. + 62., page + 1 < pages),
                ] {
                    let b = button("", sel!(noxCalendarPage:), step);
                    b.setFrame(rect(x, 20., 28., 28.));
                    ui::bare(&b, icon, name);
                    b.setEnabled(enabled);
                }
            }
        }
        self.window().setContentView(Some(&view));
        self.tick();
    }

    fn stop_tick(&self) {
        // SAFETY: the only delayed selector on this object is noxCalendarTick:.
        unsafe { NSObject::cancelPreviousPerformRequestsWithTarget(self) }
    }

    fn tick(&self) {
        self.stop_tick();
        let d = self.ivars();
        if !d.open.get()
            || !self
                .window()
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible)
        {
            return;
        }
        let Some(label) = d.banner.borrow().clone() else {
            return;
        };
        if d.waiting.get() || !configured() {
            return;
        }
        let events = d.events.borrow();
        if access() != EKAuthorizationStatus::FullAccess {
            if !events.is_empty() {
                drop(events);
                self.revoke();
            }
            return;
        }
        let time = now();
        if events.iter().any(|e| e.link.is_some() && e.end <= time) {
            drop(events);
            for e in d.events.borrow_mut().iter_mut().filter(|e| e.end <= time) {
                e.link = None;
            }
            self.render();
            return;
        }
        let expires = events
            .iter()
            .filter(|e| e.link.is_some())
            .map(|e| e.end - time)
            .min();
        let mut deadline = expires;
        if let Some(next) = upcoming(&events, time) {
            let (summary, delay) = countdown(next, time);
            label.setStringValue(&NSString::from_str(&summary));
            deadline = Some(expires.map_or(delay, |n| n.min(delay)));
        } else {
            let message = if events.is_empty() {
                d.message.get()
            } else {
                "No more timed events in this schedule."
            };
            label.setStringValue(&NSString::from_str(message));
        }
        if let Some(delay) = deadline {
            // SAFETY: selector is registered above and accepts a nullable object.
            unsafe {
                self.performSelector_withObject_afterDelay(
                    sel!(noxCalendarTick:),
                    None,
                    delay as f64,
                )
            }
        }
    }

    fn open_meeting(&self, sender: &NSButton) {
        let d = self.ivars();
        if !d.open.get() || sender.window().is_none() {
            return;
        }
        if access() != EKAuthorizationStatus::FullAccess {
            self.revoke();
            return;
        }
        let link = d
            .events
            .borrow()
            .get(sender.tag() as usize)
            .filter(|e| e.end > now())
            .and_then(|e| e.link.clone());
        let Some((_, raw)) = link else {
            self.render();
            return;
        };
        let opened = NSURL::URLWithString(&NSString::from_str(&raw))
            .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
        if !opened && let Some(label) = d.banner.borrow().as_ref() {
            label.setStringValue(ns_string!("Couldn’t open this meeting link."));
        }
    }
}
