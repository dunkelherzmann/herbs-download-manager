//! The HTTP client and what the engine reads from response headers.

use std::time::Duration;

use reqwest::header::{CONTENT_DISPOSITION, CONTENT_RANGE, ETAG, HeaderMap, LAST_MODIFIED};

/// One client for every download: HTTP/1.1 only, so each connection is its own TCP connection (HTTP/2 would fold
/// them into one), TLS with the system's certificates, and proxies from the system settings.
pub fn client() -> reqwest::Client {
    builder().build().expect("the HTTP client's settings are fixed and valid")
}

/// A download's own proxy (Part II §9.2, the Options tab): the system's (the default), none, or an address of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadProxy {
    #[default]
    System,
    None,
    /// "socks5://127.0.0.1:1080", "http://user:password@proxy.example:8080": checked by `proxy_address`.
    /// Written without its sign-in: a password is kept only until the app quits, as a site's is (§9.1).
    Custom(#[serde(serialize_with = "without_sign_in")] String),
}

impl DownloadProxy {
    pub fn is_system(&self) -> bool {
        *self == DownloadProxy::System
    }

    /// The status while a download reconnects through it: "Reconnecting through 127.0.0.1:1080…".
    pub fn reconnecting_text(&self) -> String {
        match self {
            // On a phone the system's proxy is the phone's (Part III §9.2).
            DownloadProxy::System if cfg!(target_os = "android") => crate::language::text("connections.reconnectPhone"),
            DownloadProxy::System => crate::language::text("connections.reconnectSystem"),
            DownloadProxy::None => crate::language::text("connections.reconnectDirect"),
            DownloadProxy::Custom(address) => crate::language::text_with("connections.reconnectThrough", &[("address", &proxy_host_port(address))]),
        }
    }
}

/// A typed proxy address, tidied, when it is one: `socks5://`, `socks5h://` or `http://`, then host:port, optionally
/// with `user:password@` before the host. Only its form is checked; nothing is tried.
pub fn proxy_address(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if !["socks5", "socks5h", "http"].contains(&scheme.as_str()) {
        return None;
    }
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.contains(['/', '?', '#', ' ']) {
        return None;
    }
    // The port must be written: a proxy has no usual one.
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = host_port.rsplit_once(':')?;
    if host.is_empty() || port.parse::<u16>().ok().filter(|&p| p > 0).is_none() {
        return None;
    }
    let url = reqwest::Url::parse(&format!("{scheme}://{authority}")).ok()?;
    url.host_str().filter(|h| !h.is_empty())?;
    Some(format!("{scheme}://{authority}"))
}

/// "socks5://127.0.0.1:1080" from "socks5://user:pw@127.0.0.1:1080", for the download list on disk.
fn without_sign_in<S: serde::Serializer>(address: &str, s: S) -> Result<S::Ok, S::Error> {
    let scheme = address.split_once("://").map_or("", |(k, _)| k);
    s.serialize_str(&format!("{scheme}://{}", proxy_host_port(address)))
}

/// "127.0.0.1:1080" from "socks5://user:pw@127.0.0.1:1080": the address without its kind or sign-in.
fn proxy_host_port(address: &str) -> String {
    let rest = address.split_once("://").map_or(address, |(_, r)| r);
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    rest.rsplit_once('@').map_or(rest, |(_, h)| h).to_string()
}

/// The client for a download's own proxy: one per choice, so changing it drops the connections the old one made.
pub fn client_for(proxy: &DownloadProxy) -> reqwest::Client {
    static CLIENTS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<DownloadProxy, reqwest::Client>>> = std::sync::OnceLock::new();
    if proxy.is_system() {
        return client();
    }
    let mut clients = CLIENTS.get_or_init(Default::default).lock().unwrap();
    clients.entry(proxy.clone()).or_insert_with(|| routed(base(), proxy).build().expect("the HTTP client's settings are fixed and valid")).clone()
}

