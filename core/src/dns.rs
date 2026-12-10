//! Secure DNS (SPECIFICATION.md §9.3, S24): names looked up over HTTPS at one provider (DNS over HTTPS, RFC 8484)
//! instead of by the system. Strict: when the provider can't answer, the lookup fails and says so; it never falls back
//! to the system's DNS without being asked. This computer's own names (localhost, `.local`, a name without a dot) and
//! the proxy's own name stay with the system. Through a proxy the proxy looks names up, so this covers direct
//! connections only.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::language::text_with;

/// S24: who looks names up. Kept in `settings.json` under `dns` as `off`, `cloudflare`, `google`, `quad9`, or the
/// custom address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SecureDns {
    /// The system, as other apps do.
    #[default]
    Off,
    Cloudflare,
    Google,
    Quad9,
    /// An `https://` address of a provider's DoH service.
    Custom(String),
}

impl SecureDns {
    /// Where the provider answers. The built-in ones by address, so reaching them needs no lookup of its own.
    pub fn endpoint(&self) -> Option<&str> {
        match self {
            SecureDns::Off => None,
            SecureDns::Cloudflare => Some("https://1.1.1.1/dns-query"),
            SecureDns::Google => Some("https://8.8.8.8/dns-query"),
            SecureDns::Quad9 => Some("https://9.9.9.9/dns-query"),
            SecureDns::Custom(address) => Some(address),
        }
    }

    /// The provider's name in messages: "Cloudflare", or a custom address's host.
    pub fn name(&self) -> String {
        match self {
            SecureDns::Off => String::new(),
            SecureDns::Cloudflare => "Cloudflare".into(),
            SecureDns::Google => "Google".into(),
            SecureDns::Quad9 => "Quad9".into(),
            SecureDns::Custom(address) => host_of(address),
        }
    }

    /// How it is kept: `off`, `cloudflare`, `google`, `quad9`, or the custom address.
    pub fn key(&self) -> &str {
        match self {
            SecureDns::Off => "off",
            SecureDns::Cloudflare => "cloudflare",
            SecureDns::Google => "google",
            SecureDns::Quad9 => "quad9",
            SecureDns::Custom(address) => address,
        }
    }

    /// The setting a kept word names; anything unusable is Off.
    pub fn from_key(key: &str) -> SecureDns {
        match key {
            "cloudflare" => SecureDns::Cloudflare,
            "google" => SecureDns::Google,
            "quad9" => SecureDns::Quad9,
            k if usable(k).is_ok() => SecureDns::Custom(k.to_string()),
            _ => SecureDns::Off,
        }
    }
}

impl Serialize for SecureDns {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.key())
    }
}

impl<'de> Deserialize<'de> for SecureDns {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(SecureDns::from_key(&String::deserialize(d)?))
    }
}

fn host_of(address: &str) -> String {
    reqwest::Url::parse(address).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| address.to_string())
}

/// Whether a custom address can be used: `https://` with a host (`http://` only to this computer, for tests).
fn usable(address: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(address.trim()).map_err(|_| text_with("dns.notHttps", &[]))?;
    let local = url.host_str().is_some_and(|h| h == "localhost" || h.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()));
    match url.scheme() {
        "https" if url.host_str().is_some() => Ok(url),
        "http" if local => Ok(url),
        _ => Err(text_with("dns.notHttps", &[])),
    }
}

fn current_cell() -> &'static RwLock<SecureDns> {
    static CELL: OnceLock<RwLock<SecureDns>> = OnceLock::new();
    CELL.get_or_init(Default::default)
}

/// Answers kept until their time to live runs out: (provider, name) → (addresses, until).
type Cache = Mutex<HashMap<(String, String), (Vec<IpAddr>, Instant)>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Proxies' own names, which the system looks up (a company's proxy is often a name only its DNS knows).
fn proxy_hosts() -> &'static Mutex<HashSet<String>> {
    static HOSTS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    HOSTS.get_or_init(Default::default)
}

/// Uses `dns` from the next lookup on (the Manager calls it as it opens and whenever the settings change).
pub fn set(dns: SecureDns) {
    let mut current = current_cell().write().unwrap();
    if *current != dns {
        *current = dns;
        cache().lock().unwrap().clear();
    }
}

/// The provider in use.
pub fn current() -> SecureDns {
    current_cell().read().unwrap().clone()
}

