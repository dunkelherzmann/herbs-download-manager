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

/// Called each frame: the app's other windows (Add Links, a download's window) take drops too, as soon as they
/// open. Does nothing until `install` has run, so the tests' windows are left alone.
pub fn cover_windows() {
    if !INSTALLED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::cover_windows();
    #[cfg(windows)]
    win::cover_windows();
}

static INSTALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A copied part of a web page, as the clipboard holds it beside its text (§5.2): its HTML, and the page it came from
/// when the browser stores that (Chromium's browsers everywhere, Firefox on Linux and Windows).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CopiedPage {
    pub html: String,
    pub from: Option<String>,
}

/// The clipboard's copied page, read the system's own way; `None` when it holds no HTML, or where the system's way
/// isn't open (Linux under X11: the caller falls back to arboard's HTML alone).
pub fn copied_page() -> Option<CopiedPage> {
    #[cfg(target_os = "macos")]
    return mac::copied_page();
    #[cfg(windows)]
    return win::copied_page();
    #[cfg(all(unix, not(target_os = "macos")))]
    return wayland::copied_page();
    #[allow(unreachable_code)]
    None
}

/// Raises the main window with a launch's activation token (xdg-activation), the one way GNOME on Wayland brings a
/// minimized window back; false where there is no Wayland window or the compositor lacks the protocol.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn activate(token: &str) -> bool {
    wayland::activate(token)
}

