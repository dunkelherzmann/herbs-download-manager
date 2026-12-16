//! What `Manager::add` keeps for a new download before it starts (SPECIFICATION.md Part I §22 for a zip's picks).

mod common;

use std::io::{Cursor, Write};

use hd_core::addflow::{AddSession, PendingLink, Step};
use hd_core::manager::Manager;
use hd_mock::{MockFile, MockServer, pattern};

#[test]
fn a_pick_added_unstarted_already_has_its_place() {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (i, name) in ["a.jpg", "b.jpg"].iter().enumerate() {
        w.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
        w.write_all(&pattern(20_000, i as u8)).unwrap();
    }
    let zip = w.finish().unwrap().into_inner();
    let size = zip.len() as u64;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/photos.zip", MockFile::new(zip));
    let dir = common::Scratch::new("add-new-pick-place");
    let files = dir.join("files");
    std::fs::create_dir_all(&files).unwrap();
    let m = Manager::open(&dir).unwrap();
    let l = m.list_zip(&s.url("/photos.zip"), size).unwrap();

    let link = PendingLink { url: s.url("/photos.zip"), name: Some("photos.zip".into()), size: Some(size), zip: Some(l.pick(&[1])), ..Default::default() };
    let mut session = AddSession::new(&m, vec![link], &files, 4, false);
    assert!(matches!(session.step(&m), Step::Done(_)));
    let r = m.rows().into_iter().max_by_key(|r| r.id).unwrap();
    // Not started, its smaller zip's name is already its own: Show in Folder and a later clash both see it.
    assert_eq!(r.path.as_deref(), Some(files.join("photos.zip").as_path()));
}