/// Notes a proxy's name, so it is looked up by the system.
pub(crate) fn proxy_host(host: &str) {
    if host.parse::<IpAddr>().is_err() {
        let mut hosts = proxy_hosts().lock().unwrap();
        if !hosts.contains(host) {
            hosts.insert(host.to_ascii_lowercase());
        }
    }
}

/// Names only this computer or its network know: never sent to a provider.
fn stays_local(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    !host.contains('.')
        || ["localhost", "local", "home.arpa", "internal", "lan"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
        || proxy_hosts().lock().unwrap().contains(&host)
        || proxy_names(PROXY_VARS.iter().filter_map(|v| std::env::var(v).ok())).contains(&host)
}

/// The variables a proxy may be named in (reqwest's client uses them as they are, with no resolver of ours).
const PROXY_VARS: [&str; 6] = ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"];

/// The proxies' names in these variables' values (a bare `host:port` counts as http), addresses typed as numbers left out.
fn proxy_names(values: impl Iterator<Item = String>) -> HashSet<String> {
    values
        .filter_map(|v| {
            let v = v.trim();
            let url = if v.contains("://") { reqwest::Url::parse(v) } else { reqwest::Url::parse(&format!("http://{v}")) };
            url.ok()?.host_str().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase())
        })
        .filter(|h| !h.is_empty() && h.parse::<IpAddr>().is_err())
        .collect()
}

/// The addresses of `host`, by the system or the provider chosen in S24.
pub async fn lookup(host: &str) -> std::io::Result<Vec<IpAddr>> {
    let dns = current();
    if let Some(endpoint) = dns.endpoint().filter(|_| !stays_local(host)) {
        return over_https(endpoint, host).await.ok_or_else(|| std::io::Error::other(text_with("dns.failed", &[("provider", &dns.name()), ("host", host)])));
    }
    Ok(tokio::net::lookup_host((host, 0)).await?.map(|a| a.ip()).collect())
}

/// Checks a custom address with one lookup, as Custom… is set: the setting to keep, or why it can't be used.
pub async fn check(address: &str) -> Result<SecureDns, String> {
    let url = usable(address)?;
    let host = url.host_str().unwrap_or_default().to_string();
    // A client of its own: one pooled in the shared client would die with check_now's runtime.
    match ask(&new_provider_client(), url.as_str(), "example.com", A).await {
        Some(_) => Ok(SecureDns::Custom(url.to_string())),
        None => Err(text_with("dns.unreachable", &[("host", &host)])),
    }
}

/// `check` for a caller without a runtime of its own (the apps' windows, from a thread of theirs). Blocks.
pub fn check_now(address: &str) -> Result<SecureDns, String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(check(address))
}

const A: u16 = 1;
const AAAA: u16 = 28;

/// Both families' addresses from the provider (IPv6 first, as systems list them), or None when it gave none.
async fn over_https(endpoint: &str, host: &str) -> Option<Vec<IpAddr>> {
    let key = (endpoint.to_string(), host.to_ascii_lowercase());
    if let Some((addrs, until)) = cache().lock().unwrap().get(&key)
        && *until > Instant::now()
    {
        return Some(addrs.clone());
    }
    let client = provider_client();
    let (v6, v4) = tokio::join!(ask(client, endpoint, host, AAAA), ask(client, endpoint, host, A));
    // A half answer (one family's question failed) is used but not kept, or the cache would hide the failure.
    let whole = v6.is_some() && v4.is_some();
    let mut addrs = Vec::new();
    let mut ttl = u32::MAX;
    for (found, t) in [v6, v4].into_iter().flatten() {
        addrs.extend(found);
        ttl = ttl.min(t);
    }
    if addrs.is_empty() {
        return None;
    }
    if whole {
        let until = Instant::now() + Duration::from_secs(ttl.clamp(10, 300) as u64);
        cache().lock().unwrap().insert(key, (addrs.clone(), until));
    }
    Some(addrs)
}

/// The client for the providers: direct (a proxy looks names up itself), and the system's DNS for a custom
/// provider's own name.
fn provider_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(new_provider_client)
}

fn new_provider_client() -> reqwest::Client {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let b = reqwest::Client::builder()
        .no_proxy()
        .user_agent(format!("HerbsDownloadManager/{}", crate::version()))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15));
    #[cfg(target_os = "android")]
    let b = b.tls_certs_only(crate::http::android_roots());
    b.build().expect("the DNS client's settings are fixed and valid")
}

