//! Updating itself (Part II §18): checks against hd-mock serving a fake release (newer, not newer, skipped), the
//! download checked against GitHub's SHA-256 and SHA256SUMS.txt (good, altered, unpublished) and against its minisign
//! signature (good, missing, another key's, another file's, altered), a real replace of a test copy of this system's
//! kind, and the Software Update window's pictures in light and dark.

mod common;

#[cfg(not(windows))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use hd_core::settings::Updates;
use hd_mock::{MockFile, MockServer, pattern};
#[cfg(not(windows))]
use hdm_app::update::replace;
use hdm_app::update::replace::Install;
use hdm_app::update::signature::Keys;
use hdm_app::update::text as t;
use hdm_app::update::window::{State, Updater};
use hdm_app::update::{self, Failure, Found, Progress, Release};

const NOTES: &str = "## What's new\n\n- ftp:// links download like any other link\n- Settings in pages, one per subject\n- Failed downloads can go back in the queue and be retried\n- The browser's downloads can skip chosen sites\n- Open at login\n- Fixed: the Delete alert's bubbles speak of one file or several\n";

struct Mock {
    _rt: tokio::runtime::Runtime,
    server: MockServer,
}

fn mock() -> Mock {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt.block_on(MockServer::start()).unwrap();
    Mock { _rt: rt, server }
}

fn sha256(data: &[u8]) -> String {
    let dir = scratch("sha");
    let f = dir.join("f");
    std::fs::write(&f, data).unwrap();
    let v = hd_core::checksum::hash_file(&f, hd_core::checksum::Algorithm::Sha256).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    v
}