/// `b` sending through `proxy`.
fn routed(b: reqwest::ClientBuilder, proxy: &DownloadProxy) -> reqwest::ClientBuilder {
    match proxy {
        DownloadProxy::System => with_system_proxy(b),
        DownloadProxy::None => b.no_proxy(),
        DownloadProxy::Custom(address) => {
            // Its own name is the system's to look up, as the system's proxy's is.
            if let Some(host) = reqwest::Url::parse(address).ok().as_ref().and_then(|u| u.host_str()) {
                crate::dns::proxy_host(host);
            }
            match reqwest::Proxy::all(address) {
                Ok(p) => b.no_proxy().proxy(p),
                // `proxy_address` let only good ones in; a bad one kept from elsewhere connects through nothing.
                Err(_) => b.no_proxy().proxy(reqwest::Proxy::all("http://0.0.0.0:9").expect("a fixed address")),
            }
        }
    }
}

/// A client and the proxy it sends through, for code that picks other clients for the same download (an address
/// family's, `send_via`).
#[derive(Clone)]
pub struct Route {
    pub client: reqwest::Client,
    pub proxy: DownloadProxy,
}

impl Route {
    pub fn new(client: &reqwest::Client, proxy: &DownloadProxy) -> Route {
        Route { client: client.clone(), proxy: proxy.clone() }
    }
}

impl std::ops::Deref for Route {
    type Target = reqwest::Client;
    fn deref(&self) -> &reqwest::Client {
        &self.client
    }
}

fn builder() -> reqwest::ClientBuilder {
    with_system_proxy(base())
}

fn base() -> reqwest::ClientBuilder {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let b = reqwest::Client::builder()
        .http1_only()
        .user_agent(format!("HerbsDownloadManager/{}", crate::version()))
        .connect_timeout(Duration::from_secs(30))
        // Names by the system, or by the provider Secure DNS names (§9.3).
        .dns_resolver(std::sync::Arc::new(Lookup));
    // Android: the system's trusted certificates, read from its own store. reqwest's usual check (the platform verifier)
    // needs a handle on Android's Java runtime that the core doesn't have, and failed every HTTPS request ("Expect
    // rustls-platform-verifier to be initialized", bugs.md 2026-12-02).
    #[cfg(target_os = "android")]
    let b = b.tls_certs_only(android_roots());
    b
}

fn with_system_proxy(b: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    // The app's own way to find the system's proxy for each address, when it set one (the Linux app asks the
    // desktop, which knows GNOME's settings and automatic setup scripts); otherwise the client reads the system's
    // fixed proxy settings itself (macOS, Windows) and the usual environment variables.
    match proxy_resolver() {
        Some(resolve) => b.proxy(reqwest::Proxy::custom(move |url| {
            let proxy = resolve(url).and_then(|p| reqwest::Url::parse(&p).ok());
            // The proxy's own name is the system's to look up.
            if let Some(host) = proxy.as_ref().and_then(|p| p.host_str()) {
                crate::dns::proxy_host(host);
            }
            proxy
        })),
        None => b,
    }
}

/// The certificates Android trusts: Conscrypt's store, which Android 14 and later update on their own, else the
/// system's folder (one PEM file each).
#[cfg(target_os = "android")]
pub fn android_roots() -> Vec<reqwest::Certificate> {
    // Read once (each stream preview makes a client of its own).
    static ROOTS: std::sync::OnceLock<Vec<reqwest::Certificate>> = std::sync::OnceLock::new();
    ROOTS.get_or_init(read_android_roots).clone()
}

#[cfg(target_os = "android")]
fn read_android_roots() -> Vec<reqwest::Certificate> {
    for dir in ["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"] {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let roots: Vec<_> = entries
            .flatten()
            .filter_map(|e| std::fs::read(e.path()).ok())
            .filter_map(|pem| reqwest::Certificate::from_pem(&pem).ok())
            .collect();
        if !roots.is_empty() {
            return roots;
        }
    }
    Vec::new()
}

/// Finds the proxy for an address: its URL ("http://proxy:8080", "socks5://…"), or None to connect directly.
pub type ProxyResolver = std::sync::Arc<dyn Fn(&reqwest::Url) -> Option<String> + Send + Sync>;

fn resolver_cell() -> &'static std::sync::Mutex<Option<ProxyResolver>> {
    static CELL: std::sync::OnceLock<std::sync::Mutex<Option<ProxyResolver>>> = std::sync::OnceLock::new();
    CELL.get_or_init(Default::default)
}

