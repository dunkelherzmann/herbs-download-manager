//! Each system's own way in for what egui doesn't take (§5.4): links and text dragged from a browser onto the window,
//! and on the Mac the files opened with the app (Open With, a drop on its Dock icon), which come as an Apple Event.
//! Whatever arrives goes to `drops`, where the window takes it.

/// Called in `main` before the window's event loop starts: on the Mac, files the app is opened with arrive while it
/// launches, before there is a window.
pub fn before_launch() {
    #[cfg(target_os = "macos")]
    mac::before_launch();
}

/// Called once the window exists: the window takes drags of links and text (and files, where egui would miss them).
pub fn install(cc: &eframe::CreationContext<'_>) {
    #[cfg(target_os = "macos")]
    mac::install(cc);
    #[cfg(windows)]
    win::install(cc);
    #[cfg(all(unix, not(target_os = "macos")))]
    wayland::install(cc);
    let _ = cc;
    INSTALLED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Called each frame with how many windows the app has: its other windows (Add Links, a download's window) take
/// drops too, as soon as they open. Does nothing until `install` has run, so the tests' windows are left alone.
pub fn cover_windows(windows: usize) {
    if !INSTALLED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::cover_windows();
    #[cfg(windows)]
    win::cover_windows();
    #[cfg(all(unix, not(target_os = "macos")))]
    wayland::cover_windows(windows);
    let _ = windows;
}

static INSTALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What a drag holds, in the order the window reads it: files first, else the links' addresses, else their text,
/// else a web page's HTML. `None` when it holds nothing the window takes.
pub fn read(files: Vec<std::path::PathBuf>, urls: &[String], text: Option<String>, html: Option<String>) -> Option<crate::drops::Handed> {
    use crate::drops::Handed;
    if !files.is_empty() {
        return Some(Handed::Files(files));
    }
    let mut words: Vec<String> = urls.iter().filter(|u| !u.trim().is_empty()).cloned().collect();
    if let Some(text) = text.filter(|t| !t.trim().is_empty() && !words.iter().any(|w| w == t.trim())) {
        words.push(text);
    }
    if words.is_empty() {
        return html.filter(|h| !h.trim().is_empty()).map(Handed::Text);
    }
    Some(Handed::Text(words.join("\n")))
}

/// Whether what is dragged is worth the copy sign: files (read when dropped), or text holding links.
pub fn takes(what: &crate::drops::Handed) -> bool {
    match what {
        crate::drops::Handed::Files(_) => true,
        crate::drops::Handed::Text(text) => !hd_core::links::find(text).is_empty(),
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject};
    use objc2::{AllocAnyThread, ClassType, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_foundation::NSObjectProtocol;
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSDragOperation, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypeHTML, NSPasteboardTypeString,
        NSPasteboardTypeURL, NSView,
    };
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSNotificationCenter, NSPoint, NSString, NSURL};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::path::PathBuf;

    /// 'aevt' 'odoc': open these documents; '----': the event's direct object.
    const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
    const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        /// Hears the Open Documents event: Open With in Finder, files dropped on the Dock icon.
        #[unsafe(super(NSObject))]
        #[name = "HDMOpenDocuments"]
        struct OpenDocuments;

        impl OpenDocuments {
            #[unsafe(method(handleOpen:withReply:))]
            fn handle_open(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                let list: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
                let Some(list) = list else { return };
                let path = |d: &NSAppleEventDescriptor| d.fileURLValue().and_then(|u| u.path()).map(|p| PathBuf::from(p.to_string()));
                let n = list.numberOfItems();
                let files: Vec<PathBuf> = if n > 0 { (1..=n).filter_map(|i| list.descriptorAtIndex(i)).filter_map(|d| path(&d)).collect() } else { path(&list).into_iter().collect() };
                crate::drops::hand_and_show(files);
            }
        }
    );

    /// AppKit puts in its own Open Documents handler as it finishes launching, which hands the files to the
    /// application delegate (winit's, which ignores them); the app's own goes in after it, before the event comes.
    pub fn before_launch() {
        let block = block2::RcBlock::new(|_| {
            let handler: Retained<OpenDocuments> = unsafe { msg_send![OpenDocuments::alloc(), init] };
            let manager = NSAppleEventManager::sharedAppleEventManager();
            let action = sel!(handleOpen:withReply:);
            let () = unsafe { msg_send![&manager, setEventHandler: &*handler, andSelector: action, forEventClass: CORE_EVENTS, andEventID: OPEN_DOCUMENTS] };
            // The manager keeps its handler unretained: this one lives as long as the app.
            std::mem::forget(handler);
        });
        let observer = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(objc2_app_kit::NSApplicationWillFinishLaunchingNotification),
                None,
                None,
                &block,
            )
        };
        std::mem::forget(observer);
    }

    define_class!(
        /// A see-through view over the whole window that takes drags of files, links and text. Clicks pass through it
        /// (`hitTest:` finds nothing), so egui's own view still gets the mouse; winit's own drop handling sees files
        /// only.
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[name = "HDMDropView"]
        struct DropView;

        impl DropView {
            #[unsafe(method(hitTest:))]
            fn hit_test(&self, _point: NSPoint) -> *mut NSView {
                std::ptr::null_mut()
            }

            #[unsafe(method(draggingEntered:))]
            fn dragging_entered(&self, sender: &AnyObject) -> NSDragOperation {
                hovering(sender)
            }

            #[unsafe(method(draggingUpdated:))]
            fn dragging_updated(&self, sender: &AnyObject) -> NSDragOperation {
                hovering(sender)
            }

            #[unsafe(method(draggingExited:))]
            fn dragging_exited(&self, _sender: Option<&AnyObject>) {
                crate::drops::set_hovering(false);
            }

            #[unsafe(method(prepareForDragOperation:))]
            fn prepare(&self, _sender: &AnyObject) -> Bool {
                Bool::YES
            }

            #[unsafe(method(performDragOperation:))]
            fn perform(&self, sender: &AnyObject) -> Bool {
                crate::drops::set_hovering(false);
                match dragged(sender) {
                    Some(what) => {
                        crate::drops::hand(what);
                        Bool::YES
                    }
                    None => Bool::NO,
                }
            }

            #[unsafe(method(concludeDragOperation:))]
            fn conclude(&self, _sender: Option<&AnyObject>) {
                crate::drops::set_hovering(false);
            }
        }
    );

    fn hovering(sender: &AnyObject) -> NSDragOperation {
        let take = dragged(sender).is_some_and(|w| super::takes(&w));
        crate::drops::set_hovering(take);
        if take { NSDragOperation::Copy } else { NSDragOperation::None }
    }

    /// What the drag's pasteboard holds, as the window takes it.
    fn dragged(sender: &AnyObject) -> Option<crate::drops::Handed> {
        let pb: Retained<NSPasteboard> = unsafe { msg_send![sender, draggingPasteboard] };
        let items = pb.pasteboardItems().map(|a| a.to_vec()).unwrap_or_default();
        let strings = |kind: &objc2_app_kit::NSPasteboardType| items.iter().filter_map(|i| i.stringForType(kind)).map(|s| s.to_string()).collect::<Vec<_>>();
        let files: Vec<PathBuf> = strings(unsafe { NSPasteboardTypeFileURL })
            .iter()
            .filter_map(|u| NSURL::URLWithString(&NSString::from_str(u)))
            .filter_map(|u| u.path())
            .map(|p| PathBuf::from(p.to_string()))
            .collect();
        let urls = strings(unsafe { NSPasteboardTypeURL });
        let text = pb.stringForType(unsafe { NSPasteboardTypeString }).map(|s| s.to_string());
        let html = pb.stringForType(unsafe { NSPasteboardTypeHTML }).map(|s| s.to_string());
        super::read(files, &urls, text, html)
    }

    pub fn install(cc: &eframe::CreationContext<'_>) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Ok(handle) = cc.window_handle() else { return };
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else { return };
        let view: &NSView = unsafe { appkit.ns_view.cast().as_ref() };
        cover(view, mtm);
    }

    /// Every window the app has opened since: its content view gets a drop view, once.
    pub fn cover_windows() {
        let Some(mtm) = MainThreadMarker::new() else { return };
        for window in objc2_app_kit::NSApplication::sharedApplication(mtm).windows().iter() {
            // Only egui's own windows (winit's view), not menus or the system's panels.
            let Some(view) = window.contentView() else { continue };
            let egui_window = view.class().name().to_bytes().starts_with(b"Winit");
            if egui_window && !view.subviews().iter().any(|v| v.isKindOfClass(DropView::class())) {
                cover(&view, mtm);
            }
        }
    }

    fn cover(view: &NSView, mtm: MainThreadMarker) {
        let drop_view: Retained<DropView> = unsafe { msg_send![DropView::alloc(mtm), initWithFrame: view.bounds()] };
        drop_view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        let kinds = unsafe { [NSPasteboardTypeFileURL, NSPasteboardTypeURL, NSPasteboardTypeString, NSPasteboardTypeHTML] };
        drop_view.registerForDraggedTypes(&NSArray::from_slice(&kinds));
        view.addSubview(&drop_view);
    }
}