fn scratch(name: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("hdm-update-test-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A key made for this run, which signs the fake releases as dunkelherzmann's Mac signs the real ones.
fn test_key() -> &'static minisign::KeyPair {
    static KEY: std::sync::OnceLock<minisign::KeyPair> = std::sync::OnceLock::new();
    KEY.get_or_init(new_key)
}

fn new_key() -> minisign::KeyPair {
    minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap()
}

/// What a copy that trusts `key` carries.
fn keys_of(key: &minisign::KeyPair) -> Keys {
    Keys::parse(&[&key.pk.to_box().unwrap().into_string()]).unwrap()
}

fn test_keys() -> Keys {
    keys_of(test_key())
}

/// The `.minisig` text `minisign -S` writes for a file `name` holding `data`.
fn sign(key: &minisign::KeyPair, data: &[u8], name: &str) -> String {
    let comment = format!("timestamp:1797069217\tfile:{name}\thashed");
    minisign::sign(Some(&key.pk), &key.sk, std::io::Cursor::new(data), Some(&comment), None).unwrap().into_string()
}

/// Publishes a release `tag` with `files` on the mock: each with GitHub's digest (`digest` false leaves it out), a
/// SHA256SUMS.txt line (`sums` lists what it says, by name) and its signature by the test key. Returns the API's
/// address.
fn publish(m: &Mock, tag: &str, files: &[(&str, &[u8])], digest: bool, sums: &[(&str, String)]) -> String {
    publish_as(m, tag, files, digest, sums, true)
}

/// `publish`, with `signed` false for a release from before files were signed.
fn publish_as(m: &Mock, tag: &str, files: &[(&str, &[u8])], digest: bool, sums: &[(&str, String)], signed: bool) -> String {
    let mut assets = Vec::new();
    for (name, data) in files {
        let path = format!("/download/{tag}/{name}");
        m.server.put(&path, MockFile::new(data.to_vec()));
        let d = if digest { format!("\"sha256:{}\"", sha256(data)) } else { "null".into() };
        assets.push(format!(r#"{{"name": "{name}", "size": {}, "browser_download_url": "{}", "digest": {d}}}"#, data.len(), m.server.url(&path)));
        if signed {
            let text = sign(test_key(), data, name);
            let path = format!("{path}.minisig");
            m.server.put(&path, MockFile::new(text.clone().into_bytes()));
            assets.push(format!(
                r#"{{"name": "{name}.minisig", "size": {}, "browser_download_url": "{}", "digest": "sha256:{}"}}"#,
                text.len(),
                m.server.url(&path),
                sha256(text.as_bytes())
            ));
        }
    }
    let text: String = sums.iter().map(|(n, v)| format!("{v}  {n}\n")).collect();
    let sums_path = format!("/download/{tag}/SHA256SUMS.txt");
    m.server.put(&sums_path, MockFile::new(text.clone().into_bytes()));
    assets.push(format!(
        r#"{{"name": "SHA256SUMS.txt", "size": {}, "browser_download_url": "{}", "digest": "sha256:{}"}}"#,
        text.len(),
        m.server.url(&sums_path),
        sha256(text.as_bytes())
    ));
    let json = format!(
        r#"{{"tag_name": "{tag}", "html_url": "https://github.com/dunkelherzmann/herbs-download-manager/releases/tag/{tag}", "body": {}, "assets": [{}]}}"#,
        serde_json_string(NOTES),
        assets.join(",")
    );
    m.server.put("/releases/latest", MockFile::new(json.into_bytes()));
    m.server.url("/releases/latest")
}

fn serde_json_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

fn check(url: &str, current: &str, updates: &Updates, by_hand: bool) -> Result<update::Checked, String> {
    update::block_on(update::check(&hd_core::http::client(), url, current, updates, 1_000, by_hand))
}

#[test]
fn a_check_offers_only_a_newer_version_and_keeps_its_time_and_etag() {
    let m = mock();
    let url = publish(&m, "v0.2.40", &[("a.zip", b"zip")], true, &[]);
    let fresh = Updates::default();

    let c = check(&url, "0.2.31", &fresh, false).unwrap();
    let Found::Newer { release, skipped: false } = c.found else { panic!("{:?}", c.found) };
    assert_eq!(release.version, "0.2.40");
    assert_eq!(release.note_lines().len(), 6);
    assert_eq!(c.updates.last_checked, Some(1_000));
    assert_eq!(c.updates.etag, None, "an answer that offers something keeps no ETag, so it's offered again");

    let c = check(&url, "0.2.40", &fresh, false).unwrap();
    assert_eq!(c.found, Found::UpToDate);
    assert!(c.updates.etag.is_some(), "an answer with nothing new keeps its ETag for the next check");

    let skipping = Updates { skipped: Some("0.2.40".into()), ..fresh.clone() };
    let c = check(&url, "0.2.31", &skipping, false).unwrap();
    assert!(matches!(c.found, Found::Newer { skipped: true, .. }));

    // The older apps' releases count as up to date, never an error.
    let url = publish(&m, "v0.1.221", &[], true, &[]);
    assert_eq!(check(&url, "0.2.0", &fresh, true).unwrap().found, Found::UpToDate);

    // No release at all: up to date. A server error: said in words.
    m.server.remove("/releases/latest");
    assert_eq!(check(&url, "0.2.0", &fresh, true).unwrap().found, Found::UpToDate);
    assert!(check("http://127.0.0.1:9/none", "0.2.0", &fresh, true).is_err());
}

#[test]
fn the_window_offers_a_newer_version_only_once_skipped_and_always_at_check_now() {
    let mut u = Updater::with(Install::Portable { exe: PathBuf::from("x") }, "0.2.31", "http://unused");
    let release = sample_release();
    u.answered(Found::Newer { release: release.clone(), skipped: true }, false);
    assert!(!u.is_open(), "the daily check stays quiet about a skipped version");
    u.answered(Found::UpToDate, false);
    assert!(!u.is_open(), "and about nothing new");
    u.answered(Found::Newer { release: release.clone(), skipped: true }, true);
    assert!(matches!(u.state, State::Available(_)), "Check Now offers it all the same");
    u.answered(Found::UpToDate, true);
    assert!(matches!(u.state, State::UpToDate), "Check Now says there's nothing newer");
}

fn download(url: &str, name: &str) -> Result<PathBuf, Failure> {
    download_with(url, name, &test_keys()).0
}

/// A download by a copy that carries `keys`, and the folder it downloaded into.
fn download_with(url: &str, name: &str, keys: &Keys) -> (Result<PathBuf, Failure>, PathBuf) {
    let release = update::block_on(async {
        let body = hd_core::http::client().get(url).send().await.unwrap().text().await.unwrap();
        update::parse_release(&body).unwrap()
    });
    let folder = scratch("dl");
    let got = update::block_on(update::download(&hd_core::http::client(), &release, name, &folder, keys, Arc::new(Progress::default())));
    (got, folder)
}

fn files_in(folder: &std::path::Path) -> usize {
    std::fs::read_dir(folder).unwrap().count()
}

#[test]
fn a_download_is_used_only_with_our_signature_on_that_very_file() {
    let m = mock();
    let data = pattern(300_000, 7);
    let name = "Herbs-Download-Manager-0.2.40-macOS.zip";
    let signature = format!("/download/v0.2.40/{name}.minisig");
    let ours = test_keys();
    let refused = |url: &str, keys: &Keys, why: Failure, what: &str| {
        let (got, folder) = download_with(url, name, keys);
        assert_eq!(got.unwrap_err(), why, "{what}");
        assert_eq!(files_in(&folder), 0, "{what}: neither the file nor its .part is left");
        let _ = std::fs::remove_dir_all(folder);
    };

    // Good: signed by the key this copy carries, under the file's own name.
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(&data))]);
    let (got, folder) = download_with(&url, name, &ours);
    assert_eq!(std::fs::read(got.unwrap()).unwrap(), data);
    let _ = std::fs::remove_dir_all(folder);
    // A copy that also carries a key which signed nothing (the spare) takes it all the same.
    let both = Keys::parse(&[&new_key().pk.to_box().unwrap().into_string(), &test_key().pk.to_box().unwrap().into_string()]).unwrap();
    let (got, folder) = download_with(&url, name, &both);
    assert!(got.is_ok());
    let _ = std::fs::remove_dir_all(folder);

    // Signed by a key this copy doesn't carry: the app's own keys know nothing of the test key, nor it of another.
    refused(&url, &Keys::ours(), Failure::UnknownSigner, "the built-in keys");
    m.server.change(&signature, sign(&new_key(), &data, name).into_bytes());
    refused(&url, &ours, Failure::UnknownSigner, "another key's signature");
    refused(&url, &Keys::parse(&[]).unwrap(), Failure::UnknownSigner, "a copy with no key takes nothing");

    // Not a signature at all, and one too long to be one.
    m.server.change(&signature, b"not a signature".to_vec());
    refused(&url, &ours, Failure::UnknownSigner, "text that is no signature");
    m.server.change(&signature, vec![b'A'; 40_000]);
    refused(&url, &ours, Failure::UnknownSigner, "40 KB in place of a signature");

    // Our signature of these very bytes, but made for an older version's file: it can't stand in for this one.
    let older = "Herbs-Download-Manager-0.2.39-macOS.zip";
    m.server.change(&signature, sign(test_key(), &data, older).into_bytes());
    refused(&url, &ours, Failure::UnknownSigner, "our signature for another file");
    // The same with the name in it rewritten: the words aren't the ones the key signed.
    m.server.change(&signature, sign(test_key(), &data, older).replace(older, name).into_bytes());
    refused(&url, &ours, Failure::BadSignature, "a signature whose words were changed");

    // Another file put in the release's place with both SHA-256 values made to match, as someone who can upload
    // to the release could: only the signature tells, and it is still the real file's.
    let other = pattern(300_000, 8);
    let url = publish(&m, "v0.2.40", &[(name, &other)], true, &[(name, sha256(&other))]);
    m.server.change(&signature, sign(test_key(), &data, name).into_bytes());
    refused(&url, &ours, Failure::BadSignature, "a swapped file with matching SHA-256");

    // A good file whose name is taken by a folder: it can't get its name, and its .part goes too.
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(&data))]);
    let release = update::block_on(async { update::parse_release(&hd_core::http::client().get(&url).send().await.unwrap().text().await.unwrap()).unwrap() });
    let folder = scratch("taken");
    std::fs::create_dir_all(folder.join(name).join("in the way")).unwrap();
    let got = update::block_on(update::download(&hd_core::http::client(), &release, name, &folder, &ours, Arc::new(Progress::default())));
    assert!(matches!(got, Err(Failure::Other(_))), "{got:?}");
    assert_eq!(files_in(&folder), 1, "only the folder that was in the way");
    let _ = std::fs::remove_dir_all(folder);

    // A release from before files were signed, though both its SHA-256 values are right.
    let url = publish_as(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(&data))], false);
    refused(&url, &ours, Failure::NoSignature, "an unsigned release");
}

