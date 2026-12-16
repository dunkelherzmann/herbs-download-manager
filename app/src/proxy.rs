//! §9.2: the system's proxy for each address. The Mac and Windows settings are read again at each lookup and followed
//! as they change (a Wi-Fi network or a VPN brings its own), fixed proxies and automatic setup alike: the Mac asks
//! CFNetwork, which runs an automatic setup script (PAC) or Auto Proxy Discovery as the system does (a script read
//! again after five minutes); Windows asks WinHTTP (the script, or "Automatically detect settings"; when it can't be
//! read or run, the fixed proxy). A proxy named in the environment is left to the core's client, which reads it
//! first, as it always has. Linux asks the desktop's portal for each address, which answers with GIO's resolver
//! (GNOME's settings, automatic setup scripts, the environment), in the Flatpak and outside it. A test copy can name
//! its own script (`--pac URL`, only with `$HD_DATA_DIR`), so the computer's settings never change for a test.

use std::sync::{Arc, Mutex};

/// A proxy URL as the core takes it: "http://host:port", "socks5://host:port", or None to go directly.
pub type Answer = Option<String>;

/// Sets the core's resolver when the system (or a test copy's script) calls for one. Call before the Manager opens,
/// whose client is made once.
pub fn install(test_pac: Option<String>) {
    if let Some(resolve) = resolver(test_pac) {
        hd_core::http::set_proxy_resolver(resolve);
    }
}

/// The Mac's and Windows' settings and the lookup made from them (for the tests: a computer's real settings never
/// change for a test).
#[cfg(any(target_os = "macos", windows))]
pub use native::{Settings, finder};

/// This system's way to find the proxy for each address, when it has one to add to the client's own.
pub fn resolver(test_pac: Option<String>) -> Option<hd_core::http::ProxyResolver> {
    native::resolver(test_pac)
}

/// `--pac URL`, honoured only in a test copy.
pub fn test_pac(args: &[String], test_copy: bool) -> Option<String> {
    test_copy.then(|| args.windows(2).find(|p| p[0] == "--pac").map(|p| p[1].clone())).flatten()
}

/// A lookup that follows the system's settings: `read` gives them as they are now (None: none can be read, go
/// directly), and `make` the lookup for them. The settings are read at each lookup, and the lookup made anew only when
/// they changed, so a change of network is followed without a restart.
pub fn following<S, R, M>(read: R, make: M) -> hd_core::http::ProxyResolver
where
    S: PartialEq + Send + 'static,
    R: Fn() -> Option<S> + Send + Sync + 'static,
    M: Fn(&S) -> Option<hd_core::http::ProxyResolver> + Send + Sync + 'static,
{
    let current: Mutex<Option<(S, Option<hd_core::http::ProxyResolver>)>> = Mutex::new(None);
    Arc::new(move |url: &reqwest::Url| {
        let now = read();
        let lookup = {
            let mut current = current.lock().unwrap();
            match now {
                Some(now) if current.as_ref().is_some_and(|(s, _)| *s == now) => current.as_ref().and_then(|(_, l)| l.clone()),
                Some(now) => {
                    let lookup = make(&now);
                    *current = Some((now, lookup.clone()));
                    lookup
                }
                None => {
                    *current = None;
                    None
                }
            }
        };
        // Outside the lock: a script may take a moment to fetch.
        lookup.and_then(|l| l(url))
    })
}

/// Whether the environment names a proxy, which the core's client then follows before the system's settings.
#[cfg(any(target_os = "macos", windows))]
fn environment_names_a_proxy() -> bool {
    ["http_proxy", "https_proxy", "all_proxy", "HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"]
        .iter()
        .any(|v| std::env::var(v).is_ok_and(|p| !p.trim().is_empty()))
}