#[cfg(windows)]
mod win {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, POINTL};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible};
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Ole::{
        CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop,
        ReleaseStgMedium, RevokeDragDrop,
    };
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::core::{Ref, implement, w};

    /// The window's own drop target, in place of winit's (which takes files only): files, links and text.
    #[implement(IDropTarget)]
    struct Target {
        /// What the drag over the window holds, read as it came in.
        dragged: RefCell<Option<crate::drops::Handed>>,
    }

    impl Target {
        fn effect(&self) -> DROPEFFECT {
            if self.dragged.borrow().as_ref().is_some_and(super::takes) { DROPEFFECT_COPY } else { DROPEFFECT_NONE }
        }
    }

    impl IDropTarget_Impl for Target_Impl {
        fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            *self.dragged.borrow_mut() = data.as_ref().and_then(read);
            let e = self.effect();
            crate::drops::set_hovering(e == DROPEFFECT_COPY);
            unsafe { *effect = e };
            Ok(())
        }

        fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            unsafe { *effect = self.effect() };
            Ok(())
        }

        fn DragLeave(&self) -> windows::core::Result<()> {
            *self.dragged.borrow_mut() = None;
            crate::drops::set_hovering(false);
            Ok(())
        }

        fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            crate::drops::set_hovering(false);
            self.dragged.borrow_mut().take();
            let what = data.as_ref().and_then(read);
            unsafe { *effect = if what.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
            if let Some(what) = what {
                crate::drops::hand(what);
            }
            Ok(())
        }
    }

    /// One format's bytes, if the drag holds it.
    fn bytes(data: &IDataObject, format: u32) -> Option<Vec<u8>> {
        let asked = FORMATETC { cfFormat: format as u16, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        unsafe {
            let mut medium = data.GetData(&asked).ok()?;
            let global: HGLOBAL = medium.u.hGlobal;
            let at = GlobalLock(global) as *const u8;
            let out = (!at.is_null()).then(|| std::slice::from_raw_parts(at, GlobalSize(global)).to_vec());
            let _ = GlobalUnlock(global);
            ReleaseStgMedium(&mut medium);
            out
        }
    }

    /// UTF-16 text up to its first NUL.
    fn utf16(bytes: &[u8]) -> String {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
        String::from_utf16_lossy(&units)
    }

    fn files(data: &IDataObject) -> Vec<PathBuf> {
        let asked = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let mut out = Vec::new();
        unsafe {
            let Ok(mut medium) = data.GetData(&asked) else { return out };
            let drop = HDROP(GlobalLock(medium.u.hGlobal));
            if !drop.0.is_null() {
                for n in 0..DragQueryFileW(drop, u32::MAX, None) {
                    let mut name = vec![0u16; DragQueryFileW(drop, n, None) as usize + 1];
                    let len = DragQueryFileW(drop, n, Some(&mut name)) as usize;
                    out.push(PathBuf::from(String::from_utf16_lossy(&name[..len])));
                }
                let _ = GlobalUnlock(medium.u.hGlobal);
            }
            ReleaseStgMedium(&mut medium);
        }
        out
    }

    /// Files, else the link's address (a link dragged from a browser), else text, else the HTML a selection carries
    /// (its "HTML Format" header left out).
    fn read(data: &IDataObject) -> Option<crate::drops::Handed> {
        let url = bytes(data, unsafe { RegisterClipboardFormatW(w!("UniformResourceLocatorW")) }).map(|b| utf16(&b));
        let text = bytes(data, CF_UNICODETEXT.0 as u32).map(|b| utf16(&b));
        let html = bytes(data, unsafe { RegisterClipboardFormatW(w!("HTML Format")) })
            .map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_string())
            .map(|h| h.find('<').map(|at| h[at..].to_string()).unwrap_or_default());
        super::read(files(data), &url.into_iter().collect::<Vec<_>>(), text, html)
    }

    pub fn install(cc: &eframe::CreationContext<'_>) {
        let Ok(handle) = cc.window_handle() else { return };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
        let hwnd = HWND(win32.hwnd.get() as *mut _);
        unsafe {
            // winit's own drop target is off (main.rs), and with it its OleInitialize.
            if OleInitialize(None).is_err() {
                eprintln!("Herb's Download Manager can't take drops: OLE didn't start");
                return;
            }
        }
        cover(hwnd);
    }

    thread_local! {
        /// The windows that have the app's drop target.
        static COVERED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    }

    /// Every window the app has opened since on this thread (egui's other windows): winit's drop target, which
    /// takes files only, is replaced by the app's, once.
    pub fn cover_windows() {
        unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> BOOL {
            if unsafe { IsWindowVisible(hwnd) }.as_bool() && !COVERED.with(|c| c.borrow().contains(&(hwnd.0 as isize))) {
                cover(hwnd);
            }
            BOOL(1)
        }
        unsafe {
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(0));
        }
    }

    fn cover(hwnd: HWND) {
        COVERED.with(|c| c.borrow_mut().push(hwnd.0 as isize));
        unsafe {
            let _ = RevokeDragDrop(hwnd);
            let target: IDropTarget = Target { dragged: RefCell::new(None) }.into();
            if let Err(e) = RegisterDragDrop(hwnd, &target) {
                eprintln!("Herb's Download Manager can't take drops: {e}");
            }
        }
    }
}