#[test]
fn a_signature_made_by_the_minisign_program_is_read() {
    // tests/fixtures/update-signature: `minisign -G -E -W`, then `minisign -S -m` on a file with this name and text
    // (minisign 2.0.1; the secret key was thrown away).
    let name = "Herbs-Download-Manager-0.2.40-macOS.zip";
    let keys = Keys::parse(&[include_str!("fixtures/update-signature/cli.pub")]).unwrap();
    let signed = keys.signature(include_str!("fixtures/update-signature/cli.minisig"), name).expect("ours, and for this file");
    let dir = scratch("cli");
    let file = dir.join(name);
    std::fs::write(&file, b"TEST update file, signed by the minisign program\n").unwrap();
    assert!(signed.is_for(&file).unwrap());
    std::fs::write(&file, b"TEST update file, signed by the minisign program!\n").unwrap();
    assert!(!signed.is_for(&file).unwrap(), "one byte more");
    assert!(keys.signature(include_str!("fixtures/update-signature/cli.minisig"), "Herbs-Download-Manager-0.2.40-Linux.flatpak").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_download_is_used_only_when_it_matches_both_published_sha256() {
    let m = mock();
    let data = pattern(300_000, 7);
    let name = "Herbs-Download-Manager-0.2.40-macOS.zip";

    // Good: GitHub's digest and the SHA256SUMS.txt line agree, and so do the bytes.
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(&data))]);
    let file = download(&url, name).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), data);
    assert_eq!(file.file_name().unwrap(), name);
    let folder = file.parent().unwrap().to_path_buf();

    // Altered on the way: the bytes match neither, and nothing is left behind.
    m.server.change(&format!("/download/v0.2.40/{name}"), pattern(300_000, 8));
    let err = download(&url, name).unwrap_err();
    assert_eq!(err, Failure::Mismatch);

    // The two published values disagree: nothing is downloaded.
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(b"other"))]);
    assert_eq!(download(&url, name).unwrap_err(), Failure::Disagree);

    // GitHub publishes no digest (a file from before June 2025), or SHA256SUMS.txt has no line for it.
    let url = publish(&m, "v0.2.40", &[(name, &data)], false, &[(name, sha256(&data))]);
    assert_eq!(download(&url, name).unwrap_err(), Failure::NoChecksum);
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[("other.zip", sha256(&data))]);
    assert_eq!(download(&url, name).unwrap_err(), Failure::NoChecksum);

    // A release without this copy's file.
    assert!(matches!(download(&url, "missing.zip").unwrap_err(), Failure::NoFile(_)));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_failed_download_leaves_no_file_under_its_name() {
    let m = mock();
    let data = pattern(100_000, 1);
    let name = "x.tar.gz";
    let url = publish(&m, "v0.2.40", &[(name, &data)], true, &[(name, sha256(&data))]);
    m.server.change(&format!("/download/v0.2.40/{name}"), pattern(100_000, 2));
    let release = update::block_on(async { update::parse_release(&hd_core::http::client().get(&url).send().await.unwrap().text().await.unwrap()).unwrap() });
    let folder = scratch("left");
    let got = update::block_on(update::download(&hd_core::http::client(), &release, name, &folder, &test_keys(), Arc::new(Progress::default())));
    assert_eq!(got.unwrap_err(), Failure::Mismatch);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "neither the file nor its .part is left");
    let _ = std::fs::remove_dir_all(folder);
}

