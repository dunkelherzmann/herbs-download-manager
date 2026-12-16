//! Each system's own side of `desktop::Desktop` (§2, §9 S9, §10): on the Mac the Dock and AppKit, on Linux the status
//! area and the desktop's portal and notification service over D-Bus, on Windows the notification area, the power
//! state and toasts. A test copy ($HD_DATA_DIR) shows no notifications unless $HD_NOTIFY is set, so feature runs
//! don't fill the screen with them.

use std::path::PathBuf;
use std::sync::OnceLock;

use hd_core::manager::{Manager, Row};

use crate::desktop::{Desktop, Plain};

/// The list, for a notification's click: the file may have been renamed or moved since it finished.
static MANAGER: OnceLock<Manager> = OnceLock::new();

/// The path of download `id`, if its file is still there.
fn file_of(id: u64) -> Option<PathBuf> {
    MANAGER.get()?.rows().into_iter().find(|r| r.id == id)?.path.filter(|p| p.exists())
}

/// A notification's answer: "window" (a failed download's) brings the window back, "open" opens the file, anything
/// else but dismissing shows it in its folder.
fn clicked(id: u64, action: &str) {
    if action == "window" {
        crate::desktop::ask(crate::desktop::Asked::Show);
        return;
    }
    if let Some(path) = file_of(id) {
        if action == "open" {
            crate::main_window::open_path(&path);
        } else {
            crate::main_window::reveal(&path);
        }
    }
}

fn notifies() -> bool {
    std::env::var_os("HD_DATA_DIR").is_none_or(|d| d.is_empty()) || std::env::var_os("HD_NOTIFY").is_some()
}

pub struct Native {
    #[cfg(target_os = "macos")]
    activity: Option<objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>>,
    #[cfg(all(unix, not(target_os = "macos")))]
    linux: linux::State,
}

/// Windows: running downloads pause when the session ends (sign-out, restart, shut down), as Quit pauses them.
#[cfg(windows)]
pub fn quit_at_sign_out(window: &impl raw_window_handle::HasWindowHandle) {
    win::quit_at_sign_out(window);
}

impl Native {
    /// Called once the window exists, with the list (for notifications' clicks).
    pub fn new(ctx: &egui::Context, manager: &Manager) -> Native {
        let _ = MANAGER.set(manager.clone());
        crate::desktop::wake_with(ctx);
        #[cfg(target_os = "macos")]
        {
            mac::on_dock_click();
            mac::app_menu();
            // The center's delegate is set at launch, as Apple asks. macOS asks it whether to show a banner while the
            // app is in front only when the app was opened through LaunchServices (Finder, the Dock, `open`): a
            // binary started from a shell gets none then, only the Notification Center entry (2026-12-04).
            if notifies() {
                mac::center();
            }
        }
        Native {
            #[cfg(target_os = "macos")]
            activity: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            linux: linux::State::new(),
        }
    }
}

