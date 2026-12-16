//! Pages out of sight on Windows: WebView2 (as the old Win32 app's played.rs and youtube.rs did), each page in a
//! window nobody sees, with a user-data folder of its own removed when it closes. WebView2 lives on one thread of its
//! own with a message loop; the driver's commands reach it through a channel that loop drains.
//!
//! The scripts run in every frame; a page's lines come from its top frame and from each frame (`FrameCreated`). A page
//! that runs the catch script also has its network watched, the lines written in the script's words with the frame
//! that asked as the Referer, so a frame whose messages don't arrive is still seen (`core/src/media/played.rs`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use hd_core::media::played;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DownloadStartingEventHandler, Error, ExecuteScriptCompletedHandler, FrameCreatedEventHandler, FrameWebMessageReceivedEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler, WebResourceResponseReceivedEventHandler,
};
use windows::Win32::Foundation::{COLORREF, E_POINTER, HWND, RECT};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use super::{Backend, Command, Event, Input};

/// How long a closing page keeps its window, so a last line of script sent just before (an ack) still reaches it.
const FLUSH: Duration = Duration::from_millis(200);
/// How long the thread sleeps between looks at its windows' messages while no page is open.
const IDLE: Duration = Duration::from_secs(1);

pub struct Pages {
    commands: Sender<Command>,
}

impl Pages {
    pub fn start(events: Sender<Input>, start: u64) -> Result<Pages, String> {
        // Without the WebView2 runtime no page could open: said once, as on Linux without WebKitGTK.
        let mut version = PWSTR::null();
        let found = unsafe { GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut version) }.is_ok() && !version.is_null();
        take(version);
        if !found {
            return Err(hd_core::language::text("desktop.add.noEngine"));
        }
        let (commands, inbox) = channel();
        let data = hd_core::control::default_data_dir();
        std::thread::Builder::new()
            .name("WebView2".into())
            .spawn(move || {
                run(inbox, &events, &data);
                // Its thread ended: its pages with it.
                let _ = events.send(Input::Event(Event::Gone(start)));
            })
            .map_err(|e| e.to_string())?;
        Ok(Pages { commands })
    }
}

impl Backend for Pages {
    fn send(&mut self, command: Command) -> Result<(), String> {
        self.commands.send(command).map_err(|_| hd_core::language::text("desktop.add.noEngine"))
    }
}

struct Page {
    window: HWND,
    controller: ICoreWebView2Controller,
    view: ICoreWebView2,
    folder: PathBuf,
}

/// WebView2's thread: opens, runs script in and closes pages as told, dispatching the windows' messages between,
/// until the driver lets go of its backend.
fn run(inbox: Receiver<Command>, events: &Sender<Input>, data: &Path) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let mut pages: HashMap<u64, Page> = HashMap::new();
    let mut closing: Vec<(Instant, Page)> = Vec::new();
    let mut msg = MSG::default();
    sweep(data);
    'run: loop {
        // With no page open nothing needs its messages dispatched: wait for the driver's next command.
        let mut next = if pages.is_empty() && closing.is_empty() {
            match inbox.recv_timeout(IDLE) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break 'run,
            }
        } else {
            None
        };
        loop {
            let command = match next.take().map(Ok).unwrap_or_else(|| inbox.try_recv()) {
                Ok(c) => c,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break 'run,
            };
            match command {
                Command::Open { id, url, scripts, all_frames } => match open(id, &url, &scripts, all_frames, events, data) {
                    Ok(page) => {
                        pages.insert(id, page);
                    }
                    Err(e) => {
                        eprintln!("Pages out of sight: WebView2 couldn't open page {id}: {e}");
                        let _ = events.send(Input::Event(Event::Closed(id)));
                    }
                },
                Command::Eval { id, js } => {
                    if let Some(page) = pages.get(&id) {
                        unsafe {
                            let _ = page.view.ExecuteScript(&HSTRING::from(js), &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))));
                        }
                    }
                }
                Command::Close { id } => {
                    if let Some(page) = pages.remove(&id) {
                        closing.push((Instant::now() + FLUSH, page));
                    }
                }
            }
        }
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let now = Instant::now();
        let (due, wait): (Vec<_>, Vec<_>) = closing.into_iter().partition(|(at, _)| *at <= now);
        closing = wait;
        for (_, page) in due {
            close(page);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for page in pages.into_values().chain(closing.into_iter().map(|(_, p)| p)) {
        close(page);
    }
    unsafe { CoUninitialize() };
}