#[cfg(not(windows))]
/// This build's own program, to stand in for both the copy and its update.
fn built_program() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_herbs-download-manager"))
}

#[cfg(target_os = "linux")]
fn release_archive(dir: &Path, version: &str, marker: &[u8]) -> PathBuf {
    use std::io::Write;
    fn entry(name: &str, body: &[u8], kind: u8, mode: &str) -> Vec<u8> {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(mode.as_bytes());
        h[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
        h[156] = kind;
        h[257..263].copy_from_slice(b"ustar ");
        let mut out = h.to_vec();
        out.extend_from_slice(body);
        out.resize(out.len() + (512 - body.len() % 512) % 512, 0);
        out
    }
    let folder = format!("herbs-download-manager-{version}");
    let mut tar = entry(&format!("{folder}/"), b"", b'5', "0000755");
    tar.extend(entry(&format!("{folder}/herbs-download-manager"), &std::fs::read(built_program()).unwrap(), b'0', "0000755"));
    tar.extend(entry(&format!("{folder}/hdm"), marker, b'0', "0000755"));
    tar.extend([0u8; 1024]);
    // The machine's own architecture, as the app asks for it: the gui tier may run on the Mac's arm64 Linux VM.
    let path = dir.join(format!("Herbs-Download-Manager-{version}-Linux-{}.tar.gz", std::env::consts::ARCH));
    let mut gz = flate2::write::GzEncoder::new(std::fs::File::create(&path).unwrap(), flate2::Compression::fast());
    gz.write_all(&tar).unwrap();
    gz.finish().unwrap();
    path
}

/// A `.app` around this build's program, ad-hoc signed as the release's is.
#[cfg(target_os = "macos")]
fn make_app(folder: &Path, name: &str, id: &str, marker: &[u8]) -> PathBuf {
    let app = folder.join(name);
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::copy(built_program(), app.join("Contents/MacOS/herbs-download-manager")).unwrap();
    // What tells the old copy from the new: a resource (codesign takes no unsigned file among the programs).
    std::fs::create_dir_all(app.join("Contents/Resources")).unwrap();
    std::fs::write(app.join("Contents/Resources/marker"), marker).unwrap();
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleExecutable</key><string>herbs-download-manager</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#
    );
    std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    assert!(std::process::Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(&app).status().unwrap().success());
    app
}

