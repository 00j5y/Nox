//! One transient file shelf per application. The island only owns a drop view.
//! All AppKit objects and callbacks stay on the main thread.
use dispatch2::{DispatchQueue, DispatchQueueGlobalPriority, GlobalQueueIdentifier};
use objc2::{
    AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send,
    rc::{Allocated, Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::{Cell, OnceCell, RefCell};

use super::ui::{self, Ink, rect};
use nox::files::{LIMIT, merge};
type File = Retained<NSURL>;
type Drag = ProtocolObject<dyn NSDraggingInfo>;

thread_local! {
    static SHELF: OnceCell<Retained<NoxShelf>> = const { OnceCell::new() };
}

fn shelf(mtm: MainThreadMarker) -> Retained<NoxShelf> {
    SHELF.with(|s| s.get_or_init(|| NoxShelf::new(mtm)).clone())
}

/// Call once per island, after its content has been added to `view`.
///
/// `view` must be a plain container, not the layer-hosting view itself. Existing
/// subviews move inside the drop target: clicks still reach them first, while
/// file drags they do not handle go up to this registered ancestor.
pub(super) fn install(view: &NSView) {
    // SAFETY: NoxFileDrop inherits NSView's designated initializer, no ivars.
    let target: Retained<NoxFileDrop> =
        unsafe { msg_send![NoxFileDrop::alloc(view.mtm()), initWithFrame: view.bounds()] };
    target.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    // SAFETY: exported constant on all supported macOS versions.
    target.registerForDraggedTypes(&NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]));
    // Same bounds and origin, so frames and autoresizing masks stay valid.
    for child in view.subviews().to_vec() {
        target.addSubview(&child);
    }
    view.addSubview(&target);
}

pub(super) fn show(mtm: MainThreadMarker) {
    let owner = shelf(mtm);
    NSApplication::sharedApplication(mtm).activate();
    owner.ivars().panel.makeKeyAndOrderFront(None);
}

fn local_url(value: &NSString) -> Option<File> {
    let url = NSURL::URLWithString(value)?;
    if !url.isFileURL()
        || url
            .host()
            .is_some_and(|h| h.length() > 0 && !h.isEqualToString(ns_string!("localhost")))
        || url.user().is_some()
        || url.password().is_some()
        || url.port().is_some()
        || url.fragment().is_some()
        || url.query().is_some()
        || !url.path()?.hasPrefix(ns_string!("/"))
    {
        return None;
    }
    // Finder can send file-reference URLs. Store the path form so names and
    // duplicate detection stay stable. Deleted files yield None.
    url.filePathURL()
}

// Validate the entire batch before changing the shelf. Do not silently drop
// a subset of a large selection or evict older references.
fn dropped_files(sender: &Drag) -> Option<Vec<File>> {
    let items = sender.draggingPasteboard().pasteboardItems()?;
    let count = items.count();
    if !(1..=LIMIT).contains(&count) {
        return None;
    }
    (0..count)
        .map(|i| {
            // SAFETY: read just public.file-url from this drag, never the clipboard.
            let s = items
                .objectAtIndex(i)
                .stringForType(unsafe { NSPasteboardTypeFileURL })?;
            local_url(&s)
        })
        .collect()
}

fn operation(sender: &Drag) -> NSDragOperation {
    sender.draggingSourceOperationMask() & NSDragOperation::Copy
}

define_class!(
    // SAFETY: NSView's drag destination callbacks run on the main thread.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct NoxFileDrop;
    unsafe impl NSObjectProtocol for NoxFileDrop {}
    unsafe impl NSDraggingDestination for NoxFileDrop {
        #[unsafe(method(draggingEntered:))]
        fn entered(&self, sender: &Drag) -> NSDragOperation {
            let op = operation(sender);
            if op == NSDragOperation::Copy {
                drag(self, true)
            }
            op
        }
        #[unsafe(method(draggingExited:))]
        fn exited(&self, _: Option<&Drag>) {
            drag(self, false)
        }
        #[unsafe(method(draggingEnded:))]
        fn ended(&self, _: &Drag) {
            drag(self, false)
        }

        #[unsafe(method(draggingUpdated:))]
        fn updated(&self, sender: &Drag) -> NSDragOperation {
            operation(sender)
        }

        #[unsafe(method(prepareForDragOperation:))]
        fn prepare(&self, sender: &Drag) -> bool {
            operation(sender) == NSDragOperation::Copy
        }

        #[unsafe(method(performDragOperation:))]
        fn receive(&self, sender: &Drag) -> bool {
            drag(self, false);
            self.window().is_some_and(|window| window.isVisible())
                && receive_files(self.mtm(), sender)
        }
    }
);