/// A proxy list as Windows writes it ("host:port", "host:port;other:port", "http=host:port;https=host:port",
/// "socks=host:port") as the proxy for this address's scheme, as a URL.
pub fn pick(list: &str, scheme: &str) -> Answer {
    let entries: Vec<&str> = list.split([';', ' ']).map(str::trim).filter(|e| !e.is_empty()).collect();
    let chosen = entries
        .iter()
        .find_map(|e| e.strip_prefix(&format!("{scheme}=")))
        .or_else(|| entries.iter().find(|e| !e.contains('=')).copied())
        .or_else(|| entries.iter().find_map(|e| e.strip_prefix("http=")));
    match chosen {
        Some(c) if c.contains("://") => Some(c.to_string()),
        Some(c) => Some(format!("http://{c}")),
        None => entries.iter().find_map(|e| e.strip_prefix("socks=")).map(|s| format!("socks5://{s}")),
    }
}

/// Whether a host is left out of a fixed proxy by Windows' bypass list ("<local>", "*.example.com", "10.*",
/// "host"): `*` stands for any run of characters, anywhere in an entry, and case is ignored.
pub fn bypassed(host: &str, bypass: &str) -> bool {
    let host = host.to_ascii_lowercase();
    bypass.split([';', ' ']).map(str::trim).filter(|b| !b.is_empty()).any(|b| {
        let b = b.to_ascii_lowercase();
        if b == "<local>" {
            return !host.contains('.');
        }
        wildcard_match(&b, &host)
    })
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let Some(mut rest) = text.strip_prefix(first) else { return false };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else { return rest.is_empty() };
    for part in middle {
        match rest.find(part) {
            Some(i) => rest = &rest[i + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// The portal's and GIO's answers ("direct://", "http://h:p", "socks://h:p", "socks5://…") as the core takes them:
/// the first one it can use.
pub fn first_usable(answers: &[String]) -> Answer {
    for a in answers {
        if a.starts_with("direct:") {
            return None;
        }
        if let Some(rest) = a.strip_prefix("socks://") {
            return Some(format!("socks5://{rest}"));
        }
        if ["http://", "https://", "socks5://", "socks5h://", "socks4://"].iter().any(|p| a.starts_with(p)) {
            return Some(a.clone());
        }
    }
    None
}

/// The text of an automatic setup script: file:// read from disk, http(s) fetched without any proxy on a thread of
/// its own (the resolver is called from inside the client's runtime).
#[cfg(target_os = "macos")]
fn fetch_script(url: &str) -> Option<String> {
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::read_to_string(path).ok();
    }
    let url = url.to_string();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        runtime.block_on(async {
            // The core's client puts the TLS provider in place; the script itself is read without any proxy.
            let _ = hd_core::http::client();
            let client = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(10)).build().ok()?;
            let response = client.get(&url).send().await.ok()?.error_for_status().ok()?;
            response.text().await.ok()
        })
    })
    .join()
    .ok()
    .flatten()
}

#[cfg(target_os = "macos")]
mod native {
    use super::Answer;
    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation::url::{CFURL, CFURLRef};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[link(name = "CFNetwork", kind = "framework")]
    unsafe extern "C" {
        fn CFNetworkCopySystemProxySettings() -> CFDictionaryRef;
        fn CFNetworkCopyProxiesForURL(url: CFURLRef, settings: CFDictionaryRef) -> CFArrayRef;
        fn CFNetworkCopyProxiesForAutoConfigurationScript(script: CFStringRef, url: CFURLRef, error: *mut *const std::ffi::c_void) -> CFArrayRef;
        static kCFNetworkProxiesProxyAutoConfigEnable: CFStringRef;
        static kCFNetworkProxiesProxyAutoConfigURLString: CFStringRef;
        static kCFProxyTypeKey: CFStringRef;
        static kCFProxyHostNameKey: CFStringRef;
        static kCFProxyPortNumberKey: CFStringRef;
        static kCFProxyAutoConfigurationURLKey: CFStringRef;
        static kCFProxyAutoConfigurationJavaScriptKey: CFStringRef;
        static kCFProxyTypeNone: CFStringRef;
        static kCFProxyTypeHTTP: CFStringRef;
        static kCFProxyTypeHTTPS: CFStringRef;
        static kCFProxyTypeSOCKS: CFStringRef;
        static kCFProxyTypeAutoConfigurationURL: CFStringRef;
        static kCFProxyTypeAutoConfigurationJavaScript: CFStringRef;
    }

    fn key(k: CFStringRef) -> CFString {
        unsafe { CFString::wrap_under_get_rule(k) }
    }