#[cfg(target_os = "macos")]
fn release_archive(dir: &Path, version: &str, marker: &[u8]) -> PathBuf {
    let build = scratch("app");
    let app = make_app(&build, "TEST Herb’s DM.app", "org.herbsdownloadmanager.test-update", marker);
    let path = dir.join(format!("Herbs-Download-Manager-{version}-macOS.zip"));
    assert!(std::process::Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&app).arg(&path).status().unwrap().success());
    let _ = std::fs::remove_dir_all(build);
    path
}

#[cfg(not(windows))]
/// A test copy of this system's kind, in a folder of its own: its program (and `hdm`, saying "old").
fn test_copy(dir: &Path) -> Install {
    #[cfg(target_os = "macos")]
    {
        let app = make_app(dir, "TEST Herb’s DM.app", "org.herbsdownloadmanager.test-update", b"old");
        Install::detect_at(&app.join("Contents/MacOS/herbs-download-manager"), false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let exe = dir.join("herbs-download-manager");
        std::fs::copy(built_program(), &exe).unwrap();
        std::fs::write(exe.with_file_name("hdm"), b"old").unwrap();
        Install::detect_at(&exe, false)
    }
}

#[cfg(not(windows))]
fn hdm_of(install: &Install) -> PathBuf {
    match install {
        Install::Mac { app } => app.join("Contents/Resources/marker"),
        Install::Portable { exe } => exe.with_file_name("hdm"),
        other => panic!("{other:?}"),
    }
}

// Windows has no copy that replaces itself this way: its installer takes the update (replace.rs's own tests).
#[cfg(not(windows))]
#[test]
fn a_test_copy_downloads_checks_and_replaces_itself_from_a_published_release() {
    let m = mock();
    let dir = scratch("copy");
    let install = test_copy(&dir);
    assert!(install.replaces_itself(), "{install:?}");
    let built = scratch("built");
    let archive = release_archive(&built, "0.2.40", b"new");
    let name = install.file_name("0.2.40");
    assert_eq!(archive.file_name().unwrap().to_string_lossy(), name);
    let data = std::fs::read(&archive).unwrap();
    let url = publish(&m, "v0.2.40", &[(&name, &data)], true, &[(&name, sha256(&data))]);

    let release: Release = update::block_on(async { update::parse_release(&hd_core::http::client().get(&url).send().await.unwrap().text().await.unwrap()).unwrap() });
    let folder = install.download_folder("0.2.40");
    let file = update::block_on(update::download(&hd_core::http::client(), &release, &name, &folder, &test_keys(), Arc::new(Progress::default()))).unwrap();
    let ready = replace::prepare(&install, &file).unwrap();
    assert_eq!(std::fs::read(hdm_of(&install)).unwrap(), b"old", "preparing changes nothing of the copy");
    replace::swap(&ready).unwrap();
    assert_eq!(std::fs::read(hdm_of(&install)).unwrap(), b"new", "the new copy is in place");
    let program = match &install {
        Install::Mac { app } => app.join("Contents/MacOS/herbs-download-manager"),
        Install::Portable { exe } => exe.clone(),
        _ => unreachable!(),
    };
    let out = std::process::Command::new(&program).arg("--self-check").output().unwrap();
    assert!(out.status.success(), "the swapped-in program runs: {}", String::from_utf8_lossy(&out.stdout));

    // The next start removes what the update left: the staging folder and the swapped-out programs.
    replace::clean_up(&install);
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().all(|n| !n.starts_with(".hdm-update-") && !n.ends_with(".old")), "{left:?}");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(built);
}