/// One question to the provider: the addresses of `qtype` and their time to live, or None when it couldn't answer.
async fn ask(client: &reqwest::Client, endpoint: &str, host: &str, qtype: u16) -> Option<(Vec<IpAddr>, u32)> {
    use base64::Engine;
    let query = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(query(host, qtype)?);
    let separator = if endpoint.contains('?') { '&' } else { '?' };
    let response = client
        .get(format!("{endpoint}{separator}dns={query}"))
        .header(reqwest::header::ACCEPT, "application/dns-message")
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    answers(&response.bytes().await.ok()?, qtype)
}

/// A DNS query for `host`'s records of `qtype` (id 0, recursion desired), or None for a name DNS can't carry.
fn query(host: &str, qtype: u16) -> Option<Vec<u8>> {
    let host = host.trim_end_matches('.');
    if host.is_empty() || host.len() > 253 {
        return None;
    }
    let mut msg = vec![0, 0, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        msg.push(label.len() as u8);
        msg.extend_from_slice(label.as_bytes());
    }
    msg.push(0);
    msg.extend_from_slice(&qtype.to_be_bytes());
    msg.extend_from_slice(&[0, 1]);
    Some(msg)
}

/// The addresses of `qtype` in a DNS response, with the shortest time to live among them; none for a name that
/// doesn't exist. None when the message is damaged or reports a failure.
fn answers(msg: &[u8], qtype: u16) -> Option<(Vec<IpAddr>, u32)> {
    let u16_at = |p: usize| Some(u16::from_be_bytes([*msg.get(p)?, *msg.get(p + 1)?]));
    let flags = u16_at(2)?;
    if flags & 0x8000 == 0 {
        return None; // not a response
    }
    match flags & 0x000f {
        0 => {}
        3 => return Some((Vec::new(), 60)), // no such name
        _ => return None,
    }
    let (questions, records) = (u16_at(4)?, u16_at(6)?);
    let mut pos = 12;
    for _ in 0..questions {
        pos = skip_name(msg, pos)? + 4;
    }
    let mut found = Vec::new();
    let mut ttl = u32::MAX;
    for _ in 0..records {
        pos = skip_name(msg, pos)?;
        let (kind, class) = (u16_at(pos)?, u16_at(pos + 2)?);
        let life = u32::from_be_bytes(msg.get(pos + 4..pos + 8)?.try_into().ok()?);
        let len = u16_at(pos + 8)? as usize;
        let data = msg.get(pos + 10..pos + 10 + len)?;
        pos += 10 + len;
        if kind != qtype || class != 1 {
            continue; // the CNAMEs on the way
        }
        let ip = match data.len() {
            4 if kind == A => IpAddr::from(<[u8; 4]>::try_from(data).ok()?),
            16 if kind == AAAA => IpAddr::from(<[u8; 16]>::try_from(data).ok()?),
            _ => return None,
        };
        found.push(ip);
        ttl = ttl.min(life);
    }
    Some((found, if ttl == u32::MAX { 60 } else { ttl }))
}

