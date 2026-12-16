//! Scanning a web page for what can be downloaded (SPECIFICATION.md §15): the files and media it links to or plays,
//! never its pages, scripts, styles or other bits of the site. Every candidate is checked with its server, so what's
//! listed is a real file with its name and size.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;

/// What a found file is, for the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An HLS playlist: downloaded as a stream and joined into MP4.
    Stream,
    Video,
    Audio,
    Image,
    Archive,
    Document,
    Program,
    Other,
}

impl Kind {
    /// Its word's key in the language file (`word` is the English one, a protocol value for the browser extension).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Stream => "media.kind.stream",
            Kind::Video => "media.kind.video",
            Kind::Audio => "media.kind.audio",
            Kind::Image => "media.kind.image",
            Kind::Archive => "media.kind.archive",
            Kind::Document => "media.kind.document",
            Kind::Program => "media.kind.program",
            Kind::Other => "media.kind.file",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Kind::Stream => "Video stream",
            Kind::Video => "Video",
            Kind::Audio => "Audio",
            Kind::Image => "Picture",
            Kind::Archive => "Archive",
            Kind::Document => "Document",
            Kind::Program => "Program",
            Kind::Other => "File",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
    pub kind: Kind,
}

/// The page itself: its title and what it found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub title: String,
    pub found: Vec<Found>,
    /// A stream on it was left out as protected (DRM): with nothing found, that's what the page says (`media.drm`).
    pub protected: bool,
}

impl Scan {
    /// No video, audio or stream in its text (its pictures don't count): its player may build the address only while
    /// it runs, so the page is worth running out of sight (§15).
    pub fn needs_player(&self) -> bool {
        !self.found.iter().any(|f| matches!(f.kind, Kind::Stream | Kind::Video | Kind::Audio))
    }
}

/// The app's way of running a page out of sight (Part II §15), lent to the core at launch so the control server's
/// scan and add (hdm, MCP) run pages as Add Links does. A core without the app (tests, hdm alone) has none and reads
/// pages as text only.
#[derive(Clone, Copy)]
pub struct Player {
    /// What a page and its frames fetched or played, as `played` lines (`media::played::parse`); takes up to 15 seconds.
    pub played: fn(&str) -> Vec<String>,
    /// The bridge's line about the video a YouTube link names, or `None` when its page never streamed it; takes up to
    /// `youtube::WAIT_SECS`.
    pub describe: fn(&str) -> Option<String>,
}

static PLAYER: std::sync::OnceLock<Player> = std::sync::OnceLock::new();

/// Lends the core the app's player (once, at launch; later calls change nothing).
pub fn lend_player(player: Player) {
    let _ = PLAYER.set(player);
}

/// The app's player, when the app lent one.
pub fn player() -> Option<Player> {
    PLAYER.get().copied()
}

/// The longest page read.
const PAGE_MAX: usize = 8 * 1024 * 1024;
/// The most pages read for one scan: the page and the players and frames it embeds, two levels deep.
const FRAMES_MAX: usize = 12;
const FRAME_DEPTH: usize = 2;
/// The most addresses taken from a player's setup (`"file":`, `"hls":`…) that name no file type.
const MEDIA_VALUES_MAX: usize = 60;