#[cfg(target_os = "macos")]
#[test]
fn a_mac_update_of_another_app_is_refused_and_this_copy_kept() {
    let dir = scratch("other");
    let install = test_copy(&dir);
    let build = scratch("otherbuild");
    let other = make_app(&build, "Other.app", "com.example.other", b"x");
    let zip = build.join("Other.zip");
    assert!(std::process::Command::new("/usr/bin/ditto").args(["-c", "-k", "--keepParent"]).arg(&other).arg(&zip).status().unwrap().success());
    let staging = install.download_folder("0.2.40");
    std::fs::create_dir_all(&staging).unwrap();
    let staged = staging.join("Other.zip");
    std::fs::copy(&zip, &staged).unwrap();
    assert_eq!(replace::prepare(&install, &staged).unwrap_err(), t::NOT_SAME_APP());
    assert_eq!(std::fs::read(hdm_of(&install)).unwrap(), b"old");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(build);
}

// The window's pictures.

#[derive(Default)]
struct FakeStore {
    updates: Mutex<Updates>,
    running: usize,
    paused: Mutex<bool>,
    resumed: Mutex<Vec<u64>>,
}

impl update::Store for FakeStore {
    fn updates(&self) -> Updates {
        self.updates.lock().unwrap().clone()
    }
    fn set_updates(&self, u: Updates) {
        *self.updates.lock().unwrap() = u;
    }
    fn running(&self) -> usize {
        self.running
    }
    fn pause_for_update(&self) -> Vec<u64> {
        *self.paused.lock().unwrap() = true;
        vec![7, 8]
    }
    fn resume_after_update(&self, ids: &[u64]) {
        self.resumed.lock().unwrap().extend_from_slice(ids);
    }
}

fn sample_release() -> Release {
    let mut r = update::parse_release(&format!(
        r#"{{"tag_name": "v0.2.40", "html_url": "https://github.com/dunkelherzmann/herbs-download-manager/releases/tag/v0.2.40", "body": {}, "assets": []}}"#,
        serde_json_string(NOTES)
    ))
    .unwrap();
    for name in ["macOS.zip", "Windows-Setup.exe", "Linux-x86_64.tar.gz", "Linux.flatpak"] {
        r.assets.push(update::Asset { name: format!("Herbs-Download-Manager-0.2.40-{name}"), url: String::new(), size: 38_000_000, digest: None });
    }
    r
}

struct Alone {
    updater: Updater,
    store: Arc<FakeStore>,
}

impl eframe::App for Alone {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let fill = hdm_app::theme::of(ui).content;
        egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(20, 16)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            self.updater.ui(ui, self.store.as_ref());
        });
    }
}

fn harness(theme: Theme, updater: Updater, store: Arc<FakeStore>) -> Harness<'static, Alone> {
    let size = updater.size();
    let builder = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .with_theme(theme)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_render_cursor(false)
        .with_context_setup(hdm_app::theme::install);
    let mut h = builder.wgpu_setup(common::wgpu_setup()).build_eframe(move |_| Alone { updater, store });
    h.run_steps(3);
    h
}

/// The pointer resting on a button, its hover text shown.
fn hover(results: &mut SnapshotResults, h: &mut Harness<'static, Alone>, button: &str, name: &str, suffix: &str) {
    h.get_by_role_and_label(Role::Button, button).hover();
    h.run_steps(4);
    picture(results, h, name, suffix);
}

/// An update's progress: `done` of 38.0 MB, at `step`.
fn at(done: u64, step: u8) -> Arc<Progress> {
    let progress = Arc::new(Progress::default());
    progress.done.store(done, std::sync::atomic::Ordering::Relaxed);
    progress.total.store(38_000_000, std::sync::atomic::Ordering::Relaxed);
    progress.step.store(step, std::sync::atomic::Ordering::Relaxed);
    progress
}

fn updater(install: Install, state: State) -> Updater {
    let mut u = Updater::with(install, "0.2.31", "http://unused");
    u.state = state;
    u
}

fn own_kind() -> Install {
    if cfg!(target_os = "macos") {
        Install::Mac { app: PathBuf::from("/Applications/Herb’s DM.app") }
    } else if cfg!(windows) {
        Install::WindowsInstalled { exe: PathBuf::from(r"C:\Program Files\Herb’s Download Manager\HerbsDownloadManager.exe"), all_users: true }
    } else {
        Install::Portable { exe: PathBuf::from("herbs-download-manager") }
    }
}

