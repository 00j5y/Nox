use nox::{Event, Layout, Screen, Size, State};
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyObject, ProtocolObject, Sel},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::*;
use std::cell::{Cell, OnceCell, RefCell};
mod assistant;
mod bubble;
mod calendar;
mod clipboard;
mod controller;
mod cover;
mod desk;
#[cfg(feature = "distribution")]
mod distribution;
mod ears;
mod glass;
mod guide;
mod jobs;
mod media;
mod monitor;
mod player;
use nox::media::Player;
mod settings;
mod shelf;
mod signals;
mod skylight;
mod surface;
#[cfg(feature = "gallery")]
mod trial;
mod ui;
use nox::activity::{Action, Deck, Lock, Page};
use nox::assistant::Assistant;
use nox::bubble::Row;
use nox::screens::{Display, Off};
use surface::Surface;

fn motion_reduced() -> bool {
    settings::on("Still") || NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

fn geometry(screen: &NSScreen, virtual_notch: bool) -> Option<Layout> {
    let f = screen.frame();
    let left = screen.auxiliaryTopLeftArea();
    let right = screen.auxiliaryTopRightArea();
    Screen {
        x: f.origin.x,
        top: f.origin.y + f.size.height,
        size: Size {
            w: f.size.width,
            h: f.size.height,
        },
        inset: screen.safeAreaInsets().top,
        gap: (left.size.width > 0. && right.size.width > 0.)
            .then_some((left.origin.x + left.size.width, right.origin.x)),
        scale: screen.backingScaleFactor(),
    }
    .layout(virtual_notch)
}

struct IslandData {
    panel: Retained<NSPanel>,
    closing: Cell<bool>,
    swipe: Cell<nox::scene::Swipe>,
    canvas: Option<Retained<controller::Canvas>>,
    surface: Option<Surface>,
    layout: Layout,
    state: Cell<State>,
    retired: Cell<bool>,
    locked: Cell<bool>,
    raised: Cell<bool>,
    area: OnceCell<Retained<NSTrackingArea>>,
    beads: bubble::Beads,
}

define_class!(
    // SAFETY: AppKit delivers tracking and delayed selectors on the main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = IslandData]
    struct Island;
    unsafe impl NSObjectProtocol for Island {}
    impl Island{
        #[unsafe(method(mouseEntered:))]
        fn enter(&self,_event:&NSEvent){self.send(Event::Enter)}
        #[unsafe(method(mouseExited:))]
        fn exit(&self,_event:&NSEvent){self.send(Event::Exit)}
        #[unsafe(method(noxTimeout:))]
        fn timeout(&self,_sender:Option<&AnyObject>){self.send(Event::Timeout)}
        #[unsafe(method(noxTrim:))]
        fn trim(&self,_sender:Option<&AnyObject>){
            let d=self.ivars();
            if !d.retired.get() && !d.state.get().expanded(){d.closing.set(false);d.resize(false);if let Some(s)=&d.surface{s.paint(None,true);s.rested()}}
        }
        #[unsafe(method(noxLand:))]
        fn land(&self,_sender:Option<&AnyObject>){self.ivars().beads.land()}
    }
);

fn rect(l: Layout, size: Size) -> NSRect {
    NSRect::new(
        NSPoint::new(l.center - size.w / 2., l.top - size.h),
        NSSize::new(size.w, size.h),
    )
}

impl IslandData {
    fn resize(&self, open: bool) {
        let size = if open {
            self.layout.open
        } else {
            self.surface
                .as_ref()
                .map_or(self.layout.closed, Surface::rest)
        };
        self.fit(size)
    }
    fn fit(&self, size: Size) {
        self.panel.setFrame_display(rect(self.layout, size), true);
        if let Some(surface) = &self.surface {
            surface.place(size);
        }
    }
}

/// A clear panel over the menu bar that never takes the focus.
fn overlay(mtm: MainThreadMarker, frame: NSRect) -> Retained<NSPanel> {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        frame,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: the caller owns the panel for its whole lifetime.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setMovable(false);
    panel.setHidesOnDeactivate(false);
    panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
    panel.setLevel(NSStatusWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel
}

impl Island {
    fn new(mtm: MainThreadMarker, layout: Layout, scale: f64, baseline: bool) -> Retained<Self> {
        let panel = overlay(mtm, rect(layout, layout.closed));
        let view = panel.contentView().expect("content view");
        let mut canvas_ref = None;
        let surface = if baseline {
            panel.setBackgroundColor(Some(&NSColor::blackColor()));
            panel.setIgnoresMouseEvents(true);
            None
        } else {
            let canvas = controller::Canvas::make(mtm, view.bounds());
            canvas.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable,
            );
            view.addSubview(&canvas);
            let surface = Surface::new(&canvas, layout, scale);
            if !settings::on("NoDrop") {
                shelf::install(&view);
            }
            canvas_ref = Some(canvas);
            Some(surface)
        };
        let this = Self::alloc(mtm).set_ivars(IslandData {
            panel,
            closing: Cell::new(false),
            swipe: Cell::default(),
            canvas: canvas_ref,
            surface,
            layout,
            state: Cell::new(State::Closed),
            retired: Cell::new(false),
            locked: Cell::new(false),
            raised: Cell::new(false),
            area: OnceCell::new(),
            beads: Default::default(),
        });
        // SAFETY: NSObject init, then owner implements both mouse selectors and
        // outlives the tracking area, removed explicitly on teardown.
        let obj: Retained<Self> = unsafe { msg_send![super(this), init] };
        if !baseline {
            let options = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::default(),
                    options,
                    Some(&obj),
                    None,
                )
            };
            view.addTrackingArea(&area);
            let _ = obj.ivars().area.set(area);
        }
        obj.ivars().panel.orderFrontRegardless();
        obj
    }
    fn send(&self, event: Event) {
        let d = self.ivars();
        if d.retired.get() {
            return;
        }
        // Tracking areas can still fire behind the lock screen.
        if d.locked.get() && !matches!(event, Event::Lock | Event::ClearHud) {
            return;
        }
        let Some(surface) = &d.surface else { return };
        let old = d.state.get();
        let new = old.next(event);
        if old == new {
            return;
        }
        d.state.set(new);
        // An alert keeps its short panel while it closes.
        let resized = match new {
            State::Hud | State::Dragging => surface.shorten(true),
            State::Expanded | State::Intro => surface.shorten(false),
            _ => false,
        };
        if new == State::Expanded && old != State::Leaving {
            if matches!(old, State::Hover) && !settings::on("NoTouch") {
                // A light tap under the finger, only on a Force Touch trackpad.
                NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(
                    NSHapticFeedbackPattern::Alignment,
                    NSHapticFeedbackPerformanceTime::Now,
                )
            }
            controller::with_owner(|owner| {
                owner.ivars().deck.borrow_mut().enter(old, event);
                if owner.ivars().deck.borrow().page == Page::Home {
                    owner.listen_again()
                }
                if owner.ivars().deck.borrow().page == Page::Music {
                    owner.transport(None)
                }
            })
        }
        controller::repaint();
        // SAFETY: Both one-shot selectors take one nullable object and return void.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxTimeout:),
                None,
            );
            if let Some(ms) = new.delay_ms() {
                self.performSelector_withObject_afterDelay(
                    sel!(noxTimeout:),
                    None,
                    if new == State::Hover && settings::on("Instant") {
                        0.
                    } else if event == Event::Peek {
                        2.8
                    } else {
                        ms as f64 / 1000.
                    },
                );
            }
        }
        let open = new.expanded();
        if old.expanded() == open && !(open && resized) {
            return;
        }
        let reduced = motion_reduced();
        // SAFETY: noxTrim: is registered on Island. Cancel before reversal.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxTrim:),
                None,
            )
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        d.closing.set(!open && !reduced);
        if !open && let Some(view) = &d.canvas {
            view.setAccessibilityLabel(Some(ns_string!("Nox · Show activity")));
        }
        if open {
            d.resize(true)
        }
        let duration = surface.transition(open, reduced, new == State::Intro);
        CATransaction::commit();
        if !open {
            if reduced {
                d.resize(false);
            } else {
                // SAFETY: same selector contract as above.
                unsafe {
                    self.performSelector_withObject_afterDelay(
                        sel!(noxTrim:),
                        None,
                        duration + 0.02,
                    )
                }
            }
        }
    }
    /// The wings changed size: the shape springs to its new width. The panel
    /// covers both widths during the movement and shrinks after it.
    fn settle(&self, reduced: bool) {
        let d = self.ivars();
        let Some(surface) = &d.surface else { return };
        // SAFETY: noxTrim: is registered on Island and takes one nullable object.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxTrim:),
                None,
            )
        };
        if reduced {
            surface.transition(false, true, false);
            d.closing.set(false);
            d.resize(false);
            surface.rested();
            return;
        }
        let (now, rest) = (d.panel.frame().size, surface.rest());
        d.fit(Size {
            w: now.width.max(rest.w),
            h: now.height.max(rest.h),
        });
        d.closing.set(true);
        let duration = surface.transition(false, false, false);
        // SAFETY: same selector contract as above.
        unsafe { self.performSelector_withObject_afterDelay(sel!(noxTrim:), None, duration + 0.02) }
    }
    /// Bubbles stand beside a resting notch only. Returns whether they may show.
    fn bubbles(&self, row: Option<&Row>, media: &media::Transport, reduced: bool) -> bool {
        let d = self.ivars();
        let Some(surface) = &d.surface else {
            return false;
        };
        let rest = !d.state.get().expanded() && !d.locked.get();
        let row = row.filter(|_| rest);
        if let Some(wait) = d.beads.show(&d.panel, surface, row, media, reduced) {
            // SAFETY: noxLand: is registered on Island and takes one nullable object.
            unsafe {
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                    self,
                    sel!(noxLand:),
                    None,
                );
                self.performSelector_withObject_afterDelay(sel!(noxLand:), None, wait + 0.02)
            }
        }
        row.is_some()
    }
    /// Behind the lock screen the notch only shows a padlock and takes no input.
    fn lock(&self, locked: bool) {
        let d = self.ivars();
        if locked {
            // At once: a movement would show what is running.
            d.beads.clear();
            self.send(Event::Lock);
            if !d.raised.get() {
                d.raised.set(skylight::raise(&d.panel))
            }
        }
        d.locked.set(locked);
        d.panel.setIgnoresMouseEvents(locked);
    }
    fn retire(&self) {
        let d = self.ivars();
        d.retired.set(true);
        // SAFETY: all delayed methods are private to this owner.
        unsafe { NSObject::cancelPreviousPerformRequestsWithTarget(self) };
        if let (Some(v), Some(area)) = (d.panel.contentView(), d.area.get()) {
            v.removeTrackingArea(area);
        }
        d.beads.clear();
        d.panel.orderOut(None);
    }
}