/// The address in a `text/x-moz-url` (the address, then the link's title, a line each). Firefox writes it in
/// UTF-16, Chromium's browsers (Edge, Chrome) on Wayland in UTF-8. An address starts with a letter, so in UTF-16
/// (little-endian, maybe after its mark) the second byte is zero.
pub fn moz_url(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
    let utf16 = bytes.len() >= 2 && bytes[0] != 0 && bytes[1] == 0;
    let text = if utf16 {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    text.lines().map(|l| l.trim_matches(|c: char| c == '\0' || c.is_whitespace())).find(|l| !l.is_empty()).map(String::from)
}

/// What a `text/uri-list` holds: local files, else its web addresses as text (a link dragged from a browser).
pub fn uri_list(list: &str) -> Option<crate::drops::Handed> {
    let uris: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let files: Vec<std::path::PathBuf> = uris
        .iter()
        .filter_map(|u| u.strip_prefix("file://"))
        // file:///path, or file://localhost/path.
        .filter_map(|rest| rest.find('/').map(|at| &rest[at..]))
        .map(|p| std::path::PathBuf::from(percent_decode(p)))
        .collect();
    let others: Vec<String> = uris.iter().filter(|u| !u.starts_with("file://")).map(|u| u.to_string()).collect();
    read(files, &others, None, None)
}

/// `%20` and the like, as bytes, read as UTF-8.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(h), Some(l)) = (bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex))
        {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(all(unix, not(target_os = "macos")))]
mod wayland {
    //! winit takes no drops at all on Wayland (only X11's files): the app opens its own connection on the window's
    //! display, as the clipboard does (smithay-clipboard), with a data device for each seat.
    //!
    //! Each window's clipboard has a data device of its own too, and GNOME (Mutter) sends a drag only to the app's
    //! newest one: once a window opens, the app's data devices are made again, after its clipboard's, or no window
    //! of the app would take drops any more.
    use std::io::Read;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
    use sctk::data_device_manager::data_device::{DataDevice, DataDeviceHandler};
    use sctk::data_device_manager::data_offer::{DataOfferHandler, DragOffer};
    use sctk::data_device_manager::data_source::DataSourceHandler;
    use sctk::data_device_manager::{DataDeviceManagerState, WritePipe};
    use sctk::reexports::client::globals::registry_queue_init;
    use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
    use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
    use sctk::reexports::client::protocol::wl_data_source::WlDataSource;
    use sctk::reexports::client::protocol::wl_seat::WlSeat;
    use sctk::reexports::client::protocol::wl_surface::WlSurface;
    use sctk::reexports::client::{Connection, QueueHandle};
    use sctk::registry::{ProvidesRegistryState, RegistryState};
    use sctk::seat::{Capability, SeatHandler, SeatState};
    use sctk::{delegate_data_device, delegate_registry, delegate_seat, registry_handlers};

    /// The kinds the window reads, best first: files or links, Firefox's link, text, HTML.
    const KINDS: [&str; 6] = ["text/uri-list", "text/x-moz-url", "text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "text/html"];

    struct State {
        registry: RegistryState,
        seats: SeatState,
        conn: Connection,
        /// The serial of the drag's last enter, to accept it with.
        serial: u32,
    }

    /// The data devices, made on the drops thread's queue and made again from the window's thread.
    struct Devices {
        manager: DataDeviceManagerState,
        queue: QueueHandle<State>,
        conn: Connection,
        seats: Vec<WlSeat>,
        devices: Vec<DataDevice>,
    }

    static DEVICES: Mutex<Option<Devices>> = Mutex::new(None);

    impl Devices {
        /// Makes each seat's data device again, the newest of the app's, and lets the old ones go.
        fn remake(&mut self) {
            self.devices = self.seats.iter().map(|s| self.manager.get_data_device(&self.queue, s)).collect();
            let _ = self.conn.flush();
        }
    }

    /// The window count went up: once the new window's clipboard has its data device (made on its own thread, soon
    /// after the window), the app's are made again, newer than it.
    pub fn cover_windows(windows: usize) {
        static SEEN: AtomicUsize = AtomicUsize::new(0);
        if windows <= SEEN.swap(windows, Ordering::Relaxed) {
            return;
        }
        let _ = std::thread::Builder::new().name("drops-again".into()).spawn(|| {
            for wait in [300, 1200] {
                std::thread::sleep(Duration::from_millis(wait));
                if let Some(d) = DEVICES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    d.remake();
                }
            }
        });
    }

    /// The best kind the offer has.
    fn kind_of(offer: &DragOffer) -> Option<String> {
        offer.with_mime_types(|kinds| KINDS.iter().find(|k| kinds.iter().any(|m| m == *k)).map(|k| k.to_string()))
    }

    /// Reads the offer as `kind` (the source writes it through a pipe).
    fn receive(conn: &Connection, offer: &DragOffer, kind: &str) -> Option<crate::drops::Handed> {
        let mut pipe = offer.receive(kind.to_string()).ok()?;
        conn.flush().ok()?;
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes).ok()?;
        let text = || String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string();
        match kind {
            "text/uri-list" => super::uri_list(&text()),
            "text/x-moz-url" => super::read(Vec::new(), &super::moz_url(&bytes).into_iter().collect::<Vec<_>>(), None, None),
            "text/html" => super::read(Vec::new(), &[], None, Some(text())),
            _ => super::read(Vec::new(), &[], Some(text()), None),
        }
    }

    impl DataDeviceHandler for State {
        fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice, _: f64, _: f64, _: &WlSurface) {
            let Some(offer) = self.offer(device) else { return };
            self.serial = offer.serial;
            let Some(kind) = kind_of(&offer) else {
                offer.accept_mime_type(self.serial, None);
                offer.set_actions(DndAction::empty(), DndAction::empty());
                return;
            };
            offer.accept_mime_type(self.serial, Some(kind.clone()));
            offer.set_actions(DndAction::Copy, DndAction::Copy);
            // Whether it holds links is read off the window's thread: the copy sign is taken back when it doesn't.
            let (conn, serial) = (self.conn.clone(), self.serial);
            std::thread::spawn(move || {
                let take = receive(&conn, &offer, &kind).is_some_and(|w| super::takes(&w));
                if !take {
                    offer.accept_mime_type(serial, None);
                    offer.set_actions(DndAction::empty(), DndAction::empty());
                    let _ = conn.flush();
                }
                crate::drops::set_hovering(take);
            });
        }

        fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
            crate::drops::set_hovering(false);
        }

        fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}

        fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

        fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
            crate::drops::set_hovering(false);
            let Some(offer) = self.offer(device) else { return };
            let Some(kind) = kind_of(&offer) else { return };
            let conn = self.conn.clone();
            std::thread::spawn(move || {
                let what = receive(&conn, &offer, &kind);
                offer.finish();
                offer.destroy();
                let _ = conn.flush();
                if let Some(what) = what {
                    crate::drops::hand(what);
                }
            });
        }
    }

    impl State {
        fn offer(&self, device: &WlDataDevice) -> Option<DragOffer> {
            let devices = DEVICES.lock().unwrap_or_else(|e| e.into_inner());
            devices.as_ref()?.devices.iter().find(|d| d.inner() == device)?.data().drag_offer()
        }
    }

    impl DataOfferHandler for State {
        fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, offer: &mut DragOffer, _: DndAction) {
            offer.set_actions(DndAction::Copy, DndAction::Copy);
        }

        fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    }

    // The app offers nothing itself; sctk asks for these all the same.
    impl DataSourceHandler for State {
        fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
        fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: String, _: WritePipe) {}
        fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
        fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
        fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
        fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
    }

    impl SeatHandler for State {
        fn seat_state(&mut self) -> &mut SeatState {
            &mut self.seats
        }
        fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: WlSeat) {
            if let Some(d) = DEVICES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                d.devices.push(d.manager.get_data_device(&d.queue, &seat));
                d.seats.push(seat);
            }
        }
        fn new_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: Capability) {}
        fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat, _: Capability) {}
        fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: WlSeat) {
            if let Some(d) = DEVICES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                d.devices.retain(|x| x.data().seat() != &seat);
                d.seats.retain(|s| s != &seat);
            }
        }
    }

    impl ProvidesRegistryState for State {
        fn registry(&mut self) -> &mut RegistryState {
            &mut self.registry
        }
        registry_handlers![SeatState];
    }

    delegate_registry!(State);
    delegate_seat!(State);
    delegate_data_device!(State);

    pub fn install(cc: &eframe::CreationContext<'_>) {
        let Ok(handle) = cc.display_handle() else { return };
        let RawDisplayHandle::Wayland(wayland) = handle.as_raw() else { return };
        let display = wayland.display.as_ptr();
        // The window's display outlives the app's window: the thread runs as long as the app.
        let conn = Connection::from_backend(unsafe { wayland_backend::client::Backend::from_foreign_display(display.cast()) });
        let started = std::thread::Builder::new().name("drops".into()).spawn(move || {
            let Ok((globals, mut queue)) = registry_queue_init::<State>(&conn) else { return };
            let qh = queue.handle();
            let Ok(manager) = DataDeviceManagerState::bind(&globals, &qh) else {
                eprintln!("Herb's Download Manager can't take drops: the desktop offers no drag and drop");
                return;
            };
            let seats = SeatState::new(&globals, &qh);
            let mut devices = Devices { manager, queue: qh.clone(), conn: conn.clone(), seats: seats.seats().collect(), devices: Vec::new() };
            devices.remake();
            *DEVICES.lock().unwrap_or_else(|e| e.into_inner()) = Some(devices);
            let mut state = State { registry: RegistryState::new(&globals), seats, conn: conn.clone(), serial: 0 };
            while queue.blocking_dispatch(&mut state).is_ok() {}
        });
        if let Err(e) = started {
            eprintln!("Herb's Download Manager can't take drops: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::Handed;

    #[test]
    fn a_drag_is_read_files_first_then_links_then_text_then_html() {
        let files = vec![std::path::PathBuf::from("/tmp/links.txt")];
        assert_eq!(read(files.clone(), &["https://a/x.zip".into()], Some("t".into()), None), Some(Handed::Files(files)));
        let link = read(Vec::new(), &["https://a/x.zip".into()], Some("https://a/x.zip".into()), Some("<a href=\"https://a/x.zip\">x</a>".into()));
        assert_eq!(link, Some(Handed::Text("https://a/x.zip".into())), "a browser's link: its address once");
        assert_eq!(read(Vec::new(), &[], Some("see https://a/y.zip".into()), None), Some(Handed::Text("see https://a/y.zip".into())));
        assert_eq!(read(Vec::new(), &[], Some("  ".into()), Some("<a href=\"https://a/z.zip\">z</a>".into())), Some(Handed::Text("<a href=\"https://a/z.zip\">z</a>".into())));
        assert_eq!(read(Vec::new(), &[], None, None), None);
        assert!(takes(&Handed::Text("https://a/x.zip".into())));
        assert!(!takes(&Handed::Text("no links here".into())), "the copy sign only when it holds links");
        assert!(takes(&Handed::Files(vec![])), "files are read when dropped");
    }

    #[test]
    fn a_moz_url_is_read_in_utf_16_from_firefox_and_utf_8_from_edge() {
        let firefox: Vec<u8> = "https://a/x.zip\nx".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(moz_url(&firefox).as_deref(), Some("https://a/x.zip"));
        assert_eq!(moz_url(b"https://a/y.zip\nThe y file").as_deref(), Some("https://a/y.zip"), "Edge and Chrome on Wayland");
        assert_eq!(moz_url(b"https://a/z.zip").as_deref(), Some("https://a/z.zip"), "no title");
        assert_eq!(moz_url(b"https://a/zz.zip\0").as_deref(), Some("https://a/zz.zip"), "a closing zero");
        assert_eq!(moz_url(b""), None);
    }

    #[test]
    fn a_uri_list_gives_local_files_or_web_links() {
        assert_eq!(
            uri_list("# from Files\r\nfile:///home/h/My%20links.txt\r\nfile://localhost/tmp/caf%C3%A9.html\r\n"),
            Some(Handed::Files(vec!["/home/h/My links.txt".into(), "/tmp/café.html".into()]))
        );
        assert_eq!(uri_list("https://example.com/a.zip\r\n"), Some(Handed::Text("https://example.com/a.zip".into())));
        assert_eq!(uri_list(""), None);
    }
}