#[cfg(target_os = "macos")]
impl Desktop for Native {
    /// Hide Herb's DM (⌘H): the whole app, as every Mac app hides.
    fn hide(&mut self, _: &egui::Context) {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            objc2_app_kit::NSApplication::sharedApplication(mtm).hide(None);
        }
    }
    /// The close button: the window goes, the app stays in the Dock; a click on its Dock icon brings it back.
    fn closed(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }
    fn show(&mut self, ctx: &egui::Context) {
        if let Some(mtm) = objc2::MainThreadMarker::new() {
            let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
            app.unhide(None);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
        }
        Plain.show(ctx);
    }
    /// Above full-screen apps too: every window of the app joins every space, full-screen ones included.
    fn keep_on_top(&mut self, ctx: &egui::Context, on: bool) {
        Plain.keep_on_top(ctx, on);
        mac::float_over_full_screen(on);
    }
    fn window_opened(&mut self, on_top: bool) {
        if on_top {
            mac::float_over_full_screen(true);
        }
    }
    fn language_changed(&mut self) {
        mac::app_menu();
    }
    fn speed(&mut self, speed: Option<&crate::desktop::Speed>) {
        mac::dock_speed(speed.map(|s| s.label()).as_deref());
    }
    fn keep_awake(&mut self, downloading: bool) {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
        let info = NSProcessInfo::processInfo();
        match (downloading, self.activity.take()) {
            (true, None) => {
                let reason = NSString::from_str("Downloads are running");
                self.activity = Some(info.beginActivityWithOptions_reason(NSActivityOptions::IdleSystemSleepDisabled, &reason));
            }
            (false, Some(activity)) => unsafe { info.endActivity(&activity) },
            (_, held) => self.activity = held,
        }
    }
    fn finished(&mut self, row: &Row) {
        if notifies() {
            mac::notify(row);
        }
    }
    fn failed(&mut self, row: &Row, reason: &str) {
        if notifies() {
            mac::notify_failed(row, reason);
        }
    }
    fn summary(&mut self, title: &str, body: &str) {
        if notifies() {
            mac::notify_summary(title, body);
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
    use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSWindowCollectionBehavior};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSSet, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAction, UNNotificationActionOptions,
        UNNotificationCategory, UNNotificationCategoryOptions, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use hd_core::manager::Row;

    const CATEGORY: &str = "finished";

    define_class!(
        /// The app menu's own items: they ask the window, as the Dock and a second launch do.
        #[unsafe(super(NSObject))]
        #[name = "HDMAppMenu"]
        struct MenuTarget;

        impl MenuTarget {
            #[unsafe(method(hdmAbout:))]
            fn about(&self, _: &AnyObject) {
                crate::desktop::ask(crate::desktop::Asked::About);
            }
            #[unsafe(method(hdmCheckForUpdates:))]
            fn check_for_updates(&self, _: &AnyObject) {
                crate::desktop::ask(crate::desktop::Asked::CheckForUpdates);
            }
            #[unsafe(method(hdmSettings:))]
            fn settings(&self, _: &AnyObject) {
                crate::desktop::ask(crate::desktop::Asked::Settings);
            }
            #[unsafe(method(hdmQuit:))]
            fn quit(&self, _: &AnyObject) {
                crate::desktop::ask(crate::desktop::Asked::Quit);
            }
        }
    );

    /// The menu bar's app menu as the spec has it (winit's own says the program's file name and has no Settings):
    /// Herb's DM ▸ About Herb's Download Manager · Check for Updates… · Settings… ⌘, · Hide Herb's DM ⌘H · Hide Others ⌥⌘H · Show All ·
    /// Quit Herb's DM ⌘Q. Quit asks first while downloads run, as ☰'s does.
    pub fn app_menu() {
        use crate::text::main_window as t;
        use objc2_app_kit::{NSEventModifierFlags, NSMenu, NSMenuItem};
        let Some(mtm) = MainThreadMarker::new() else { return };
        let target: Retained<MenuTarget> = unsafe { msg_send![MenuTarget::alloc(), init] };
        let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(t::APP_MENU()));
        let add = |title: &str, action: Sel, key: &str, mods: NSEventModifierFlags, ours: bool| {
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &NSString::from_str(title), Some(action), &NSString::from_str(key)) };
            item.setKeyEquivalentModifierMask(mods);
            if ours {
                unsafe { item.setTarget(Some(&target)) };
            }
            menu.addItem(&item);
        };
        let cmd = NSEventModifierFlags::Command;
        add(t::ABOUT(), sel!(hdmAbout:), "", NSEventModifierFlags::empty(), true);
        // Where Sparkle apps put it (design/desktop/pelican-features P9).
        add(t::CHECK_FOR_UPDATES(), sel!(hdmCheckForUpdates:), "", NSEventModifierFlags::empty(), true);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::SETTINGS_MENU(), sel!(hdmSettings:), ",", cmd, true);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::HIDE(), sel!(hide:), "h", cmd, false);
        add(t::HIDE_OTHERS(), sel!(hideOtherApplications:), "h", cmd | NSEventModifierFlags::Option, false);
        add(t::SHOW_ALL(), sel!(unhideAllApplications:), "", NSEventModifierFlags::empty(), false);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::QUIT_MAC(), sel!(hdmQuit:), "q", cmd, true);
        let app_item = NSMenuItem::new(mtm);
        app_item.setSubmenu(Some(&menu));
        let bar = NSMenu::new(mtm);
        bar.addItem(&app_item);
        NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
        // The menu holds its items' target weakly: this one lives as long as the app.
        std::mem::forget(target);
    }

    /// winit's application delegate answers no Dock click: the app teaches it `applicationShouldHandleReopen:…`,
    /// which brings the window back as a second launch does.
    pub fn on_dock_click() {
        extern "C-unwind" fn reopen(_: &AnyObject, _: Sel, _: &AnyObject, _: Bool) -> Bool {
            crate::desktop::ask(crate::desktop::Asked::Show);
            Bool::YES
        }
        let Some(mtm) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(mtm);
        let Some(delegate) = app.delegate() else { return };
        let types = c"c@:@c";
        unsafe {
            let class = objc2::ffi::object_getClass(Retained::as_ptr(&delegate).cast());
            objc2::ffi::class_addMethod(
                class as *mut _,
                sel!(applicationShouldHandleReopen:hasVisibleWindows:),
                std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool, objc2::runtime::Imp>(reopen),
                types.as_ptr(),
            );
        }
    }

    /// The speed as a dark label across the Dock icon's lower edge, the Dock tile's own drawing (not the red badge,
    /// which means "look at me"); `None` gives the tile back its icon.
    pub fn dock_speed(label: Option<&str>) {
        use objc2_app_kit::{NSBox, NSBoxType, NSColor, NSFont, NSImageView, NSTextAlignment, NSTextField, NSTitlePosition, NSView};
        use objc2_foundation::{NSPoint, NSRect, NSSize};
        let Some(mtm) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(mtm);
        let tile = app.dockTile();
        let (Some(label), Some(icon)) = (label, app.applicationIconImage()) else {
            tile.setContentView(None);
            tile.display();
            return;
        };
        let size = tile.size();
        let (w, h) = (size.width, size.height);
        let whole = NSRect::new(NSPoint::new(0.0, 0.0), size);
        let view = NSView::initWithFrame(mtm.alloc(), whole);
        let picture = NSImageView::imageViewWithImage(&icon, mtm);
        picture.setFrame(whole);
        view.addSubview(&picture);
        let text = NSTextField::labelWithString(&NSString::from_str(label), mtm);
        text.setTextColor(Some(&NSColor::whiteColor()));
        text.setAlignment(NSTextAlignment::Center);
        let (pad, mut font) = (h * 0.07, h * 0.17);
        loop {
            text.setFont(Some(&NSFont::boldSystemFontOfSize(font)));
            text.sizeToFit();
            if text.frame().size.width + 2.0 * pad <= w || font <= h * 0.1 {
                break;
            }
            font -= 1.0;
        }
        let fits = text.frame().size;
        let (bw, bh) = ((fits.width + 2.0 * pad).min(w), fits.height + h * 0.04);
        let pill = NSBox::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new((w - bw) / 2.0, h * 0.03), NSSize::new(bw, bh)));
        pill.setBoxType(NSBoxType::Custom);
        pill.setTitlePosition(NSTitlePosition::NoTitle);
        pill.setBorderWidth(0.0);
        pill.setCornerRadius(bh / 2.0);
        pill.setFillColor(&NSColor::colorWithWhite_alpha(0.12, 0.87));
        pill.setContentViewMargins(NSSize::new(0.0, 0.0));
        let inside = NSView::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(bw, bh)));
        text.setFrame(NSRect::new(NSPoint::new((bw - fits.width) / 2.0, (bh - fits.height) / 2.0), fits));
        inside.addSubview(&text);
        pill.setContentView(Some(&inside));
        view.addSubview(&pill);
        tile.setContentView(Some(&view));
        tile.display();
    }

    pub fn float_over_full_screen(on: bool) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let every_space = NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::CanJoinAllSpaces;
        for window in NSApplication::sharedApplication(mtm).windows().iter() {
            let behavior = window.collectionBehavior();
            window.setCollectionBehavior(if on { behavior | every_space } else { behavior & !every_space });
        }
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "HDMFinishedNotifications"]
        struct Answers;

        unsafe impl NSObjectProtocol for Answers {}

        unsafe impl UNUserNotificationCenterDelegate for Answers {
            /// Shown while the app is in front too.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(&self, _: &UNUserNotificationCenter, _: &UNNotification, done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
                done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::Sound,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(&self, _: &UNUserNotificationCenter, response: &UNNotificationResponse, done: &block2::DynBlock<dyn Fn()>) {
                let action = response.actionIdentifier().to_string();
                let id = response.notification().request().identifier().to_string();
                done.call(());
                let dismissed = action == unsafe { objc2_user_notifications::UNNotificationDismissActionIdentifier }.to_string();
                if let (false, Some(id)) = (dismissed, id.strip_prefix("finished-").and_then(|n| n.parse().ok())) {
                    super::clicked(id, &action);
                } else if let (false, Some(id)) = (dismissed, id.strip_prefix("failed-").and_then(|n| n.parse().ok())) {
                    super::clicked(id, "window");
                } else if !dismissed && id.starts_with("batch-") {
                    super::clicked(0, "window");
                }
            }
        }
    );

    impl Answers {
        fn new() -> Retained<Answers> {
            let this = Self::alloc().set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }

    /// The center, set up once: Open and Show in Finder, and who hears the clicks. None outside an app bundle (macOS
    /// raises an exception there).
    pub fn center() -> Option<Retained<UNUserNotificationCenter>> {
        static READY: std::sync::Once = std::sync::Once::new();
        NSBundle::mainBundle().bundleIdentifier()?;
        let center = UNUserNotificationCenter::currentNotificationCenter();
        READY.call_once(|| {
            let action = |id: &str, title: &str| UNNotificationAction::actionWithIdentifier_title_options(&NSString::from_str(id), &NSString::from_str(title), UNNotificationActionOptions::Foreground);
            let actions = NSArray::from_retained_slice(&[action("open", crate::text::main_window::OPEN()), action("show", crate::text::main_window::SHOW_IN_FINDER())]);
            let category = UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(&NSString::from_str(CATEGORY), &actions, &NSArray::new(), UNNotificationCategoryOptions::empty());
            center.setNotificationCategories(&NSSet::from_retained_slice(&[category]));
            let answers = Answers::new();
            center.setDelegate(Some(ProtocolObject::from_ref(&*answers)));
            // The center holds its delegate weakly: this one lives as long as the app.
            std::mem::forget(answers);
        });
        Some(center)
    }

    /// "Download finished" with Open and Show in Finder.
    pub fn notify(row: &Row) {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(crate::text::main_window::FINISHED_TITLE()));
        content.setBody(&NSString::from_str(&row.name));
        content.setCategoryIdentifier(&NSString::from_str(CATEGORY));
        post(content, &format!("finished-{}", row.id));
    }

    /// "Download failed", the name and why; a click brings the window back.
    pub fn notify_failed(row: &Row, reason: &str) {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(crate::text::main_window::FAILED_TITLE()));
        content.setBody(&NSString::from_str(&format!("{}\n{reason}", row.name)));
        post(content, &format!("failed-{}", row.id));
    }

    /// One notice for downloads started together; a click brings the window back.
    pub fn notify_summary(title: &str, body: &str) {
        static SENT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        post(content, &format!("batch-{}", SENT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    }

    fn post(content: Retained<UNMutableNotificationContent>, id: &str) {
        let Some(center) = center() else { return };
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(id), &content, None);
        // Asked once; macOS remembers the answer and the request is only shown once allowed.
        let add = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            if granted.as_bool() {
                UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &add);
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
impl Desktop for Native {
    /// Out of sight; the status area's icon brings it back. Wayland hides no window: it closes, and Show opens a
    /// new one (main.rs). With no status area to show the icon (GNOME without its AppIndicator extension) the
    /// window is minimized instead, so the dock still shows the app while downloads run.
    fn hide(&mut self, ctx: &egui::Context) {
        self.linux.icon(true);
        match linux::away_as(self.linux.wayland, self.linux.has_icon()) {
            linux::Away::Minimized => {
                // A close asked for when a status area seemed there (closes_for_real) stays a window here.
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            linux::Away::Hidden => Plain.hide(ctx),
            linux::Away::Closed => {
                if !crate::desktop::away() {
                    crate::desktop::set_away(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }
    fn show(&mut self, ctx: &egui::Context) {
        if crate::desktop::away() {
            crate::desktop::want_window();
            return;
        }
        self.linux.icon(false);
        Plain.show(ctx);
        // GNOME on Wayland ignores un-minimizing: it raises a window only for a launch's activation token.
        if let Some(token) = crate::drops::take_activation() {
            crate::drop_target::activate(&token);
        }
    }
    /// Asked before `hide` makes the icon, so a status area able to show it is asked for directly.
    fn closes_for_real(&self) -> bool {
        self.linux.wayland && (self.linux.has_icon() || linux::status_area())
    }
    fn language_changed(&mut self) {
        self.linux.relabel();
    }
    fn speed(&mut self, speed: Option<&crate::desktop::Speed>) {
        self.linux.speed(speed.copied());
    }
    fn keep_awake(&mut self, downloading: bool) {
        self.linux.inhibit(downloading);
    }
    /// X11 takes the window level; GNOME on Wayland needs the app's helper, asked on a thread of its own.
    fn keep_on_top(&mut self, ctx: &egui::Context, on: bool) {
        Plain.keep_on_top(ctx, on);
        let (done, ctx) = (self.linux.on_top.clone(), ctx.clone());
        std::thread::spawn(move || {
            let outcome = crate::gnome_keep_on_top::apply(on);
            *done.lock().unwrap() = Some(outcome);
            ctx.request_repaint();
        });
    }
    fn keep_on_top_outcome(&mut self) -> Option<crate::gnome_keep_on_top::Outcome> {
        self.linux.on_top.lock().unwrap().take()
    }
    fn finished(&mut self, row: &Row) {
        if notifies() {
            linux::notify(row);
        }
    }
    fn failed(&mut self, row: &Row, reason: &str) {
        if notifies() {
            linux::notify_failed(row, reason);
        }
    }
    fn summary(&mut self, title: &str, body: &str) {
        if notifies() {
            linux::notify_summary(title, body);
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use ksni::blocking::TrayMethods;
    use zbus::blocking::Connection;
    use zbus::zvariant::{OwnedObjectPath, Value};

    use hd_core::manager::Row;

    use crate::text::main_window as t;

    #[derive(Default)]
    pub struct State {
        icon: Option<ksni::blocking::Handle<Icon>>,
        /// What the icon shows while anything downloads (S30), kept for an icon made later.
        speed: Option<crate::desktop::Speed>,
        /// The desktop's promise not to suspend, and the connection that holds it (closing it lets go too).
        inhibited: Option<(Connection, OwnedObjectPath)>,
        /// How the last Keep on Top went, set by its thread.
        pub on_top: std::sync::Arc<Mutex<Option<crate::gnome_keep_on_top::Outcome>>>,
        /// The window is a Wayland one (winit's choice: WAYLAND_DISPLAY or WAYLAND_SOCKET set), which can't hide.
        pub wayland: bool,
    }

    impl State {
        pub fn new() -> State {
            let wayland = ["WAYLAND_DISPLAY", "WAYLAND_SOCKET"].iter().any(|v| std::env::var_os(v).is_some_and(|d| !d.is_empty()));
            State { wayland, ..Default::default() }
        }

        /// The status area's icon while the window is out of sight (§2), a StatusNotifierItem.
        pub fn icon(&mut self, on: bool) {
            if on && self.icon.is_none() {
                // The Flatpak may not own the item's usual bus name: the item goes by its connection's own name.
                let icon = Icon { pictures: pictures(), speed: self.speed, gnome: gnome() };
                match icon.disable_dbus_name(true).spawn() {
                    Ok(handle) => self.icon = Some(handle),
                    Err(e) => eprintln!("No status-area icon: {e}"),
                }
            } else if !on && let Some(handle) = self.icon.take() {
                handle.shutdown();
            }
        }

        /// The icon's menu in the language in use: ksni keeps the menu it built until it is told to build it again.
        pub fn relabel(&self) {
            if let Some(handle) = &self.icon {
                handle.update(|_| {});
            }
        }

        /// The speed on the icon, or the app's picture again (S30).
        pub fn speed(&mut self, speed: Option<crate::desktop::Speed>) {
            self.speed = speed;
            if let Some(handle) = &self.icon {
                handle.update(|icon| icon.speed = speed);
            }
        }

        /// The status area's icon is up: something shows it, so a click there brings the window back.
        pub fn has_icon(&self) -> bool {
            self.icon.is_some()
        }

        /// Asks the desktop (its portal, inside the Flatpak and out) not to suspend while downloads run (§10).
        pub fn inhibit(&mut self, on: bool) {
            if on && self.inhibited.is_none() {
                let ask = || -> zbus::Result<(Connection, OwnedObjectPath)> {
                    let bus = Connection::session()?;
                    let options: HashMap<&str, Value> = HashMap::from([("reason", Value::from("Downloads are running"))]);
                    let reply = bus.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Inhibit"), "Inhibit", &("", 4u32, options))?;
                    let handle: OwnedObjectPath = reply.body().deserialize()?;
                    Ok((bus, handle))
                };
                match ask() {
                    Ok(held) => self.inhibited = Some(held),
                    Err(e) => eprintln!("The computer may sleep while downloading: {e}"),
                }
            } else if !on && let Some((bus, handle)) = self.inhibited.take() {
                let _ = bus.call_method(Some("org.freedesktop.portal.Desktop"), handle.as_str(), Some("org.freedesktop.portal.Request"), "Close", &());
            }
        }
    }

    /// How the window goes out of sight on Linux.
    #[derive(Debug, PartialEq, Eq)]
    pub enum Away {
        /// Hidden (X11); the status area's icon brings it back.
        Hidden,
        /// Closed for real (Wayland hides no window); the status area's icon opens a new one.
        Closed,
        /// No status area shows the icon: minimized, so the dock and Activities still show the app.
        Minimized,
    }

    pub fn away_as(wayland: bool, icon: bool) -> Away {
        match (icon, wayland) {
            (false, _) => Away::Minimized,
            (true, false) => Away::Hidden,
            (true, true) => Away::Closed,
        }
    }

    /// A status area is there to show the icon: the StatusNotifierWatcher has a host (GNOME's AppIndicator
    /// extension, KDE's panel). The same check ksni makes before its icon counts as shown.
    pub fn status_area() -> bool {
        let ask = || -> zbus::Result<bool> {
            let bus = Connection::session()?;
            let watcher = zbus::blocking::Proxy::new(&bus, "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher")?;
            watcher.get_property("IsStatusNotifierHostRegistered")
        };
        ask().unwrap_or(false)
    }

    #[cfg(test)]
    mod tests {
        use super::{Away, away_as};

        #[test]
        fn closing_without_a_status_area_icon_minimizes_the_window() {
            assert_eq!(away_as(false, false), Away::Minimized);
            assert_eq!(away_as(true, false), Away::Minimized);
        }

        #[test]
        fn closing_with_the_icon_hides_on_x11_and_closes_on_wayland() {
            assert_eq!(away_as(false, true), Away::Hidden);
            assert_eq!(away_as(true, true), Away::Closed);
        }

        #[test]
        fn while_downloading_gnome_gets_the_white_arrow_and_other_desktops_the_number() {
            use ksni::Tray;
            let app = ksni::Icon { width: 1, height: 1, data: vec![255, 1, 2, 3] };
            let speed = Some(crate::desktop::Speed { bytes_per_second: 2_100_000, downloading: 1 });
            let icon = |speed, gnome| super::Icon { pictures: vec![app.clone()], speed, gnome };
            // ARGB: white is 255,255,255,255; the number's square is the app icon's blue.
            let gnome = icon(speed, true).icon_pixmap();
            assert_eq!(gnome.iter().map(|i| i.width).collect::<Vec<_>>(), [16, 22, 24, 32, 48]);
            assert!(gnome.iter().all(|i| i.data.chunks_exact(4).all(|p| p == [255, 255, 255, 255] || p[0] == 0)));
            let kde = icon(speed, false).icon_pixmap();
            assert!(kde[0].data.chunks_exact(4).any(|p| p == [255, 0x2f, 0x6f, 0xd6]));
            assert_eq!(icon(None, true).icon_pixmap()[0].data, app.data);
            assert_eq!(icon(None, false).icon_pixmap()[0].data, app.data);
        }
    }

    pub struct Icon {
        pictures: Vec<ksni::Icon>,
        speed: Option<crate::desktop::Speed>,
        /// GNOME's top bar shows a status icon's label and takes monochrome icons: the speed goes in the label and
        /// the picture is a white down arrow. KDE shows no label, so there the picture is drawn as the number, as
        /// on Windows (Part II §2).
        gnome: bool,
    }

    /// The desktop is GNOME (XDG_CURRENT_DESKTOP, a list such as "ubuntu:GNOME").
    fn gnome() -> bool {
        std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|name| name.eq_ignore_ascii_case("gnome")))
    }

    /// The icon drawn as the speed's number (KDE and the others) or as GNOME's symbolic arrow, at the sizes panels
    /// ask for.
    fn speed_pictures(speed: &crate::desktop::Speed, gnome: bool) -> Vec<ksni::Icon> {
        let number = speed.number();
        [16, 22, 24, 32, 48]
            .into_iter()
            .map(|size| {
                let rgba = if gnome { crate::desktop::arrow_picture(size) } else { crate::desktop::speed_picture(&number, size) };
                let data = rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
                ksni::Icon { width: size as i32, height: size as i32, data }
            })
            .collect()
    }

    impl ksni::Tray for Icon {
        fn id(&self) -> String {
            crate::APP_ID.into()
        }
        fn title(&self) -> String {
            crate::APP_NAME.into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            match &self.speed {
                Some(speed) => speed_pictures(speed, self.gnome),
                None => self.pictures.clone(),
            }
        }
        fn x_ayatana_label(&self) -> String {
            self.speed.map(|s| s.short_label()).unwrap_or_default()
        }
        fn x_ayatana_label_guide(&self) -> String {
            // The widest label it gives, so the top bar keeps its place as the number changes.
            "999.9 MB/s".into()
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            let title = self.speed.map_or_else(|| crate::APP_NAME.to_string(), |s| s.tip());
            ksni::ToolTip { title, ..Default::default() }
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            crate::desktop::ask(crate::desktop::Asked::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem { label: t::TRAY_SHOW().into(), activate: Box::new(|_| crate::desktop::ask(crate::desktop::Asked::Show)), ..Default::default() }.into(),
                ksni::MenuItem::Separator,
                StandardItem { label: t::TRAY_QUIT_LINUX().into(), activate: Box::new(|_| crate::desktop::ask(crate::desktop::Asked::Quit)), ..Default::default() }.into(),
            ]
        }
    }

    /// The app's icon as the item's picture (ARGB, big-endian).
    fn pictures() -> Vec<ksni::Icon> {
        let Ok(icon) = eframe::icon_data::from_png_bytes(crate::ICON_PNG) else { return Vec::new() };
        let data = icon.rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        vec![ksni::Icon { width: icon.width as i32, height: icon.height as i32, data }]
    }

    /// Which download each notification shown is about, by the notification service's number, and whether it
    /// failed (a click then brings the window back).
    static SHOWN: Mutex<Option<HashMap<u32, (u64, bool)>>> = Mutex::new(None);

    /// One connection for every notification, so their answers come back to it, and a thread hearing them.
    fn bus() -> Option<&'static Connection> {
        static BUS: std::sync::OnceLock<Option<Connection>> = std::sync::OnceLock::new();
        BUS.get_or_init(|| {
            let bus = Connection::session().ok()?;
            let heard = bus.clone();
            std::thread::spawn(move || {
                let Ok(proxy) = zbus::blocking::Proxy::new(&heard, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications") else { return };
                let Ok(signals) = proxy.receive_signal("ActionInvoked") else { return };
                for signal in signals {
                    let Ok((number, action)) = signal.body().deserialize::<(u32, String)>() else { continue };
                    let id = SHOWN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|s| s.remove(&number));
                    if let Some((id, failed)) = id {
                        super::clicked(id, if failed { "window" } else { &action });
                    }
                }
            });
            Some(bus)
        })
        .as_ref()
    }

    /// "Download finished" with Open and Show in Folder; a click on it shows the file too.
    pub fn notify(row: &Row) {
        send(row.id, false, t::FINISHED_TITLE(), row.name.clone(), vec!["default", "", "open", t::OPEN(), "show", t::SHOW_IN_FOLDER()]);
    }

    /// "Download failed", the name and why; a click on it brings the window back.
    pub fn notify_failed(row: &Row, reason: &str) {
        send(row.id, true, t::FAILED_TITLE(), format!("{}\n{reason}", row.name), vec!["default", ""]);
    }

    /// One notice for downloads started together; a click on it brings the window back.
    pub fn notify_summary(title: &str, body: &str) {
        send(0, true, title.to_string(), body.to_string(), vec!["default", ""]);
    }

    /// `to_window`: a click brings the window back rather than showing the file.
    fn send(id: u64, to_window: bool, title: impl Into<String>, body: String, actions: Vec<&'static str>) {
        let (failed, title) = (to_window, title.into());
        std::thread::spawn(move || {
            let send = || -> zbus::Result<()> {
                let bus = bus().ok_or_else(|| zbus::Error::Failure("no session bus".into()))?;
                let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from(crate::APP_ID))]);
                let reply = bus.call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &(crate::APP_NAME, 0u32, crate::APP_ID, title.as_str(), body.as_str(), actions.as_slice(), hints, -1i32),
                )?;
                let number: u32 = reply.body().deserialize()?;
                SHOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(number, (id, failed));
                Ok(())
            };
            if let Err(e) = send() {
                eprintln!("No notification: {e}");
            }
        });
    }
}

#[cfg(windows)]
impl Desktop for Native {
    /// Out of sight, in the notification area: a click on its icon brings the window back.
    fn hide(&mut self, ctx: &egui::Context) {
        Plain.hide(ctx);
        win::icon(true);
    }
    fn show(&mut self, ctx: &egui::Context) {
        win::icon(false);
        Plain.show(ctx);
    }
    fn keep_awake(&mut self, downloading: bool) {
        win::keep_awake(downloading);
    }
    fn speed(&mut self, speed: Option<&crate::desktop::Speed>) {
        win::speed(speed.copied());
    }
    fn finished(&mut self, row: &Row) {
        if notifies() {
            win::toast(row.id, &row.name);
        }
    }
    fn failed(&mut self, row: &Row, reason: &str) {
        if notifies() {
            win::toast_failed(row.id, &row.name, reason);
        }
    }
    fn summary(&mut self, title: &str, body: &str) {
        if notifies() {
            win::toast_summary(title, body);
        }
    }
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegSetValueExW};
    use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows_core::{HSTRING, IInspectable, Interface, PCWSTR, w};

    use crate::text::main_window as t;

    /// The app's name with Windows, for its toasts (the installer's Start menu shortcut carries the same).
    const APP_USER_MODEL_ID: &str = "dunkelherzmann.HerbsDownloadManager";
    const WM_TRAY: u32 = WM_APP + 21;
    const WM_TRAY_GONE: u32 = WM_APP + 22;
    /// The speed changed (S30): the icon is drawn again.
    const WM_TRAY_SPEED: u32 = WM_APP + 23;
    const SHOW: usize = 1;
    const EXIT: usize = 2;

    /// The hidden window of the icon's thread, while the icon shows.
    static TRAY: AtomicIsize = AtomicIsize::new(0);
    /// What the icon shows while anything downloads (S30), kept for an icon made later.
    static SPEED: std::sync::Mutex<Option<crate::desktop::Speed>> = std::sync::Mutex::new(None);
    /// The icon drawn as the speed now shown, destroyed once another replaces it.
    static DRAWN: AtomicIsize = AtomicIsize::new(0);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Signing out, restarting or shutting down: Windows ends the process once WM_ENDSESSION returns, so the window
    /// is subclassed to pause running downloads first, as Quit does (§10); winit itself lets the message pass.
    pub fn quit_at_sign_out(window: &impl raw_window_handle::HasWindowHandle) {
        let Ok(handle) = window.window_handle() else { return };
        let raw_window_handle::RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
        let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
        unsafe {
            let _ = windows::Win32::UI::Shell::SetWindowSubclass(hwnd, Some(ending), 1, 0);
        }
    }

    unsafe extern "system" fn ending(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
        if msg == WM_ENDSESSION && wparam.0 != 0 {
            if let Some(manager) = super::MANAGER.get() {
                manager.quit(std::time::Duration::from_secs(5));
            }
            std::process::exit(0);
        }
        unsafe { windows::Win32::UI::Shell::DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    pub fn keep_awake(on: bool) {
        unsafe {
            SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
        }
    }

    /// The speed on the icon, or the app's picture again.
    pub fn speed(speed: Option<crate::desktop::Speed>) {
        *SPEED.lock().unwrap_or_else(|e| e.into_inner()) = speed;
        let tray = TRAY.load(Ordering::SeqCst);
        if tray != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(tray as *mut _)), WM_TRAY_SPEED, WPARAM(0), LPARAM(0));
            }
        }
    }

    /// The icon drawn as `number`, `size` pixels square, from `desktop::speed_picture`.
    fn speed_icon(number: &str, size: i32) -> Option<HICON> {
        use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, GetDC, ReleaseDC};
        let rgba = crate::desktop::speed_picture(number, size as u32);
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    // Rows from the top, as the picture has them.
                    biHeight: -size,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let screen = GetDC(None);
            let color = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            ReleaseDC(None, screen);
            let color = color.ok()?;
            if bits.is_null() {
                let _ = DeleteObject(color.into());
                return None;
            }
            let out = std::slice::from_raw_parts_mut(bits as *mut u8, rgba.len());
            for (to, from) in out.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
                to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
            }
            let mask = CreateBitmap(size, size, 1, 1, None);
            let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            icon.ok()
        }
    }

    /// The icon as `SPEED` has it, with its hover text: "Herb's Download Manager · ↓ 2.1 MB/s · 2 downloading".
    /// Returns the icon drawn before, to destroy once the shell has the new one.
    unsafe fn draw(data: &mut NOTIFYICONDATAW, app_icon: HICON) -> Option<HICON> {
        let speed = *SPEED.lock().unwrap_or_else(|e| e.into_inner());
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let drawn = speed.and_then(|s| speed_icon(&s.number(), size));
        data.hIcon = drawn.unwrap_or(app_icon);
        let tip = speed.map_or_else(|| crate::APP_NAME.to_string(), |s| s.tip());
        data.szTip = [0; 128];
        for (slot, c) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *slot = c;
        }
        let old = DRAWN.swap(drawn.map_or(0, |h| h.0 as isize), Ordering::SeqCst);
        (old != 0).then(|| HICON(old as *mut _))
    }

    /// The notification area's icon, on a thread of its own with a hidden window for its clicks.
    pub fn icon(on: bool) {
        let tray = TRAY.load(Ordering::SeqCst);
        if on && tray == 0 {
            std::thread::spawn(run_icon);
        } else if !on && tray != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(tray as *mut _)), WM_TRAY_GONE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn run_icon() {
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else { return };
            let class = WNDCLASSW { lpfnWndProc: Some(answer), hInstance: module.into(), lpszClassName: w!("HerbsDownloadManagerTray"), ..Default::default() };
            RegisterClassW(&class);
            let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("HerbsDownloadManagerTray"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(module.into()), None) else { return };
            if TRAY.compare_exchange(0, hwnd.0 as isize, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                let _ = DestroyWindow(hwnd);
                return;
            }
            let size = GetSystemMetrics(SM_CXSMICON);
            let icon = LoadImageW(Some(module.into()), PCWSTR(1 as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or_default();
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
                uCallbackMessage: WM_TRAY,
                hIcon: icon,
                ..Default::default()
            };
            let _ = draw(&mut data, icon);
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_TRAY_SPEED {
                    let old = draw(&mut data, icon);
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
                    if let Some(old) = old {
                        let _ = DestroyIcon(old);
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
            let drawn = DRAWN.swap(0, Ordering::SeqCst);
            if drawn != 0 {
                let _ = DestroyIcon(HICON(drawn as *mut _));
            }
            let _ = DestroyWindow(hwnd);
            TRAY.store(0, Ordering::SeqCst);
        }
    }

    unsafe extern "system" fn answer(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        unsafe {
            match msg {
                WM_TRAY_GONE => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                WM_TRAY => {
                    match lparam.0 as u32 & 0xffff {
                        WM_LBUTTONUP => crate::desktop::ask(crate::desktop::Asked::Show),
                        WM_RBUTTONUP | WM_CONTEXTMENU => {
                            let Ok(menu) = CreatePopupMenu() else { return LRESULT(0) };
                            let (show, exit) = (wide(t::TRAY_SHOW()), wide(t::TRAY_EXIT_WINDOWS()));
                            let _ = AppendMenuW(menu, MF_STRING, SHOW, PCWSTR(show.as_ptr()));
                            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                            let _ = AppendMenuW(menu, MF_STRING, EXIT, PCWSTR(exit.as_ptr()));
                            let mut at = POINT::default();
                            let _ = GetCursorPos(&mut at);
                            // The menu closes when clicked elsewhere only if its window is in front.
                            let _ = SetForegroundWindow(hwnd);
                            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, hwnd, None);
                            let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                            let _ = DestroyMenu(menu);
                            match chosen.0 as usize {
                                SHOW => crate::desktop::ask(crate::desktop::Asked::Show),
                                EXIT => crate::desktop::ask(crate::desktop::Asked::Quit),
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }

    /// The app's name and icon for Windows to show on its toasts (written once a run).
    fn register() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let icon = hd_core::control::default_data_dir().join("notification-icon.png");
            if std::fs::read(&icon).ok().as_deref() != Some(crate::ICON_PNG) {
                let _ = std::fs::write(&icon, crate::ICON_PNG);
            }
            unsafe {
                let path = wide(&format!("Software\\Classes\\AppUserModelId\\{APP_USER_MODEL_ID}"));
                let mut key = HKEY::default();
                if RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut key, None).is_err() {
                    return;
                }
                for (name, value) in [("DisplayName", crate::APP_NAME.to_string()), ("IconUri", icon.display().to_string())] {
                    let (name, value) = (wide(name), wide(&value));
                    let bytes = std::slice::from_raw_parts(value.as_ptr() as *const u8, value.len() * 2);
                    let _ = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes));
                }
                let _ = RegCloseKey(key);
            }
        });
    }

    fn escape(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
    }

    /// "Download finished" as a toast with Open and Show in Folder; a click on it shows the file in its folder.
    pub fn toast(id: u64, name: &str) {
        show_toast(format!(
            "<toast launch=\"show:{id}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
             </binding></visual><actions><action content=\"{}\" arguments=\"open:{id}\"/>\
             <action content=\"{}\" arguments=\"show:{id}\"/></actions></toast>",
            escape(t::FINISHED_TITLE()),
            escape(name),
            escape(t::OPEN()),
            escape(t::SHOW_IN_FOLDER()),
        ));
    }

    /// "Download failed", the name and why; a click on it brings the window back.
    pub fn toast_failed(id: u64, name: &str, reason: &str) {
        show_toast(format!(
            "<toast launch=\"window:{id}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
             <text>{}</text></binding></visual></toast>",
            escape(t::FAILED_TITLE()),
            escape(name),
            escape(reason),
        ));
    }

    /// One toast for downloads started together, a line of text each; a click on it brings the window back.
    pub fn toast_summary(title: &str, body: &str) {
        let lines: String = body.lines().map(|l| format!("<text>{}</text>", escape(l))).collect();
        show_toast(format!(
            "<toast launch=\"window:0\"><visual><binding template=\"ToastGeneric\"><text>{}</text>{lines}</binding></visual></toast>",
            escape(title),
        ));
    }

    fn show_toast(xml: String) {
        register();
        let show = || -> windows_core::Result<()> {
            let doc = XmlDocument::new()?;
            doc.LoadXml(&HSTRING::from(xml.as_str()))?;
            let toast = ToastNotification::CreateToastNotification(&doc)?;
            toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(move |_, args| {
                let arguments = args.ok()?.cast::<ToastActivatedEventArgs>()?.Arguments()?.to_string();
                if let Some((action, id)) = arguments.split_once(':')
                    && let Ok(id) = id.parse::<u64>()
                {
                    super::clicked(id, action);
                }
                Ok(())
            }))?;
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_USER_MODEL_ID))?.Show(&toast)?;
            // Kept so its click handler lives on.
            std::mem::forget(toast);
            Ok(())
        };
        if let Err(e) = show() {
            eprintln!("No toast: {e}");
        }
    }
}

