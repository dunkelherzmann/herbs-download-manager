//! Updating itself from GitHub Releases (Part II §18, docs/self-update.md): the newest release through GitHub's API,
//! once a day while S20 is on and at Check Now; a newer version's own file downloaded and checked against the SHA-256
//! GitHub publishes for it and the release's SHA256SUMS.txt (both must be there and agree) and against its minisign
//! signature, which only our key makes (`signature`); then this copy replaced (`replace`), or the checked file left
//! in Downloads where a copy can't replace itself. The Software Update window and its alerts are `window`.

pub mod replace;
pub mod signature;
pub mod text;
pub mod window;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use hd_core::checksum::{Algorithm, hash_file, parse};
use hd_core::settings::Updates;

/// The newest release that is neither a draft nor a prerelease.
pub const LATEST_URL: &str = "https://api.github.com/repos/dunkelherzmann/herbs-download-manager/releases/latest";
/// The release's own checksum file, written by `scripts/release.sh` from the list it uploads.
pub const SUMS_NAME: &str = "SHA256SUMS.txt";
/// How often S20 checks.
pub const DAY: i64 = 24 * 60 * 60;
/// How long the API's answer may take.
const ASK_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a download may go without a byte before it counts as failed.
const STALL_TIMEOUT: Duration = Duration::from_secs(60);

/// A version's numbers (`v0.2.40` → 0, 2, 40); none for a tag that isn't one.
pub fn version_numbers(tag: &str) -> Option<Vec<u64>> {
    let v = tag.trim().trim_start_matches(['v', 'V']);
    let numbers: Option<Vec<u64>> = v.split('.').map(|n| n.parse().ok()).collect();
    numbers.filter(|n| !n.is_empty())
}

/// Whether `tag` names a higher version than `current`. Anything that isn't a version counts as not newer.
pub fn is_newer(tag: &str, current: &str) -> bool {
    let (Some(mut new), Some(mut have)) = (version_numbers(tag), version_numbers(current)) else { return false };
    let len = new.len().max(have.len());
    new.resize(len, 0);
    have.resize(len, 0);
    new > have
}

/// One file of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// The SHA-256 GitHub computed when it was uploaded (lowercase hex); none for files uploaded before June 2025.
    pub digest: Option<String>,
}

/// What the API says of the newest release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Its version, from its tag without the `v` (`0.2.40`).
    pub version: String,
    /// Its notes, as written.
    pub notes: String,
    /// Its page on GitHub.
    pub page: String,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == name)
    }

    /// The notes as lines to show: list marks as bullets, headings and blank lines left out.
    pub fn note_lines(&self) -> Vec<String> {
        self.notes
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
                Some(item) => format!("\u{2022} {item}"),
                None => l.to_string(),
            })
            .collect()
    }
}

/// Reads the API's answer for one release.
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("GitHub's answer isn't readable: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or("GitHub's answer names no version")?;
    let assets = v["assets"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Asset {
                        name: a["name"].as_str()?.to_string(),
                        url: a["browser_download_url"].as_str()?.to_string(),
                        size: a["size"].as_u64().unwrap_or(0),
                        digest: a["digest"]
                            .as_str()
                            .and_then(|d| d.strip_prefix("sha256:"))
                            .filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()))
                            .map(str::to_ascii_lowercase),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: v["body"].as_str().unwrap_or("").to_string(),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        assets,
    })
}

/// Whether S20's daily check is due: on, not a test copy (`HD_DATA_DIR` set), and a day since the last answer.
pub fn due(updates: &Updates, now: i64, test_copy: bool) -> bool {
    updates.check && !test_copy && updates.last_checked.is_none_or(|last| now - last >= DAY || now < last)
}

/// Whether this copy is a test copy, which never checks by itself.
pub fn is_test_copy() -> bool {
    std::env::var_os("HD_DATA_DIR").is_some_and(|d| !d.is_empty())
}

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// This copy is the newest (or newer than any release, or the newest is one of the older apps' `v0.1.*`).
    UpToDate,
    /// The answer is the same as the last time, which offered nothing new.
    NotModified,
    /// A newer version; `skipped` when Skip This Version passed over it.
    Newer { release: Release, skipped: bool },
}

/// A check's answer and what it leaves in `updates` (the time, the ETag).
#[derive(Clone, Debug)]
pub struct Checked {
    pub found: Found,
    pub updates: Updates,
}