/// The User-Agent pages are read with when the browser didn't give its own: sites send other programs a bare page
/// without its player, or none at all.
#[cfg(target_os = "macos")]
pub const BROWSER_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
#[cfg(target_os = "windows")]
pub const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const BROWSER_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// What the browser extension hands over with a scan: the page as the browser shows it (every frame, after its
/// scripts ran), the addresses it already fetched, and the browser's User-Agent. `played` is what the app's own
/// hidden run of the page saw (`super::played`), each address with the frame that asked for it.
#[derive(Clone, Debug, Default)]
pub struct Given {
    pub pages: Vec<GivenPage>,
    pub resources: Vec<String>,
    pub user_agent: Option<String>,
    pub played: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub struct GivenPage {
    pub url: String,
    pub html: String,
}
/// The most candidates checked on one page.
const CHECK_MAX: usize = 400;
/// Checked at once, and at once on one server.
const AT_ONCE: usize = 8;
const PER_HOST: usize = 4;
/// Smaller pictures are icons and thumbnails; smaller other files are bits of the site.
const PICTURE_MIN: u64 = 50 * 1024;
const FILE_MIN: u64 = 10 * 1024;
/// Small by nature, so kept whatever their size: checksums, recovery and info files, subtitles.
const SMALL_EXT: &[&str] = &["par2", "sfv", "md5", "sha1", "sha256", "sha512", "nfo", "srt", "vtt", "ass", "ssa", "sub", "torrent"];
/// A server's folder listing ("Index of /files/"): its subfolders are read this deep, at most this many of them.
const LISTING_DEPTH: usize = 3;
const LISTING_PAGES_MAX: usize = 40;

const PAGE_EXT: &[&str] = &["html", "htm", "xhtml", "shtml", "php", "asp", "aspx", "jsp", "cgi", "pl"];
const SITE_EXT: &[&str] = &["js", "mjs", "css", "json", "map", "woff", "woff2", "ttf", "otf", "eot", "ico", "svg", "webmanifest", "xml", "rss", "atom", "txt"];
/// Stream pieces: listed as their stream, never one by one.
const PIECE_EXT: &[&str] = &["ts", "m4s", "m4f", "cmfv", "cmfa"];

fn kind_of_ext(ext: &str) -> Option<Kind> {
    Some(match ext {
        "m3u8" | "mpd" => Kind::Stream,
        "mp4" | "m4v" | "webm" | "mkv" | "mov" | "avi" | "wmv" | "flv" | "f4v" | "3gp" | "ogv" | "mpg" | "mpeg" | "m2ts" | "mts" | "vob"
        | "rmvb" | "divx" => Kind::Video,
        "mp3" | "m4a" | "m4b" | "aac" | "ogg" | "oga" | "opus" | "flac" | "wav" | "wma" | "aiff" | "mka" | "ac3" | "ape" => Kind::Audio,
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "heic" | "tif" | "tiff" | "bmp" => Kind::Image,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "lz" | "lzma" | "cab" | "iso" | "dmg" | "img" | "wim" => Kind::Archive,
        // Archives split in parts: .001, .7z.002, .r00, .z01 (as JDownloader takes them).
        _ if ext.len() == 3 && ext.chars().all(|c| c.is_ascii_digit()) => Kind::Archive,
        _ if ext.len() == 3 && (ext.starts_with('r') || ext.starts_with('z')) && ext[1..].chars().all(|c| c.is_ascii_digit()) => Kind::Archive,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "epub" | "rtf" | "csv" | "mobi" | "azw3" | "djvu"
        | "cbz" | "cbr" | "srt" | "vtt" | "ass" | "ssa" | "sub" => Kind::Document,
        "exe" | "msi" | "pkg" | "deb" | "rpm" | "appimage" | "apk" | "xapk" | "ipa" | "jar" | "bin" | "flatpakref" | "torrent" => Kind::Program,
        "par2" | "sfv" | "md5" | "sha1" | "sha256" | "sha512" | "nfo" | "gguf" | "safetensors" | "ckpt" => Kind::Other,
        _ => return None,
    })
}

fn kind_of_type(mime: &str) -> Option<Kind> {
    let m = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    Some(match m.as_str() {
        _ if m.contains("mpegurl") || m == "application/dash+xml" => Kind::Stream,
        _ if m.starts_with("video/") => Kind::Video,
        _ if m.starts_with("audio/") || m == "application/ogg" => Kind::Audio,
        "image/svg+xml" => return None,
        _ if m.starts_with("image/") => Kind::Image,
        "application/pdf" | "application/msword" | "application/epub+zip" => Kind::Document,
        _ if m.contains("officedocument") || m.contains("opendocument") => Kind::Document,
        "application/zip" | "application/x-7z-compressed" | "application/vnd.rar" | "application/x-rar-compressed" | "application/gzip"
        | "application/x-tar" | "application/x-xz" | "application/x-bzip2" | "application/zstd" | "application/x-iso9660-image"
        | "application/x-apple-diskimage" => Kind::Archive,
        "application/x-msdownload" | "application/x-msi" | "application/vnd.debian.binary-package" | "application/x-rpm"
        | "application/vnd.android.package-archive" | "application/x-bittorrent" => Kind::Program,
        "application/octet-stream" | "binary/octet-stream" | "application/x-download" | "application/force-download" => Kind::Other,
        _ => return None, // pages, scripts, styles, data
    })
}

fn extension(url: &Url) -> String {
    let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
    last.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// HTML entities that turn up in links (`&amp;`), and JSON's escaped slashes.
fn unescape(s: &str) -> String {
    s.replace("\\/", "/").replace("&amp;", "&").replace("&#38;", "&").replace("&#x2F;", "/").replace("&#47;", "/").replace("&quot;", "")
}

/// The page's title, for naming its streams.
fn title_of(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let Some(start) = lower.find("<title") else { return String::new() };
    let Some(open_end) = lower[start..].find('>').map(|i| start + i + 1) else { return String::new() };
    let Some(end) = lower[open_end..].find("</title>").map(|i| open_end + i) else { return String::new() };
    let raw = &html[open_end..end];
    let text = raw.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every address the page mentions: in its attributes (`href`, `src`, `data-src`, `content`, `srcset`…) and anywhere
/// in its text (scripts and JSON name players' streams), in the order they appear.
pub fn links_in(html: &str, page: &Url) -> Vec<Url> {
    let base = {
        let lower = html.to_ascii_lowercase();
        lower.find("<base ").and_then(|i| {
            let tag = &html[i..i + lower[i..].find('>').unwrap_or(0)];
            attribute_values(tag).into_iter().next().and_then(|v| page.join(&unescape(&v)).ok())
        })
    }
    .unwrap_or_else(|| page.clone());
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut keep = |text: &str| {
        let text = unescape(text.trim());
        if text.is_empty() || text.starts_with('#') || text.starts_with("javascript:") || text.starts_with("mailto:") || text.starts_with("data:") {
            return;
        }
        let Ok(mut url) = base.join(&text) else { return };
        if !matches!(url.scheme(), "http" | "https") {
            return;
        }
        url.set_fragment(None);
        if url.as_str() != page.as_str() && seen.insert(url.as_str().to_string()) {
            out.push(url);
        }
    };
    // Attribute values of tags.
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        let after = &rest[lt + 1..];
        let end = after.find('>').unwrap_or(after.len());
        for v in attribute_values(&after[..end]) {
            for part in v.split(',') {
                // srcset: "a.jpg 1x, b.jpg 2x" → the addresses.
                if let Some(first) = part.split_whitespace().next() {
                    keep(first);
                }
            }
        }
        rest = &after[end..];
    }
    // Paths in quotes in scripts and data ("clip/index.m3u8", '/v/trip.mp4'): only those ending in a file type the
    // scan knows, since a script's strings are mostly other things.
    for quote in ['"', '\'', '`'] {
        for (n, piece) in html.split(quote).enumerate() {
            let piece = piece.replace("\\/", "/");
            if n % 2 == 1 && piece.len() < 2048 && !piece.contains(char::is_whitespace) && !piece.contains('<') {
                let path = piece.split(['?', '#']).next().unwrap_or("");
                let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
                if path.contains('.') && kind_of_ext(&ext).is_some() {
                    keep(&piece);
                }
            }
        }
    }
    // Addresses written out in scripts and data.
    let text = html.replace("\\/", "/");
    let mut i = 0;
    while let Some(at) = text[i..].find("http").map(|p| p + i) {
        let tail = &text[at..];
        if tail.starts_with("https://") || tail.starts_with("http://") {
            let len = tail.find(|c: char| c.is_whitespace() || "\"'<>`\\()[]{}".contains(c)).unwrap_or(tail.len());
            keep(&tail[..len]);
            i = at + len.max(4);
        } else {
            i = at + 4;
        }
    }
    out
}

/// The values of a tag's link-like attributes.
fn attribute_values(tag: &str) -> Vec<String> {
    const NAMES: &[&str] = &["href", "src", "data-src", "data-href", "data-url", "data-video", "data-stream", "content", "srcset", "data-srcset", "poster", "action"];
    let lower = tag.to_ascii_lowercase();
    let mut out = Vec::new();
    for name in NAMES {
        let mut from = 0;
        while let Some(p) = lower[from..].find(name).map(|p| p + from) {
            from = p + name.len();
            // A whole attribute name: preceded by a space and followed by "=".
            if p > 0 && !lower.as_bytes()[p - 1].is_ascii_whitespace() {
                continue;
            }
            let after = lower[from..].trim_start();
            if !after.starts_with('=') {
                continue;
            }
            let value_start = tag.len() - after.len() + 1;
            let v = tag[value_start..].trim_start();
            let value = match v.chars().next() {
                Some(q @ ('"' | '\'')) => v[1..].split(q).next().unwrap_or(""),
                _ => v.split(|c: char| c.is_whitespace()).next().unwrap_or(""),
            };
            out.push(value.to_string());
        }
    }
    out
}

/// What a candidate's server says about it.
#[derive(Clone)]
struct Answer {
    kind: Option<Kind>,
    name: String,
    size: Option<u64>,
    /// A playlist's quality and sound playlists, to leave out of the list (a master lists them).
    variants: Vec<String>,
    is_playlist: bool,
    /// The server answered with a web page.
    html: bool,
    /// A stream protected with DRM, left out.
    protected: bool,
}

/// How each request of a scan introduces itself: the browser's User-Agent, and the page the address was found on.
#[derive(Clone)]
struct Asking {
    user_agent: String,
}

impl Asking {
    fn get(&self, client: &reqwest::Client, url: &Url, vault: &crate::vault::Vault, referer: Option<&str>) -> reqwest::RequestBuilder {
        let mut rb = crate::transfer::signed(client.get(url.clone()), url, vault).header(reqwest::header::USER_AGENT, &self.user_agent);
        if let Some(r) = referer.filter(|r| !r.is_empty()) {
            rb = rb.header(reqwest::header::REFERER, r);
        }
        rb
    }
}

/// A playlist's text, read whole (playlists are small).
async fn text_of(rb: reqwest::RequestBuilder) -> Option<String> {
    tokio::time::timeout(Duration::from_secs(15), async {
        let response = rb.send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        let bytes = response.bytes().await.ok()?;
        (bytes.len() <= 4 * 1024 * 1024).then(|| String::from_utf8_lossy(&bytes).into_owned())
    })
    .await
    .ok()?
}

/// Reads a stream's playlist or manifest to be sure it is one, to find the qualities a master lists, and to leave out
/// a protected (DRM) one, which can't be saved.
fn read_stream(answer: &mut Answer, text: &str, url: &Url) -> bool {
    if text.trim_start().starts_with("#EXTM3U") {
        match super::hls::parse(text, url) {
            Ok(super::hls::Playlist::Master { variants, audio, .. }) => {
                answer.variants = variants.iter().map(|v| v.url.to_string()).chain(audio.iter().filter_map(|a| a.url.as_ref().map(|u| u.to_string()))).collect();
            }
            Ok(super::hls::Playlist::Media { segments, .. }) if segments.iter().any(|s| matches!(s.key, super::hls::Key::Protected(_))) => {
                answer.protected = true;
                return false;
            }
            Ok(_) => {}
            Err(_) => return false,
        }
    } else if text.contains("<MPD") {
        match super::dash::parse(text, url) {
            Ok(m) if !m.protected => {}
            // Some tracks protected, or all of them (the parser then says `media.drm`).
            Ok(_) => {
                answer.protected = true;
                return false;
            }
            Err(e) => {
                answer.protected = e == crate::language::text("media.drm");
                return false;
            }
        }
    } else {
        return false;
    }
    answer.kind = Some(Kind::Stream);
    answer.is_playlist = true;
    true
}

async fn check(client: &reqwest::Client, url: &Url, vault: &crate::vault::Vault, referer: &str, asking: &Asking) -> Option<Answer> {
    let rb = asking.get(client, url, vault, Some(referer)).header(reqwest::header::RANGE, "bytes=0-0").header(reqwest::header::ACCEPT_ENCODING, "identity");
    let response = tokio::time::timeout(Duration::from_secs(15), rb.send()).await.ok()?.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let headers = response.headers().clone();
    let mime = headers.get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let ranged = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let size = if ranged { crate::http::content_range_total(&headers) } else { response.content_length() };
    let name = crate::http::file_name(&headers, response.url());
    let final_url = response.url().clone();
    drop(response);
    let attachment = headers.get(reqwest::header::CONTENT_DISPOSITION).is_some_and(|v| v.as_bytes().to_ascii_lowercase().windows(10).any(|w| w == b"attachment"));
    let by_ext = kind_of_ext(&extension(&final_url)).or_else(|| kind_of_ext(&extension(url)));
    let mut kind = kind_of_type(&mime);
    // A server that types everything as octet-stream: the address says better.
    if kind == Some(Kind::Other) && by_ext.is_some() {
        kind = by_ext;
    }
    if kind.is_none() && attachment {
        kind = by_ext.or(Some(Kind::Other));
    }
    let texty = mime.is_empty() || mime.starts_with("text/") || mime.contains("json") || mime.contains("xml") || mime.contains("octet-stream");
    let html = mime.contains("html");
    // Something big that isn't text is a file even when its server names no type (as JDownloader takes it).
    if kind.is_none() && !texty && size.is_some_and(|s| s > 2 * 1024 * 1024) {
        kind = by_ext.or(Some(Kind::Other));
    }
    let mut answer = Answer { kind, name, size, variants: Vec::new(), is_playlist: false, html, protected: false };
    // A playlist or manifest, by its type or address, or text that may be one whatever its address says.
    let maybe_stream = kind == Some(Kind::Stream) || by_ext == Some(Kind::Stream) || (!html && texty && size.is_none_or(|s| s < 4 * 1024 * 1024) && (kind.is_none() || kind == Some(Kind::Other)));
    if maybe_stream {
        let text = text_of(asking.get(client, url, vault, Some(referer))).await;
        let is_stream = text.is_some_and(|t| read_stream(&mut answer, &t, url));
        // A master playlist names no keys: its first quality is read too, where a DRM key shows (Vimeo's FairPlay).
        if is_stream && let Some(first) = answer.variants.first().and_then(|v| Url::parse(v).ok())
            && let Some(t) = text_of(asking.get(client, &first, vault, Some(referer))).await
        {
            let mut variant = Answer { protected: false, ..answer.clone() };
            read_stream(&mut variant, &t, &first);
            answer.protected = variant.protected;
        }
        // A protected stream: never listed, but the page can say why it has nothing.
        if answer.protected {
            answer.kind = None;
            return Some(answer);
        }
        if !is_stream && (kind == Some(Kind::Stream) || by_ext == Some(Kind::Stream)) {
            return None;
        }
        if !is_stream && kind == Some(Kind::Other) && mime.starts_with("text/") {
            return None;
        }
    }
    // Text the address names as a file the scan knows (subtitles, checksums, a .csv): a file, not a page.
    if answer.kind.is_none() && !html {
        answer.kind = by_ext;
    }
    Some(answer)
}

/// A page read for the scan: its address after redirects and its text.
enum Read {
    Page(Url, String),
    /// Not a web page (a file or a stream): checked as one.
    Other(Url),
}

async fn read_page(client: &reqwest::Client, url: &Url, vault: &crate::vault::Vault, referer: Option<&str>, asking: &Asking, wait: u64) -> Result<Read, String> {
    let rb = asking.get(client, url, vault, referer).header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8");
    let response = tokio::time::timeout(Duration::from_secs(wait), rb.send())
        .await
        .map_err(|_| crate::language::text("error.noAnswer"))?
        .map_err(|e| crate::transfer::error_text(&e))?;
    if !response.status().is_success() {
        return Err(format!("{} {}", response.status().as_u16(), response.status().canonical_reason().unwrap_or("")).trim().to_string());
    }
    let at = response.url().clone();
    let mime = response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let unknown = mime.is_empty() || mime.starts_with("text/plain");
    if !mime.contains("html") && !unknown {
        return Ok(Read::Other(at));
    }
    if response.content_length().is_some_and(|l| l as usize > PAGE_MAX) {
        return Ok(Read::Other(at));
    }
    let bytes = tokio::time::timeout(Duration::from_secs(wait), response.bytes())
        .await
        .map_err(|_| crate::language::text("media.scan.tooLong"))?
        .map_err(|e| crate::transfer::error_text(&e))?;
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(PAGE_MAX)]).into_owned();
    // A server that names no type: it's a page if it reads like one.
    if unknown && !text.trim_start().starts_with('<') {
        return Ok(Read::Other(at));
    }
    Ok(Read::Page(at, text))
}

