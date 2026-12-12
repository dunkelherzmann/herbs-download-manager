//! Unpacking a finished archive (SPECIFICATION.md §20): every format from real files made by the Mac's archivers
//! (tests/fixtures/unpack/make.sh), and the safety rules on archives written here to break them.

mod common;

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use common::Scratch;
use hd_core::unpack::{self, Failure, Limits, Options, Plan, Set, Unpacked};

fn fixture(name: &str) -> PathBuf {
    hd_core::test_crate_dir().join("tests/fixtures/unpack").join(name)
}

/// A scratch folder with these fixtures copied in.
fn scratch(label: &str, names: &[&str]) -> Scratch {
    let dir = Scratch::new(&format!("unpack-{label}"));
    for n in names {
        std::fs::copy(fixture(n), dir.join(n)).unwrap();
    }
    dir
}

fn ready(path: &Path) -> Set {
    match unpack::plan(path, &[]) {
        Plan::Ready(set) => set,
        other => panic!("{} not ready: {other:?}", path.display()),
    }
}

fn run(path: &Path, options: &Options) -> Result<Unpacked, Failure> {
    unpack::unpack(&ready(path), options, &mut |_| {})
}

/// The files under `folder`, as "a/b.txt", sorted.
fn listing(folder: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                out.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(folder, folder, &mut out);
    out.sort();
    out
}

/// What's in the scratch folder beside the archives: nothing a failure left behind.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn check_album(u: &Unpacked, folder: &str) {
    assert_eq!(u.folder.file_name().unwrap(), folder);
    assert_eq!(listing(&u.folder), ["hello.txt", "sub/run.sh"]);
    assert_eq!(std::fs::read_to_string(u.folder.join("hello.txt")).unwrap(), "hello from the archive\n");
    assert_eq!(u.files.len(), 2);
    assert!(u.files.iter().all(|f| f.starts_with(&u.folder) && f.is_file()), "{:?}", u.files);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| std::fs::metadata(u.folder.join(p)).unwrap().permissions().mode();
        assert_ne!(mode("sub/run.sh") & 0o111, 0, "the script keeps its x bit");
        assert_eq!(mode("hello.txt") & 0o111, 0);
    }
}

#[test]
fn every_format_unpacks_into_a_folder_beside_it() {
    let loose = ["loose.zip", "loose.7z", "loose.tar"];
    let album = ["album.zip", "album.7z", "album.tar.gz", "album.tar.bz2", "album.tar.xz", "album.tar.zst"];
    for name in loose.iter().chain(&album) {
        let dir = scratch(&format!("format-{name}"), &[name]);
        let u = run(&dir.join(name), &Options::default()).unwrap_or_else(|f| panic!("{name}: {f:?}"));
        // Loose files go into a folder named after the archive; one folder at the top moves out as it is.
        check_album(&u, if loose.contains(name) { "loose" } else { "Album" });
        assert!(u.left_out.is_empty(), "{name}: {:?}", u.left_out);
        assert_eq!(u.text(), format!("Finished · unpacked into {}", u.folder.file_name().unwrap().to_string_lossy()));
        assert!(dir.join(name).is_file(), "the archive stays");
        assert_eq!(names_in(&dir).len(), 2, "{name}: {:?}", names_in(&dir));
    }
}

#[test]
fn a_taken_name_gets_a_number() {
    let dir = scratch("taken", &["loose.zip", "album.tar.gz"]);
    let names: Vec<_> = (0..3).map(|_| run(&dir.join("loose.zip"), &Options::default()).unwrap().folder).collect();
    assert_eq!(names, [dir.join("loose"), dir.join("loose 2"), dir.join("loose 3")]);
    let a = run(&dir.join("album.tar.gz"), &Options::default()).unwrap();
    let b = run(&dir.join("album.tar.gz"), &Options::default()).unwrap();
    assert_eq!((a.folder, b.folder.clone()), (dir.join("Album"), dir.join("Album 2")));
    check_album(&b, "Album 2");
}

#[test]
fn progress_climbs_to_the_end() {
    let dir = scratch("progress", &["big.7z.001", "big.7z.002", "big.7z.003"]);
    let mut seen = Vec::new();
    unpack::unpack(&ready(&dir.join("big.7z.001")), &Options::default(), &mut |p| seen.push(p)).unwrap();
    assert!(seen.len() > 3, "{seen:?}");
    assert!(seen.windows(2).all(|w| w[0] < w[1]), "{seen:?}");
    assert!(*seen.last().unwrap() >= 90 && *seen.last().unwrap() <= 100, "{seen:?}");
    assert_eq!(unpack::progress_text(45), "Unpacking 45%");
}