    /// The system's settings, which CFNetwork reads from any thread; equal when CoreFoundation says so.
    #[derive(Clone)]
    pub struct Settings(CFDictionary<CFString, CFType>);
    unsafe impl Send for Settings {}
    unsafe impl Sync for Settings {}

    impl PartialEq for Settings {
        fn eq(&self, other: &Self) -> bool {
            self.0.as_CFType() == other.0.as_CFType()
        }
    }

    impl Settings {
        /// Settings as the Mac keeps them for a fixed web proxy (`host:port`, the hosts in `exceptions` left out), or
        /// none (`host` None: every address goes directly).
        pub fn fixed(host: Option<&str>, port: i64, exceptions: &[&str]) -> Settings {
            let mut pairs = vec![(CFString::new("HTTPEnable"), CFNumber::from(i64::from(host.is_some())).as_CFType())];
            if let Some(host) = host {
                pairs.push((CFString::new("HTTPProxy"), CFString::new(host).as_CFType()));
                pairs.push((CFString::new("HTTPPort"), CFNumber::from(port).as_CFType()));
                let list: Vec<CFString> = exceptions.iter().map(|e| CFString::new(e)).collect();
                pairs.push((CFString::new("ExceptionsList"), CFArray::from_CFTypes(&list).as_CFType()));
            }
            Settings(CFDictionary::from_CFType_pairs(&pairs))
        }
    }

    struct Finder {
        settings: Settings,
        /// The scripts read, by address, for five minutes.
        scripts: Mutex<HashMap<String, (String, Instant)>>,
    }

    pub fn resolver(test_pac: Option<String>) -> Option<hd_core::http::ProxyResolver> {
        match test_pac {
            // A test copy names its own script, so the computer's real settings never change for a test.
            Some(url) => {
                let settings = CFDictionary::from_CFType_pairs(&[
                    (key(unsafe { kCFNetworkProxiesProxyAutoConfigEnable }), CFNumber::from(1).as_CFType()),
                    (key(unsafe { kCFNetworkProxiesProxyAutoConfigURLString }), CFString::new(&url).as_CFType()),
                ]);
                let fixed = Settings(settings);
                Some(super::following(move || Some(fixed.clone()), finder))
            }
            None if super::environment_names_a_proxy() => None,
            None => Some(super::following(system_settings, finder)),
        }
    }

    /// The system's proxy settings as they are now (the network in use's).
    fn system_settings() -> Option<Settings> {
        let raw = unsafe { CFNetworkCopySystemProxySettings() };
        (!raw.is_null()).then(|| Settings(unsafe { CFDictionary::wrap_under_create_rule(raw) }))
    }

    /// The lookup for these settings: CFNetwork's answer for each address, fixed proxies and their exceptions,
    /// automatic setup scripts and Auto Proxy Discovery alike.
    pub fn finder(settings: &Settings) -> Option<hd_core::http::ProxyResolver> {
        let finder = Arc::new(Finder { settings: settings.clone(), scripts: Mutex::new(HashMap::new()) });
        Some(Arc::new(move |url: &reqwest::Url| finder.proxy_for(url.as_str())))
    }

    impl Finder {
        fn proxy_for(&self, address: &str) -> Answer {
            let address_cf = CFString::new(address);
            let raw_url = unsafe { core_foundation_sys::url::CFURLCreateWithString(std::ptr::null(), address_cf.as_concrete_TypeRef(), std::ptr::null()) };
            if raw_url.is_null() {
                return None;
            }
            let url = unsafe { CFURL::wrap_under_create_rule(raw_url) };
            let list = unsafe { CFNetworkCopyProxiesForURL(url.as_concrete_TypeRef(), self.settings.0.as_concrete_TypeRef()) };
            if list.is_null() {
                return None;
            }
            let list: CFArray<CFDictionary<CFString, CFType>> = unsafe { CFArray::wrap_under_create_rule(list) };
            for proxy in list.iter() {
                if let Some(answer) = self.answer(&proxy, &url, true) {
                    return answer;
                }
            }
            None
        }