/// The address a page sends its visitor on to (`<meta http-equiv="refresh" content="0; url=…">`).
fn refresh_target(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let at = lower.find("http-equiv=\"refresh\"").or_else(|| lower.find("http-equiv='refresh'")).or_else(|| lower.find("http-equiv=refresh"))?;
    let start = lower[..at].rfind('<')?;
    let end = start + lower[start..].find('>')?;
    let tag = &lower[start..end];
    let url_at = tag.find("url=")? + 4;
    let raw = &html[start + url_at..end];
    let value = raw.trim_start_matches(['\'', '"', ' ']).split(['\'', '"']).next()?.trim();
    (!value.is_empty()).then(|| super::scan_text::decode_entities(value))
}

fn is_web(u: &Url) -> bool {
    matches!(u.scheme(), "http" | "https")
}

/// Reads the page at `url` and checks what it mentions; blocks until done (call it off the main thread).
pub async fn scan(client: &reqwest::Client, url: &str, vault: Arc<crate::vault::Vault>, given: Given) -> Result<Scan, String> {
    let start = Url::parse(url.trim()).map_err(|_| crate::language::text("links.notWebLink"))?;
    let asking = Asking { user_agent: given.user_agent.clone().filter(|a| !a.trim().is_empty()).unwrap_or_else(|| BROWSER_UA.to_string()) };
    // The pages to look through, with how deep in the page each one is embedded.
    let mut pages: Vec<(Url, String, usize)> = given
        .pages
        .iter()
        .filter_map(|p| Some((Url::parse(&p.url).ok().filter(is_web)?, p.html.chars().take(PAGE_MAX).collect::<String>(), 0)))
        .collect();
    if pages.is_empty() {
        match read_page(client, &start, &vault, None, &asking, 20).await? {
            Read::Page(at, html) => pages.push((at, html, 0)),
            // A link to a file or a stream: it is what's found.
            Read::Other(at) => {
                let answer = check(client, &at, &vault, "", &asking).await;
                return match answer.clone().filter(|a| a.kind.is_some()) {
                    Some(a) => {
                        let kind = a.kind.unwrap_or(Kind::Other);
                        let name = if kind == Kind::Stream { super::download::stream_name(at.as_str()) } else { a.name };
                        Ok(Scan { title: name.clone(), found: vec![Found { url: at.to_string(), name, size: if kind == Kind::Stream { None } else { a.size }, kind }], protected: false })
                    }
                    None if answer.as_ref().is_some_and(|a| a.protected) => Err(crate::language::text("media.drm")),
                    None => Err(crate::language::text("media.scan.nothing")),
                };
            }
        }
    }
    let title = pages.iter().map(|(_, html, _)| title_of(html)).find(|t| !t.is_empty()).unwrap_or_default();
    // Embedded players and frames the browser didn't hand over (or the app read the page itself), and a page that
    // only sends its visitor on: read too, with the page that embeds them as their referer.
    let mut read: HashSet<String> = pages.iter().map(|(u, _, _)| u.as_str().to_string()).collect();
    let mut i = 0;
    while i < pages.len() && pages.len() < FRAMES_MAX {
        let (base, html, depth) = pages[i].clone();
        i += 1;
        if depth >= FRAME_DEPTH {
            continue;
        }
        let mut targets: Vec<Url> = super::scan_text::frame_sources(&html).into_iter().chain(refresh_target(&html)).filter_map(|f| base.join(&f).ok()).filter(is_web).collect();
        targets.retain(|t| kind_of_ext(&extension(t)).is_none() && read.insert(t.as_str().to_string()));
        targets.truncate(FRAMES_MAX - pages.len());
        let mut tasks = tokio::task::JoinSet::new();
        for t in targets {
            let (client, vault, asking, referer) = (client.clone(), vault.clone(), asking.clone(), base.to_string());
            tasks.spawn(async move { read_page(&client, &t, &vault, Some(&referer), &asking, 12).await });
        }
        while let Some(done) = tasks.join_next().await {
            if let Ok(Ok(Read::Page(at, text))) = done {
                read.insert(at.as_str().to_string());
                pages.push((at, text, depth + 1));
            }
        }
    }
    // A Vimeo player's settings name its stream many times over: one is listed, the rest passed over. They're told by
    // their path, since the page's text holds each address with its query cut or escaped too.
    let players: Vec<(String, super::vimeo::Settings)> = pages.iter().flat_map(|(base, html, _)| super::vimeo::settings_in(html).into_iter().map(|s| (base.to_string(), s))).collect();
    let bare = |u: &Url| u.as_str().split('?').next().unwrap_or_default().to_string();
    let passed_over: HashSet<String> = players.iter().flat_map(|(_, s)| &s.playlists).filter_map(|p| Url::parse(p).ok()).map(|u| bare(&u)).collect();
    // Candidates, each with the page it was found on: everything but pages, the site's own scripts and styles, and
    // stream pieces. Links with no file type that stay on the site are its other pages, so only addresses with a type
    // the scan knows, download paths, and what a player's setup names as its media are asked about.
    let skipped = |u: &Url| {
        if passed_over.contains(&bare(u)) {
            return true;
        }
        let ext = extension(u);
        PAGE_EXT.contains(&ext.as_str()) || SITE_EXT.contains(&ext.as_str()) || PIECE_EXT.contains(&ext.as_str())
    };
    // A server's folder listing: every file in it is a candidate whatever its type, and its subfolders are read too.
    let mut listed: HashSet<String> = HashSet::new();
    let mut listing_files: Vec<(Url, String)> = Vec::new();
    {
        let mut folders: Vec<(Url, String, usize)> = pages.iter().filter(|(_, html, _)| is_listing(html)).map(|(u, h, _)| (u.clone(), h.clone(), 0)).collect();
        let mut read_folders: HashSet<String> = folders.iter().map(|(u, _, _)| u.as_str().to_string()).collect();
        let mut i = 0;
        while i < folders.len() {
            let (base, html, depth) = folders[i].clone();
            i += 1;
            let (files, subfolders) = listing_entries(&html, &base);
            for f in files {
                if listed.insert(f.to_string()) {
                    listing_files.push((f, base.to_string()));
                }
            }
            if depth + 1 > LISTING_DEPTH {
                continue;
            }
            for sub in subfolders {
                if read_folders.len() >= LISTING_PAGES_MAX || !read_folders.insert(sub.as_str().to_string()) {
                    continue;
                }
                if let Ok(Read::Page(at, text)) = read_page(client, &sub, &vault, Some(base.as_str()), &asking, 12).await
                    && is_listing(&text)
                {
                    folders.push((at, text, depth + 1));
                }
            }
        }
    }
    let page_urls: HashSet<String> = pages.iter().map(|(u, _, _)| u.as_str().to_string()).collect();
    let mut seen: HashSet<String> = listed.clone();
    let mut candidates: Vec<(Url, String)> = listing_files;
    let mut media_named = 0;
    // An embed can name itself again (`?h=…`), read as a page of its own whose links are signed anew: one a video.
    let mut videos: HashSet<u64> = HashSet::new();
    for (base, settings) in &players {
        if let Some(u) = settings.stream_for(base).and_then(|s| Url::parse(s).ok())
            && videos.insert(settings.video)
            && seen.insert(u.to_string())
        {
            candidates.push((u, base.clone()));
        }
    }
    for (base, html, _) in &pages {
        let text = super::scan_text::expand(html);
        for u in links_in(&text, base) {
            if !skipped(&u) && (kind_of_ext(&extension(&u)).is_some() || extension(&u).is_empty() && looks_like_download(&u)) && !page_urls.contains(u.as_str()) && seen.insert(u.to_string()) {
                candidates.push((u, base.to_string()));
            }
        }
        for v in super::scan_text::media_values(&super::scan_text::unescape_js(html)) {
            let Ok(mut u) = base.join(&v) else { continue };
            u.set_fragment(None);
            if media_named < MEDIA_VALUES_MAX && !skipped(&u) && !page_urls.contains(u.as_str()) && seen.insert(u.to_string()) {
                media_named += 1;
                candidates.push((u, base.to_string()));
            }
        }
    }
    // What the page already fetched (from the browser): its media files and streams.
    let referer = pages.first().map(|(u, _, _)| u.to_string()).unwrap_or_default();
    for r in &given.resources {
        let Ok(mut u) = Url::parse(r) else { continue };
        u.set_fragment(None);
        if is_web(&u) && !skipped(&u) && kind_of_ext(&extension(&u)).is_some() && seen.insert(u.to_string()) {
            candidates.push((u, referer.clone()));
        }
    }
    // What the app's hidden run of the page fetched or played: checked whatever its address looks like (a player's
    // playlist is often just `/m3u8/ID`), with its frame as the Referer.
    for (r, frame) in &given.played {
        let Ok(mut u) = Url::parse(r) else { continue };
        u.set_fragment(None);
        if is_web(&u) && seen.insert(u.to_string()) {
            candidates.insert(0, (u, if frame.is_empty() { referer.clone() } else { frame.clone() }));
        }
    }
    candidates.truncate(CHECK_MAX);
    let semaphore = Arc::new(tokio::sync::Semaphore::new(AT_ONCE));
    let hosts: Arc<std::sync::Mutex<std::collections::HashMap<String, Arc<tokio::sync::Semaphore>>>> = Arc::default();
    let mut tasks = tokio::task::JoinSet::new();
    for (i, (url, referer)) in candidates.into_iter().enumerate() {
        let (client, vault, asking, semaphore, hosts) = (client.clone(), vault.clone(), asking.clone(), semaphore.clone(), hosts.clone());
        tasks.spawn(async move {
            let host = hosts.lock().unwrap().entry(url.host_str().unwrap_or("").to_string()).or_insert_with(|| Arc::new(tokio::sync::Semaphore::new(PER_HOST))).clone();
            let _a = semaphore.acquire_owned().await;
            let _b = host.acquire_owned().await;
            (i, url.clone(), check(&client, &url, &vault, &referer, &asking).await)
        });
    }
    let mut answers = Vec::new();
    while let Some(Ok(done)) = tasks.join_next().await {
        answers.push(done);
    }
    answers.sort_by_key(|(i, _, _)| *i);
    let hidden: HashSet<String> = answers.iter().filter_map(|(_, _, a)| a.as_ref()).flat_map(|a| a.variants.iter().cloned()).collect();
    let streams = answers.iter().filter(|(_, u, a)| a.as_ref().is_some_and(|a| a.is_playlist) && !hidden.contains(u.as_str())).count();
    let mut found = Vec::new();
    let mut names = HashSet::new();
    let mut protected = false;
    for (_, url, answer) in answers {
        let Some(mut a) = answer else { continue };
        if a.protected {
            protected = true;
            continue;
        }
        let in_listing = listed.contains(url.as_str());
        // Whatever a folder listing holds is a file, unless it answers as a page.
        if in_listing && a.kind.is_none() && !a.html {
            a.kind = Some(Kind::Other);
        }
        let Some(kind) = a.kind else { continue };
        if hidden.contains(url.as_str()) {
            continue;
        }
        let min = match kind {
            _ if in_listing || SMALL_EXT.contains(&extension(&url).as_str()) => 0,
            Kind::Stream => 0,
            Kind::Image => PICTURE_MIN,
            _ => FILE_MIN,
        };
        if a.size.is_some_and(|s| s < min) {
            continue;
        }
        // A page's one stream is named after the page; several, after their own playlists.
        let name = if kind == Kind::Stream {
            if streams == 1 && !title.is_empty() { format!("{}.mp4", file_safe(&title)) } else { super::download::stream_name(url.as_str()) }
        } else {
            a.name
        };
        // The same file under two addresses (a thumbnail link and its picture) is listed once.
        if !names.insert((name.clone(), a.size)) {
            continue;
        }
        found.push(Found { url: url.to_string(), name, size: if kind == Kind::Stream { None } else { a.size }, kind });
    }
    Ok(Scan { title, found, protected })
}