pub(crate) fn proxy_resolver() -> Option<ProxyResolver> {
    resolver_cell().lock().unwrap().clone()
}

/// Sets how the system's proxy is found for each address (§9): call it before opening the Manager, whose client is
/// made once. "direct://" and empty answers connect directly.
pub fn set_proxy_resolver(resolve: ProxyResolver) {
    let wrapped: ProxyResolver = std::sync::Arc::new(move |url: &reqwest::Url| {
        // A proxy is for the internet: this computer's own servers are always reached directly.
        if url.host_str().is_some_and(|h| h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())) {
            return None;
        }
        resolve(url).filter(|p| !p.is_empty() && !p.starts_with("direct:"))
    });
    *resolver_cell().lock().unwrap() = Some(wrapped);
}

/// An internet address family: IPv4 or IPv6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    fn of(ip: &std::net::IpAddr) -> Family {
        if ip.is_ipv4() || matches!(ip, std::net::IpAddr::V6(v6) if v6.to_ipv4_mapped().is_some()) { Family::V4 } else { Family::V6 }
    }

    fn other(self) -> Family {
        if self == Family::V4 { Family::V6 } else { Family::V4 }
    }
}

/// Looks names up as Secure DNS says (§9.3): by the system, or over HTTPS at the provider chosen.
struct Lookup;