// --- Names that would leave the folder, and links ---

fn zip_with(entries: &[(&str, &[u8])], links: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in entries {
        w.start_file(*name, opts).unwrap();
        w.write_all(data).unwrap();
    }
    for (name, target) in links {
        w.add_symlink(*name, *target, opts).unwrap();
    }
    w.finish().unwrap().into_inner()
}

/// A tar whose names are written byte for byte, as the tar crate's own writer won't write `..`.
fn tar_with(entries: &[(&str, &[u8])], links: &[(&str, &str)]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    let mut raw = |name: &str, data: &[u8], kind: tar::EntryType, target: Option<&str>| {
        let mut h = tar::Header::new_old();
        let old = h.as_old_mut();
        old.name[..name.len()].copy_from_slice(name.as_bytes());
        if let Some(t) = target {
            old.linkname[..t.len()].copy_from_slice(t.as_bytes());
        }
        h.set_entry_type(kind);
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append(&h, data).unwrap();
    };
    for (name, data) in entries {
        raw(name, data, tar::EntryType::Regular, None);
    }
    for (name, target) in links {
        raw(name, b"", tar::EntryType::Symlink, Some(target));
        raw(&format!("{name}.hard"), b"", tar::EntryType::Link, Some(target));
    }
    b.into_inner().unwrap()
}

fn seven_with(entries: &[(&str, &[u8])], password: Option<&str>, lock_names: bool) -> Vec<u8> {
    let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    if let Some(p) = password {
        w.set_content_methods(vec![
            sevenz_rust2::encoder_options::AesEncoderOptions::new(p.into()).into(),
            sevenz_rust2::EncoderConfiguration::new(sevenz_rust2::EncoderMethod::LZMA2),
        ]);
        w.set_encrypt_header(lock_names);
    }
    for (name, data) in entries {
        w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(name), Some(*data)).unwrap();
    }
    w.finish().unwrap().into_inner()
}

const ESCAPING: &[&str] = &["../evil.txt", "/abs.txt", "\\abs2.txt", "C:\\drive.txt", "c:drive2.txt", "ok.txt:stream", "a/../../up.txt", "sub\\..\\..\\up2.txt"];

#[test]
fn names_that_leave_the_folder_are_left_out_in_every_format() {
    let mut entries: Vec<(&str, &[u8])> = ESCAPING.iter().map(|n| (*n, b"bad".as_slice())).collect();
    entries.push(("ok/../fine.txt", b"fine"));
    entries.push(("dir\\inner.txt", b"inner"));
    let archives = [("bad.zip", zip_with(&entries, &[])), ("bad.tar", tar_with(&entries, &[])), ("bad.7z", seven_with(&entries, None, false))];
    for (name, bytes) in archives {
        let outer = Scratch::new(&format!("unpack-escape-{name}"));
        let dir = outer.join("in");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(name), bytes).unwrap();
        let u = run(&dir.join(name), &Options::default()).unwrap_or_else(|f| panic!("{name}: {f:?}"));
        assert_eq!(listing(&u.folder), ["dir/inner.txt", "fine.txt"], "{name}");
        let mut left: Vec<&str> = u.left_out.iter().map(String::as_str).collect();
        left.sort();
        let mut want = ESCAPING.to_vec();
        want.sort();
        // Each format may tidy a name it reads ("/abs.txt"); every one of them is left out all the same.
        assert_eq!(left.len(), want.len(), "{name}: {left:?}");
        // Nothing landed outside: not beside the archive, not above it, not at the top of the disk.
        assert_eq!(names_in(&dir), ["bad", name], "{name}");
        assert_eq!(names_in(&outer), ["in"], "{name}");
        assert!(!Path::new("/abs.txt").exists());
    }
}

#[test]
fn links_are_not_made() {
    let entries: &[(&str, &[u8])] = &[("real.txt", b"real")];
    let links = &[("link", "/etc/passwd"), ("up", "../../x")];
    for (name, bytes) in [("links.zip", zip_with(entries, links)), ("links.tar", tar_with(entries, links))] {
        let dir = Scratch::new(&format!("unpack-links-{name}"));
        std::fs::write(dir.join(name), bytes).unwrap();
        let u = run(&dir.join(name), &Options::default()).unwrap();
        assert_eq!(listing(&u.folder), ["real.txt"], "{name}");
        assert!(u.left_out.iter().any(|l| l == "link") && u.left_out.iter().any(|l| l.starts_with("up")), "{name}: {:?}", u.left_out);
        let made: Vec<_> = std::fs::read_dir(&u.folder).unwrap().flatten().filter(|e| e.file_type().unwrap().is_symlink()).collect();
        assert!(made.is_empty(), "{name}");
    }
}