fn receive_files(mtm: MainThreadMarker, sender: &Drag) -> bool {
    if operation(sender) != NSDragOperation::Copy {
        return false;
    }
    let owner = shelf(mtm);
    let ui = owner.ivars();
    let focus = dropped_files(sender).and_then(|files| merge(&mut ui.files.borrow_mut(), files));
    if let Some(index) = focus {
        ui.reload(Some(index));
    } else {
        ui.status.setStringValue(ns_string!(
            "Drop local files only. The shelf holds up to 128 items."
        ));
    }
    // Keep the source application active during the drag.
    ui.panel.orderFrontRegardless();
    focus.is_some()
}

struct ShelfUI {
    files: RefCell<Vec<File>>,
    panel: Retained<NSPanel>,
    table: Retained<NSTableView>,
    empty: Vec<Retained<NSView>>,
    status: Retained<NSTextField>,
    preview: Retained<NSButton>,
    share: Retained<NSButton>,
    remove: Retained<NSButton>,
    clear: Retained<NSButton>,
    picker: RefCell<Option<Retained<NSSharingServicePicker>>>,
    quick_look: RefCell<Option<Retained<NSPanel>>>,
    generation: Cell<u64>,
    checking: Cell<bool>,
}

define_class!(
    // SAFETY: the lazy main-thread owner outlives the table's weak references
    // and button targets. No mutable borrow spans an AppKit UI update.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = ShelfUI]
    struct NoxShelf;
    unsafe impl NSObjectProtocol for NoxShelf {}
    unsafe impl NSTableViewDataSource for NoxShelf {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn rows(&self, _: &NSTableView) -> isize {
            self.ivars().files.borrow().len() as isize
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn writer(&self, _: &NSTableView, row: isize) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            self.ivars().file(row).map(ProtocolObject::from_retained)
        }
    }
    unsafe impl NSControlTextEditingDelegate for NoxShelf {}
    unsafe impl NSTableViewDelegate for NoxShelf {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn cell(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: isize) -> Option<Retained<NSView>> {
            self.row_label(row)
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, _: &NSNotification) {
            self.ivars().invalidate();
            self.ivars().update_controls();
        }
    }
    unsafe impl NSSharingServicePickerDelegate for NoxShelf {
        #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
        fn chosen(&self, picker: &NSSharingServicePicker, _: Option<&NSSharingService>) {
            let mut active = self.ivars().picker.borrow_mut();
            if active.as_deref().is_some_and(|p| std::ptr::eq(p, picker))
                && let Some(current) = active.take()
            {
                // AppKit is still inside this picker: release it after the callback.
                let _ = Retained::autorelease_ptr(current);
            }
        }
    }
    unsafe impl NSWindowDelegate for NoxShelf {
        #[unsafe(method(windowWillClose:))]
        fn closing(&self, note: &NSNotification) {
            let ui = self.ivars();
            if note.object().as_deref().is_some_and(|w| std::ptr::eq(w, &*ui.panel as &AnyObject)) {
                ui.end_actions();
            } else {
                // QLPreviewView closes with its window and releases the preview.
                if let Some(panel) = ui.quick_look.take() { let _ = Retained::autorelease_ptr(panel); }
            }
        }
    }
    impl NoxShelf {
        #[unsafe(method(noxRemove:))]
        fn remove(&self, _: &NSButton) {
            let ui = self.ivars();
            let selected = ui.table.selectedRowIndexes();
            let first = selected.firstIndex();
            if first >= ui.files.borrow().len() { return; }
            ui.end_actions();
            let mut files = ui.files.borrow_mut();
            for index in (0..files.len()).rev() {
                if selected.containsIndex(index) { files.remove(index); }
            }
            let next = files.len().checked_sub(1).map(|last| first.min(last));
            drop(files);
            ui.reload(next);
        }

        #[unsafe(method(noxClear:))]
        fn clear(&self, _: &NSButton) {
            let ui = self.ivars();
            ui.end_actions();
            ui.files.borrow_mut().clear();
            ui.reload(None);
        }

        #[unsafe(method(noxShare:))]
        fn share(&self, sender: &NSButton) {
            let ui = self.ivars();
            let selected = ui.table.selectedRowIndexes();
            let items: Vec<Retained<AnyObject>> = ui.files.borrow().iter().enumerate()
                .filter(|(index, _)| selected.containsIndex(*index))
                .map(|(_, url)| url.clone().into_super().into_super()).collect();
            if items.is_empty() { return; }
            let array = NSArray::from_retained_slice(&items);
            // SAFETY: every item is an NSURL conforming to NSPasteboardWriting.
            let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &array) };
            picker.setDelegate(Some(ProtocolObject::from_ref(self)));
            ui.picker.replace(Some(picker.clone()));
            picker.showRelativeToRect_ofView_preferredEdge(sender.bounds(), sender, NSRectEdge::MinY);
        }

        #[unsafe(method(noxPreview:))]
        fn preview(&self, _: &NSButton) {
            let ui = self.ivars();
            let Some(file) = ui.file(ui.table.selectedRow()) else { return };
            if ui.checking.replace(true) { return; }
            let generation = ui.generation.get();
            ui.update_controls();
            // At most one metadata lookup. Do not block AppKit on a file provider.
            let queue = GlobalQueueIdentifier::Priority(DispatchQueueGlobalPriority::Default);
            DispatchQueue::global_queue(queue).exec_async(move || {
                let ready = autoreleasepool(|_| preview_ready(&file));
                DispatchQueue::main().exec_async(move || {
                    if let Some(mtm) = MainThreadMarker::new() {
                        shelf(mtm).finish_preview(file, generation, ready);
                    }
                });
            });
        }
    }
);