/// Open at login (Part II §1.1, S19), each system's own way so its own settings show it and can turn it off: on the
/// Mac a LaunchAgent (System Settings ▸ General ▸ Login Items ▸ Allow in the Background), on Linux an autostart entry
/// (the Background portal's in the Flatpak), on Windows a `Run` entry for the user (Settings ▸ Apps ▸ Startup). Each
/// starts this copy with `--background`. A test copy ($HD_DATA_DIR) never changes the computer's login items. The
/// entries' words are plain functions here, so every system's tests read and write them.
pub mod login {
    use std::path::Path;

    /// The Mac's LaunchAgent.
    pub const LABEL: &str = "org.herbsdownloadmanager.app.login";
    /// The portable Linux binary's autostart entry (the Flatpak's is the portal's, named by the app id).
    pub const AUTOSTART: &str = "herbs-download-manager.desktop";
    pub const FLATPAK_ID: &str = "org.herbsdownloadmanager.app";
    /// The Windows `Run` value.
    pub const RUN_NAME: &str = "HerbsDownloadManager";

    /// Not in a test copy, which dims the checkbox: "A test copy can't open at login".
    pub fn allowed() -> bool {
        allowed_for(std::env::var_os("HD_DATA_DIR").as_deref())
    }

    /// With $HD_DATA_DIR as given.
    pub fn allowed_for(data_dir: Option<&std::ffi::OsStr>) -> bool {
        data_dir.is_none_or(|d| d.is_empty())
    }