fn open(id: u64, url: &str, scripts: &[String], all_frames: bool, events: &Sender<Input>, data: &Path) -> windows::core::Result<Page> {
    let folder = data.join(format!("page-{}-{id}", std::process::id()));
    let window = hidden_window()?;
    let made = unsafe { controller(window, &folder) }.and_then(|c| match unsafe { c.CoreWebView2() } {
        Ok(view) => Ok((view, c)),
        Err(e) => {
            unsafe {
                let _ = c.Close();
            }
            Err(e)
        }
    });
    let (view, controller) = match made {
        Ok(made) => made,
        Err(e) => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            remove_folder(folder);
            return Err(e);
        }
    };
    let page = Page { window, view, controller, folder };
    if let Err(e) = unsafe { watch(&page.view, id, url, scripts, all_frames, events) } {
        close(page);
        return Err(e);
    }
    Ok(page)
}

/// Sets up `view` for page `id` (muted, its scripts in, its lines passed on, never opening windows or downloading)
/// and goes to `url`.
unsafe fn watch(view: &ICoreWebView2, id: u64, url: &str, scripts: &[String], all_frames: bool, events: &Sender<Input>) -> windows::core::Result<()> {
    let say = {
        let events = events.clone();
        move |line: String| {
            let _ = events.send(Input::Event(Event::Message(id, line)));
        }
    };
    unsafe {
        if let Ok(v8) = view.cast::<ICoreWebView2_8>() {
            let _ = v8.SetIsMuted(true);
        }
        if let Ok(settings) = view.Settings() {
            let _ = settings.SetAreDefaultScriptDialogsEnabled(false);
        }
        // WebView2 runs these in every frame; a page's own scripts are kept to its top frame.
        for script in scripts {
            let script = if all_frames { script.clone() } else { format!("if (window.top === window) {{\n{script}\n}}") };
            view.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), None)?;
        }
        let mut token = 0i64;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        // Its web process ended (it crashed, or the system took its memory back).
        let events = events.clone();
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                    let _ = events.send(Input::Event(Event::Closed(id)));
                }
                Ok(())
            })),
            &mut token,
        )?;
        if let Ok(v4) = view.cast::<ICoreWebView2_4>() {
            let _ = v4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(|_, args| {
                    if let Some(args) = args {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            );
            if all_frames {
                let s = say.clone();
                let _ = v4.add_FrameCreated(
                    &FrameCreatedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let frame: ICoreWebView2Frame2 = args.Frame()?.cast()?;
                        let s = s.clone();
                        let mut token = 0i64;
                        frame.add_WebMessageReceived(
                            &FrameWebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                                if let Some(args) = args {
                                    let mut text = PWSTR::null();
                                    if args.TryGetWebMessageAsString(&mut text).is_ok() {
                                        s(take(text));
                                    }
                                }
                                Ok(())
                            })),
                            &mut token,
                        )?;
                        Ok(())
                    })),
                    &mut token,
                );
            }
        }
        let s = say.clone();
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut text = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut text).is_ok() {
                        s(take(text));
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        if scripts.iter().any(|s| s == played::CATCH_SCRIPT) {
            watch_network(view, say)?;
        }
        view.Navigate(&HSTRING::from(url))?;
    }
    Ok(())
}