const W: f64 = 540.;
const H: f64 = 464.;
const ROW: f64 = 48.;

fn panel(
    mtm: MainThreadMarker,
    width: f64,
    height: f64,
    extra: NSWindowStyleMask,
) -> Retained<NSPanel> {
    let p = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        rect(0., 0., width, height),
        NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | extra,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: the owner holds a strong reference and controls teardown.
    unsafe { p.setReleasedWhenClosed(false) };
    p.setHidesOnDeactivate(false);
    p.setFloatingPanel(true);
    p.setLevel(NSFloatingWindowLevel);
    p.setCollectionBehavior(
        NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    p.center();
    p
}

// Only request metadata. In particular, do not request an iCloud download.
fn preview_ready(file: &NSURL) -> bool {
    file.removeAllCachedResourceValues();
    // SAFETY: Foundation resource keys and status constants on macOS 14+.
    let (local, readable, cloud, status, current, link) = unsafe {
        (
            NSURLVolumeIsLocalKey,
            NSURLIsReadableKey,
            NSURLIsUbiquitousItemKey,
            NSURLUbiquitousItemDownloadingStatusKey,
            NSURLUbiquitousItemDownloadingStatusCurrent,
            NSURLIsSymbolicLinkKey,
        )
    };
    let keys = NSArray::from_slice(&[local, readable, cloud, status, link]);
    let Ok(values) = file.resourceValuesForKeys_error(&keys) else {
        return false;
    };
    let flag = |key| {
        values
            .objectForKey(key)?
            .downcast_ref::<NSNumber>()
            .map(NSNumber::boolValue)
    };
    flag(local) == Some(true)
        && flag(readable) == Some(true)
        && flag(link) == Some(false)
        && match flag(cloud) {
            Some(false) => true,
            Some(true) => values.objectForKey(status).is_some_and(|value| {
                value
                    .downcast_ref::<NSString>()
                    .is_some_and(|s| s.isEqualToString(current))
            }),
            None => false,
        }
}

// Quick Look UI is part of the system Quartz umbrella. Resolve it only on an
// explicit preview request. No helper process, alternate file opener or shell.
fn preview_view(file: &NSURL, _mtm: MainThreadMarker) -> Option<Retained<NSView>> {
    let quartz =
        NSBundle::bundleWithPath(ns_string!("/System/Library/Frameworks/Quartz.framework"))?;
    // SAFETY: fixed system framework, not a path derived from a drop.
    if !quartz.isLoaded() && !unsafe { quartz.load() } {
        return None;
    }
    let class = AnyClass::get(c"QLPreviewView")?;
    class.instance_method(sel!(setPreviewItem:))?;
    class.instance_method(sel!(setAutostarts:))?;
    class.instance_method(sel!(setShouldCloseWithWindow:))?;
    // SAFETY: QLPreviewView is an NSView. Its previewItem is id<QLPreviewItem>
    // (NSURL conforms). Both property setters below take Objective-C BOOL.
    unsafe {
        let alloc: Allocated<NSView> = msg_send![class, alloc];
        let view: Option<Retained<NSView>> =
            msg_send![alloc, initWithFrame: rect(0., 0., 620., 430.)];
        let view = view?;
        let _: () = msg_send![&view, setAutostarts: false];
        let _: () = msg_send![&view, setShouldCloseWithWindow: true];
        let _: () = msg_send![&view, setPreviewItem: file];
        Some(view)
    }
}

impl NoxShelf {
    fn finish_preview(&self, file: File, generation: u64, ready: bool) {
        let ui = self.ivars();
        ui.checking.set(false);
        ui.update_controls();
        if ui.generation.get() != generation || !ui.panel.isVisible() {
            return;
        }
        if !ready {
            ui.status.setStringValue(ns_string!(
                "File unavailable. Check access or download it in Finder."
            ));
            return;
        }
        let Some(view) = preview_view(&file, self.mtm()) else {
            ui.status
                .setStringValue(ns_string!("Quick Look is unavailable."));
            return;
        };
        ui.close_preview();
        let panel = panel(self.mtm(), 620., 430., NSWindowStyleMask::Resizable);
        panel.setContentView(Some(&view));
        if let Some(name) = file.lastPathComponent() {
            panel.setTitle(&name);
        }
        panel.setDelegate(Some(ProtocolObject::from_ref(self)));
        ui.quick_look.replace(Some(panel.clone()));
        panel.makeKeyAndOrderFront(None);
    }

    fn row_label(&self, row: isize) -> Option<Retained<NSView>> {
        let url = self.ivars().file(row)?;
        let path = url.path()?;
        let view = NSView::initWithFrame(NSView::alloc(self.mtm()), rect(0., 0., 480., ROW));
        view.setToolTip(Some(&path));
        let picture = NSImageView::initWithFrame(
            NSImageView::alloc(self.mtm()),
            rect(8., (ROW - 32.) / 2., 32., 32.),
        );
        picture.setImage(Some(&NSWorkspace::sharedWorkspace().iconForFile(&path)));
        view.addSubview(&picture);
        let name = url.lastPathComponent()?.to_string();
        let folder = url.URLByDeletingLastPathComponent()?.path()?;
        let folder = folder.stringByAbbreviatingWithTildeInPath().to_string();
        let name = ui::text(&view, &name, rect(50., 23., 420., 18.), 13., Ink::Plain);
        name.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        let place = ui::text(&view, &folder, rect(50., 7., 420., 15.), 11., Ink::Soft);
        place.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
        for label in [name, place] {
            label.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        }
        Some(view)
    }

    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let panel = panel(mtm, W, H, NSWindowStyleMask::empty());
        panel.setTitle(ns_string!("File Shelf"));
        ui::dress(&panel);
        // A drag that starts on a row belongs to the file, not to the window.
        panel.setMovableByWindowBackground(false);
        let content = ui::glass(mtm, W, H);
        panel.setContentView(Some(&content));
        let status = ui::header(
            &content,
            ("tray.full.fill", ui::TEAL),
            "File Shelf",
            "",
            rect(24., H - 86., W - 48., 42.),
        );
        let list = rect(24., 68., W - 48., H - 176.);
        ui::group(&content, list);
        let empty = ui::empty(
            &content,
            "tray.and.arrow.down",
            "Drop files on the notch",
            "They stay here until you quit. Originals never move.",
            NSPoint::new(W / 2., 68. + list.size.height / 2.),
        );
        // The inset table style brings its own margins and rounded selection.
        let list = rect(26., 70., list.size.width - 4., list.size.height - 4.);
        let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), list);
        scroll.setBorderType(NSBorderType::NoBorder);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        let table = NSTableView::initWithFrame(
            NSTableView::alloc(mtm),
            rect(0., 0., list.size.width, list.size.height),
        );
        table.setStyle(NSTableViewStyle::Inset);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setHeaderView(None);
        table.setRowHeight(ROW);
        table.setIntercellSpacing(NSSize::new(0., 2.));
        table.setAllowsMultipleSelection(true);
        table.setAccessibilityLabel(Some(ns_string!("Files")));
        table.setColumnAutoresizingStyle(
            NSTableViewColumnAutoresizingStyle::LastColumnOnlyAutoresizingStyle,
        );
        table.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        let column =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("file"));
        column.setWidth(list.size.width - 36.);
        column.setEditable(false);
        table.addTableColumn(&column);
        // Never negotiate a move or delete, even with Finder.
        for local in [false, true] {
            table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Copy, local);
        }
        scroll.setDocumentView(Some(&table));
        table.sizeLastColumnToFit();
        content.addSubview(&scroll);

        let button = |title: &NSString, icon: &str, x: f64, width: f64| {
            // SAFETY: no action until a live target has been installed.
            let button = unsafe { NSButton::buttonWithTitle_target_action(title, None, None, mtm) };
            button.setFrame(rect(x, 20., width, 32.));
            ui::decorate(&button, icon, 12.);
            content.addSubview(&button);
            button
        };
        let preview = button(ns_string!("Quick Look"), "eye", 20., 122.);
        preview.setKeyEquivalent(ns_string!(" "));
        preview.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
        let share = button(ns_string!("Share…"), "square.and.arrow.up", 144., 104.);
        share.sendActionOn(NSEventMask::LeftMouseDown);
        let remove = button(ns_string!("Remove"), "minus.circle", W - 236., 106.);
        let clear = button(ns_string!("Clear All"), "trash", W - 128., 108.);
        remove.setToolTip(Some(ns_string!(
            "Remove the selection from Nox. Originals stay in place."
        )));
        clear.setToolTip(Some(ns_string!(
            "Empty the shelf. Originals stay in place."
        )));

        let this = Self::alloc(mtm).set_ivars(ShelfUI {
            files: RefCell::default(),
            panel,
            table,
            empty,
            status,
            preview,
            share,
            remove,
            clear,
            picker: RefCell::default(),
            quick_look: RefCell::default(),
            generation: Cell::new(0),
            checking: Cell::new(false),
        });
        // SAFETY: NSObject initializer and main-thread lifetime of the owner.
        let owner: Retained<Self> = unsafe { msg_send![super(this), init] };
        let ui = owner.ivars();
        ui.panel
            .setDelegate(Some(ProtocolObject::from_ref(&*owner)));
        // SAFETY: selectors accept exactly the sending button. The owner
        // implements both table protocols and stays alive while UI is in use.
        unsafe {
            ui.table
                .setDataSource(Some(ProtocolObject::from_ref(&*owner)));
            ui.table
                .setDelegate(Some(ProtocolObject::from_ref(&*owner)));
            for (button, action) in [
                (&ui.preview, sel!(noxPreview:)),
                (&ui.share, sel!(noxShare:)),
                (&ui.remove, sel!(noxRemove:)),
                (&ui.clear, sel!(noxClear:)),
            ] {
                button.setTarget(Some(&owner));
                button.setAction(Some(action));
            }
        }
        ui.update_controls();
        owner
    }
}