/// Asks GitHub for the newest release. `by_hand` (Check Now, ☰ ▸ Help ▸ Check for Updates…) always reads the whole
/// answer; the daily check sends the last ETag, so an unchanged answer comes back "not modified" and costs nothing.
/// The ETag is kept only from an answer that offered nothing new, so a newer version is offered again at the next
/// check (Later lasts until the app quits).
pub async fn check(client: &reqwest::Client, url: &str, current: &str, updates: &Updates, now: i64, by_hand: bool) -> Result<Checked, String> {
    let mut ask = client
        .get(url)
        .header(reqwest::header::USER_AGENT, format!("HerbsDownloadManager/{current}"))
        .header(reqwest::header::ACCEPT, "application/vnd.github+json");
    if let (false, Some(etag)) = (by_hand, updates.etag.as_deref()) {
        ask = ask.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    let response = tokio::time::timeout(ASK_TIMEOUT, ask.send())
        .await
        .map_err(|_| text::NO_ANSWER().to_string())?
        .map_err(|e| crate::text::fill(text::CANT_REACH(), &[("error", &e.to_string())]))?;
    let mut kept = Updates { last_checked: Some(now), ..updates.clone() };
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(Checked { found: Found::NotModified, updates: kept });
    }
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        // No release published yet.
        kept.etag = None;
        return Ok(Checked { found: Found::UpToDate, updates: kept });
    }
    if !response.status().is_success() {
        return Err(crate::text::fill(text::GITHUB_REFUSED(), &[("status", response.status().as_str())]));
    }
    let etag = response.headers().get(reqwest::header::ETAG).and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = tokio::time::timeout(ASK_TIMEOUT, response.text())
        .await
        .map_err(|_| text::NO_ANSWER().to_string())?
        .map_err(|e| crate::text::fill(text::CANT_REACH(), &[("error", &e.to_string())]))?;
    let release = parse_release(&body)?;
    if !is_newer(&release.version, current) {
        kept.etag = etag;
        return Ok(Checked { found: Found::UpToDate, updates: kept });
    }
    let skipped = updates.skipped.as_deref() == Some(release.version.as_str());
    kept.etag = if skipped { etag } else { None };
    Ok(Checked { found: Found::Newer { release, skipped }, updates: kept })
}

/// Why a downloaded update isn't used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The release has no file for this kind of copy.
    NoFile(String),
    /// GitHub's SHA-256 or the release's SHA256SUMS.txt line is missing, so the file can't be checked.
    NoChecksum,
    /// The downloaded file doesn't match the published SHA-256: it was thrown away.
    Mismatch,
    /// GitHub's SHA-256 and the release's SHA256SUMS.txt line disagree: nothing was downloaded.
    Disagree,
    /// The release has no signature for the file: nothing was downloaded.
    NoSignature,
    /// The file's signature isn't by a key this copy carries, names another file or can't be read: nothing was
    /// downloaded.
    UnknownSigner,
    /// The downloaded file isn't the one our key signed: it was thrown away.
    BadSignature,
    Cancelled,
    /// Checked, but it couldn't be put in place of this copy, in words.
    Replace(String),
    /// Put in place, but this copy couldn't start the new one after quitting, in words.
    NotRestarted(String),
    /// The network or the disk failed, in words.
    Other(String),
}

/// How far a download has come, read by the window in each frame.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    /// The step under way: `STEP_DOWNLOADING` and the ones after it.
    pub step: AtomicU8,
    pub cancel: AtomicBool,
}

pub const STEP_DOWNLOADING: u8 = 0;
pub const STEP_CHECKING: u8 = 1;
pub const STEP_REPLACING: u8 = 2;
pub const STEP_RESTARTING: u8 = 3;