    /// Whether the system opens this copy at login: read each time Settings opens, so an entry turned off in the
    /// system's settings, or one naming another copy, shows off.
    pub fn opens_at_login() -> bool {
        allowed() && std::env::current_exe().is_ok_and(|exe| system::opens(&exe))
    }

    /// Turns opening at login on or off for this copy; on points an entry naming another copy at this one. On Linux
    /// in the Flatpak it waits for the desktop's answer (it may ask the user), so call it off the window's thread.
    pub fn set_open_at_login(on: bool) -> Result<(), String> {
        if !allowed() {
            return Err("A test copy can't open at login".into());
        }
        let exe = std::env::current_exe().map_err(|e| format!("Can't find the app's own file: {e}"))?;
        system::set(&exe, on)
    }

    fn same(a: &str, b: &Path) -> bool {
        let b = b.to_string_lossy();
        if cfg!(windows) { a.eq_ignore_ascii_case(&b) } else { a == b }
    }

    fn removed(r: std::io::Result<()>) -> std::io::Result<()> {
        match r {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    // The Mac: a LaunchAgent in ~/Library/LaunchAgents.

    fn xml(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }

    /// The LaunchAgent that starts `exe --background` when the user logs in to the desktop.
    pub fn launch_agent(label: &str, exe: &Path) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n<dict>\n\
             \t<key>Label</key>\n\t<string>{}</string>\n\
             \t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{}</string>\n\t\t<string>--background</string>\n\t</array>\n\
             \t<key>RunAtLoad</key>\n\t<true/>\n\
             \t<key>LimitLoadToSessionType</key>\n\t<string>Aqua</string>\n\
             \t<key>ProcessType</key>\n\t<string>Interactive</string>\n\
             </dict>\n</plist>\n",
            xml(label),
            xml(&exe.to_string_lossy())
        )
    }