/// What the network gave the page and its frames, in the catch script's words.
unsafe fn watch_network(view: &ICoreWebView2, say: impl Fn(String) + 'static) -> windows::core::Result<()> {
    let mut token = 0i64;
    unsafe {
        view.cast::<ICoreWebView2_2>()?.add_WebResourceResponseReceived(
            &WebResourceResponseReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let request = args.Request()?;
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                let uri = take(uri);
                let frame = request.Headers().map(|h| header(&h, w!("Referer"))).unwrap_or_default();
                let mime = args.Response().and_then(|r| r.Headers()).map(|h| response_header(&h, w!("Content-Type"))).unwrap_or_default();
                let mime = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
                let media = mime.contains("mpegurl") || mime.contains("dash+xml") || mime.starts_with("video/") || mime.starts_with("audio/");
                if media || played::is_playlist(&uri, &mime) {
                    say(serde_json::json!({ "url": uri, "mime": mime, "frame": frame }).to_string());
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

fn header(headers: &ICoreWebView2HttpRequestHeaders, name: PCWSTR) -> String {
    let mut value = PWSTR::null();
    if unsafe { headers.GetHeader(name, &mut value) }.is_ok() { take(value) } else { String::new() }
}

fn response_header(headers: &ICoreWebView2HttpResponseHeaders, name: PCWSTR) -> String {
    let mut value = PWSTR::null();
    if unsafe { headers.GetHeader(name, &mut value) }.is_ok() { take(value) } else { String::new() }
}

fn close(page: Page) {
    unsafe {
        let _ = page.view.Stop();
        let _ = page.controller.Close();
        let _ = DestroyWindow(page.window);
    }
    // The browser's own processes let go of the folder a moment after the view closes.
    let folder = page.folder;
    let _ = std::thread::Builder::new().name("WebView2 folder".into()).spawn(move || remove_folder(folder));
}

/// A window nobody sees for a view to play in (§15): a view in a window that isn't really shown doesn't play its
/// video (YouTube then gives it no full token) and has its timers slowed. So the window is shown, without taking the
/// focus, but off every screen, fully transparent, letting the mouse through, and out of the taskbar and Alt+Tab.
fn hidden_window() -> windows::core::Result<HWND> {
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!(""),
            WS_POPUP,
            -32000,
            -32000,
            960,
            540,
            None,
            None,
            None,
            None,
        )?;
        let _ = SetLayeredWindowAttributes(window, COLORREF(0), 0, LWA_ALPHA);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        Ok(window)
    }
}

/// A WebView2 in `parent` with a user-data folder of its own (`folder`), muted, playing without a click and never
/// slowed down for being out of sight; shown at the window's size.
unsafe fn controller(parent: HWND, folder: &Path) -> windows::core::Result<ICoreWebView2Controller> {
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(
            "--mute-audio --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling \
             --disable-renderer-backgrounding --disable-backgrounding-occluded-windows \
             --disable-features=CalculateNativeWinOcclusion"
                .into(),
        );
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let dir = HSTRING::from(folder.as_os_str());
    let (tx, rx) = channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, &options, &handler).map_err(Error::WindowsError)
        }),
        Box::new(move |code, environment| {
            code?;
            let _ = tx.send(environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .map_err(to_win)?;
    let environment = rx.recv().map_err(|_| windows::core::Error::from(E_POINTER))??;

    let (tx, rx) = channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { environment.CreateCoreWebView2Controller(parent, &handler).map_err(Error::WindowsError) }),
        Box::new(move |code, controller| {
            code?;
            let _ = tx.send(controller.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .map_err(to_win)?;
    let controller = rx.recv().map_err(|_| windows::core::Error::from(E_POINTER))??;
    unsafe {
        let _ = controller.SetBounds(RECT { left: 0, top: 0, right: 960, bottom: 540 });
        let _ = controller.SetIsVisible(true);
    }
    Ok(controller)
}

/// Removes the data folders pages of earlier runs left (the app quit or crashed before a closed page's folder went):
/// each is named after the process that made it (`page-PID-N`), and only those whose process has ended go.
fn sweep(data: &Path) {
    let Ok(entries) = std::fs::read_dir(data) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix("page-").and_then(|r| r.split('-').next()).and_then(|p| p.parse::<u32>().ok()) else { continue };
        if pid != std::process::id() && !running(pid) && entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Whether process `pid` is still running (one this copy may not look at counts as running).
fn running(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, E_ACCESSDENIED, STILL_ACTIVE};
    use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(process) => {
            let mut code = 0u32;
            let alive = unsafe { GetExitCodeProcess(process, &mut code) }.is_ok() && code == STILL_ACTIVE.0 as u32;
            unsafe {
                let _ = CloseHandle(process);
            }
            alive
        }
        Err(e) => e.code() == E_ACCESSDENIED,
    }
}

fn remove_folder(folder: PathBuf) {
    for _ in 0..30 {
        if std::fs::remove_dir_all(&folder).is_ok() || !folder.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn to_win(e: Error) -> windows::core::Error {
    match e {
        Error::WindowsError(e) => e,
        _ => windows::core::Error::from(E_POINTER),
    }
}

/// A string WebView2 handed over, freed once read.
fn take(text: PWSTR) -> String {
    if text.is_null() {
        return String::new();
    }
    let s = unsafe { text.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(text.0 as *const _)) };
    s
}
