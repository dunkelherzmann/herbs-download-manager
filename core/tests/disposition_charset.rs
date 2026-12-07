//! A Content-Disposition name outside ASCII (SPECIFICATION.md A3): a raw name is read as UTF-8, else as Latin-1, and
//! `filename*` is decoded in the charset it names, so `Résumé.pdf` sent from `/dl.php?id=3` is saved as `Résumé.pdf`,
//! not `dl.php`.

mod common;

use std::time::{Duration, Instant};

use hd_core::http::file_name;
use hd_core::manager::{Manager, NewDownload, Status};
use hd_mock::{MockFile, MockServer, pattern};
use reqwest::header::{CONTENT_DISPOSITION, HeaderMap, HeaderValue};

fn named(disposition: &[u8]) -> String {
    let mut h = HeaderMap::new();
    h.insert(CONTENT_DISPOSITION, HeaderValue::from_bytes(disposition).unwrap());
    file_name(&h, &reqwest::Url::parse("https://example.com/dl.php?id=3").unwrap())
}

#[test]
fn a_raw_name_is_read_as_utf8_else_latin1() {
    assert_eq!(named("attachment; filename=\"Résumé.pdf\"".as_bytes()), "Résumé.pdf");
    assert_eq!(named(b"attachment; filename=\"R\xe9sum\xe9.pdf\""), "Résumé.pdf");
    assert_eq!(named("attachment; filename=Übersicht.zip".as_bytes()), "Übersicht.zip");
}

#[test]
fn filename_star_is_decoded_in_its_charset() {
    assert_eq!(named(b"attachment; filename*=ISO-8859-1''caf%E9.txt"), "café.txt");
    assert_eq!(named(b"attachment; filename*=iso-8859-1'fr'caf%E9.txt"), "café.txt");
    assert_eq!(named(b"attachment; filename*=UTF-8''caf%C3%A9.txt"), "café.txt");
    assert_eq!(named(b"attachment; filename*=utf-8'en'caf%C3%A9.txt"), "café.txt");
    // filename* still wins over a raw filename beside it.
    assert_eq!(named(b"attachment; filename=\"cafe.txt\"; filename*=ISO-8859-1''caf%E9.txt"), "café.txt");
}

#[test]
fn a_raw_utf8_name_from_a_server_is_the_saved_name() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let data = pattern(20_000, 3);
    let mut file = MockFile::new(data.clone());
    file.headers = vec!["Content-Disposition: attachment; filename=\"Résumé.pdf\"".into()];
    s.put("/dl.php?id=3", file);
    let dir = common::Scratch::new("disposition-charset");
    std::fs::create_dir_all(dir.join("files")).unwrap();
    let m = Manager::open(&dir).unwrap();
    let id = m.add(NewDownload { url: s.url("/dl.php?id=3"), folder: dir.join("files"), connections: 1, start: true, ..Default::default() });
    let until = Instant::now() + Duration::from_secs(30);
    let row = loop {
        let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
        if row.status == Status::Finished {
            break row;
        }
        assert!(!matches!(row.status, Status::Failed(_)), "{:?}", row.status);
        assert!(Instant::now() < until, "never finished: {:?}", row.status);
        std::thread::sleep(Duration::from_millis(50));
    };
    let path = row.path.unwrap();
    assert_eq!(path.file_name().unwrap().to_string_lossy(), "Résumé.pdf");
    assert_eq!(std::fs::read(&path).unwrap(), data);
}

/// A page scan (§15) counts a link sent as an attachment as a file, whatever characters its name has.
#[test]
fn a_page_scan_finds_an_attachment_with_a_raw_utf8_name() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut file = MockFile::new(pattern(30_000, 4));
    // A type no list knows: only "attachment" says it is a file.
    file.headers = vec!["Content-Type: application/x-unknown-thing".into(), "Content-Disposition: attachment; filename=\"Résumé.txt\"".into()];
    s.put("/download/3", file);
    let mut page = MockFile::new(br#"<html><head><title>Files</title></head><body><a href="/download/3">CV</a></body></html>"#.to_vec());
    page.headers = vec!["Content-Type: text/html; charset=utf-8".into()];
    s.put("/files.html", page);
    let dir = common::Scratch::new("disposition-scan");
    let m = Manager::open(&dir).unwrap();
    let scan = m.scan_page(&s.url("/files.html")).unwrap();
    let names: Vec<&str> = scan.found.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Résumé.txt"]);
}