#[test]
fn the_inside_check_by_itself() {
    use unpack::safety::inside;
    for bad in ESCAPING.iter().chain(&["", ".", "..", "./", "a/..", "a\0b", "//server/share"]) {
        assert_eq!(inside(bad), None, "{bad:?}");
    }
    assert_eq!(inside("a/./b//c"), Some(vec!["a".into(), "b".into(), "c".into()]));
    assert_eq!(inside("a/b/../c"), Some(vec!["a".into(), "c".into()]));
    assert_eq!(inside("a\\b"), Some(vec!["a".into(), "b".into()]));
}

// --- Limits: bombs, the disk, too many entries ---

fn assert_stopped(dir: &Path, name: &str, result: Result<Unpacked, Failure>, want: Failure) {
    assert_eq!(result, Err(want), "{name}");
    assert_eq!(names_in(dir), [name], "what was unpacked is removed; the archive stays");
}

#[test]
fn a_bomb_is_stopped_and_cleaned_up() {
    let zeros = vec![0u8; 20_000_000];
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    w.start_file("a.bin", opts).unwrap();
    w.write_all(&zeros).unwrap();
    w.start_file("b.bin", opts).unwrap();
    w.write_all(&zeros).unwrap();
    let bytes = w.finish().unwrap().into_inner();
    // 40 MB from a few dozen KB: past 100 times its size, and past a floor of 1 MB.
    let most = (bytes.len() as u64 * 100).max(1_000_000);
    assert!(most < 40_000_000, "{most}");
    let dir = Scratch::new("unpack-bomb");
    std::fs::write(dir.join("bomb.zip"), bytes).unwrap();
    let limits = Limits { floor: 1_000_000, ..Limits::default() };
    let result = run(&dir.join("bomb.zip"), &Options { limits, ..Options::default() });
    assert_stopped(&dir, "bomb.zip", result, Failure::TooBig(most));
    assert_eq!(Failure::TooBig(10_000_000_000).message("Photos.zip"), "Unpacking stopped: the archive Photos.zip would unpack to more than 10 GB. If you trust it, use another app");
    // Past 100 times its size but under the floor: it unpacks.
    let limits = Limits { floor: 50_000_000, ..Limits::default() };
    let u = run(&dir.join("bomb.zip"), &Options { limits, ..Options::default() }).unwrap();
    assert_eq!(listing(&u.folder), ["a.bin", "b.bin"]);
}

#[test]
fn the_disk_keeps_its_reserve() {
    let dir = scratch("space", &["big.7z.001", "big.7z.002", "big.7z.003"]);
    // 100 KB free less a 0 reserve: the 300 KB inside doesn't fit.
    let limits = Limits { free: Some(100_000), reserve: 0, ..Limits::default() };
    let result = unpack::unpack(&ready(&dir.join("big.7z.001")), &Options { limits, ..Options::default() }, &mut |_| {});
    assert_eq!(result, Err(Failure::NoSpace));
    assert_eq!(names_in(&dir), ["big.7z.001", "big.7z.002", "big.7z.003"]);
    // 1.4 GB free: less the 1 GB reserve, it fits.
    let limits = Limits { free: Some(1_400_000_000), ..Limits::default() };
    unpack::unpack(&ready(&dir.join("big.7z.001")), &Options { limits, ..Options::default() }, &mut |_| {}).unwrap();
    // 1.0001 GB free: only the reserve is left.
    let limits = Limits { free: Some(1_000_100_000), ..Limits::default() };
    let result = unpack::unpack(&ready(&dir.join("big.7z.001")), &Options { limits, ..Options::default() }, &mut |_| {});
    assert_eq!(result, Err(Failure::NoSpace));
    assert_eq!(Failure::NoSpace.message("Photos.zip"), "Not enough space: free some, then unpack Photos.zip");
}

#[test]
fn too_many_entries_stop() {
    for name in ["loose.zip", "loose.7z", "album.tar.gz"] {
        let dir = scratch(&format!("entries-{name}"), &[name]);
        let limits = Limits { entries: 2, ..Limits::default() };
        assert_stopped(&dir, name, run(&dir.join(name), &Options { limits, ..Options::default() }), Failure::TooManyEntries(2));
        let limits = Limits { entries: 4, ..Limits::default() };
        run(&dir.join(name), &Options { limits, ..Options::default() }).unwrap();
    }
    assert_eq!(Failure::TooManyEntries(100_000).message("Photos.zip"), "Unpacking stopped: the archive Photos.zip holds more than 100000 files. If you trust it, use another app");
}