/// A small text file of the release, whole. None when it holds more than `most` bytes or isn't text.
async fn small_text(client: &reqwest::Client, url: &str, most: usize) -> Result<Option<String>, Failure> {
    let read = async {
        let mut response = client.get(url).send().await.map_err(|e| Failure::Other(e.to_string()))?;
        if !response.status().is_success() {
            // There, but not read: GitHub's answer says why.
            return Err(Failure::Other(crate::text::fill(text::GITHUB_REFUSED(), &[("status", response.status().as_str())])));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| Failure::Other(e.to_string()))? {
            if body.len() + chunk.len() > most {
                return Ok(None);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(String::from_utf8(body).ok())
    };
    tokio::time::timeout(ASK_TIMEOUT, read).await.map_err(|_| Failure::Other(text::NO_ANSWER().into()))?
}

/// The most SHA256SUMS.txt may hold: ours has a line of about 110 bytes for each of a release's eight files.
const MAX_SUMS_BYTES: usize = 1024 * 1024;

/// The SHA-256 both GitHub and the release's SHA256SUMS.txt give for `asset`: both must be there and agree.
pub async fn published_sha256(client: &reqwest::Client, release: &Release, asset: &Asset) -> Result<String, Failure> {
    let digest = asset.digest.clone().ok_or(Failure::NoChecksum)?;
    let sums = release.asset(SUMS_NAME).ok_or(Failure::NoChecksum)?;
    let body = small_text(client, &sums.url, MAX_SUMS_BYTES).await?.ok_or(Failure::NoChecksum)?;
    // Only a line naming the file counts: a bare hash would be any file's.
    let named = body.lines().any(|l| l.split_whitespace().nth(1).map(|n| n.trim_start_matches('*')) == Some(asset.name.as_str()));
    let listed = parse(&body, Algorithm::Sha256, &asset.name).filter(|_| named).ok_or(Failure::NoChecksum)?;
    if listed != digest {
        return Err(Failure::Disagree);
    }
    Ok(digest)
}

/// The signature the release publishes for `asset`, when one of `keys` made it for that file. Nothing of the file
/// itself is read yet: `Signed::is_for` proves it against the downloaded bytes.
pub async fn published_signature(client: &reqwest::Client, release: &Release, asset: &Asset, keys: &signature::Keys) -> Result<signature::Signed, Failure> {
    let published = release.asset(&format!("{}{}", asset.name, signature::SUFFIX)).ok_or(Failure::NoSignature)?;
    let text = small_text(client, &published.url, signature::MAX_BYTES).await?.ok_or(Failure::UnknownSigner)?;
    keys.signature(&text, &asset.name).ok_or(Failure::UnknownSigner)
}

/// Downloads `name` from `release` into `folder` and checks it: whole (both published SHA-256) and ours (signed by
/// one of `keys`; the app passes `Keys::ours()`). Returns the checked file. A file that fails a check, a cancelled
/// one and a broken one are removed, so nothing unchecked is ever left under the file's name.
pub async fn download(
    client: &reqwest::Client,
    release: &Release,
    name: &str,
    folder: &Path,
    keys: &signature::Keys,
    progress: Arc<Progress>,
) -> Result<PathBuf, Failure> {
    let asset = release.asset(name).ok_or_else(|| Failure::NoFile(name.to_string()))?;
    let signed = published_signature(client, release, asset, keys).await?;
    let expected = published_sha256(client, release, asset).await?;
    std::fs::create_dir_all(folder).map_err(|e| Failure::Other(e.to_string()))?;
    let part = folder.join(format!("{name}.part"));
    let result = fetch(client, asset, &part, &progress).await;
    let checked = result.and_then(|()| {
        progress.step.store(STEP_CHECKING, Ordering::Relaxed);
        let got = hash_file(&part, Algorithm::Sha256).map_err(|e| Failure::Other(e.to_string()))?;
        if got != expected {
            return Err(Failure::Mismatch);
        }
        if signed.is_for(&part).map_err(|e| Failure::Other(e.to_string()))? { Ok(()) } else { Err(Failure::BadSignature) }
    });
    match checked {
        Ok(()) => {
            let file = folder.join(name);
            // Checked, but not under its name: it goes too, like every other failure's.
            std::fs::rename(&part, &file).map_err(|e| {
                let _ = std::fs::remove_file(&part);
                Failure::Other(e.to_string())
            })?;
            Ok(file)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

async fn fetch(client: &reqwest::Client, asset: &Asset, part: &Path, progress: &Progress) -> Result<(), Failure> {
    use std::io::Write;
    let other = |e: &dyn std::fmt::Display| Failure::Other(e.to_string());
    let mut response = tokio::time::timeout(ASK_TIMEOUT, client.get(&asset.url).send())
        .await
        .map_err(|_| Failure::Other(text::NO_ANSWER().into()))?
        .map_err(|e| other(&e))?;
    if !response.status().is_success() {
        return Err(Failure::Other(crate::text::fill(text::GITHUB_REFUSED(), &[("status", response.status().as_str())])));
    }
    progress.total.store(response.content_length().unwrap_or(asset.size), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    let mut out = std::io::BufWriter::new(std::fs::File::create(part).map_err(|e| other(&e))?);
    loop {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        let chunk = tokio::time::timeout(STALL_TIMEOUT, response.chunk())
            .await
            .map_err(|_| Failure::Other(text::NO_ANSWER().into()))?
            .map_err(|e| other(&e))?;
        let Some(chunk) = chunk else { break };
        out.write_all(&chunk).map_err(|e| other(&e))?;
        progress.done.fetch_add(chunk.len() as u64, Ordering::Relaxed);
    }
    out.flush().map_err(|e| other(&e))?;
    out.into_inner().map_err(|e| other(&e))?.sync_all().map_err(|e| other(&e))
}

/// Runs `work` on a runtime of its own, on the calling thread (a `work::Job`'s, never the window's).
pub fn block_on<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime of one thread can always be built")
        .block_on(work)
}

/// What the app keeps for updating: S20's setting and what checks leave, read and saved through it.
pub trait Store {
    fn updates(&self) -> Updates;
    fn set_updates(&self, updates: Updates);
    /// Downloads running now, paused before a copy replaces itself.
    fn running(&self) -> usize;
    /// Pauses the running downloads to go on after the restart; returns them.
    fn pause_for_update(&self) -> Vec<u64>;
    /// The update stopped: those downloads go on now.
    fn resume_after_update(&self, ids: &[u64]);
}

impl Store for hd_core::manager::Manager {
    fn updates(&self) -> Updates {
        self.settings().updates
    }

    fn set_updates(&self, updates: Updates) {
        let s = hd_core::settings::Settings { updates, ..self.settings() };
        self.set_settings(s);
    }

    fn running(&self) -> usize {
        self.rows().iter().filter(|r| r.status.is_running()).count()
    }

    fn pause_for_update(&self) -> Vec<u64> {
        hd_core::manager::Manager::pause_for_update(self)
    }

    fn resume_after_update(&self, ids: &[u64]) {
        hd_core::manager::Manager::resume_after_update(self, ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_higher_version_is_newer_and_every_other_tag_is_not() {
        assert!(is_newer("v0.2.40", "0.2.31"));
        assert!(is_newer("0.3", "0.2.99"));
        assert!(is_newer("v0.2.10", "0.2.9"), "numbers compare as numbers, not text");
        assert!(!is_newer("v0.2.31", "0.2.31"));
        assert!(!is_newer("v0.1.221", "0.2.0"), "the older apps' releases count as up to date");
        assert!(!is_newer("v0.2.30", "0.2.31"));
        assert!(!is_newer("nightly", "0.2.31"));
        assert!(!is_newer("v0.2.x", "0.2.31"));
        assert!(!is_newer("v0.2.40", "dev"));
        assert!(!is_newer("v0.2.0", "0.2"), "a missing number counts as 0");
    }

    const ANSWER: &str = r###"{
      "tag_name": "v0.2.40", "html_url": "https://github.com/dunkelherzmann/herbs-download-manager/releases/tag/v0.2.40",
      "body": "## What's new\n\n- ftp:// links download like any other link\n- Open at login\n",
      "assets": [
        {"name": "Herbs-Download-Manager-0.2.40-macOS.zip", "size": 38000000,
         "browser_download_url": "https://github.com/x/releases/download/v0.2.40/Herbs-Download-Manager-0.2.40-macOS.zip",
         "digest": "sha256:ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"},
        {"name": "old.zip", "size": 1, "browser_download_url": "https://x/old.zip", "digest": null},
        {"name": "short.zip", "size": 1, "browser_download_url": "https://x/short.zip", "digest": "sha256:abc"}
      ]}"###;

    #[test]
    fn the_answer_gives_version_notes_page_and_each_files_sha256() {
        let r = parse_release(ANSWER).unwrap();
        assert_eq!(r.version, "0.2.40");
        assert!(r.page.ends_with("/tag/v0.2.40"));
        assert_eq!(r.note_lines(), vec!["\u{2022} ftp:// links download like any other link", "\u{2022} Open at login"]);
        let mac = r.asset("Herbs-Download-Manager-0.2.40-macOS.zip").unwrap();
        assert_eq!(mac.size, 38_000_000);
        assert_eq!(mac.digest.as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"), "lowercased");
        assert_eq!(r.asset("old.zip").unwrap().digest, None, "files from before June 2025 have none");
        assert_eq!(r.asset("short.zip").unwrap().digest, None, "a digest that isn't a SHA-256 counts as none");
        assert!(parse_release("{}").is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn the_daily_check_waits_a_day_and_never_runs_in_a_test_copy_or_when_off() {
        let now = 1_000_000;
        let fresh = Updates::default();
        assert!(due(&fresh, now, false));
        assert!(!due(&fresh, now, true), "a test copy never checks by itself");
        assert!(!due(&Updates { check: false, ..fresh.clone() }, now, false));
        assert!(!due(&Updates { last_checked: Some(now - DAY + 1), ..fresh.clone() }, now, false));
        assert!(due(&Updates { last_checked: Some(now - DAY), ..fresh.clone() }, now, false));
        assert!(due(&Updates { last_checked: Some(now + 3600), ..fresh }, now, false), "a clock set back checks again");
    }
}