/// Windows' "HTML Format": a header (`Version:`, `StartHTML:`, …, `SourceURL:` the page), then the HTML.
pub fn html_format(raw: &str) -> CopiedPage {
    let raw = raw.trim_end_matches('\0');
    let at = raw.find('<').unwrap_or(raw.len());
    let from = raw[..at]
        .lines()
        .find_map(|l| l.strip_prefix("SourceURL:"))
        .and_then(|u| hd_core::links::copied_from(u.trim().as_bytes()));
    CopiedPage { html: raw[at..].to_string(), from }
}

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
                crate::drops::hand_and_show(files, None);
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
                hovering(self, sender)
            }

            #[unsafe(method(draggingUpdated:))]
            fn dragging_updated(&self, sender: &AnyObject) -> NSDragOperation {
                hovering(self, sender)
            }

            #[unsafe(method(draggingExited:))]
            fn dragging_exited(&self, _sender: Option<&AnyObject>) {
                crate::drops::set_hovering(false);
                crate::drops::set_point(None);
            }

            #[unsafe(method(prepareForDragOperation:))]
            fn prepare(&self, _sender: &AnyObject) -> Bool {
                Bool::YES
            }

            #[unsafe(method(performDragOperation:))]
            fn perform(&self, sender: &AnyObject) -> Bool {
                crate::drops::set_hovering(false);
                crate::drops::set_point(point(self, sender));
                match dragged(sender) {
                    Some(what) => {
                        crate::drops::hand(what);
                        Bool::YES
                    }
                    None => {
                        crate::drops::set_point(None);
                        Bool::NO
                    }
                }
            }

            #[unsafe(method(concludeDragOperation:))]
            fn conclude(&self, _sender: Option<&AnyObject>) {
                crate::drops::set_hovering(false);
                crate::drops::set_point(None);
            }
        }
    );

    /// The main window's content view, whose drop view says where a drag is.
    static MAIN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// Where the drag is over the main window, from its top left; `None` over another window.
    fn point(view: &DropView, sender: &AnyObject) -> Option<(f32, f32)> {
        let over = unsafe { view.superview() }?;
        if Retained::as_ptr(&over) as usize != MAIN.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let at: NSPoint = unsafe { msg_send![sender, draggingLocation] };
        let at = view.convertPoint_fromView(at, None);
        let y = if view.isFlipped() { at.y } else { view.bounds().size.height - at.y };
        Some((at.x as f32, y as f32))
    }

    fn hovering(view: &DropView, sender: &AnyObject) -> NSDragOperation {
        let take = dragged(sender).is_some_and(|w| super::takes(&w));
        crate::drops::set_hovering(take);
        crate::drops::set_point(if take { point(view, sender) } else { None });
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

    /// The general pasteboard's HTML, and the page Chromium's browsers store with a copy.
    pub fn copied_page() -> Option<super::CopiedPage> {
        let pb = NSPasteboard::generalPasteboard();
        let html = pb.stringForType(unsafe { NSPasteboardTypeHTML })?.to_string();
        let from = pb.stringForType(&NSString::from_str("org.chromium.source-url")).and_then(|u| hd_core::links::copied_from(u.to_string().as_bytes()));
        Some(super::CopiedPage { html, from })
    }

    pub fn install(cc: &eframe::CreationContext<'_>) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Ok(handle) = cc.window_handle() else { return };
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else { return };
        let view: &NSView = unsafe { appkit.ns_view.cast().as_ref() };
        MAIN.store(view as *const NSView as usize, std::sync::atomic::Ordering::Relaxed);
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
    use windows::Win32::Foundation::{HGLOBAL, HWND, LPARAM, POINT, POINTL};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindow, IsWindowVisible};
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
        /// The window it covers, and whether it is the main one (where a drop on a row adds mirrors).
        hwnd: isize,
        main: bool,
    }

    impl Target {
        /// Where the drag (`at`, on the screen) is over the main window, in its points from the top left.
        fn point(&self, at: &POINTL) -> Option<(f32, f32)> {
            if !self.main {
                return None;
            }
            let hwnd = HWND(self.hwnd as *mut _);
            let mut p = POINT { x: at.x, y: at.y };
            let scale = unsafe {
                if !ScreenToClient(hwnd, &mut p).as_bool() {
                    return None;
                }
                GetDpiForWindow(hwnd).max(96) as f32 / 96.0
            };
            Some((p.x as f32 / scale, p.y as f32 / scale))
        }

        fn effect(&self) -> DROPEFFECT {
            if self.dragged.borrow().as_ref().is_some_and(super::takes) { DROPEFFECT_COPY } else { DROPEFFECT_NONE }
        }
    }

    impl IDropTarget_Impl for Target_Impl {
        fn DragEnter(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            *self.dragged.borrow_mut() = data.as_ref().and_then(read);
            let e = self.effect();
            crate::drops::set_hovering(e == DROPEFFECT_COPY);
            crate::drops::set_point(if e == DROPEFFECT_COPY { self.point(at) } else { None });
            unsafe { *effect = e };
            Ok(())
        }

        fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            let e = self.effect();
            crate::drops::set_point(if e == DROPEFFECT_COPY { self.point(at) } else { None });
            unsafe { *effect = e };
            Ok(())
        }

        fn DragLeave(&self) -> windows::core::Result<()> {
            *self.dragged.borrow_mut() = None;
            crate::drops::set_hovering(false);
            crate::drops::set_point(None);
            Ok(())
        }

        fn Drop(&self, data: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
            crate::drops::set_hovering(false);
            crate::drops::set_point(self.point(at));
            self.dragged.borrow_mut().take();
            let what = data.as_ref().and_then(read);
            unsafe { *effect = if what.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
            match what {
                Some(what) => crate::drops::hand(what),
                None => crate::drops::set_point(None),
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

    /// The clipboard's "HTML Format": the HTML and its `SourceURL:` (Chromium's browsers and Firefox write it).
    pub fn copied_page() -> Option<super::CopiedPage> {
        use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
        let format = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
        unsafe { OpenClipboard(None) }.ok()?;
        let raw = unsafe { GetClipboardData(format) }.ok().and_then(|handle| unsafe {
            let global = HGLOBAL(handle.0);
            let at = GlobalLock(global) as *const u8;
            let out = (!at.is_null()).then(|| std::slice::from_raw_parts(at, GlobalSize(global)).to_vec());
            let _ = GlobalUnlock(global);
            out
        });
        let _ = unsafe { CloseClipboard() };
        let page = super::html_format(&String::from_utf8_lossy(&raw?));
        (!page.html.trim().is_empty()).then_some(page)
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
        cover(hwnd, true);
    }

    thread_local! {
        /// The windows that have the app's drop target.
        static COVERED: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    }

    /// Every window the app has opened since on this thread (egui's other windows): winit's drop target, which
    /// takes files only, is replaced by the app's, once.
    pub fn cover_windows() {
        // A closed window's handle may come back as a new window's: forget the closed ones.
        COVERED.with(|c| c.borrow_mut().retain(|h| unsafe { IsWindow(Some(HWND(*h as *mut _))) }.as_bool()));
        unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> BOOL {
            if unsafe { IsWindowVisible(hwnd) }.as_bool() && !COVERED.with(|c| c.borrow().contains(&(hwnd.0 as isize))) {
                cover(hwnd, false);
            }
            BOOL(1)
        }
        unsafe {
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(each), LPARAM(0));
        }
    }

    fn cover(hwnd: HWND, main: bool) {
        COVERED.with(|c| c.borrow_mut().push(hwnd.0 as isize));
        unsafe {
            let _ = RevokeDragDrop(hwnd);
            let target: IDropTarget = Target { dragged: RefCell::new(None), hwnd: hwnd.0 as isize, main }.into();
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
    //! winit takes no drops at all on Wayland (only X11's files). They come through egui's clipboard instead: the
    //! compositor keeps one data device per app, and the clipboard's is it (vendor/smithay-clipboard/PATCH.md).
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use smithay_clipboard::sctk::reexports::client::Proxy;
    use smithay_clipboard::sctk::data_device_manager::data_offer::DragOffer;
    use smithay_clipboard::sctk::reexports::client::Connection;
    use smithay_clipboard::sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
    use smithay_clipboard::sctk::reexports::client::backend::{Backend, ObjectId};
    use smithay_clipboard::sctk::reexports::client::globals::{GlobalListContents, registry_queue_init};
    use smithay_clipboard::sctk::reexports::client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
    use smithay_clipboard::sctk::reexports::client::{Dispatch, QueueHandle};
    use smithay_clipboard::sctk::reexports::protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

    /// The kinds the window reads, best first: files or links, Firefox's link, text, HTML.
    const KINDS: [&str; 6] = ["text/uri-list", "text/x-moz-url", "text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "text/html"];

    /// The best kind the offer has.
    fn kind_of(offer: &DragOffer) -> Option<String> {
        offer.with_mime_types(|kinds| KINDS.iter().find(|k| kinds.iter().any(|m| m == *k)).map(|k| k.to_string()))
    }

    /// Reads the offer as `kind` (the source writes it through a pipe).
    fn receive(conn: &Connection, offer: &DragOffer, kind: &str) -> Option<crate::drops::Handed> {
        let pipe = offer.receive(kind.to_string()).ok()?;
        conn.flush().ok()?;
        let mut bytes = Vec::new();
        // A source that sends without end stops at 16 MB.
        pipe.take(16 << 20).read_to_end(&mut bytes).ok()?;
        let text = || String::from_utf8_lossy(&bytes).trim_end_matches('\0').to_string();
        match kind {
            "text/uri-list" => super::uri_list(&text()),
            "text/x-moz-url" => super::read(Vec::new(), &super::moz_url(&bytes).into_iter().collect::<Vec<_>>(), None, None),
            "text/html" => super::read(Vec::new(), &[], None, Some(text())),
            _ => super::read(Vec::new(), &[], Some(text()), None),
        }
    }

    struct Drops;

    /// The main window's surface, and whether the drag is over it (where a drop on a row adds mirrors).
    static MAIN: AtomicUsize = AtomicUsize::new(0);
    static OVER_MAIN: AtomicBool = AtomicBool::new(false);

    impl smithay_clipboard::DropHandler for Drops {
        fn enter(&self, conn: &Connection, offer: DragOffer) {
            let serial = offer.serial;
            let drag = crate::drops::drag_entered();
            let main = offer.surface.id().as_ptr() as usize == MAIN.load(Ordering::Relaxed);
            OVER_MAIN.store(main, Ordering::Relaxed);
            crate::drops::set_point(main.then_some((offer.x as f32, offer.y as f32)));
            let Some(kind) = kind_of(&offer) else {
                offer.accept_mime_type(serial, None);
                offer.set_actions(DndAction::empty(), DndAction::empty());
                return;
            };
            offer.accept_mime_type(serial, Some(kind.clone()));
            offer.set_actions(DndAction::Copy, DndAction::Copy);
            // Whether it holds links is read off the clipboard's thread: the copy sign is taken back when it doesn't.
            let conn = conn.clone();
            std::thread::spawn(move || {
                let take = receive(&conn, &offer, &kind).is_some_and(|w| super::takes(&w));
                if !take {
                    offer.accept_mime_type(serial, None);
                    offer.set_actions(DndAction::empty(), DndAction::empty());
                    let _ = conn.flush();
                }
                crate::drops::hover_if_current(drag, take);
            });
        }

        fn source_actions(&self, offer: &mut DragOffer) {
            if kind_of(offer).is_some() {
                offer.set_actions(DndAction::Copy, DndAction::Copy);
            }
        }

        fn motion(&self, x: f64, y: f64) {
            if OVER_MAIN.load(Ordering::Relaxed) {
                crate::drops::set_point(Some((x as f32, y as f32)));
            }
        }

        fn leave(&self) {
            crate::drops::drag_ended();
        }

        fn drop_performed(&self, conn: &Connection, offer: DragOffer) {
            let at = crate::drops::point();
            crate::drops::drag_ended();
            let Some(kind) = kind_of(&offer) else { return };
            let conn = conn.clone();
            std::thread::spawn(move || {
                let what = receive(&conn, &offer, &kind);
                offer.finish();
                offer.destroy();
                let _ = conn.flush();
                if let Some(what) = what {
                    crate::drops::hand_at(what, at);
                }
            });
        }
    }

    /// The window's Wayland display, for reading the clipboard through the app's one data device.
    static DISPLAY: AtomicUsize = AtomicUsize::new(0);

    pub fn install(cc: &eframe::CreationContext<'_>) {
        smithay_clipboard::set_drop_handler(Box::new(Drops));
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
        if let Ok(handle) = cc.window_handle()
            && let RawWindowHandle::Wayland(w) = handle.as_raw()
        {
            MAIN.store(w.surface.as_ptr() as usize, Ordering::Relaxed);
        }
        if let Ok(handle) = cc.display_handle()
            && let RawDisplayHandle::Wayland(w) = handle.as_raw()
        {
            DISPLAY.store(w.display.as_ptr() as usize, Ordering::Relaxed);
        }
    }

    struct Activation;

    impl Dispatch<WlRegistry, GlobalListContents> for Activation {
        fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<XdgActivationV1, ()> for Activation {
        fn event(_: &mut Self, _: &XdgActivationV1, _: <XdgActivationV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    /// Activates the main window's surface with `token`, on the window's own connection (a surface is known only to
    /// the connection that made it), through a queue of its own.
    pub fn activate(token: &str) -> bool {
        let (display, surface) = (DISPLAY.load(Ordering::Relaxed), MAIN.load(Ordering::Relaxed));
        if display == 0 || surface == 0 {
            return false;
        }
        // SAFETY: the window's display, alive as long as the window, the way the clipboard opens it.
        let conn = Connection::from_backend(unsafe { Backend::from_foreign_display(display as *mut _) });
        let Ok((globals, mut queue)) = registry_queue_init::<Activation>(&conn) else { return false };
        let Ok(activation) = globals.bind::<XdgActivationV1, _, _>(&queue.handle(), 1..=1, ()) else { return false };
        // SAFETY: the main window's surface, alive as long as the window.
        let Ok(id) = (unsafe { ObjectId::from_ptr(WlSurface::interface(), surface as *mut _) }) else { return false };
        let Ok(surface) = WlSurface::from_id(&conn, id) else { return false };
        activation.activate(token.to_string(), &surface);
        activation.destroy();
        queue.roundtrip(&mut Activation).is_ok()
    }

    /// The clipboard's HTML and the page Chromium's browsers (`chromium/x-source-url`) or Firefox
    /// (`text/x-moz-url-priv`) store with it; `None` under X11, where there is no Wayland display.
    pub fn copied_page() -> Option<super::CopiedPage> {
        let display = DISPLAY.load(Ordering::Relaxed);
        if display == 0 {
            return None;
        }
        // The window's own clipboard: it shares the one worker of this display (vendor/smithay-clipboard/PATCH.md).
        let clipboard = unsafe { smithay_clipboard::Clipboard::new(display as *mut std::ffi::c_void) };
        let html = clipboard.load_kind("text/html").ok().filter(|h| !h.trim().is_empty())?;
        let from = ["chromium/x-source-url", "text/x-moz-url-priv"]
            .iter()
            .find_map(|kind| clipboard.load_kind(kind).ok().and_then(|u| hd_core::links::copied_from(u.as_bytes())));
        Some(super::CopiedPage { html, from })
    }

    #[cfg(test)]
    mod tests {
        //! A paste must not wait for good on a clipboard owner that offers a kind and never writes it (bugs.md, #351's
        //! Reviewer): the vendored clipboard's reader gives up on silence, and late replies aren't taken for others.
        use std::io::{ErrorKind, Write};
        use std::os::fd::{FromRawFd, OwnedFd};
        use std::time::{Duration, Instant};

        use smithay_clipboard::sctk::data_device_manager::ReadPipe;
        use smithay_clipboard::sctk::reexports::calloop::EventLoop;

        type Read = Option<std::io::Result<Vec<u8>>>;

        /// A pipe whose read end doesn't block, as the clipboard's are; the write end is the clipboard's owner.
        fn pipe() -> (ReadPipe, std::fs::File) {
            let mut fds = [0; 2];
            assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
            unsafe { libc::fcntl(fds[0], libc::F_SETFL, libc::fcntl(fds[0], libc::F_GETFL) | libc::O_NONBLOCK) };
            let read = ReadPipe::from(unsafe { OwnedFd::from_raw_fd(fds[0]) });
            (read, unsafe { std::fs::File::from_raw_fd(fds[1]) })
        }

        /// Runs the loop until the read is done, for at most 10 s.
        fn read(pipe: ReadPipe, limit: Duration, owner: impl FnOnce() + Send + 'static) -> (Read, Duration) {
            let mut event_loop = EventLoop::<Read>::try_new().unwrap();
            smithay_clipboard::read_all(&event_loop.handle(), pipe, limit, |out: &mut Read, read| *out = Some(read));
            let started = Instant::now();
            let owner = std::thread::spawn(owner);
            let mut out = None;
            while out.is_none() && started.elapsed() < Duration::from_secs(10) {
                event_loop.dispatch(Some(Duration::from_millis(50)), &mut out).unwrap();
            }
            let took = started.elapsed();
            owner.join().unwrap();
            (out, took)
        }

        #[test]
        fn a_silent_owner_is_given_up_on_and_its_pipe_closed() {
            let (pipe, mut owner) = pipe();
            let (tx, rx) = std::sync::mpsc::channel();
            let (out, took) = read(pipe, Duration::from_millis(300), move || {
                // Offers the kind, writes nothing and keeps its end open until the reader has given up.
                std::thread::sleep(Duration::from_millis(1500));
                let _ = tx.send(owner.write_all(b"too late"));
            });
            let err = out.expect("the read never ended").unwrap_err();
            assert_eq!(err.kind(), ErrorKind::TimedOut);
            assert!(took < Duration::from_secs(1), "gave up after {took:?}");
            let late = rx.recv().unwrap().unwrap_err();
            assert_eq!(late.kind(), ErrorKind::BrokenPipe, "the reader's end was closed");
        }

        #[test]
        fn an_owner_that_keeps_writing_is_read_to_the_end_past_the_limit() {
            let (pipe, mut owner) = pipe();
            // Never 800 ms silent, but 1.5 s in all: the limit is on silence, not on the whole read. The gaps leave
            // half a second for a loaded machine (a 100 ms margin failed on GitHub's runner).
            let (out, took) = read(pipe, Duration::from_millis(800), move || {
                for part in [&b"<a "[..], b"href=", b"\"x.zip\"", b">x", b"</a>"] {
                    owner.write_all(part).unwrap();
                    std::thread::sleep(Duration::from_millis(300));
                }
            });
            assert_eq!(out.expect("the read never ended").unwrap(), b"<a href=\"x.zip\">x</a>");
            assert!(took >= Duration::from_millis(1200), "read past the limit ({took:?})");
        }

        #[test]
        fn a_late_reply_is_not_taken_for_the_next_reads() {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send((0, Ok("the first read's, given up on".to_string()))).unwrap();
            tx.send((1, Ok("<a href=\"x.zip\">x</a>".to_string()))).unwrap();
            let reply = smithay_clipboard::wait_for_reply(&rx, 1, Duration::from_secs(1)).unwrap();
            assert_eq!(reply, "<a href=\"x.zip\">x</a>");
            let started = Instant::now();
            let none = smithay_clipboard::wait_for_reply(&rx, 2, Duration::from_millis(200)).unwrap_err();
            assert_eq!(none.kind(), ErrorKind::TimedOut);
            assert!(started.elapsed() < Duration::from_secs(1));
            assert!(smithay_clipboard::READ_LIMIT < Duration::from_secs(3), "a paste waits seconds, not for good");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::Handed;

    #[test]
    fn windows_html_format_gives_the_page_and_the_address_it_came_from() {
        let raw = "Version:0.9\r\nStartHTML:00000105\r\nEndHTML:00000200\r\nSourceURL:https://example.com/dl/index.html\r\n<html><body><a href=\"files/a.zip\">a</a></body></html>\0";
        let page = html_format(raw);
        assert_eq!(page.from.as_deref(), Some("https://example.com/dl/index.html"));
        assert_eq!(page.html, "<html><body><a href=\"files/a.zip\">a</a></body></html>");
        assert_eq!(html_format("<p>no header</p>"), CopiedPage { html: "<p>no header</p>".into(), from: None });
    }

    #[test]
    fn a_pasted_pages_relative_links_count_against_the_page() {
        let page = CopiedPage { html: "<a href=\"files/a.zip\">a</a>".into(), from: Some("https://example.com/dl/index.html".into()) };
        let text = crate::main_window::copied_links(Some("a".into()), Some(page)).unwrap();
        assert!(hd_core::links::find(&text).contains(&"https://example.com/dl/files/a.zip".to_string()), "{text}");
        assert_eq!(crate::main_window::copied_links(None, None), None);
    }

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
