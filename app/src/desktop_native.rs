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

/// A notification's answer: "open" opens the file, anything else but dismissing shows it in its folder.
fn clicked(id: u64, action: &str) {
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
    #[cfg(windows)]
    windows: windows::State,
}

impl Native {
    /// Called once the window exists, with the list (for notifications' clicks).
    pub fn new(ctx: &egui::Context, manager: &Manager) -> Native {
        let _ = MANAGER.set(manager.clone());
        crate::desktop::wake_with(ctx);
        #[cfg(target_os = "macos")]
        mac::on_dock_click();
        Native {
            #[cfg(target_os = "macos")]
            activity: None,
            #[cfg(all(unix, not(target_os = "macos")))]
            linux: Default::default(),
            #[cfg(windows)]
            windows: Default::default(),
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
    fn center() -> Option<Retained<UNUserNotificationCenter>> {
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

    pub fn notify(row: &Row) {
        let Some(center) = center() else { return };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(crate::text::main_window::FINISHED_TITLE));
        content.setBody(&NSString::from_str(&row.name));
        content.setCategoryIdentifier(&NSString::from_str(CATEGORY));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&format!("finished-{}", row.id)), &content, None);
        // Asked once; macOS remembers the answer and the request is only shown once allowed.
        let add = RcBlock::new(move |granted: Bool, _: *mut NSError| {
            if granted.as_bool() {
                UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, None);
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &add);
    }
}
