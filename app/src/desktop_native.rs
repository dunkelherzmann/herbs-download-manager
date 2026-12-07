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
    /// Herb's DM ▸ About Herb's Download Manager · Settings… ⌘, · Hide Herb's DM ⌘H · Hide Others ⌥⌘H · Show All ·
    /// Quit Herb's DM ⌘Q. Quit asks first while downloads run, as ☰'s does.
    pub fn app_menu() {
        use crate::text::main_window as t;
        use objc2_app_kit::{NSEventModifierFlags, NSMenu, NSMenuItem};
        let Some(mtm) = MainThreadMarker::new() else { return };
        let target: Retained<MenuTarget> = unsafe { msg_send![MenuTarget::alloc(), init] };
        let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(t::APP_MENU));
        let add = |title: &str, action: Sel, key: &str, mods: NSEventModifierFlags, ours: bool| {
            let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &NSString::from_str(title), Some(action), &NSString::from_str(key)) };
            item.setKeyEquivalentModifierMask(mods);
            if ours {
                unsafe { item.setTarget(Some(&target)) };
            }
            menu.addItem(&item);
        };
        let cmd = NSEventModifierFlags::Command;
        add(t::ABOUT, sel!(hdmAbout:), "", NSEventModifierFlags::empty(), true);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::SETTINGS_MENU, sel!(hdmSettings:), ",", cmd, true);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::HIDE, sel!(hide:), "h", cmd, false);
        add(t::HIDE_OTHERS, sel!(hideOtherApplications:), "h", cmd | NSEventModifierFlags::Option, false);
        add(t::SHOW_ALL, sel!(unhideAllApplications:), "", NSEventModifierFlags::empty(), false);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(t::QUIT_MAC, sel!(hdmQuit:), "q", cmd, true);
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
            let actions = NSArray::from_retained_slice(&[action("open", crate::text::main_window::OPEN), action("show", crate::text::main_window::SHOW_IN_FINDER)]);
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
        content.setTitle(&NSString::from_str(crate::text::main_window::FINISHED_TITLE));
        content.setBody(&NSString::from_str(&row.name));
        content.setCategoryIdentifier(&NSString::from_str(CATEGORY));
        post(content, &format!("finished-{}", row.id));
    }

    /// "Download failed", the name and why; a click brings the window back.
    pub fn notify_failed(row: &Row, reason: &str) {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(crate::text::main_window::FAILED_TITLE));
        content.setBody(&NSString::from_str(&format!("{}\n{reason}", row.name)));
        post(content, &format!("failed-{}", row.id));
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
    }
    /// Asked before `hide` makes the icon, so a status area able to show it is asked for directly.
    fn closes_for_real(&self) -> bool {
        self.linux.wayland && (self.linux.has_icon() || linux::status_area())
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
                match (Icon { pictures: pictures() }).disable_dbus_name(true).spawn() {
                    Ok(handle) => self.icon = Some(handle),
                    Err(e) => eprintln!("No status-area icon: {e}"),
                }
            } else if !on && let Some(handle) = self.icon.take() {
                handle.shutdown();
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
    }

    pub struct Icon {
        pictures: Vec<ksni::Icon>,
    }

    impl ksni::Tray for Icon {
        fn id(&self) -> String {
            crate::APP_ID.into()
        }
        fn title(&self) -> String {
            crate::APP_NAME.into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.pictures.clone()
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip { title: crate::APP_NAME.into(), ..Default::default() }
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            crate::desktop::ask(crate::desktop::Asked::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem { label: t::TRAY_SHOW.into(), activate: Box::new(|_| crate::desktop::ask(crate::desktop::Asked::Show)), ..Default::default() }.into(),
                ksni::MenuItem::Separator,
                StandardItem { label: t::TRAY_QUIT_LINUX.into(), activate: Box::new(|_| crate::desktop::ask(crate::desktop::Asked::Quit)), ..Default::default() }.into(),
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
        send(row.id, false, row.name.clone(), &["default", "", "open", t::OPEN, "show", t::SHOW_IN_FOLDER]);
    }

    /// "Download failed", the name and why; a click on it brings the window back.
    pub fn notify_failed(row: &Row, reason: &str) {
        send(row.id, true, format!("{}\n{reason}", row.name), &["default", ""]);
    }

    fn send(id: u64, failed: bool, body: String, actions: &'static [&'static str]) {
        let title = if failed { t::FAILED_TITLE } else { t::FINISHED_TITLE };
        std::thread::spawn(move || {
            let send = || -> zbus::Result<()> {
                let bus = bus().ok_or_else(|| zbus::Error::Failure("no session bus".into()))?;
                let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from(crate::APP_ID))]);
                let reply = bus.call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &(crate::APP_NAME, 0u32, crate::APP_ID, title, body.as_str(), actions, hints, -1i32),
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
    use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows_core::{HSTRING, IInspectable, Interface, PCWSTR, w};

    use crate::text::main_window as t;

    /// The app's name with Windows, for its toasts (the installer's Start menu shortcut carries the same).
    const APP_USER_MODEL_ID: &str = "dunkelherzmann.HerbsDownloadManager";
    const WM_TRAY: u32 = WM_APP + 21;
    const WM_TRAY_GONE: u32 = WM_APP + 22;
    const SHOW: usize = 1;
    const EXIT: usize = 2;

    /// The hidden window of the icon's thread, while the icon shows.
    static TRAY: AtomicIsize = AtomicIsize::new(0);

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
            for (slot, c) in data.szTip.iter_mut().zip(crate::APP_NAME.encode_utf16().take(127)) {
                *slot = c;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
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
                            let (show, exit) = (wide(t::TRAY_SHOW), wide(t::TRAY_EXIT_WINDOWS));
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
    /// "Download finished" with Open and Show in Folder; a click on it shows the file.
    pub fn toast(id: u64, name: &str) {
        show_toast(format!(
            "<toast launch=\"show:{id}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
             </binding></visual><actions><action content=\"{}\" arguments=\"open:{id}\"/>\
             <action content=\"{}\" arguments=\"show:{id}\"/></actions></toast>",
            escape(t::FINISHED_TITLE),
            escape(name),
            escape(t::OPEN),
            escape(t::SHOW_IN_FOLDER),
        ));
    }

    /// "Download failed", the name and why; a click on it brings the window back.
    pub fn toast_failed(id: u64, name: &str, reason: &str) {
        show_toast(format!(
            "<toast launch=\"window:{id}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
             <text>{}</text></binding></visual></toast>",
            escape(t::FAILED_TITLE),
            escape(name),
            escape(reason),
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