impl ShelfUI {
    fn file(&self, row: isize) -> Option<File> {
        self.files.borrow().get(usize::try_from(row).ok()?).cloned()
    }
    fn close_preview(&self) {
        if let Some(window) = self.quick_look.take() {
            window.close();
        }
    }
    fn invalidate(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
    }
    fn end_actions(&self) {
        self.invalidate();
        if let Some(picker) = self.picker.take() {
            picker.close();
        }
        self.close_preview();
    }
    fn update_controls(&self) {
        let count = self.files.borrow().len();
        let selected = self.table.numberOfSelectedRows();
        self.preview
            .setEnabled(selected == 1 && !self.checking.get());
        self.share.setEnabled(selected > 0);
        self.remove.setEnabled(selected > 0);
        self.clear.setEnabled(count > 0);
        for view in &self.empty {
            view.setHidden(count > 0);
        }
        if self.checking.get() {
            self.status
                .setStringValue(ns_string!("Checking preview availability…"));
        } else if count == 0 {
            self.status
                .setStringValue(ns_string!("Nothing on the shelf yet."));
        } else {
            self.status.setStringValue(&NSString::from_str(&format!(
                "{count} of {LIMIT} · Drag a row to another app to copy it."
            )));
        }
    }
    fn reload(&self, focus: Option<usize>) {
        self.invalidate();
        self.table.reloadData();
        if let Some(i) = focus {
            self.table
                .selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(i), false);
            self.table.scrollRowToVisible(i as isize);
        }
        self.update_controls();
    }
}

fn drag(view: &NSView, start: bool) {
    if let Some(window) = view.window() {
        super::controller::with_owner(|owner| {
            let list = owner.ivars().islands.borrow().clone();
            for island in list {
                if island.ivars().panel.windowNumber() == window.windowNumber() {
                    island.send(if start {
                        nox::Event::DragEnter
                    } else {
                        nox::Event::DragExit
                    });
                }
            }
        });
    }
}

/// Photo studio only: system files that exist on every Mac.
#[cfg(feature = "gallery")]
pub(super) fn sample(mtm: MainThreadMarker) {
    let owner = shelf(mtm);
    let files = [
        "/System/Applications/Music.app",
        "/System/Library/CoreServices/DefaultDesktop.heic",
        "/System/Library/Fonts/Helvetica.ttc",
        "/etc/hosts",
        "/Library",
    ]
    .map(|p| NSURL::fileURLWithPath(&NSString::from_str(p)));
    merge(&mut owner.ivars().files.borrow_mut(), files.to_vec());
    owner.ivars().reload(Some(1));
    show(mtm);
}
