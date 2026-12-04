//! §9.2, the system's proxy: each system's answers turned into the proxy the core uses, and (Mac and Windows) a test
//! copy's own automatic setup script run by the system for a made-up address.

use hdm_app::proxy::{bypassed, first_usable, pick, test_pac};

#[test]
fn windows_proxy_lists_give_the_proxy_for_the_scheme() {
    assert_eq!(pick("proxy:8080", "https").as_deref(), Some("http://proxy:8080"));
    assert_eq!(pick("http=a:1;https=b:2", "https").as_deref(), Some("http://b:2"));
    assert_eq!(pick("http=a:1;https=b:2", "ftp").as_deref(), Some("http://a:1"));
    assert_eq!(pick("socks=s:1080", "http").as_deref(), Some("socks5://s:1080"));
    assert_eq!(pick("", "http"), None);
    assert!(bypassed("intranet", "<local>"));
    assert!(!bypassed("example.com", "<local>"));
    assert!(bypassed("a.example.com", "*.example.com;other"));
    assert!(!bypassed("example.org", "*.example.com"));
}

#[test]
fn the_desktops_answers_give_the_first_usable_proxy() {
    assert_eq!(first_usable(&["direct://".into()]), None);
    assert_eq!(first_usable(&["http://p:3128".into(), "direct://".into()]).as_deref(), Some("http://p:3128"));
    assert_eq!(first_usable(&["socks://s:1080".into()]).as_deref(), Some("socks5://s:1080"));
    assert_eq!(first_usable(&["ftp://x:1".into(), "direct://".into()]), None);
    assert_eq!(first_usable(&[]), None);
}

#[test]
fn only_a_test_copy_names_its_own_script() {
    let args: Vec<String> = ["app", "--pac", "http://127.0.0.1:1/p.pac"].iter().map(|s| s.to_string()).collect();
    assert_eq!(test_pac(&args, true).as_deref(), Some("http://127.0.0.1:1/p.pac"));
    assert_eq!(test_pac(&args, false), None);
}

/// Serves one automatic setup script over HTTP, as many times as asked; returns its address.
#[cfg(any(target_os = "macos", windows))]
fn serve_script(script: String) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let reply = format!("HTTP/1.0 200 OK\r\nContent-Type: application/x-ns-proxy-autoconfig\r\nContent-Length: {}\r\n\r\n{script}", script.len());
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    format!("http://127.0.0.1:{port}/proxy.pac")
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_test_copys_script_sends_a_made_up_address_through_its_proxy() {
    let script = "function FindProxyForURL(url, host) { if (host == \"made-up.example\") return \"PROXY 10.9.8.7:3128\"; return \"DIRECT\"; }";
    let pac = serve_script(script.into());
    let resolve = hdm_app::proxy::resolver(Some(pac)).expect("a script makes a resolver");
    let made_up = reqwest::Url::parse("http://made-up.example/file.zip").unwrap();
    assert_eq!(resolve(&made_up).as_deref(), Some("http://10.9.8.7:3128"));
    let other = reqwest::Url::parse("http://other.example/file.zip").unwrap();
    assert_eq!(resolve(&other), None, "DIRECT goes directly");
}

/// Linux asks the desktop's portal: with no proxy set in this session, an address goes directly. (His settings are
/// never changed for a test.)
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn linux_asks_the_desktops_portal() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("no session bus here: the portal can't be asked");
        return;
    }
    let resolve = hdm_app::proxy::resolver(None).expect("the session bus is there");
    let url = reqwest::Url::parse("http://example.com/").unwrap();
    assert_eq!(resolve(&url), None);
}