/// A picture of the window; an alert lies over it on purpose, so one with an alert isn't checked for overlaps.
fn picture(results: &mut SnapshotResults, h: &mut Harness<'static, Alone>, name: &str, suffix: &str) {
    let alert = matches!(h.state().updater.state, State::AskPause(_) | State::Failed { .. } | State::HandedOver { .. });
    let name = format!("update/{name}_{}_{suffix}", common::SYSTEM);
    h.snapshot(&name);
    common::check_controls(h, &name);
    if !alert && !name.contains("hover") {
        common::assert_no_overlaps(h, &name);
    }
    results.extend(h.take_snapshot_results());
}

/// Software Update in Spanish (NAME_es): a newer version, the question while downloads run, and the progress.
#[test]
fn software_update_is_pictured_in_spanish() {
    hd_core::language::set_for_this_thread(Some("es"));
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let store = Arc::new(FakeStore { running: 2, ..FakeStore::default() });
        let mut h = harness(theme, updater(own_kind(), State::Available(sample_release())), store.clone());
        picture(&mut results, &mut h, "available_es", suffix);
        h.get_by_role_and_label(Role::Button, t::UPDATE());
        let mut h = harness(theme, updater(own_kind(), State::AskPause(sample_release())), store.clone());
        picture(&mut results, &mut h, "pause_es", suffix);
        let mut h = harness(theme, updater(own_kind(), State::Updating { release: sample_release(), progress: at(12_400_000, 0) }), store.clone());
        picture(&mut results, &mut h, "progress_es", suffix);
    }
    hd_core::language::set_for_this_thread(None);
}

#[test]
fn software_update_is_pictured_in_each_state_in_light_and_dark() {
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let store = Arc::new(FakeStore { running: 2, ..FakeStore::default() });
        let mut h = harness(theme, updater(own_kind(), State::Available(sample_release())), store.clone());
        picture(&mut results, &mut h, "available", suffix);
        h.get_by_label("Herb\u{2019}s DM 0.2.40 is available");
        h.get_by_label("You have 0.2.31.");
        h.get_by_label("\u{2022} Open at login");
        h.get_by_role_and_label(Role::Button, t::UPDATE());
        hover(&mut results, &mut h, t::SKIP(), "hover_skip", suffix);
        let mut h = harness(theme, updater(own_kind(), State::Available(sample_release())), store.clone());
        hover(&mut results, &mut h, t::UPDATE(), "hover_update", suffix);
        let mut h = harness(theme, updater(own_kind(), State::Available(sample_release())), store.clone());
        hover(&mut results, &mut h, t::LATER(), "hover_later", suffix);

        let mut h = harness(theme, updater(Install::Flatpak, State::Available(sample_release())), store.clone());
        picture(&mut results, &mut h, "flatpak", suffix);
        h.get_by_role_and_label(Role::Button, t::DOWNLOAD());
        assert!(h.query_by_label(t::UPDATE()).is_none(), "the Flatpak downloads, it doesn't update");
        hover(&mut results, &mut h, t::DOWNLOAD(), "hover_download", suffix);

        let mut h = harness(theme, updater(own_kind(), State::AskPause(sample_release())), store.clone());
        picture(&mut results, &mut h, "pause", suffix);
        h.get_by_label(t::PAUSE_ASK());
        h.get_by_role_and_label(Role::Button, t::PAUSE_AND_UPDATE());
        hover(&mut results, &mut h, t::PAUSE_AND_UPDATE(), "hover_pause", suffix);
        let mut h = harness(theme, updater(own_kind(), State::AskPause(sample_release())), store.clone());
        hover(&mut results, &mut h, t::CANCEL(), "hover_pause_cancel", suffix);

        let mut h = harness(theme, updater(own_kind(), State::Updating { release: sample_release(), progress: at(12_400_000, 0) }), store.clone());
        picture(&mut results, &mut h, "progress", suffix);
        h.get_by_label("12.4 of 38.0 MB");
        h.get_by_label(t::STEP_CHECKING());
        h.get_by_label(t::STEP_RESTARTING());
        hover(&mut results, &mut h, t::CANCEL(), "hover_cancel", suffix);

        let checking = State::Updating { release: sample_release(), progress: at(38_000_000, hdm_app::update::STEP_CHECKING) };
        let mut h = harness(theme, updater(own_kind(), checking), store.clone());
        picture(&mut results, &mut h, "checking", suffix);
        h.get_by_label("38.0 of 38.0 MB");

        // A download-only copy: two steps, a shorter window.
        let only = State::Updating { release: sample_release(), progress: at(12_400_000, 0) };
        let mut h = harness(theme, updater(Install::Flatpak, only), store.clone());
        picture(&mut results, &mut h, "download_only", suffix);
        assert!(h.query_by_label(t::STEP_REPLACING()).is_none(), "a download-only copy replaces nothing");

        let failed = State::Failed {
            release: sample_release(),
            progress: at(38_000_000, hdm_app::update::STEP_CHECKING),
            heading: t::NOT_CHECKED().into(),
            body: t::MISMATCH().into(),
            page: true,
        };
        let mut h = harness(theme, updater(own_kind(), failed), store.clone());
        picture(&mut results, &mut h, "mismatch", suffix);
        h.get_by_label(t::MISMATCH());
        h.get_by_role_and_label(Role::Button, t::SHOW_PAGE());
        assert!(h.query_by_label(t::CANCEL()).is_none(), "nothing to cancel under the alert");
        hover(&mut results, &mut h, t::SHOW_PAGE(), "hover_show_page", suffix);

        let handed = || State::HandedOver { release: sample_release(), progress: at(38_000_000, hdm_app::update::STEP_REPLACING), file: PathBuf::from("/tmp/x") };
        let mut h = harness(theme, updater(Install::Flatpak, handed()), store.clone());
        picture(&mut results, &mut h, "flatpak_done", suffix);
        h.get_by_label(t::OPEN_FROM_DOWNLOADS());
        let show = if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in Folder" };
        hover(&mut results, &mut h, show, "hover_show", suffix);

        // A Mac copy opened where the browser saved it.
        if cfg!(target_os = "macos") {
            let moved = Install::CantReplace { at: PathBuf::from("/private/var/folders/x/AppTranslocation/y/d/Herb\u{2019}s DM.app") };
            let mut h = harness(theme, updater(moved, handed()), store.clone());
            picture(&mut results, &mut h, "cant_replace", suffix);
            h.get_by_label(&t::MOVE_TO_APPLICATIONS().replace("{version}", "0.2.40"));
        }

        let mut h = harness(theme, updater(own_kind(), State::UpToDate), store.clone());
        picture(&mut results, &mut h, "none", suffix);
        h.get_by_label("Herb\u{2019}s DM 0.2.31 is the newest version");
        h.get_by_label(t::CHECKED_NOW());
        hover(&mut results, &mut h, t::OK(), "hover_ok", suffix);
    }
}