impl reqwest::dns::Resolve for Lookup {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs: Vec<std::net::SocketAddr> = crate::dns::lookup(&host).await?.into_iter().map(|ip| (ip, 0).into()).collect();
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// Resolves names to one family's addresses only, so every connection goes over that family.
struct OneFamily(Family);

impl reqwest::dns::Resolve for OneFamily {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let (family, host) = (self.0, name.as_str().to_string());
        Box::pin(async move {
            let addrs: Vec<std::net::SocketAddr> =
                crate::dns::lookup(&host).await?.into_iter().filter(|ip| Family::of(ip) == family).map(|ip| (ip, 0).into()).collect();
            if addrs.is_empty() {
                let version = if family == Family::V4 { "IPv4" } else { "IPv6" };
                return Err(crate::language::text_with("error.noAddress", &[("host", &host), ("version", version)]).into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// The client that connects over `family` only, through the system's proxy or none.
fn family_client(family: Family, proxy: &DownloadProxy) -> reqwest::Client {
    static CLIENTS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<(Family, DownloadProxy), reqwest::Client>>> = std::sync::OnceLock::new();
    let mut clients = CLIENTS.get_or_init(Default::default).lock().unwrap();
    clients
        .entry((family, proxy.clone()))
        .or_insert_with(|| routed(base(), proxy).dns_resolver(std::sync::Arc::new(OneFamily(family))).build().expect("the HTTP client's settings are fixed and valid"))
        .clone()
}

/// Hosts whose links work over one family only, learned from a refusal over the other.
fn learned() -> &'static std::sync::Mutex<std::collections::HashMap<String, Family>> {
    static LEARNED: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Family>>> = std::sync::OnceLock::new();
    LEARNED.get_or_init(Default::default)
}

/// Forgets the families learned for hosts (for tests).
#[doc(hidden)]
pub fn forget_families() {
    learned().lock().unwrap().clear();
}

/// The family a link is tied to, when it names the viewer's address: a token in its query (a JSON Web Token's `ip`
/// or `ip_cidr`), or an address written in its path or query (`…:185.134.89.245:…`). Sites tie a stream's links to
/// the address of the browser that asked for them; the app must then connect over the same family.
pub fn named_family(url: &reqwest::Url) -> Option<Family> {
    use base64::Engine;
    // A token's claims.
    for (_, value) in url.query_pairs() {
        let mut parts = value.split('.');
        if let (Some(_), Some(payload), Some(_)) = (parts.next(), parts.next(), parts.next())
            && let Ok(bytes) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('='))
            && let Ok(claims) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(ip) = claims.get("ip_cidr").or(claims.get("ip")).and_then(|v| v.as_str())
            && let Ok(ip) = ip.split('/').next().unwrap_or("").parse::<std::net::IpAddr>()
        {
            return Some(Family::of(&ip));
        }
    }
    // An address written out: public ones only (a private or local one isn't the viewer's address on the internet).
    let text = format!("{}?{}", url.path(), url.query().unwrap_or(""));
    let mut found: Option<Family> = None;
    for piece in text.split(|c: char| !(c.is_ascii_hexdigit() || c == '.' || c == ':')) {
        for candidate in std::iter::once(piece).chain(piece.split(':')) {
            let Ok(ip) = candidate.parse::<std::net::IpAddr>() else { continue };
            let public = match ip {
                std::net::IpAddr::V4(v4) => !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.octets()[0] == 0),
                std::net::IpAddr::V6(v6) => !(v6.is_loopback() || v6.is_unspecified()) && (v6.segments()[0] & 0xe000) == 0x2000,
            };
            if !public {
                continue;
            }
            let family = Family::of(&ip);
            if found.is_some_and(|f| f != family) {
                return None; // both families named: no telling
            }
            found = Some(family);
        }
    }
    found
}

/// Whether `host` has an address of `family`.
async fn has_family(host: &str, family: Family) -> bool {
    crate::dns::lookup(host).await.is_ok_and(|a| a.iter().any(|ip| Family::of(ip) == family))
}

/// Sends the request `build` makes for `url`, over the address family the link is tied to when it names one (or the
/// one that worked before for its host). A refusal (403) over one family, from a host that has the other, is asked
/// once more over the other, and the family that works is remembered for the host: a site that ties its links to
/// the browser's IPv6 network refuses the same computer over IPv4, and the other way round.
pub async fn send_matching(client: &reqwest::Client, url: &reqwest::Url, build: impl Fn(&reqwest::Client) -> reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
    send_via(client, &DownloadProxy::System, url, build).await
}

/// `send_matching` for a download with its own proxy, `client` being `client_for(proxy)`. Through a proxy of its
/// own every request goes that way, never around it: the server sees the proxy's address, not this computer's.
pub async fn send_via(client: &reqwest::Client, proxy: &DownloadProxy, url: &reqwest::Url, build: impl Fn(&reqwest::Client) -> reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
    let host = url.host_str().unwrap_or("").trim_matches(['[', ']']).to_string();
    // A link to an address (not a name) connects there whatever is chosen.
    if host.parse::<std::net::IpAddr>().is_ok() || host.is_empty() || matches!(proxy, DownloadProxy::Custom(_)) {
        return build(client).send().await;
    }
    // What the link itself says wins over what its host taught before.
    let want = named_family(url).or_else(|| learned().lock().unwrap().get(&host).copied());
    let chosen = match want {
        Some(f) if has_family(&host, f).await => Some(f),
        _ => None,
    };
    let response = build(&chosen.map(|f| family_client(f, proxy)).unwrap_or_else(|| client.clone())).send().await?;
    if response.status() != reqwest::StatusCode::FORBIDDEN {
        return Ok(response);
    }
    let Some(used) = response.remote_addr().map(|a| Family::of(&a.ip())) else { return Ok(response) };
    let other = used.other();
    if !has_family(&host, other).await {
        return Ok(response);
    }
    match build(&family_client(other, proxy)).send().await {
        Ok(again) if again.status().is_success() => {
            learned().lock().unwrap().insert(host, other);
            Ok(again)
        }
        _ => Ok(response),
    }
}

/// The total size in `Content-Range: bytes a-b/total`, when the server knows it.
pub fn content_range_total(headers: &HeaderMap) -> Option<u64> {
    let v = headers.get(CONTENT_RANGE)?.to_str().ok()?;
    v.rsplit_once('/')?.1.trim().parse().ok()
}

/// The first byte in `Content-Range: bytes a-b/total`.
pub fn content_range_start(headers: &HeaderMap) -> Option<u64> {
    let v = headers.get(CONTENT_RANGE)?.to_str().ok()?;
    v.trim().strip_prefix("bytes ")?.split('-').next()?.trim().parse().ok()
}

/// What identifies this version of the file: the ETag (unless weak), else Last-Modified. Sent back in `If-Range`.
/// An answer that is a web page (`text/html`, XHTML) rather than a file.
pub fn is_page(headers: &HeaderMap) -> bool {
    headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|t| { let t = t.to_ascii_lowercase(); t.starts_with("text/html") || t.starts_with("application/xhtml") })
}

pub fn validator(headers: &HeaderMap) -> Option<String> {
    if let Some(e) = headers.get(ETAG).and_then(|v| v.to_str().ok())
        && !e.starts_with("W/") {
            return Some(e.to_string());
        }
    headers.get(LAST_MODIFIED).and_then(|v| v.to_str().ok()).map(str::to_string)
}

/// The file's date on the server (`Last-Modified`, in the usual "Sun, 06 Nov 1994 08:49:37 GMT" form), as seconds
/// since 1970.
pub fn last_modified(headers: &HeaderMap) -> Option<u64> {
    parse_http_date(headers.get(LAST_MODIFIED)?.to_str().ok()?)
}

pub fn parse_http_date(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let [_, day, month, year, time, "GMT"] = parts.as_slice() else { return None };
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| m == month)? as i64 + 1;
    let (day, year): (i64, i64) = (day.parse().ok()?, year.parse().ok()?);
    let hms: Vec<i64> = time.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [h, m, s] = hms.as_slice() else { return None };
    // Days since 1970 for a date in the proleptic Gregorian calendar (Howard Hinnant's days_from_civil).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + m * 60 + s).ok()
}

/// The file name from `Content-Disposition`, else the last part of the URL's path, else "download"; given the
/// extension of its `Content-Type` when it has none or names a server script or page (`get?id=5` sent as a ZIP saves
/// as `get.zip`, `download.php` sent as a PDF as `download.pdf`).
pub fn file_name(headers: &HeaderMap, url: &reqwest::Url) -> String {
    let from_header = headers
        .get(CONTENT_DISPOSITION)
        .map(|v| header_text(v.as_bytes()))
        .and_then(|v| disposition_name(&v));
    let from_url = || {
        url.path_segments()
            .and_then(|mut s| s.next_back().map(str::to_string))
            .map(|s| percent_decode(&s))
            .filter(|s| !s.is_empty())
    };
    // A name the server chose keeps its extension; one taken from the address may name the script that sent it.
    let chosen = from_header.is_some();
    let name = from_header.or_else(from_url).unwrap_or_default();
    let clean = sanitize(&name);
    let clean = if clean.is_empty() { "download".to_string() } else { clean };
    let typed = headers.get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).and_then(type_extension);
    match typed {
        Some(ext) => with_type_extension(clean, ext, !chosen),
        None => clean,
    }
}