#[derive(Default)]
struct AppData {
    wakeup: nox::timing::Wakeup,
    #[cfg(feature = "gallery")]
    smoke_stage: Cell<u8>,
    screens_off: RefCell<Off>,
    pane: Cell<usize>,
    #[cfg(feature = "distribution")]
    receipt_rejected: Cell<bool>,
    controls: Cell<Option<(Page, [&'static str; 3])>>,
    media: media::Transport,
    /// The channel of the assistants, only while one is on.
    hooks: RefCell<Option<nox::relay::Host>>,
    /// Which one the user is connecting, and how far that is.
    talk: Cell<Option<(Assistant, assistant::Talk)>>,
    /// The full screen player, only while it is open.
    show: RefCell<Option<std::rc::Rc<player::Show>>>,
    /// The guide of the first launch, only while it is open.
    guide: RefCell<Option<std::rc::Rc<guide::Guide>>>,
    /// The card of the lock screen.
    card: RefCell<Option<std::rc::Rc<player::Card>>>,
    /// Lyrics on the desktop.
    desk: desk::Desk,
    ears: ears::Ears,
    sources: RefCell<signals::Sources>,
    settings: OnceCell<Retained<NSWindow>>,
    deck: RefCell<Deck>,
    islands: RefCell<Vec<Retained<Island>>>,
    status: OnceCell<Retained<NSStatusItem>>,
}

define_class!(
    // SAFETY: AppKit owns the run loop. All UI state is main-thread confined.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = AppData]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowWillClose:))]
        fn settings_close(&self,_note:&NSNotification){
            if let Some(w)=self.ivars().settings.get(){w.setContentView(None);}
        }
    }
    unsafe impl NSApplicationDelegate for Delegate{
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self,_notification:&NSNotification){
            self.ivars().deck.borrow_mut().prefer_music=settings::on("MusicFirst");
            self.menu();
            #[cfg(feature="gallery")]
            if std::env::args_os().nth(1).is_some_and(|s|s=="--smoke"){
                self.rebuild(true);
                self.exercise_panel();
                return
            }
            #[cfg(feature="gallery")]
            if let Some(name)=std::env::args().find_map(|a|a.strip_prefix("--show=").map(str::to_owned)){
                self.rebuild(false);
                self.studio(&name);
                return
            }
            if settings::on("LocalEvents")&&!std::env::args_os().any(|a|a=="--baseline"){self.jobs()}
            if !std::env::args_os().any(|a|a=="--baseline"){self.ivars().sources.borrow_mut().configure();calendar::restore(self.mtm());for who in Assistant::ALL{if settings::on(who.facts().on){self.attend(who)}}}
            let plain=std::env::args_os().any(|a|a=="--baseline"||a=="--no-intro");
            let intro=!plain&&!settings::on("SkipIntro");
            let first=!plain&&!settings::on(guide::SEEN);
            self.rebuild(intro&&!first);
            // A screen without room for the guide keeps the short welcome.
            if first&&!self.open_guide(0)&&intro{self.rebuild(true)}
            if !std::env::args_os().any(|a|a=="--baseline"){self.follow();self.resume();}
            // SAFETY: both centers invoke a one-notification selector. Delegate
            // is retained for the duration of the application run loop.
            unsafe {
                NSNotificationCenter::defaultCenter().addObserver_selector_name_object(self,sel!(noxChanged:),Some(NSApplicationDidChangeScreenParametersNotification),None);
                for name in [NSSystemClockDidChangeNotification,NSSystemTimeZoneDidChangeNotification]{
                    NSNotificationCenter::defaultCenter().addObserver_selector_name_object(self,sel!(noxClockChanged:),Some(name),None);
                }
                let session=NSDistributedNotificationCenter::defaultCenter();
                for (name,action) in [(ns_string!("com.apple.screenIsLocked"),sel!(noxLocked:)),(ns_string!("com.apple.screenIsUnlocked"),sel!(noxUnlocked:))]{
                    session.addObserver_selector_name_object_suspensionBehavior(self,action,Some(name),None,NSNotificationSuspensionBehavior::DeliverImmediately);
                }
                let ws=NSWorkspace::sharedWorkspace().notificationCenter();
                for name in [NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,NSWorkspaceDidWakeNotification]{
                    ws.addObserver_selector_name_object(self,sel!(noxChanged:),Some(name),None);
                }
            }
        }
        #[unsafe(method(applicationWillTerminate:))]
        fn leaving(&self,_notification:&NSNotification){self.ivars().hooks.take();}
    }
    impl Delegate{
        #[cfg(feature="gallery")]
        #[unsafe(method(noxTour:))]
        fn tour(&self,_sender:Option<&AnyObject>){self.rehearse("tour")}
        #[cfg(feature="gallery")]
        #[unsafe(method(noxSmoke:))]
        fn smoke(&self,_sender:Option<&AnyObject>){
            self.exercise_panel()
        }
        #[unsafe(method(noxDisplay:))]
        fn display(&self,b:&NSSwitch){
            self.turn_off(|off,all|off.set(b.tag() as u32,b.state()==0,all));
            self.rebuild(false)
        }
        #[unsafe(method(noxLocked:))]
        fn locked(&self,_note:&NSNotification){self.session(true)}
        #[unsafe(method(noxUnlocked:))]
        fn unlocked(&self,_note:&NSNotification){self.session(false)}
        #[unsafe(method(noxLower:))]
        fn lower_now(&self,_sender:Option<&AnyObject>){
            let islands=self.ivars().islands.borrow().clone();
            if islands.iter().all(|i|!i.ivars().raised.get()||i.ivars().locked.get()){return}
            if islands.iter().any(|i|i.ivars().state.get()!=State::Closed){self.lower(1.5)}else{self.rebuild(false)}
        }
        #[unsafe(method(noxCurtain:))]
        fn curtain(&self,_sender:Option<&AnyObject>){self.drop_show()}
        #[unsafe(method(noxGuide:))]
        fn guide_button(&self,b:&NSButton){
            use nox::guide::Press;
            self.answer(match b.tag(){0=>Press::Next,1=>Press::Back,2=>Press::Later,n=>Press::Tile((n-10).max(0) as usize)})
        }
        #[unsafe(method(noxPage:))]
        fn page_gone(&self,_sender:Option<&AnyObject>){self.guide_page()}
        #[unsafe(method(noxNight:))]
        fn night_over(&self,_sender:Option<&AnyObject>){self.guide_over()}
        #[unsafe(method(noxPlayerExit:))]
        fn player_exit(&self,_note:&NSNotification){self.check_player()}
        #[unsafe(method(noxClockChanged:))]
        fn clock_changed(&self,_note:&NSNotification){self.schedule(0.)}
        #[unsafe(method(noxLocalProgress:))]
        fn local_job(&self,n:&NSNotification){self.progress(n)}
        #[unsafe(method(noxMusicHint:))]
        fn hint(&self,note:&NSNotification){
            self.announced(note);
            unsafe{
                NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(self,sel!(noxMusicRead:),None);
                self.performSelector_withObject_afterDelay(sel!(noxMusicRead:),None,0.28);
            }
        }
        #[unsafe(method(noxMusicRead:))]
        fn read_music(&self,_sender:Option<&AnyObject>){media::trace("read asked");if !self.resume(){self.transport(None)}}
        #[unsafe(method(noxTool:))]
        fn tool(&self,item:&NSMenuItem){
            self.tool_action(item.tag())
        }
        #[unsafe(method(noxSection:))]
        fn section(&self,b:&NSButton){
            if b.tag()>=100{self.tool_action(b.tag()-100)}else{self.preferences_at(b.tag() as usize)}
        }
        #[unsafe(method(noxSettings:))]
        fn prefs(&self,_sender:&NSMenuItem){self.preferences()}
        #[unsafe(method(noxPref:))]
        fn pref(&self,b:&NSSwitch){self.preference(b)}
        #[unsafe(method(noxPump:))]
        fn tick(&self,_sender:Option<&AnyObject>){self.pump()}
        #[unsafe(method(noxAction:))]
        fn menu_action(&self,item:&NSMenuItem){
            let a=match item.tag(){
                0..=5=>Action::Select(Page::ALL[item.tag() as usize]),
                6=>Action::Prev,7=>Action::Main,8=>Action::Next,
                n=>Action::Start(n as u64)
            };
            self.act(a);
            if item.tag()<=5 {self.peek();return}
            let t=controller::now();
            let mut deck=self.ivars().deck.borrow_mut();
            let name=deck.page.name();
            deck.notice(t,name.into(),"Hover to open".into(),0.,1300);
            drop(deck); self.pump();
        }
        #[unsafe(method(noxChanged:))]
        fn changed(&self,_note:&NSNotification){
            self.rebuild(false);
            self.guide_moved();
            if self.ivars().pane.get()==settings::DISPLAYS && self.ivars().settings.get().is_some_and(|win|win.isVisible()){
                self.preferences_at(settings::DISPLAYS)
            }
        }
        #[unsafe(method(noxVirtual:))]
        fn toggle(&self,item:&NSMenuItem){
            let hide=item.state()!=0;
            NSUserDefaults::standardUserDefaults().setBool_forKey(hide,ns_string!("HideVirtual"));
            item.setState((!hide) as isize);
            self.rebuild(false);
        }
        #[unsafe(method(noxReplay:))]
        fn replay(&self,_item:&NSMenuItem){self.rebuild(true)}
    }
);