    /// The program a LaunchAgent starts.
    pub fn launch_agent_program(plist: &str) -> Option<String> {
        let args = plist.split_once("<key>ProgramArguments</key>")?.1;
        let program = args.split_once("<string>")?.1.split_once("</string>")?.0;
        Some(program.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&"))
    }

    pub fn agent_in(dir: &Path, label: &str, exe: &Path) -> bool {
        std::fs::read_to_string(dir.join(format!("{label}.plist"))).ok().and_then(|p| launch_agent_program(&p)).is_some_and(|p| same(&p, exe))
    }

    pub fn set_agent_in(dir: &Path, label: &str, exe: &Path, on: bool) -> std::io::Result<()> {
        let path = dir.join(format!("{label}.plist"));
        if on {
            std::fs::create_dir_all(dir)?;
            std::fs::write(path, launch_agent(label, exe))
        } else {
            removed(std::fs::remove_file(path))
        }
    }

    // Linux: an autostart entry in ~/.config/autostart.

    /// `exe` as the first word of a desktop entry's Exec (quoted when it must be), then `--background`.
    pub fn exec_line(exe: &Path) -> String {
        let s = exe.to_string_lossy();
        let quoted = if s.chars().any(|c| " \t\n\"'\\><~|&;$*?#()`=%".contains(c)) {
            let inner: String = s.chars().flat_map(|c| if "\"`$\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect();
            format!("\"{inner}\"")
        } else {
            s.into_owned()
        };
        // The desktop entry's own string escape doubles each backslash again, and a field code's % is written %%.
        format!("{} --background", quoted.replace('\\', "\\\\").replace('%', "%%"))
    }

    /// The entry that starts `exe --background` at login.
    pub fn autostart_entry(exe: &Path) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment=Opens Herb's DM in the background when you log in\nExec={}\nIcon={FLATPAK_ID}\nX-GNOME-Autostart-enabled=true\n",
            crate::APP_NAME,
            exec_line(exe)
        )
    }