// --- Passwords ---

/// No password, then three wrong ones, then the right one, as the row asks.
fn password_round(dir: &Path, name: &str) -> Unpacked {
    let path = dir.join(name);
    assert_stopped(dir, name, run(&path, &Options::default()), Failure::NeedsPassword);
    for _ in 0..unpack::PASSWORD_TRIES {
        assert_stopped(dir, name, run(&path, &Options { password: Some("wrong"), ..Options::default() }), Failure::WrongPassword);
    }
    run(&path, &Options { password: Some("secret"), ..Options::default() }).unwrap_or_else(|f| panic!("{name}: {f:?}"))
}

#[test]
fn locked_zips_ask_for_their_password() {
    for name in ["locked-aes.zip", "locked-zipcrypto.zip"] {
        let dir = scratch(&format!("password-{name}"), &[name]);
        check_album(&password_round(&dir, name), "Album");
    }
    assert_eq!(Failure::NeedsPassword.message("Photos.zip"), "Photos.zip needs a password");
    assert_eq!(Failure::WrongPassword.message("Photos.zip"), "Wrong password");
    for f in [Failure::Damaged, Failure::Unsupported, Failure::NoSpace, Failure::TooBig(1), Failure::TooManyEntries(1), Failure::Io("x".into())] {
        let text = f.message("Photos.zip");
        assert!(text.contains(" Photos.zip") && !text.starts_with("Photos.zip"), "{text}");
    }
}

#[test]
fn locked_7z_asks_for_its_password() {
    for lock_names in [false, true] {
        let name = if lock_names { "names.7z" } else { "content.7z" };
        let dir = Scratch::new(&format!("unpack-password-{name}"));
        std::fs::write(dir.join(name), seven_with(&[("a.txt", b"one"), ("b/c.txt", b"two")], Some("secret"), lock_names)).unwrap();
        let u = password_round(&dir, name);
        assert_eq!(listing(&u.folder), ["a.txt", "b/c.txt"], "{name}");
    }
}

#[test]
fn a_password_on_an_open_archive_is_ignored() {
    let dir = scratch("password-open", &["loose.zip"]);
    run(&dir.join("loose.zip"), &Options { password: Some("anything"), ..Options::default() }).unwrap();
}

// --- Split sets, spanned ZIPs, RAR, damage ---

#[test]
fn a_split_7z_waits_for_its_parts_then_unpacks() {
    let dir = scratch("split", &["big.7z.001", "big.7z.003"]);
    let part = |n: &str| dir.join(n);
    // Part 2 missing, part 4 still downloading.
    let plan = unpack::plan(&part("big.7z.003"), &["big.7z.004".into()]);
    assert_eq!(plan, Plan::Waiting(vec![2, 4]));
    assert_eq!(plan.waiting_text().unwrap(), "Waiting for parts 2 and 4");
    assert_eq!(unpack::plan(&part("big.7z.001"), &[]).waiting_text().unwrap(), "Waiting for part 2");
    // Part 2 arrives but is still being written.
    std::fs::copy(fixture("big.7z.002"), part("big.7z.002")).unwrap();
    assert_eq!(unpack::plan(&part("big.7z.001"), &["big.7z.002".into()]), Plan::Waiting(vec![2]));
    assert_eq!(Plan::Waiting(vec![2, 3, 4]).waiting_text().unwrap(), "Waiting for parts 2, 3 and 4");
    // All there: any part names the set, from its first.
    let set = ready(&part("big.7z.002"));
    assert_eq!(set.parts, [part("big.7z.001"), part("big.7z.002"), part("big.7z.003")]);
    assert_eq!(set.name(), "big.7z.001");
    let u = unpack::unpack(&set, &Options::default(), &mut |_| {}).unwrap();
    assert_eq!(u.folder, dir.join("Big"));
    assert_eq!(listing(&u.folder), ["end.txt", "noise.bin"]);
    assert_eq!(std::fs::metadata(u.folder.join("noise.bin")).unwrap().len(), 300_000);
}