fn virtual_enabled() -> bool {
    !NSUserDefaults::standardUserDefaults().boolForKey(ns_string!("HideVirtual"))
}

impl Delegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(AppData {
            screens_off: RefCell::new(settings::screens_off()),
            ..AppData::default()
        });
        // SAFETY: initialized NSObject subclass, main thread.
        unsafe { msg_send![super(this), init] }
    }
    /// macOS says only that the session locks or opens, never how or by whom.
    fn session(&self, locked: bool) {
        let data = self.ivars();
        if locked && settings::on("NoLock") {
            self.veil();
            return;
        }
        data.deck.borrow_mut().session(controller::now(), locked);
        self.drop_show();
        let islands = data.islands.borrow().clone();
        for island in &islands {
            island.lock(locked)
        }
        self.pump()
    }
    /// New panels return to the normal desktop level once the padlock is gone.
    fn lower(&self, seconds: f64) {
        // SAFETY: registered single-argument selector on the main run loop.
        unsafe {
            NSObject::cancelPreviousPerformRequestsWithTarget_selector_object(
                self,
                sel!(noxLower:),
                None,
            );
            self.performSelector_withObject_afterDelay(sel!(noxLower:), None, seconds);
        }
    }
    /// The screens the user left to Nox.
    fn used_screens(&self) -> Vec<Retained<NSScreen>> {
        let screens = NSScreen::screens(self.mtm());
        if settings::on("MainOnly") {
            return screens.iter().take(1).collect();
        }
        let off = self.ivars().screens_off.borrow();
        let shown = |s: &Retained<NSScreen>| settings::screen_id(s).is_none_or(|id| !off.hides(id));
        screens.iter().filter(shown).collect()
    }
    /// Saves the screens turned off, only when that list changes.
    fn turn_off(&self, change: impl FnOnce(&mut Off, &[Display])) {
        let all = settings::attached(self.mtm());
        let mut off = self.ivars().screens_off.borrow_mut();
        let before = off.write();
        change(&mut off, &all);
        let after = off.write();
        drop(off);
        if after != before {
            settings::keep_off(&after)
        }
    }
    fn rebuild(&self, intro: bool) {
        let mtm = self.mtm();
        // First: all that follows may ask for the used screens.
        self.turn_off(Off::settle);
        self.drop_show();
        self.drop_card();
        self.desk_moved();
        let old = self.ivars().islands.take();
        for island in old {
            island.retire()
        }
        let mut next = Vec::new();
        let show_virtual = virtual_enabled();
        let baseline = std::env::args_os().any(|arg| arg == "--baseline");
        for screen in self.used_screens() {
            if let Some(mut layout) = geometry(&screen, show_virtual) {
                if settings::on("Tall") && !layout.physical {
                    layout.open.h = (layout.open.h + 8.)
                        .min(screen.frame().size.height - screen.safeAreaInsets().top);
                    layout.closed.h += 8.;
                }
                if settings::on("Wide") {
                    let f = screen.frame();
                    let distance = layout.center - f.origin.x;
                    layout.open.w = layout
                        .open
                        .w
                        .max(426_f64.min(2. * distance.min(f.size.width - distance)));
                }
                let island = Island::new(mtm, layout, screen.backingScaleFactor(), baseline);
                if !baseline && intro && !motion_reduced() {
                    island.send(Event::Launch)
                } else if let Some(surface) = &island.ivars().surface {
                    // Same content as before the rebuild: no second entrance.
                    let deck = self.ivars().deck.borrow();
                    let row = controller::row(&deck, controller::now(), &layout);
                    let shut = matches!(deck.lock, Lock::Closing(_) | Lock::Closed);
                    drop(deck);
                    let media = &self.ivars().media;
                    surface.wings(row.wing.clone(), false, media, motion_reduced(), true);
                    surface.transition(false, true, false);
                    island.ivars().resize(false);
                    if shut {
                        island.lock(true)
                    } else {
                        island.bubbles(Some(&row), media, true);
                    }
                }
                next.push(island);
            }
        }
        self.ivars().islands.replace(next);
        self.schedule(0.);
    }
    fn menu(&self) {
        let mtm = self.mtm();
        let status =
            NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = status.button(mtm) {
            match ui::image("moon.stars.fill", 14.) {
                Some(moon) => {
                    moon.setTemplate(true);
                    button.setImage(Some(&moon));
                }
                None => button.setTitle(ns_string!("Nox")),
            }
            button.setToolTip(Some(ns_string!("Nox")));
            button.setAccessibilityLabel(Some(ns_string!("Nox")));
        }
        let menu = NSMenu::new(mtm);
        // SAFETY: action methods accept the sending menu item. AppKit handles
        // terminate: via the responder chain. The delegate outlives the menu.
        unsafe {
            for (id, name, icon) in [
                (0, "Today", "sun.max"),
                (1, "Focus", "timer"),
                (2, "Stopwatch", "stopwatch"),
                (3, "Music", "music.note"),
                (4, "System", "cpu"),
                (5, "Agenda", "calendar"),
                (6, "Previous / Reset", "backward.end"),
                (7, "Start / Pause", "playpause"),
                (8, "Next / +1 minute", "forward.end"),
                (15, "Start 15 minutes", "hourglass"),
                (25, "Start 25 minutes", "hourglass"),
                (50, "Start 50 minutes", "hourglass"),
            ] {
                let item = menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(name),
                    Some(sel!(noxAction:)),
                    &NSString::from_str(if id < 6 {
                        settings::shortcut(id as usize)
                    } else {
                        ""
                    }),
                );
                item.setImage(ui::image(icon, 13.).as_deref());
                item.setTag(id);
                item.setTarget(Some(self));
            }
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            const TOOLS: [(isize, &str, &str); 9] = [
                (settings::DESK, "Lyrics on Desktop", "quote.bubble"),
                (5, "Connect Apple Music…", "music.note"),
                (6, "Connect Spotify…", "waveform"),
                (7, "Disconnect player", "xmark.circle"),
                (4, "File Shelf…", "tray.full"),
                (0, "Clipboard…", "doc.on.clipboard"),
                (1, "Clear & disable clipboard", "trash"),
                (2, "Calendar…", "calendar"),
                (3, "Clear & disable calendar", "trash"),
            ];
            const _: () = settings::apart(&TOOLS);
            for (tag, title, icon) in TOOLS {
                let item = menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    Some(sel!(noxTool:)),
                    ns_string!(""),
                );
                item.setImage(ui::image(icon, 13.).as_deref());
                item.setTarget(Some(self));
                item.setTag(tag);
            }
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            let toggle = menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Virtual notch"),
                Some(sel!(noxVirtual:)),
                ns_string!(""),
            );
            toggle.setTarget(Some(self));
            toggle.setTag(85);
            toggle.setState(virtual_enabled() as isize);
            let prefs = menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Settings…"),
                Some(sel!(noxSettings:)),
                ns_string!(","),
            );
            prefs.setTarget(Some(self));
            let replay = menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Replay intro"),
                Some(sel!(noxReplay:)),
                ns_string!(""),
            );
            replay.setTarget(Some(self));
            let guide = menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Setup guide…"),
                Some(sel!(noxTool:)),
                ns_string!(""),
            );
            guide.setTarget(Some(self));
            guide.setTag(settings::GUIDE);
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Quit Nox"),
                Some(sel!(terminate:)),
                ns_string!("q"),
            );
        }
        status.setMenu(Some(&menu));
        let _ = self.ivars().status.set(status);
        self.desk_item()
    }
}
pub fn run() {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--hook") {
        assistant::hook()
    }
    #[cfg(feature = "distribution")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--verify-update")
    {
        if distribution::update().is_none() {
            eprintln!("Update verification failed or public keys missing.");
            std::process::exit(2)
        }
        println!("Local digest and signed manifest match. No installation performed.");
        return;
    }
    #[cfg(feature = "gallery")]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--render-gallery")
    {
        autoreleasepool(|_| surface::render_gallery().expect("export native layers"));
        return;
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--activity")
    {
        autoreleasepool(|_| jobs::post());
        return;
    }
    let mtm = MainThreadMarker::new().expect("main thread");
    let (app, delegate) = autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let delegate = Delegate::new(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        (app, delegate)
    });
    controller::register(delegate.clone());
    app.run();
    drop(delegate);
}