/// The extension a `Content-Type` stands for; None for one that says nothing about the file (octet-stream) or isn't
/// known.
pub(crate) fn type_extension(content_type: &str) -> Option<&'static str> {
    let mime = content_type.split(';').next()?.trim().to_ascii_lowercase();
    Some(match mime.as_str() {
        "application/zip" | "application/x-zip-compressed" => "zip",
        "application/pdf" => "pdf",
        "application/x-7z-compressed" => "7z",
        "application/vnd.rar" | "application/x-rar-compressed" => "rar",
        "application/gzip" | "application/x-gzip" => "gz",
        "application/x-tar" => "tar",
        "application/x-bzip2" => "bz2",
        "application/x-xz" => "xz",
        "application/zstd" => "zst",
        "application/x-msdownload" | "application/vnd.microsoft.portable-executable" => "exe",
        "application/x-msi" | "application/x-ms-installer" => "msi",
        "application/x-apple-diskimage" => "dmg",
        "application/vnd.android.package-archive" => "apk",
        "application/x-debian-package" | "application/vnd.debian.binary-package" => "deb",
        "application/x-rpm" => "rpm",
        "application/x-iso9660-image" => "iso",
        "application/epub+zip" => "epub",
        "application/json" => "json",
        "application/xml" | "text/xml" => "xml",
        "application/msword" => "doc",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.ms-excel" => "xls",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/vnd.ms-powerpoint" => "ppt",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        "application/vnd.oasis.opendocument.text" => "odt",
        "application/vnd.oasis.opendocument.spreadsheet" => "ods",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "image/avif" => "avif",
        "audio/mpeg" => "mp3",
        "audio/mp4" | "audio/x-m4a" => "m4a",
        "audio/ogg" => "ogg",
        "audio/flac" => "flac",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/opus" => "opus",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/x-matroska" => "mkv",
        "video/quicktime" => "mov",
        "video/x-msvideo" => "avi",
        "text/plain" => "txt",
        "text/csv" => "csv",
        "text/html" => "html",
        _ => return None,
    })
}