#[test]
fn a_split_7z_finds_a_part_missing_beside_it_among_the_lists_other_folders() {
    // Part 1 stayed in Downloads while parts 2 and 3 moved to Archives (§21): each is read where it is.
    let here = scratch("split-apart-here", &["big.7z.002", "big.7z.003"]);
    let there = scratch("split-apart-there", &["big.7z.001", "big.7z.002"]);
    let elsewhere = [there.join("big.7z.001"), there.join("big.7z.002"), there.join("notes.txt")];
    let Plan::Ready(set) = unpack::plan_among(&here.join("big.7z.003"), &[], &elsewhere) else { panic!("not ready") };
    // A part beside it wins over a same-named one elsewhere: only the missing number comes from the list.
    assert_eq!(set.parts, [there.join("big.7z.001"), here.join("big.7z.002"), here.join("big.7z.003")]);
    let u = unpack::unpack(&set, &Options::default(), &mut |_| {}).unwrap();
    assert_eq!(u.folder, there.join("Big"), "beside its first part");
    assert_eq!(listing(&u.folder), ["end.txt", "noise.bin"]);
    // A part still downloading is waited for, even when one of that number lies finished elsewhere.
    assert_eq!(unpack::plan_among(&here.join("big.7z.003"), &["big.7z.001".into()], &elsewhere), Plan::Waiting(vec![1]));
    // And with none of its number anywhere, it waits as before.
    // A part of another archive is no part of this one.
    let other = [there.join("small.7z.001"), there.join("big.7z.002")];
    assert_eq!(unpack::plan_among(&here.join("big.7z.003"), &[], &other), Plan::Waiting(vec![1]));
}

#[test]
fn odd_part_names_dont_make_a_set() {
    let dir = scratch("split-odd", &["big.7z.001"]);
    // A huge part number from a server is no part: the plan doesn't count up to it.
    let started = std::time::Instant::now();
    assert!(matches!(unpack::plan(&dir.join("big.7z.001"), &["big.7z.4000000000".into()]), Plan::Ready(_)));
    assert_eq!(unpack::plan(&dir.join("big.7z.4000000000"), &[]), Plan::NotArchive);
    assert!(started.elapsed().as_secs() < 1);
    // A second spelling of part 1 isn't joined in.
    for n in ["big.7z.002", "big.7z.003"] {
        std::fs::copy(fixture(n), dir.join(n)).unwrap();
    }
    std::fs::write(dir.join("big.7z.01"), b"x").unwrap();
    std::fs::write(dir.join("big.7z.0001"), b"x").unwrap();
    assert_eq!(ready(&dir.join("big.7z.001")).parts.len(), 3);
    assert_eq!(unpack::plan(&dir.join("big.7z.01"), &[]), Plan::NotArchive);
    std::fs::write(dir.join("big.7z.000"), b"x").unwrap();
    assert_eq!(unpack::plan(&dir.join("big.7z.000"), &[]), Plan::NotArchive);
    assert_eq!(ready(&dir.join("big.7z.001")).parts.len(), 3);
    // Its password never shows in a log.
    let shown = format!("{:?}", Options { password: Some("secret"), ..Options::default() });
    assert!(!shown.contains("secret") && shown.contains("password: Some(\"***\")"), "{shown}");
}

#[test]
fn spanned_zips_stay_packed_and_rar_is_named() {
    let dir = Scratch::new("unpack-spanned");
    for n in ["Photos.z01", "Photos.zip", "Movie.part1.rar", "Movie.part2.rar", "Old.rar", "notes.txt", "Photos.7z"] {
        std::fs::write(dir.join(n), b"x").unwrap();
    }
    assert_eq!(unpack::plan(&dir.join("Photos.z01"), &[]), Plan::Packed);
    assert_eq!(unpack::plan(&dir.join("Photos.zip"), &[]), Plan::Packed);
    assert_eq!(unpack::plan(&dir.join("notes.txt"), &[]), Plan::NotArchive);
    for rar in ["Movie.part1.rar", "Old.rar"] {
        let set = ready(&dir.join(rar));
        assert_eq!(unpack::unpack(&set, &Options::default(), &mut |_| {}), Err(Failure::Unsupported));
        assert_eq!(Failure::Unsupported.message(&set.name()), format!("The archive {rar} uses a kind of compression Herb's DM can't read: open it with another app"));
    }
    assert_eq!(ready(&dir.join("Movie.part2.rar")).stem, "Movie");
    assert_eq!(ready(&dir.join("Photos.7z")).stem, "Photos");
}

#[test]
fn a_damaged_archive_is_named_and_kept() {
    for name in ["album.zip", "album.7z", "album.tar.gz", "album.tar.xz", "album.tar.zst", "album.tar.bz2", "loose.tar"] {
        let dir = Scratch::new(&format!("unpack-damaged-{name}"));
        let mut bytes = std::fs::read(fixture(name)).unwrap();
        // Cut, then scramble what's left of the middle.
        bytes.truncate(bytes.len() * 2 / 3);
        let mid = bytes.len() / 2;
        for b in &mut bytes[mid - 20..mid + 20] {
            *b ^= 0x5a;
        }
        std::fs::write(dir.join(name), &bytes).unwrap();
        assert_stopped(&dir, name, run(&dir.join(name), &Options::default()), Failure::Damaged);
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), bytes, "{name}: left as it was");
    }
    assert_eq!(Failure::Damaged.message("Photos.zip"), "The archive Photos.zip is damaged. Restart to download it again");
}