#[cfg(feature = "gallery")]
impl Delegate {
    /// Opens one window with invented content, for photos.
    fn studio(&self, name: &str) {
        let mtm = self.mtm();
        match name {
            "shelf" => shelf::sample(mtm),
            "shelf-empty" => shelf::show(mtm),
            "clipboard" => clipboard::sample(mtm),
            "clipboard-off" => clipboard::show(mtm),
            "calendar" => calendar::sample(mtm),
            "calendar-off" => calendar::show(mtm),
            "pods" => {
                self.ivars().ears.pods.replace(Some(nox::gallery::pods()));
                self.ivars().ears.here.set(true);
                self.ears_card(true, 3800);
            }
            "music" | "player" | "lock-player" | "tour" | "bubbles" => self.rehearse(name),
            name if name.starts_with("desk-") => self.rehearse(name),
            name if name.starts_with("guide") => {
                // `guide`, or `guide-3` for one page.
                let step = name.strip_prefix("guide-").and_then(|n| n.parse().ok());
                self.open_guide(step.unwrap_or(0));
            }
            pane => self.preferences_at(pane.parse().unwrap_or(0)),
        }
    }
    /// On a clean Mac runner only. No simulated global input or system settings.
    fn exercise_panel(&self) {
        let data = self.ivars();
        let stage = data.smoke_stage.get();
        let island = data
            .islands
            .borrow()
            .first()
            .cloned()
            .expect("requires one visible display");
        let d = island.ivars();
        match stage {
            0 => assert!(data.status.get().is_some()),
            1 => {
                island.send(Event::Open);
                self.act(Action::Start(15));
                assert!(d.state.get().expanded() && data.deck.borrow().focus.running());
                assert_eq!(d.panel.frame().size.width, d.layout.open.w);
            }
            2 => {
                self.act(Action::Main);
                assert!(!data.deck.borrow().focus.running());
                island.send(Event::Exit);
                island.send(Event::Timeout);
                island.send(Event::Open);
                self.act(Action::Select(Page::Watch));
            }
            3 => {
                // Two clocks at rest: the second one stands in a bubble.
                self.act(Action::Main);
                self.act(Action::Start(15));
                assert_eq!(d.beads.standing(), 0);
                island.send(Event::Peek);
                island.send(Event::Timeout);
                self.pump();
                assert_eq!(d.state.get(), State::Closed);
                assert_eq!(d.beads.standing(), 1);
            }
            4 => {
                // The full screen player hides the bubble until it is gone.
                // Sampled now: a Mac awake for minutes would have finished the song.
                let mut track = nox::gallery::track();
                track.sampled = controller::now();
                data.deck.borrow_mut().track = Some(track);
                self.open_show();
                assert!(data.show.borrow().is_some());
                assert_eq!(d.beads.standing(), 0);
                self.drop_show();
                self.exercise_desk();
                self.exercise_guide();
                data.deck.borrow_mut().track = None;
                self.pump();
                assert_eq!(d.beads.standing(), 1);
            }
            5 => {
                self.guide_freed();
                island.send(Event::DragEnter);
                self.pump();
                assert_eq!(d.state.get(), State::Dragging);
                assert_eq!(d.beads.standing(), 0);
                island.send(Event::DragExit);
                island.send(Event::Timeout);
                self.rebuild(false);
                assert!(d.retired.get());
            }
            6 => {
                self.exercise_assistants();
                // The hooks take their time elsewhere, then call the next step.
                data.smoke_stage.set(stage + 1);
                return trial::start(self);
            }
            _ => {
                assert!(!d.retired.get());
                assert_eq!(data.desk.standing(), 0);
                println!("NOX_SMOKE_OK");
                NSApplication::sharedApplication(self.mtm()).terminate(None);
                return;
            }
        }
        data.smoke_stage.set(stage + 1);
        // SAFETY: this gallery-only selector has one nullable object parameter.
        unsafe {
            self.performSelector_withObject_afterDelay(
                sel!(noxSmoke:),
                None,
                if stage == 0 { 1.5 } else { 0.45 },
            )
        };
    }
}