/// Extensions of server scripts and pages: a download named so (`download.php`) takes its type's instead.
const SCRIPT_EXTENSIONS: [&str; 9] = ["php", "asp", "aspx", "jsp", "cgi", "pl", "html", "htm", "do"];

/// `name` with `ext`: added when the name has no extension, put in place of a script's or page's one when
/// `replace_script` (a name from the address), else left.
fn with_type_extension(name: String, ext: &str, replace_script: bool) -> String {
    let current = name.rfind('.').filter(|&i| i > 0).map(|i| (&name[..i], &name[i + 1..])).filter(|(_, e)| {
        (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_alphabetic())
    });
    match current {
        None => format!("{name}.{ext}"),
        Some((stem, e)) if replace_script && SCRIPT_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()) && !e.eq_ignore_ascii_case(ext) => {
            format!("{stem}.{ext}")
        }
        Some(_) => name,
    }
}

/// The parameters of a header value split at `;` outside quotes, each as (lower-case key, value), a quoted value
/// taken whole with its backslash escapes undone (RFC 6266, `filename="a;b.pdf"`); a backslash before anything but
/// `"` or `\\` is kept, as in an old Windows path (`"C:\\Users\\a.pdf"`).
fn header_params(value: &str) -> Vec<(String, String)> {
    let mut params = Vec::new();
    let mut chars = value.chars().peekable();
    loop {
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' || c == ';' {
                break;
            }
            key.push(c);
            chars.next();
        }
        let mut val = String::new();
        if chars.peek() == Some(&'=') {
            chars.next();
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            if chars.peek() == Some(&'"') {
                chars.next();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' if matches!(chars.peek(), Some('"' | '\\')) => val.extend(chars.next()),
                        c => val.push(c),
                    }
                }
                while chars.peek().is_some_and(|&c| c != ';') {
                    chars.next();
                }
            } else {
                while let Some(&c) = chars.peek() {
                    if c == ';' {
                        break;
                    }
                    val.push(c);
                    chars.next();
                }
                val = val.trim().to_string();
            }
            params.push((key.trim().to_ascii_lowercase(), val));
        }
        if chars.next().is_none() {
            return params;
        }
    }
}

/// A header's bytes as text: UTF-8 when they are, else Latin-1, the charset HTTP/1.1 once gave header text; servers
/// send raw names in both (`filename="Résumé.pdf"`).
fn header_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => latin1(bytes),
    }
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

fn disposition_name(value: &str) -> Option<String> {
    let mut plain = None;
    for (key, val) in header_params(value) {
        match key.as_str() {
            "filename*" => {
                // RFC 5987: charset'language'percent-encoded, decoded in the charset it names; UTF-8 and ISO-8859-1
                // are the two every client must know, and an unknown one is read as UTF-8.
                let mut parts = val.splitn(3, '\'');
                let charset = parts.next()?.trim().to_ascii_lowercase();
                let encoded = parts.nth(1)?;
                let bytes = percent_bytes(encoded);
                return Some(match charset.as_str() {
                    "iso-8859-1" | "latin1" | "us-ascii" => latin1(&bytes),
                    _ => String::from_utf8_lossy(&bytes).into_owned(),
                });
            }
            "filename" => plain = Some(val),
            _ => {}
        }
    }
    plain
}

pub(crate) fn percent_decode(s: &str) -> String {
    String::from_utf8_lossy(&percent_bytes(s)).into_owned()
}