// --- The from-the-internet mark ---

#[cfg(target_os = "macos")]
#[test]
fn every_file_gets_the_downloads_mark() {
    let dir = scratch("mark", &["album.tar.gz"]);
    let options = Options { origin: Some(("https://example.com/album.tar.gz", Some("https://example.com/"))), ..Options::default() };
    let u = run(&dir.join("album.tar.gz"), &options).unwrap();
    for f in &u.files {
        let out = std::process::Command::new("/usr/bin/xattr").arg("-p").arg("com.apple.quarantine").arg(f).output().unwrap();
        assert!(out.status.success(), "{} has no quarantine mark", f.display());
    }
}

#[cfg(windows)]
#[test]
fn every_file_gets_the_downloads_mark() {
    let dir = scratch("mark", &["album.tar.gz"]);
    let options = Options { origin: Some(("https://example.com/album.tar.gz", Some("https://example.com/"))), ..Options::default() };
    let u = run(&dir.join("album.tar.gz"), &options).unwrap();
    for f in &u.files {
        let zone = std::fs::read_to_string(format!("{}:Zone.Identifier", f.display())).unwrap();
        assert!(zone.contains("ZoneId=3"), "{}: {zone}", f.display());
    }
}

// --- What each failure is called: unknown methods, damage with a password ---