/// A server's own listing of a folder: Apache, nginx and lighttpd ("Index of /…"), Python's ("Directory listing
/// for /…") and IIS ("[To Parent Directory]").
fn is_listing(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("<title>index of /") || lower.contains("<h1>index of /") || lower.contains("<title>directory listing for /")
        || lower.contains("[to parent directory]")
}

/// A folder listing's files and subfolders: the links to what lies inside the folder, leaving out the parent, the
/// sorting links (`?C=N;O=D`) and anything elsewhere.
fn listing_entries(html: &str, folder: &Url) -> (Vec<Url>, Vec<Url>) {
    let mut dir = folder.clone();
    dir.set_query(None);
    dir.set_fragment(None);
    if !dir.path().ends_with('/') {
        let path = dir.path().rsplit_once('/').map(|(p, _)| format!("{p}/")).unwrap_or_else(|| "/".into());
        dir.set_path(&path);
    }
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(n) = lower[from..].find("<a ") {
        let at = from + n;
        from = at + 3;
        let Some(end) = lower[at..].find('>').map(|e| at + e) else { break };
        let tag = &html[at..end];
        let tag_lower = &lower[at..end];
        let Some(h) = tag_lower.find("href=") else { continue };
        let raw = &tag[h + 5..];
        let value = match raw.chars().next() {
            Some(q @ ('"' | '\'')) => raw[1..].split(q).next().unwrap_or(""),
            _ => raw.split(|c: char| c.is_whitespace()).next().unwrap_or(""),
        };
        let Ok(mut u) = dir.join(&unescape(value)) else { continue };
        u.set_fragment(None);
        if u.query().is_some() || u.host_str() != dir.host_str() || u.port_or_known_default() != dir.port_or_known_default() {
            continue;
        }
        if !u.path().starts_with(dir.path()) || u.path() == dir.path() {
            continue;
        }
        if u.path().ends_with('/') { folders.push(u) } else { files.push(u) }
    }
    (files, folders)
}