/// Where the name at `pos` ends: its labels, then a zero or a pointer.
fn skip_name(msg: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        let len = *msg.get(pos)? as usize;
        match len & 0xc0 {
            0 if len == 0 => return Some(pos + 1),
            0 => pos += 1 + len,
            0xc0 => return msg.get(pos + 1).map(|_| pos + 2),
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_is_kept_as_its_word_or_the_custom_address() {
        for (dns, json) in [
            (SecureDns::Off, "\"off\""),
            (SecureDns::Cloudflare, "\"cloudflare\""),
            (SecureDns::Google, "\"google\""),
            (SecureDns::Quad9, "\"quad9\""),
            (SecureDns::Custom("https://dns.example.com/dns-query".into()), "\"https://dns.example.com/dns-query\""),
        ] {
            assert_eq!(serde_json::to_string(&dns).unwrap(), json);
            assert_eq!(serde_json::from_str::<SecureDns>(json).unwrap(), dns);
        }
        // Anything else read back is Off, never a provider nobody chose.
        for bad in ["\"ftp://dns.example.com\"", "\"nonsense\"", "\"http://dns.example.com/q\""] {
            assert_eq!(serde_json::from_str::<SecureDns>(bad).unwrap(), SecureDns::Off, "{bad}");
        }
    }

    #[test]
    fn providers_are_named_and_reached_by_address() {
        assert_eq!(SecureDns::Cloudflare.endpoint(), Some("https://1.1.1.1/dns-query"));
        assert_eq!(SecureDns::Google.endpoint(), Some("https://8.8.8.8/dns-query"));
        assert_eq!(SecureDns::Quad9.endpoint(), Some("https://9.9.9.9/dns-query"));
        assert_eq!(SecureDns::Off.endpoint(), None);
        assert_eq!(SecureDns::Quad9.name(), "Quad9");
        assert_eq!(SecureDns::Custom("https://dns.example.com/dns-query".into()).name(), "dns.example.com");
    }

    #[test]
    fn this_computers_own_names_stay_local() {
        for host in ["localhost", "nas", "printer.local", "router.home.arpa", "box.lan", "a.b.internal", "LocalHost."] {
            assert!(stays_local(host), "{host}");
        }
        for host in ["example.com", "files.example.test", "localhost.example.com"] {
            assert!(!stays_local(host), "{host}");
        }
        proxy_host("proxy.corp.example");
        assert!(stays_local("proxy.corp.example"));
    }

    #[test]
    fn a_proxy_named_in_the_environment_is_looked_up_by_the_system() {
        let values = ["http://Proxy.Corp:3128", "socks5h://user:pw@socks.corp:1080/", "bare.corp:8080", "http://10.0.0.1:3128", "http://[::1]:8080", ""];
        let names = proxy_names(values.iter().map(|v| v.to_string()));
        let mut names: Vec<_> = names.into_iter().collect();
        names.sort();
        assert_eq!(names, ["bare.corp", "proxy.corp", "socks.corp"]);
    }

    #[test]
    fn a_query_is_the_name_in_labels_with_its_type() {
        let q = query("example.com.", AAAA).unwrap();
        assert_eq!(q, [0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 7, b'e', b'x', b'a', b'm', b'p', b'l', b'e', 3, b'c', b'o', b'm', 0, 0, 28, 0, 1]);
        assert!(query("a..b", A).is_none());
        assert!(query(&format!("{}.com", "x".repeat(64)), A).is_none());
        assert!(query("", A).is_none());
    }

    /// A response to `query(host, qtype)` with these records (type, ttl, data), each named by a pointer to the
    /// question.
    fn response(host: &str, qtype: u16, rcode: u8, records: &[(u16, u32, &[u8])]) -> Vec<u8> {
        let mut msg = query(host, qtype).unwrap();
        msg[2] = 0x81;
        msg[3] = 0x80 | rcode;
        msg[7] = records.len() as u8;
        for (kind, ttl, data) in records {
            msg.extend_from_slice(&[0xc0, 12]);
            msg.extend_from_slice(&kind.to_be_bytes());
            msg.extend_from_slice(&[0, 1]);
            msg.extend_from_slice(&ttl.to_be_bytes());
            msg.extend_from_slice(&(data.len() as u16).to_be_bytes());
            msg.extend_from_slice(data);
        }
        msg
    }

    #[test]
    fn answers_are_read_past_cnames_with_the_shortest_life() {
        let cname = [3, b'c', b'd', b'n', 0xc0, 12];
        let msg = response("example.com", A, 0, &[(5, 3600, &cname), (A, 300, &[93, 184, 215, 14]), (A, 120, &[93, 184, 215, 15])]);
        assert_eq!(answers(&msg, A), Some((vec!["93.184.215.14".parse().unwrap(), "93.184.215.15".parse().unwrap()], 120)));
        let v6: [u8; 16] = "2606:2800::1".parse::<std::net::Ipv6Addr>().unwrap().octets();
        let msg = response("example.com", AAAA, 0, &[(AAAA, 60, &v6)]);
        assert_eq!(answers(&msg, AAAA), Some((vec!["2606:2800::1".parse().unwrap()], 60)));
    }

    #[test]
    fn failures_and_damage_are_no_answer_and_a_missing_name_is_none() {
        assert_eq!(answers(&response("nope.example", A, 3, &[]), A), Some((vec![], 60)));
        assert_eq!(answers(&response("example.com", A, 2, &[]), A), None, "SERVFAIL");
        let mut query_only = query("example.com", A).unwrap();
        assert_eq!(answers(&query_only, A), None, "a query isn't a response");
        query_only[2] = 0x81;
        query_only[7] = 1; // one record promised, none there
        assert_eq!(answers(&query_only, A), None);
        let msg = response("example.com", A, 0, &[(A, 60, &[1, 2, 3])]);
        assert_eq!(answers(&msg, A), None, "an A record of 3 bytes");
        assert_eq!(answers(&[0x81], A), None);
        assert_eq!(skip_name(&[0x40, 0], 0), None, "a label type DNS no longer uses");
    }
}