/// Bytes that don't shrink, so a byte changed in their middle lands in the packed data, not a header.
fn noise(len: usize) -> Vec<u8> {
    let mut x: u32 = 0x9e37_79b9;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

/// `bytes` with every `from` replaced by `to`, which must be there.
fn patched(mut bytes: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut found = 0;
    let mut i = 0;
    while i + from.len() <= bytes.len() {
        if &bytes[i..i + from.len()] == from {
            bytes[i..i + from.len()].copy_from_slice(to);
            found += 1;
            i += from.len();
        } else {
            i += 1;
        }
    }
    assert!(found > 0, "{from:x?} not found");
    bytes
}

/// A one-file 7z written byte for byte, its header unpacked so the method's id can be one no reader knows: the
/// 7z writer only writes methods it can read, and packs its header.
fn seven_by_hand(method: u8, data: &[u8]) -> Vec<u8> {
    assert!(data.len() < 0x80);
    let crc = |b: &[u8]| {
        let mut c = flate2::Crc::new();
        c.update(b);
        c.sum()
    };
    let mut header = vec![0x01, 0x04];
    // Pack info: at 0, one stream of data.len() bytes.
    header.extend([0x06, 0x00, 0x01, 0x09, data.len() as u8, 0x00]);
    // One folder, one simple coder with a one-byte id, unpacking to data.len() bytes.
    header.extend([0x07, 0x0b, 0x01, 0x00, 0x01, 0x01, method, 0x0c, data.len() as u8, 0x00]);
    // Its one stream's CRC.
    header.extend([0x08, 0x0a, 0x01]);
    header.extend(crc(data).to_le_bytes());
    header.extend([0x00, 0x00]);
    // One file, "a.txt" in UTF-16.
    let name: Vec<u8> = "a.txt\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    header.extend([0x05, 0x01, 0x11, name.len() as u8 + 1, 0x00]);
    header.extend(&name);
    header.extend([0x00, 0x00]);
    let mut start = Vec::new();
    start.extend((data.len() as u64).to_le_bytes());
    start.extend((header.len() as u64).to_le_bytes());
    start.extend(crc(&header).to_le_bytes());
    let mut out = vec![b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, 0x00, 0x04];
    out.extend(crc(&start).to_le_bytes());
    out.extend(start);
    out.extend(data);
    out.extend(header);
    out
}

#[test]
fn a_method_no_reader_knows_is_unsupported() {
    // A stored ZIP entry relabelled with method 77, which no one defined.
    let stored = zip_with(&[("a.txt", b"hello")], &[]);
    let mut zip_77 = stored;
    for sig in [&b"PK\x03\x04"[..], b"PK\x01\x02"] {
        let at = zip_77.windows(4).position(|w| w == sig).unwrap();
        let field = at + if sig[2] == 3 { 8 } else { 10 };
        zip_77[field..field + 2].copy_from_slice(&77u16.to_le_bytes());
    }
    // An AES field one byte short: a ZIP the reader can't follow, though nothing in it is locked.
    let mut opts = zip::write::FullFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    opts.add_extra_field(0x7a7a, [1, 2, 3, 4, 5, 6], false).unwrap();
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("a.txt", opts).unwrap();
    w.write_all(b"hello").unwrap();
    let short_aes = patched(w.finish().unwrap().into_inner(), &[0x7a, 0x7a, 6, 0], &[0x01, 0x99, 6, 0]);
    // The hand-made 7z reads with method 0 (copy), so only its method's id is at fault with 0x7f.
    let dir = Scratch::new("unpack-unknown-method");
    std::fs::write(dir.join("copy.7z"), seven_by_hand(0x00, b"hello")).unwrap();
    let u = run(&dir.join("copy.7z"), &Options::default()).unwrap();
    assert_eq!(std::fs::read_to_string(u.folder.join("a.txt")).unwrap(), "hello");
    for (name, bytes) in [("unknown.zip", zip_77), ("short-aes.zip", short_aes), ("unknown.7z", seven_by_hand(0x7f, b"hello"))] {
        let dir = Scratch::new(&format!("unpack-unsupported-{name}"));
        std::fs::write(dir.join(name), bytes).unwrap();
        assert_stopped(&dir, name, run(&dir.join(name), &Options::default()), Failure::Unsupported);
        // A password changes nothing: it isn't the password's fault.
        assert_stopped(&dir, name, run(&dir.join(name), &Options { password: Some("secret"), ..Options::default() }), Failure::Unsupported);
    }
    assert_eq!(Failure::Unsupported.message("Photos.7z"), "The archive Photos.7z uses a kind of compression Herb's DM can't read: open it with another app");
}

/// `bytes` with one byte in the middle changed.
fn flipped(mut bytes: Vec<u8>) -> Vec<u8> {
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xff;
    bytes
}

#[test]
fn damage_is_the_passwords_fault_only_when_there_is_one() {
    let data = noise(64 * 1024);
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let zip_of = |opts: zip::write::SimpleFileOptions| {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("noise.bin", opts).unwrap();
        w.write_all(&data).unwrap();
        w.finish().unwrap().into_inner()
    };
    let open_zip = flipped(zip_of(stored));
    let locked_zip = flipped(zip_of(stored.with_aes_encryption(zip::AesMode::Aes256, "secret")));
    let open_7z = flipped(seven_with(&[("noise.bin", &data)], None, false));
    for (name, bytes, want) in [
        ("open.zip", open_zip, Failure::Damaged),
        ("open.7z", open_7z, Failure::Damaged),
        // The right password and still damaged: what the row can say is that the password didn't open it.
        ("locked.zip", locked_zip, Failure::WrongPassword),
    ] {
        let dir = Scratch::new(&format!("unpack-damaged-password-{name}"));
        std::fs::write(dir.join(name), bytes).unwrap();
        assert_stopped(&dir, name, run(&dir.join(name), &Options { password: Some("secret"), ..Options::default() }), want);
    }
}

#[test]
fn a_locked_7z_that_starts_with_a_folder_is_still_locked() {
    let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    w.set_content_methods(vec![
        sevenz_rust2::encoder_options::AesEncoderOptions::new("secret".into()).into(),
        sevenz_rust2::EncoderConfiguration::new(sevenz_rust2::EncoderMethod::LZMA2),
    ]);
    w.set_encrypt_header(false);
    w.push_archive_entry::<&[u8]>(sevenz_rust2::ArchiveEntry::new_directory("first"), None).unwrap();
    w.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file("first/a.txt"), Some(&b"one"[..])).unwrap();
    let dir = Scratch::new("unpack-password-folder-first");
    std::fs::write(dir.join("folder.7z"), w.finish().unwrap().into_inner()).unwrap();
    let u = password_round(&dir, "folder.7z");
    assert_eq!(listing(&u.folder), ["a.txt"]);
}

// --- 7z entries' attributes ---

