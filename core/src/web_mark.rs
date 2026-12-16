//! The system's "from the internet" mark on a finished download, as browsers set it (SPECIFICATION.md §10), so the
//! system warns before the file first opens: the quarantine attribute (and Get Info's "Where from") on the Mac,
//! which Gatekeeper reads; the Zone.Identifier stream on Windows, which SmartScreen and Office's Protected View read.
//! Linux has no such mark. A file system that can't hold the mark (FAT, exFAT, some network shares) just goes
//! without it.

use std::path::Path;

/// The name the Mac's Gatekeeper shows as the app that downloaded the file.
pub const AGENT: &str = "Herb's Download Manager";

/// Marks `path` as downloaded from `url`, found on the page `referer`.
pub fn mark(path: &Path, url: &str, referer: Option<&str>) {
    let host = clean(url);
    let referrer = referer.and_then(clean);
    imp::mark(path, host.as_deref(), referrer.as_deref());
}

/// A link as the mark keeps it: without a sign-in (`user:password@`), which browsers leave out too.
fn clean(url: &str) -> Option<String> {
    let mut u = reqwest::Url::parse(url).ok()?;
    let _ = u.set_username("");
    let _ = u.set_password(None);
    Some(u.to_string())
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub fn mark(path: &Path, host: Option<&str>, referrer: Option<&str>) {
        // "0081": a downloaded file not yet opened, as Chrome and Firefox write it; then the time in hex and the app.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        set(path, "com.apple.quarantine", format!("0081;{secs:08x};{};", super::AGENT).as_bytes());
        let froms: Vec<plist::Value> = [host, referrer].into_iter().flatten().map(|s| plist::Value::String(s.to_string())).collect();
        let mut buf = Vec::new();
        if !froms.is_empty() && plist::Value::Array(froms).to_writer_binary(&mut buf).is_ok() {
            set(path, "com.apple.metadata:kMDItemWhereFroms", &buf);
        }
    }

    fn set(path: &Path, name: &str, value: &[u8]) {
        let (Ok(p), Ok(n)) = (CString::new(path.as_os_str().as_bytes()), CString::new(name)) else { return };
        // SAFETY: both names are NUL-terminated C strings and `value` is a live slice of `value.len()` bytes.
        unsafe {
            libc::setxattr(p.as_ptr(), n.as_ptr(), value.as_ptr().cast(), value.len(), 0, 0);
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    pub fn mark(path: &Path, host: Option<&str>, referrer: Option<&str>) {
        // Zone 3 is the Internet zone; the links are what Edge and Chrome write.
        let mut text = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
        if let Some(r) = referrer {
            text.push_str(&format!("ReferrerUrl={r}\r\n"));
        }
        if let Some(h) = host {
            text.push_str(&format!("HostUrl={h}\r\n"));
        }
        // Writing the stream dates the file now: its date (the server's, S12) is put back.
        let dated = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if std::fs::write(stream, text).is_ok()
            && let Some(when) = dated
            && let Ok(file) = std::fs::OpenOptions::new().write(true).open(path)
        {
            let _ = file.set_modified(when);
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub fn mark(_path: &std::path::Path, _host: Option<&str>, _referrer: Option<&str>) {}
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_links_sign_in_is_left_out() {
        assert_eq!(super::clean("https://me:secret@example.org/a.bin").as_deref(), Some("https://example.org/a.bin"));
        assert_eq!(super::clean("not a link"), None);
    }
}