        /// One of CFNetwork's answers: Some(None) to go directly, Some(proxy), or None to try the next one.
        fn answer(&self, proxy: &CFDictionary<CFString, CFType>, url: &CFURL, scripts: bool) -> Option<Answer> {
            let text = |k: CFStringRef| proxy.find(key(k)).and_then(|v| v.downcast::<CFString>()).map(|s| s.to_string());
            let kind = text(unsafe { kCFProxyTypeKey })?;
            let is = |k: CFStringRef| kind == key(k).to_string();
            let host = text(unsafe { kCFProxyHostNameKey });
            let port = proxy.find(key(unsafe { kCFProxyPortNumberKey })).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64());
            if is(unsafe { kCFProxyTypeNone }) {
                Some(None)
            } else if is(unsafe { kCFProxyTypeHTTP }) || is(unsafe { kCFProxyTypeHTTPS }) {
                Some(Some(format!("http://{}:{}", host?, port.unwrap_or(8080))))
            } else if is(unsafe { kCFProxyTypeSOCKS }) {
                Some(Some(format!("socks5://{}:{}", host?, port.unwrap_or(1080))))
            } else if scripts && is(unsafe { kCFProxyTypeAutoConfigurationURL }) {
                let script_url = proxy.find(key(unsafe { kCFProxyAutoConfigurationURLKey })).and_then(|v| v.downcast::<CFURL>())?;
                let script = self.script(&script_url.get_string().to_string())?;
                self.run(&script, url)
            } else if scripts && is(unsafe { kCFProxyTypeAutoConfigurationJavaScript }) {
                let script = text(unsafe { kCFProxyAutoConfigurationJavaScriptKey })?;
                self.run(&script, url)
            } else {
                None
            }
        }

        fn run(&self, script: &str, url: &CFURL) -> Option<Answer> {
            let script = CFString::new(script);
            let mut error = std::ptr::null();
            let list = unsafe { CFNetworkCopyProxiesForAutoConfigurationScript(script.as_concrete_TypeRef(), url.as_concrete_TypeRef(), &mut error) };
            if list.is_null() {
                if !error.is_null() {
                    unsafe { core_foundation::base::CFRelease(error) };
                }
                return None;
            }
            let list: CFArray<CFDictionary<CFString, CFType>> = unsafe { CFArray::wrap_under_create_rule(list) };
            list.iter().find_map(|p| self.answer(&p, url, false))
        }

        /// The script's text, read again after five minutes; None when it can't be read (the address goes directly).
        fn script(&self, url: &str) -> Option<String> {
            if let Some((text, at)) = self.scripts.lock().unwrap().get(url)
                && at.elapsed() < Duration::from_secs(300)
            {
                return Some(text.clone());
            }
            let text = super::fetch_script(url)?;
            self.scripts.lock().unwrap().insert(url.to_string(), (text.clone(), Instant::now()));
            Some(text)
        }
    }
}

#[cfg(windows)]
mod native {
    use super::{bypassed, pick};
    use std::sync::{Arc, Mutex};
    use windows::Win32::Foundation::{GlobalFree, HGLOBAL};
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{PCWSTR, PWSTR, w};