#[test]
fn a_7z_entrys_attributes_say_link_or_runnable() {
    const UNIX: u32 = 0x8000;
    const REPARSE: u32 = 0x400;
    let entries: &[(&str, Option<u32>, &[u8])] = &[
        ("plain.txt", None, b"plain"),
        ("tool.sh", Some(UNIX | 0o100755 << 16), b"#!/bin/sh\n"),
        ("notes.txt", Some(UNIX | 0o100644 << 16), b"notes"),
        // Unix bits with no 0x8000 to say they are there: not read.
        ("unmarked.sh", Some(0o100755 << 16), b"#!/bin/sh\n"),
        ("unmarked-link", Some(0o120777 << 16), b"not a link"),
        ("unix-link", Some(UNIX | 0o120777 << 16), b"/etc/passwd"),
        ("windows-link", Some(REPARSE), b"C:\\Windows"),
    ];
    let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
    for (name, attributes, data) in entries {
        let mut e = sevenz_rust2::ArchiveEntry::new_file(name);
        if let Some(a) = attributes {
            e.has_windows_attributes = true;
            e.windows_attributes = *a;
        }
        w.push_archive_entry(e, Some(*data)).unwrap();
    }
    let dir = Scratch::new("unpack-7z-attributes");
    std::fs::write(dir.join("attributes.7z"), w.finish().unwrap().into_inner()).unwrap();
    let u = run(&dir.join("attributes.7z"), &Options::default()).unwrap();
    assert_eq!(listing(&u.folder), ["notes.txt", "plain.txt", "tool.sh", "unmarked-link", "unmarked.sh"]);
    let mut left = u.left_out.clone();
    left.sort();
    assert_eq!(left, ["unix-link", "windows-link"]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let runs = |p: &str| std::fs::metadata(u.folder.join(p)).unwrap().permissions().mode() & 0o111 != 0;
        assert_eq!(["plain.txt", "tool.sh", "notes.txt", "unmarked.sh"].map(runs), [false, true, false, false]);
    }
}

// --- Folders already there ---

#[test]
fn a_hidden_folder_left_from_before_is_passed_by() {
    let dir = scratch("hidden-taken", &["loose.zip"]);
    let old = dir.join(".loose.unpacking");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("kept.txt"), b"kept").unwrap();
    let u = run(&dir.join("loose.zip"), &Options::default()).unwrap();
    check_album(&u, "loose");
    assert_eq!(names_in(&dir), [".loose.unpacking", "loose", "loose.zip"]);
    assert_eq!(names_in(&old), ["kept.txt"]);
}

#[cfg(unix)]
#[test]
fn a_folder_it_cant_write_in_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("read-only", &["loose.zip"]);
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = run(&dir.join("loose.zip"), &Options::default());
    std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    // The system's own reason, not a search for a free name.
    match result {
        Err(Failure::Io(e)) => assert!(e.contains("ermission"), "{e}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(names_in(&dir), ["loose.zip"]);
}

#[test]
fn the_names_run_out_at_ten_thousand() {
    let dir = scratch("names-run-out", &["loose.zip"]);
    std::fs::create_dir(dir.join("loose")).unwrap();
    for n in 2..10_000 {
        std::fs::create_dir(dir.join(format!("loose {n}"))).unwrap();
    }
    let u = run(&dir.join("loose.zip"), &Options::default()).unwrap();
    assert_eq!(u.folder, dir.join("loose 10000"));
    match run(&dir.join("loose.zip"), &Options::default()) {
        Err(Failure::Io(e)) => assert_eq!(e, "no free name"),
        other => panic!("{other:?}"),
    }
    assert!(!names_in(&dir).iter().any(|n| n.starts_with('.')), "the hidden folder is removed");
}

// --- Split sets beside others ---

#[test]
fn another_sets_parts_dont_count() {
    let dir = scratch("split-beside", &["big.7z.001", "big.7z.002", "big.7z.003"]);
    std::fs::write(dir.join("other.7z.004"), b"x").unwrap();
    let plan = unpack::plan(&dir.join("big.7z.001"), &["other.7z.005".into()]);
    let Plan::Ready(set) = plan else { panic!("{plan:?}") };
    assert_eq!(set.parts.len(), 3);
    assert_eq!(set.stem, "big");
}

/// Each failure names its cause and the next step (product.md, Predictable apps); the password ones are asked for.
/// The name never comes first but after a space, so Android's row can leave it out (§20, P6): "The archive is damaged."
#[test]
fn a_failure_says_what_to_do_next() {
    assert_eq!(Failure::Io("Permission denied".into()).message("Photos.zip"), "Couldn't unpack Photos.zip: Permission denied. Unpack tries again");
    // A reason that ends its own sentence isn't given a second period.
    assert_eq!(Failure::Io("Disk full.".into()).message("Photos.zip"), "Couldn't unpack Photos.zip: Disk full. Unpack tries again");
    assert_eq!(Failure::NeedsPassword.message("Photos.zip"), "Photos.zip needs a password");
    assert_eq!(Failure::WrongPassword.message("Photos.zip"), "Wrong password");
    for f in [Failure::Damaged, Failure::Unsupported, Failure::NoSpace, Failure::TooBig(1), Failure::TooManyEntries(1), Failure::Io("x".into())] {
        let text = f.message("Photos.zip");
        assert!(text.contains(" Photos.zip") && !text.starts_with("Photos.zip"), "{text}");
    }
}