#[test]
fn skip_later_and_pause_do_what_they_say() {
    let store = Arc::new(FakeStore::default());
    let mut h = harness(Theme::Light, updater(own_kind(), State::Available(sample_release())), store.clone());
    h.get_by_role_and_label(Role::Button, t::SKIP()).click();
    h.run_steps(2);
    assert_eq!(store.updates.lock().unwrap().skipped.as_deref(), Some("0.2.40"), "Skip This Version is kept");
    assert!(!h.state().updater.is_open());

    let mut h = harness(Theme::Light, updater(own_kind(), State::Available(sample_release())), store.clone());
    h.get_by_role_and_label(Role::Button, t::LATER()).click();
    h.run_steps(2);
    assert_eq!(h.state().updater.offered(), Some("0.2.40"), "Later leaves the offer for the footer");
    h.state_mut().updater.reopen();
    assert!(matches!(h.state().updater.state, State::Available(_)), "the footer's Update… offers it again");

    // Downloads running: Update asks first, and Cancel leaves them running.
    let busy = Arc::new(FakeStore { running: 2, ..FakeStore::default() });
    let mut h = harness(Theme::Light, updater(own_kind(), State::Available(sample_release())), busy.clone());
    h.get_by_role_and_label(Role::Button, t::UPDATE()).click();
    h.run_steps(3);
    assert!(matches!(h.state().updater.state, State::AskPause(_)));
    h.get_by_role_and_label(Role::Button, t::CANCEL()).click();
    h.run_steps(2);
    assert!(matches!(h.state().updater.state, State::Available(_)));
    assert!(!*busy.paused.lock().unwrap(), "Cancel pauses nothing");

    // The Flatpak only downloads: nothing to pause.
    let mut h = harness(Theme::Light, updater(Install::Flatpak, State::Available(sample_release())), busy.clone());
    h.get_by_role_and_label(Role::Button, t::DOWNLOAD()).click();
    h.run_steps(2);
    assert!(matches!(h.state().updater.state, State::Updating { .. } | State::Failed { .. }), "a download-only copy doesn't ask");
    assert!(!*busy.paused.lock().unwrap(), "nothing is paused for a download");
}
