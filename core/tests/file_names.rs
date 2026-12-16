//! A download's file name (SPECIFICATION.md A3): from Content-Disposition, else the address, and given the extension
//! of its Content-Type when the name has none or names a server script or page (`get?id=5` sent as a ZIP is
//! `get.zip`, `download.php` sent as a PDF is `download.pdf`).

use hd_core::http::file_name;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_DISPOSITION, CONTENT_TYPE};

fn name(url: &str, pairs: &[(reqwest::header::HeaderName, &str)]) -> String {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        h.insert(k.clone(), HeaderValue::from_str(v).unwrap());
    }
    file_name(&h, &reqwest::Url::parse(url).unwrap())
}

#[test]
fn a_name_without_an_extension_takes_its_types() {
    assert_eq!(name("https://example.com/get?id=5", &[(CONTENT_TYPE, "application/zip")]), "get.zip");
    assert_eq!(name("https://example.com/files/report", &[(CONTENT_TYPE, "application/pdf; charset=binary")]), "report.pdf");
    assert_eq!(name("https://example.com/", &[(CONTENT_TYPE, "image/png")]), "download.png");
    assert_eq!(name("https://example.com/f", &[(CONTENT_DISPOSITION, "attachment; filename=notes"), (CONTENT_TYPE, "text/plain")]), "notes.txt");
}

#[test]
fn a_scripts_name_takes_the_types_extension() {
    assert_eq!(name("https://example.com/download.php?id=9", &[(CONTENT_TYPE, "application/zip")]), "download.zip");
    assert_eq!(name("https://example.com/Get.ASPX", &[(CONTENT_TYPE, "application/x-7z-compressed")]), "Get.7z");
    assert_eq!(name("https://example.com/file.asp", &[(CONTENT_TYPE, "video/mp4")]), "file.mp4");
    assert_eq!(name("https://example.com/index.html", &[(CONTENT_TYPE, "application/pdf")]), "index.pdf");
}

#[test]
fn a_name_that_already_fits_is_kept() {
    assert_eq!(name("https://example.com/setup.exe", &[(CONTENT_TYPE, "application/octet-stream")]), "setup.exe");
    assert_eq!(name("https://example.com/a.tar.gz", &[(CONTENT_TYPE, "application/gzip")]), "a.tar.gz");
    assert_eq!(name("https://example.com/page.html", &[(CONTENT_TYPE, "text/html")]), "page.html");
    assert_eq!(name("https://example.com/page.php", &[(CONTENT_TYPE, "text/html; charset=utf-8")]), "page.html");
    // A type that says nothing, or one not known, leaves the name alone.
    assert_eq!(name("https://example.com/get", &[(CONTENT_TYPE, "application/octet-stream")]), "get");
    assert_eq!(name("https://example.com/get", &[(CONTENT_TYPE, "application/x-unknown-thing")]), "get");
    assert_eq!(name("https://example.com/download.php", &[]), "download.php");
    // A name the server chose keeps its extension: only one taken from the address may name a script.
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="notes.html""#), (CONTENT_TYPE, "text/plain")]), "notes.html");
    assert_eq!(name("https://example.com/x.php", &[(CONTENT_DISPOSITION, "attachment; filename=run.pl"), (CONTENT_TYPE, "application/zip")]), "run.pl");
}

#[test]
fn a_quoted_name_is_kept_whole() {
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="a;b.pdf""#)]), "a;b.pdf");
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="Q1; final.pdf"; size=10"#)]), "Q1; final.pdf");
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="say \"hi\".txt""#)]), "say _hi_.txt");
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"inline; filename="a=b.zip""#)]), "a=b.zip");
    // A backslash before anything but a quote or a backslash stays (an old Windows path), and sanitizing makes it "_".
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="C:\Users\a.pdf""#)]), "C__Users_a.pdf");
    // filename* still wins over filename, wherever it stands.
    assert_eq!(name("https://example.com/x", &[(CONTENT_DISPOSITION, r#"attachment; filename="x;y.pdf"; filename*=UTF-8''r%C3%A9sum%C3%A9.pdf"#)]), "résumé.pdf");
}