    /// A PWSTR WinHTTP allocated: its text, and the memory given back.
    fn take(p: PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let text = unsafe { p.to_string() }.ok();
        unsafe {
            let _ = GlobalFree(Some(HGLOBAL(p.0 as *mut _)));
        }
        text.filter(|t| !t.trim().is_empty())
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Session(*mut core::ffi::c_void);
    unsafe impl Send for Session {}

    /// The current user's settings, as Internet Options keeps them for the network in use.
    #[derive(Clone, PartialEq)]
    pub struct Settings {
        pub auto_detect: bool,
        pub script: Option<String>,
        pub fixed: Option<String>,
        pub bypass: Option<String>,
    }

    pub fn resolver(test_pac: Option<String>) -> Option<hd_core::http::ProxyResolver> {
        match test_pac {
            // A test copy names its own script, so the computer's real settings never change for a test.
            Some(url) => {
                let fixed = Settings { auto_detect: false, script: Some(url), fixed: None, bypass: None };
                Some(super::following(move || Some(fixed.clone()), finder))
            }
            None if super::environment_names_a_proxy() => None,
            None => Some(super::following(system_settings, finder)),
        }
    }

    fn system_settings() -> Option<Settings> {
        let mut ie = WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default();
        unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut ie) }.ok()?;
        Some(Settings { auto_detect: ie.fAutoDetect.as_bool(), script: take(ie.lpszAutoConfigUrl), fixed: take(ie.lpszProxy), bypass: take(ie.lpszProxyBypass) })
    }

    /// The fixed proxy for an address, unless its bypass list leaves the address out.
    fn fixed_for(settings: &Settings, url: &reqwest::Url) -> super::Answer {
        let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
        settings.fixed.as_deref().filter(|_| !settings.bypass.as_deref().is_some_and(|b| bypassed(&host, b))).and_then(|f| pick(f, url.scheme()))
    }

    /// The lookup for these settings: the fixed proxy, or WinHTTP's answer when automatic setup is on.
    pub fn finder(settings: &Settings) -> Option<hd_core::http::ProxyResolver> {
        let settings = settings.clone();
        if !settings.auto_detect && settings.script.is_none() {
            return Some(Arc::new(move |url: &reqwest::Url| fixed_for(&settings, url)));
        }
        let session = unsafe { WinHttpOpen(w!("HerbsDownloadManager"), WINHTTP_ACCESS_TYPE_NO_PROXY, PCWSTR::null(), PCWSTR::null(), 0) };
        let session = (!session.is_null()).then(|| Mutex::new(Session(session)));
        Some(Arc::new(move |url: &reqwest::Url| {
            if let Some(session) = &session {
                let address = wide(url.as_str());
                let script_w = settings.script.as_deref().map(wide);
                let mut options = WINHTTP_AUTOPROXY_OPTIONS {
                    dwFlags: if script_w.is_some() { WINHTTP_AUTOPROXY_CONFIG_URL } else { WINHTTP_AUTOPROXY_AUTO_DETECT },
                    dwAutoDetectFlags: if script_w.is_some() { 0 } else { WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A },
                    lpszAutoConfigUrl: script_w.as_ref().map_or(PCWSTR::null(), |s| PCWSTR(s.as_ptr())),
                    fAutoLogonIfChallenged: true.into(),
                    ..Default::default()
                };
                let mut info = WINHTTP_PROXY_INFO::default();
                let found = {
                    let s = session.lock().unwrap();
                    unsafe { WinHttpGetProxyForUrl(s.0, PCWSTR(address.as_ptr()), &mut options, &mut info) }.is_ok()
                };
                if found {
                    let list = take(info.lpszProxy);
                    let _ = take(info.lpszProxyBypass);
                    // The script said DIRECT, or named proxies.
                    return if info.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY { list.and_then(|l| pick(&l, url.scheme())) } else { None };
                }
            }
            // As Windows does when the script can't be read or run: the fixed proxy, if there is one.
            fixed_for(&settings, url)
        }))
    }

    /// A WinHTTP session, closed with the lookup it served (the settings changed).
    impl Drop for Session {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod native {
    use super::first_usable;
    use std::sync::{Arc, Mutex};

    /// The desktop portal's ProxyResolver (GIO's answer, GNOME's settings included), over the session bus.
    pub fn lookup(connection: &zbus::blocking::Connection, address: &str) -> Option<Vec<String>> {
        let reply = connection
            .call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", Some("org.freedesktop.portal.ProxyResolver"), "Lookup", &(address,))
            .ok()?;
        reply.body().deserialize::<Vec<String>>().ok()
    }

    pub fn resolver(test_pac: Option<String>) -> Option<hd_core::http::ProxyResolver> {
        if test_pac.is_some() {
            eprintln!("--pac is for the Mac and Windows: Linux asks the desktop, whose settings name the script");
        }
        let connection = Mutex::new(zbus::blocking::Connection::session().ok()?);
        Some(Arc::new(move |url: &reqwest::Url| {
            // The client's runtime calls this from inside itself: the blocking bus call runs on a thread of its own.
            let answers = std::thread::scope(|s| s.spawn(|| lookup(&connection.lock().unwrap(), url.as_str())).join().ok().flatten())?;
            first_usable(&answers)
        }))
    }
}