/// A link with no extension that may still be a file: a download path ("/download/…", "?file=…", "/get/…").
fn looks_like_download(u: &Url) -> bool {
    let s = u.as_str().to_ascii_lowercase();
    ["download", "/get/", "/file/", "/files/", "attachment", "?file=", "&file=", "/dl/", "/media/", "/video/", "/audio/"].iter().any(|k| s.contains(k))
}

fn file_safe(s: &str) -> String {
    let clean: String = s.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(120).collect::<String>().trim().trim_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_in_page_text_have_their_entities_decoded() {
        let page = Url::parse("https://example.com/p.html").unwrap();
        let html = r#"<a href="a.jpg?x=1&amp;y=2">a</a><script>var p = {"src":"https://i.vimeocdn.com/video/1-d?f=webp&amp;region=us"};</script>"#;
        let text = super::super::scan_text::expand(html);
        let links: Vec<String> = links_in(&text, &page).iter().map(|u| u.to_string()).collect();
        for want in ["https://example.com/a.jpg?x=1&y=2", "https://i.vimeocdn.com/video/1-d?f=webp&region=us"] {
            assert!(links.contains(&want.to_string()), "{want} not in {links:?}");
        }
        assert!(!links.iter().any(|l| l.contains("&amp;")), "{links:?}");
    }

    #[test]
    fn a_page_mentions_its_links_in_tags_and_scripts() {
        let page = Url::parse("https://example.com/videos/trip.html").unwrap();
        let html = r#"<html><head><title>Big &amp; Small</title><link rel="stylesheet" href="/s.css">
            <meta property="og:video" content="https://cdn.example.com/v/trip.mp4"></head><body>
            <a href="files/guide.pdf">Guide</a> <a href='#top'>Top</a> <a href="mailto:x@y">Mail</a>
            <img srcset="a.jpg 1x, b.jpg 2x"><video src=clip.webm></video>
            <script>player({"hls":"https:\/\/cdn.example.com\/live\/master.m3u8","x":1}); const s = 'media/song.mp3', t = "a b.mp4";</script></body></html>"#;
        let links: Vec<String> = links_in(html, &page).iter().map(|u| u.to_string()).collect();
        for want in [
            "https://example.com/s.css",
            "https://cdn.example.com/v/trip.mp4",
            "https://example.com/videos/files/guide.pdf",
            "https://example.com/videos/a.jpg",
            "https://example.com/videos/b.jpg",
            "https://example.com/videos/clip.webm",
            "https://cdn.example.com/live/master.m3u8",
            "https://example.com/videos/media/song.mp3",
        ] {
            assert!(links.contains(&want.to_string()), "{want} not in {links:?}");
        }
        assert!(!links.iter().any(|l| l.starts_with("mailto") || l.ends_with("#top") || l.contains("a%20b")), "{links:?}");
        assert_eq!(title_of(html), "Big & Small");
    }

    #[test]
    fn kinds_by_type_and_extension() {
        assert_eq!(kind_of_type("application/vnd.apple.mpegurl"), Some(Kind::Stream));
        assert_eq!(kind_of_type("video/mp4"), Some(Kind::Video));
        assert_eq!(kind_of_type("text/html; charset=utf-8"), None);
        assert_eq!(kind_of_type("application/javascript"), None);
        assert_eq!(kind_of_type("image/svg+xml"), None);
        assert_eq!(kind_of_ext("pdf"), Some(Kind::Document));
        assert_eq!(kind_of_ext("js"), None);
        for (ext, kind) in [("001", Kind::Archive), ("r00", Kind::Archive), ("z01", Kind::Archive), ("srt", Kind::Document), ("par2", Kind::Other), ("cbz", Kind::Document)] {
            assert_eq!(kind_of_ext(ext), Some(kind), "{ext}");
        }
        assert_eq!(kind_of_ext("r2d"), None);
    }

    #[test]
    fn a_folder_listing_gives_its_files_and_subfolders() {
        let html = r#"<html><head><title>Index of /pub/iso/</title></head><body><h1>Index of /pub/iso/</h1>
            <a href="?C=N;O=D">Name</a> <a href="/pub/">Parent Directory</a> <a href="disk1.img">disk1.img</a>
            <a href='README'>README</a> <a href="old/">old/</a> <a href="https://elsewhere.org/x.zip">x</a>
            <a href="part.7z.001">part</a></body></html>"#;
        assert!(is_listing(html));
        assert!(!is_listing("<html><title>Downloads</title></html>"));
        let (files, folders) = listing_entries(html, &Url::parse("https://example.com/pub/iso/").unwrap());
        let files: Vec<&str> = files.iter().map(|u| u.as_str()).collect();
        assert_eq!(files, ["https://example.com/pub/iso/disk1.img", "https://example.com/pub/iso/README", "https://example.com/pub/iso/part.7z.001"]);
        assert_eq!(folders.iter().map(|u| u.as_str()).collect::<Vec<_>>(), ["https://example.com/pub/iso/old/"]);
        // A listing reached without its final slash still lists what's inside.
        let (files, _) = listing_entries(html, &Url::parse("https://example.com/pub/iso/index.html").unwrap());
        assert_eq!(files.len(), 3);
    }
}