fn percent_bytes(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// Keeps a name safe as one file name on every platform.
fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    cleaned.trim().trim_start_matches('.').trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    fn headers(pairs: &[(reqwest::header::HeaderName, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(k.clone(), HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn a_proxy_address_needs_its_kind_host_and_port() {
        for (typed, kept) in [
            ("socks5://127.0.0.1:1080", "socks5://127.0.0.1:1080"),
            (" SOCKS5H://proxy.example:1080/ ", "socks5h://proxy.example:1080"),
            ("http://user:p%40ss@proxy.example:8080", "http://user:p%40ss@proxy.example:8080"),
            ("http://[::1]:3128", "http://[::1]:3128"),
        ] {
            assert_eq!(proxy_address(typed).as_deref(), Some(kept), "{typed}");
        }
        for bad in ["", "127.0.0.1:1080", "socks5://127.0.0.1", "https://proxy.example:443", "ftp://proxy:21", "http://:8080", "http://proxy:0", "http://proxy:99999", "http://proxy:8080/path", "http://pro xy:8080"] {
            assert_eq!(proxy_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn reconnecting_names_the_proxy_without_its_sign_in() {
        assert_eq!(DownloadProxy::Custom("socks5://me:secret@127.0.0.1:1080".into()).reconnecting_text(), "Reconnecting through 127.0.0.1:1080…");
        assert_eq!(DownloadProxy::None.reconnecting_text(), "Reconnecting without a proxy…");
        // On a phone the system's proxy is the phone's (Part III §9.2).
        let system = if cfg!(target_os = "android") { "connections.reconnectPhone" } else { "connections.reconnectSystem" };
        assert_eq!(DownloadProxy::System.reconnecting_text(), crate::language::text(system));
        assert_eq!(crate::language::text("connections.reconnectSystem"), "Reconnecting through the system's proxy…");
    }

    #[test]
    fn a_download_keeps_only_a_proxy_of_its_own() {
        assert_eq!(serde_json::to_string(&DownloadProxy::Custom("http://p:1".into())).unwrap(), r#"{"custom":"http://p:1"}"#);
        assert_eq!(serde_json::to_string(&DownloadProxy::None).unwrap(), r#""none""#);
        assert_eq!(serde_json::from_str::<DownloadProxy>(r#""system""#).unwrap(), DownloadProxy::System);
    }

    #[test]
    fn reads_content_range() {
        let h = headers(&[(CONTENT_RANGE, "bytes 100-199/5000")]);
        assert_eq!(content_range_total(&h), Some(5000));
        assert_eq!(content_range_start(&h), Some(100));
        assert_eq!(content_range_total(&headers(&[(CONTENT_RANGE, "bytes 0-9/*")])), None);
    }

    #[test]
    fn prefers_strong_etag() {
        assert_eq!(validator(&headers(&[(ETAG, "\"abc\""), (LAST_MODIFIED, "x")])), Some("\"abc\"".into()));
        assert_eq!(parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT"), Some(784_111_777));
        assert_eq!(parse_http_date("Sat, 29 Feb 2020 00:00:00 GMT"), Some(1_582_934_400));
        assert_eq!(parse_http_date("yesterday"), None);
        assert_eq!(validator(&headers(&[(ETAG, "W/\"abc\""), (LAST_MODIFIED, "x")])), Some("x".into()));
    }

    #[test]
    fn names_files() {
        let url = reqwest::Url::parse("https://example.com/files/My%20File.zip?x=1").unwrap();
        assert_eq!(file_name(&HeaderMap::new(), &url), "My File.zip");
        let h = headers(&[(CONTENT_DISPOSITION, "attachment; filename=\"report.pdf\"")]);
        assert_eq!(file_name(&h, &url), "report.pdf");
        let h = headers(&[(CONTENT_DISPOSITION, "attachment; filename=\"a.pdf\"; filename*=UTF-8''r%C3%A9sum%C3%A9.pdf")]);
        assert_eq!(file_name(&h, &url), "résumé.pdf");
        let h = headers(&[(CONTENT_DISPOSITION, "attachment; filename=\"../../etc/passwd\"")]);
        assert_eq!(file_name(&h, &url), "_.._etc_passwd");
        let root = reqwest::Url::parse("https://example.com/").unwrap();
        assert_eq!(file_name(&HeaderMap::new(), &root), "download");
    }

    /// Android: the client trusts the system's certificates (bugs.md 2026-12-02: every HTTPS request failed).
    #[cfg(target_os = "android")]
    #[test]
    fn android_trusts_the_systems_certificates() {
        assert!(super::android_roots().len() > 100, "Android's certificate store wasn't read");
    }
}