    /// An autostart entry's Exec, unless the entry is turned off (`Hidden`, or GNOME's own switch).
    pub fn autostart_exec(entry: &str) -> Option<String> {
        let mut exec = None;
        let mut in_entry = false;
        for line in entry.lines().map(str::trim) {
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            match (in_entry, key.trim(), value.trim()) {
                (true, "Hidden", "true") | (true, "X-GNOME-Autostart-enabled", "false") => return None,
                (true, "Exec", v) => exec = Some(v.to_string()),
                _ => {}
            }
        }
        exec
    }

    /// The program an Exec line starts (its first word, unquoted).
    pub fn exec_program(exec: &str) -> String {
        let exec = exec.replace("\\\\", "\\").replace("%%", "%");
        let Some(rest) = exec.strip_prefix('"') else {
            return exec.split_whitespace().next().unwrap_or("").to_string();
        };
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => out.extend(chars.next()),
                '"' => break,
                c => out.push(c),
            }
        }
        out
    }

    pub fn autostart_in(dir: &Path, exe: &Path) -> bool {
        std::fs::read_to_string(dir.join(AUTOSTART)).ok().and_then(|e| autostart_exec(&e)).is_some_and(|e| same(&exec_program(&e), exe))
    }

    pub fn set_autostart_in(dir: &Path, exe: &Path, on: bool) -> std::io::Result<()> {
        let path = dir.join(AUTOSTART);
        if on {
            std::fs::create_dir_all(dir)?;
            std::fs::write(path, autostart_entry(exe))
        } else {
            removed(std::fs::remove_file(path))
        }
    }

    // Windows: a Run value for the user.

    pub fn run_value(exe: &Path) -> String {
        format!("\"{}\" --background", exe.display())
    }

    /// The program a Run value starts.
    pub fn run_program(value: &str) -> String {
        match value.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or("").to_string(),
            None => value.split_whitespace().next().unwrap_or("").to_string(),
        }
    }

    /// Task Manager's and Settings' switch (StartupApproved): an odd first byte is off; no value is on.
    pub fn approved(value: Option<&[u8]>) -> bool {
        value.and_then(|v| v.first()).is_none_or(|b| b % 2 == 0)
    }

    #[cfg(windows)]
    pub fn run_in(run: &str, approved_key: &str, exe: &Path) -> bool {
        reg::string(run, RUN_NAME).is_some_and(|v| same(&run_program(&v), exe)) && approved(reg::bytes(approved_key, RUN_NAME).as_deref())
    }

    #[cfg(windows)]
    pub fn set_run_in(run: &str, approved_key: &str, exe: &Path, on: bool) -> Result<(), String> {
        if on {
            reg::set_string(run, RUN_NAME, &run_value(exe))?;
            // Turned off in Task Manager before: on again.
            reg::delete(approved_key, RUN_NAME)
        } else {
            reg::delete(run, RUN_NAME)
        }
    }

    /// The user's registry (HKEY_CURRENT_USER).
    #[cfg(windows)]
    pub mod reg {
        use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_ANY, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};
        use windows_core::PCWSTR;

        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(Some(0)).collect()
        }

        pub fn bytes(key: &str, name: &str) -> Option<Vec<u8>> {
            let (key, name) = (wide(key), wide(name));
            let mut size = 0u32;
            unsafe {
                if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_ANY, None, None, Some(&mut size)) != ERROR_SUCCESS {
                    return None;
                }
                let mut data = vec![0u8; size as usize];
                if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_ANY, None, Some(data.as_mut_ptr().cast()), Some(&mut size)) != ERROR_SUCCESS {
                    return None;
                }
                data.truncate(size as usize);
                Some(data)
            }
        }

        pub fn string(key: &str, name: &str) -> Option<String> {
            let data = bytes(key, name)?;
            let units: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
            Some(String::from_utf16_lossy(&units))
        }

        pub fn set_string(key: &str, name: &str, value: &str) -> Result<(), String> {
            let (key, name, value) = (wide(key), wide(name), wide(value));
            let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), REG_SZ.0, Some(value.as_ptr().cast()), (value.len() * 2) as u32) };
            if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("Windows didn't keep the startup entry ({})", r.0)) }
        }

        pub fn set_bytes(key: &str, name: &str, value: &[u8]) -> Result<(), String> {
            let (key, name) = (wide(key), wide(name));
            let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), windows::Win32::System::Registry::REG_BINARY.0, Some(value.as_ptr().cast()), value.len() as u32) };
            if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("Windows didn't keep the value ({})", r.0)) }
        }

        pub fn delete(key: &str, name: &str) -> Result<(), String> {
            let (key, name) = (wide(key), wide(name));
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr())) } {
                r if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND => Ok(()),
                r => Err(format!("Windows didn't remove the startup entry ({})", r.0)),
            }
        }

        /// A key and everything under it (for tests' own keys).
        pub fn delete_tree(key: &str) {
            let key = wide(key);
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(key.as_ptr())) };
        }
    }

    /// Switched off in System Settings ▸ General ▸ Login Items ▸ Allow in the Background: macOS then says the agent
    /// needs the user's approval (SMAppService's status for a LaunchAgent of the user's own, macOS 13+).
    #[cfg(target_os = "macos")]
    pub fn switched_off(plist: &Path) -> bool {
        use objc2::msg_send;
        use objc2::runtime::AnyClass;
        use objc2_foundation::{NSString, NSURL};
        let Some(class) = AnyClass::get(c"SMAppService") else { return false };
        let url = NSURL::fileURLWithPath(&NSString::from_str(&plist.to_string_lossy()));
        let status: isize = unsafe { msg_send![class, statusForLegacyURL: &*url] };
        status == 2
    }

    #[cfg(target_os = "macos")]
    mod system {
        use std::path::{Path, PathBuf};

        use objc2::msg_send;
        use objc2::runtime::AnyClass;

        #[link(name = "ServiceManagement", kind = "framework")]
        unsafe extern "C" {}

        fn agents() -> Option<PathBuf> {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/LaunchAgents"))
        }

        pub fn opens(exe: &Path) -> bool {
            agents().is_some_and(|dir| super::agent_in(&dir, super::LABEL, exe) && !super::switched_off(&dir.join(format!("{}.plist", super::LABEL))))
        }

        pub fn set(exe: &Path, on: bool) -> Result<(), String> {
            let dir = agents().ok_or("No home folder")?;
            super::set_agent_in(&dir, super::LABEL, exe, on).map_err(|e| format!("Can't change the login item: {e}"))?;
            // Off only removes the entry: launchd may have started this very copy from it (no KeepAlive, so nothing
            // starts again until the next login), and unloading the job would end the app.
            if on && super::switched_off(&dir.join(format!("{}.plist", super::LABEL))) {
                if let Some(class) = AnyClass::get(c"SMAppService") {
                    let _: () = unsafe { msg_send![class, openSystemSettingsLoginItems] };
                }
                return Err("Herb's DM is turned off in System Settings ▸ General ▸ Login Items: turn it on under Allow in the Background".into());
            }
            Ok(())
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    mod system {
        use std::collections::HashMap;
        use std::path::{Path, PathBuf};

        use zbus::blocking::Connection;
        use zbus::zvariant::{OwnedValue, Value};

        fn flatpak() -> bool {
            Path::new("/.flatpak-info").exists()
        }

        /// The computer's own autostart folder (inside the Flatpak, its home's, shared read-only by the manifest).
        fn autostart() -> Option<PathBuf> {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let config = match std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty() && !flatpak()) {
                Some(d) => PathBuf::from(d),
                None => home?.join(".config"),
            };
            Some(config.join("autostart"))
        }

        pub fn opens(exe: &Path) -> bool {
            let Some(dir) = autostart() else { return false };
            if flatpak() {
                std::fs::read_to_string(dir.join(format!("{}.desktop", super::FLATPAK_ID))).ok().and_then(|e| super::autostart_exec(&e)).is_some_and(|e| e.contains(super::FLATPAK_ID))
            } else {
                super::autostart_in(&dir, exe)
            }
        }

        pub fn set(exe: &Path, on: bool) -> Result<(), String> {
            if flatpak() {
                return portal(on).map_err(|e| format!("The desktop didn't answer: {e}"))?;
            }
            let dir = autostart().ok_or("No home folder")?;
            super::set_autostart_in(&dir, exe, on).map_err(|e| format!("Can't change the autostart entry: {e}"))
        }

        /// The Background portal writes (or removes) the Flatpak's autostart entry; the desktop may ask the user first.
        fn portal(on: bool) -> zbus::Result<Result<(), String>> {
            let bus = Connection::session()?;
            let token = format!("hdm_login_{}", std::process::id());
            let sender = bus.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
            let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
            let request = zbus::blocking::Proxy::new(&bus, "org.freedesktop.portal.Desktop", path.as_str(), "org.freedesktop.portal.Request")?;
            let mut responses = request.receive_signal("Response")?;
            let options: HashMap<&str, Value> = HashMap::from([
                ("handle_token", Value::from(token.as_str())),
                ("reason", Value::from("Opens Herb's DM in the background when you log in")),
                ("autostart", Value::from(on)),
                ("commandline", Value::from(vec!["herbs-download-manager", "--background"])),
                ("dbus-activatable", Value::from(false)),
            ]);
            bus.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.Background"), "RequestBackground", &("", options))?;
            let Some(answer) = responses.next() else { return Ok(Err("no answer".into())) };
            let (response, results): (u32, HashMap<String, OwnedValue>) = answer.body().deserialize()?;
            let autostart = results.get("autostart").is_some_and(|v| matches!(&**v, Value::Bool(true)));
            Ok(match (response, autostart == on) {
                (0, true) => Ok(()),
                _ => Err("it was refused: allow Herb's DM to run in the background in the desktop's settings (Apps)".into()),
            })
        }
    }

    #[cfg(windows)]
    mod system {
        use std::path::Path;

        const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
        const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

        pub fn opens(exe: &Path) -> bool {
            super::run_in(RUN, APPROVED, exe)
        }

        pub fn set(exe: &Path, on: bool) -> Result<(), String> {
            super::set_run_in(RUN, APPROVED, exe, on)
        }
    }

    /// Each system's entry, written to a scratch folder or registry key of the test's own, never the computer's.
    #[cfg(test)]
    mod tests {
        use std::path::PathBuf;

        use super::*;

        fn scratch(name: &str) -> hd_core::scratch::Scratch {
            hd_core::scratch::Scratch::dir(&format!("hdm-app-login-{name}"))
        }

        /// A copy of the app in a folder whose name needs quoting.
        fn exe() -> PathBuf {
            if cfg!(windows) { PathBuf::from(r"C:\Program Files\Herb's DM & Co\herbs-download-manager.exe") } else { PathBuf::from("/Applications/Herb's DM & \"Co\" $1.app/Contents/MacOS/herbs-download-manager") }
        }

        #[test]
        fn the_launch_agent_starts_this_copy_in_the_background() {
            let plist = launch_agent(LABEL, &exe());
            assert_eq!(launch_agent_program(&plist).as_deref(), Some(exe().to_string_lossy().as_ref()));
            assert!(plist.contains("<string>--background</string>") && plist.contains("<key>RunAtLoad</key>\n\t<true/>"), "{plist}");
            assert!(plist.contains("DM &amp; ") && !plist.contains("DM & "), "the path is escaped for XML: {plist}");
        }

        #[test]
        fn the_launch_agent_is_on_only_for_this_copy_and_goes_when_turned_off() {
            let dir = scratch("agent");
            let agents = dir.join("LaunchAgents");
            assert!(!agent_in(&agents, LABEL, &exe()), "none yet");
            set_agent_in(&agents, LABEL, &exe(), true).unwrap();
            assert!(agent_in(&agents, LABEL, &exe()));
            assert!(!agent_in(&agents, LABEL, Path::new("/Applications/Older copy.app/Contents/MacOS/herbs-download-manager")), "another copy's entry shows off");
            set_agent_in(&agents, LABEL, &exe(), false).unwrap();
            assert!(!agent_in(&agents, LABEL, &exe()));
            assert!(!agents.join(format!("{LABEL}.plist")).exists());
            set_agent_in(&agents, LABEL, &exe(), false).expect("turning off twice is fine");
        }

        /// macOS doesn't take a freshly written agent as switched off in Login Items, or the checkbox would turn itself
        /// off again at once.
        #[cfg(target_os = "macos")]
        #[test]
        fn a_new_launch_agent_is_not_taken_as_switched_off() {
            let dir = scratch("agent-status");
            let agents = dir.join("LaunchAgents");
            let label = format!("org.herbsdownloadmanager.app.login.status-{}", std::process::id());
            set_agent_in(&agents, &label, &exe(), true).unwrap();
            assert!(!switched_off(&agents.join(format!("{label}.plist"))));
        }

        #[test]
        fn the_autostart_entry_starts_this_copy_in_the_background() {
            let entry = autostart_entry(&exe());
            let exec = autostart_exec(&entry).expect("on");
            assert!(exec.ends_with(" --background"), "{exec}");
            assert_eq!(exec_program(&exec), exe().to_string_lossy());
            assert_eq!(exec_line(Path::new("/opt/hdm/herbs-download-manager")), "/opt/hdm/herbs-download-manager --background", "quoted only when it must be");
            // A field code's % is written %% (the desktop entry spec), and read back as one.
            let percent = Path::new("/home/h/100% done/herbs-download-manager");
            assert_eq!(exec_line(percent), "\"/home/h/100%% done/herbs-download-manager\" --background");
            assert_eq!(exec_program(&exec_line(percent)), percent.to_string_lossy());
            // Turned off in the desktop's settings.
            assert_eq!(autostart_exec(&format!("{entry}Hidden=true\n")), None);
            assert_eq!(autostart_exec(&entry.replace("X-GNOME-Autostart-enabled=true", "X-GNOME-Autostart-enabled=false")), None);
            // A key of another group doesn't count.
            assert!(autostart_exec(&format!("{entry}[Desktop Action New]\nHidden=true\n")).is_some());
            // The portal's entry for the Flatpak.
            let portal = "[Desktop Entry]\nType=Application\nName=org.herbsdownloadmanager.app\nExec=flatpak run --command=herbs-download-manager org.herbsdownloadmanager.app --background\nX-Flatpak=org.herbsdownloadmanager.app\n";
            assert!(autostart_exec(portal).is_some_and(|e| e.contains(FLATPAK_ID)));
        }

        #[test]
        fn the_autostart_entry_is_on_only_for_this_copy_and_goes_when_turned_off() {
            let dir = scratch("autostart");
            let autostart = dir.join("autostart");
            set_autostart_in(&autostart, &exe(), true).unwrap();
            assert!(autostart_in(&autostart, &exe()));
            assert!(!autostart_in(&autostart, Path::new("/home/h/old/herbs-download-manager")), "another copy's entry shows off");
            set_autostart_in(&autostart, &exe(), false).unwrap();
            assert!(!autostart_in(&autostart, &exe()));
            set_autostart_in(&autostart, &exe(), false).expect("turning off twice is fine");
        }

        #[test]
        fn the_run_value_starts_this_copy_in_the_background() {
            let exe = Path::new(r"C:\Program Files\Herb's DM & Co\herbs-download-manager.exe");
            let value = run_value(exe);
            assert!(value.starts_with('"') && value.ends_with("\" --background"), "{value}");
            assert_eq!(run_program(&value), exe.to_string_lossy());
            assert_eq!(run_program(r"C:\hdm\hdm.exe --background"), r"C:\hdm\hdm.exe");
            // Task Manager's switch: 02… on, 03… off, none on.
            assert!(approved(None));
            assert!(approved(Some(&[2, 0, 0, 0])));
            assert!(!approved(Some(&[3, 0, 0, 0])));
        }

        #[test]
        fn a_test_copy_never_opens_at_login() {
            assert!(!allowed_for(Some(std::ffi::OsStr::new("/tmp/hdm-test"))));
            assert!(allowed_for(None));
            assert!(allowed_for(Some(std::ffi::OsStr::new(""))), "an empty $HD_DATA_DIR is no test copy");
        }

        /// launchd itself loads the agent and starts the program with `--background`, as it does at login.
        #[cfg(target_os = "macos")]
        #[test]
        fn launchd_starts_the_agent_with_background() {
            let dir = scratch("launchd");
            let ran = dir.join("ran.txt");
            let program = dir.join("recorder.sh");
            std::fs::write(&program, format!("#!/bin/sh\necho \"$@\" > '{}'\n", ran.display())).unwrap();
            std::process::Command::new("chmod").arg("+x").arg(&program).status().unwrap();
            let label = format!("org.herbsdownloadmanager.app.login.test-{}", std::process::id());
            let agents = dir.join("LaunchAgents");
            set_agent_in(&agents, &label, &program, true).unwrap();
            let uid = unsafe { libc::getuid() };
            let plist = agents.join(format!("{label}.plist"));
            let loaded = std::process::Command::new("/bin/launchctl").arg("bootstrap").arg(format!("gui/{uid}")).arg(&plist).status().unwrap();
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !ran.exists() && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let _ = std::process::Command::new("/bin/launchctl").arg("bootout").arg(format!("gui/{uid}/{label}")).status();
            assert!(loaded.success(), "launchd refused the agent");
            assert_eq!(std::fs::read_to_string(&ran).expect("launchd started it").trim(), "--background");
        }

        #[cfg(windows)]
        #[test]
        fn the_run_entry_is_on_only_for_this_copy_and_task_managers_switch_counts() {
            let base = format!(r"Software\HerbsDownloadManagerTests\login-{}", std::process::id());
            let (run, approved_key) = (format!(r"{base}\Run"), format!(r"{base}\StartupApproved\Run"));
            let check = || {
                assert!(!run_in(&run, &approved_key, &exe()), "none yet");
                set_run_in(&run, &approved_key, &exe(), true).unwrap();
                assert!(run_in(&run, &approved_key, &exe()));
                assert!(run_in(&run, &approved_key, Path::new(&exe().to_string_lossy().to_uppercase())), "Windows paths ignore case");
                assert!(!run_in(&run, &approved_key, Path::new(r"C:\old\herbs-download-manager.exe")), "another copy's entry shows off");
                // Turned off in Task Manager, then on again here.
                reg::set_bytes(&approved_key, RUN_NAME, &[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
                assert!(!run_in(&run, &approved_key, &exe()), "Task Manager's switch shows off");
                set_run_in(&run, &approved_key, &exe(), true).unwrap();
                assert!(run_in(&run, &approved_key, &exe()));
                set_run_in(&run, &approved_key, &exe(), false).unwrap();
                assert!(!run_in(&run, &approved_key, &exe()));
                set_run_in(&run, &approved_key, &exe(), false).expect("turning off twice is fine");
            };
            let result = std::panic::catch_unwind(check);
            reg::delete_tree(&base);
            result.unwrap();
        }

    }
}
