//! The command line and MCP server (SPECIFICATION.md §12) against a list with its control server running.

mod common;

use std::time::{Duration, Instant};

use hd_core::cli;
use hd_core::control::{self, Request};
use hd_core::manager::Manager;
use hd_mock::{MockFile, MockServer, pattern};
use serde_json::{Value, json};

/// The test's own folder (with `files` in it for downloads), removed when the test ends.
fn folder(name: &str) -> common::Scratch {
    let dir = common::Scratch::new(&format!("control-{name}"));
    std::fs::create_dir_all(dir.join("files")).unwrap();
    dir
}

fn ask(dir: &std::path::Path, args: &[&str]) -> control::Answer {
    let (request, _) = cli::parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()).unwrap();
    control::send(dir, &request).unwrap()
}

fn state_of(dir: &std::path::Path, id: u64) -> String {
    ask(dir, &["list"]).downloads.unwrap().into_iter().find(|d| d.id == id).map(|d| d.state).unwrap_or_default()
}

fn wait_for(dir: &std::path::Path, id: u64, state: &str) {
    let until = Instant::now() + Duration::from_secs(30);
    while state_of(dir, id) != state {
        assert!(Instant::now() < until, "download {id} never became {state}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_command_line_adds_lists_notes_pauses_resumes_and_removes() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let data = pattern(4 * 1024 * 1024, 7);
    let mut slow = MockFile::new(data.clone());
    // Per response: 32 connections at 32 KiB/s take about 4 s, long enough to see it downloading and pause it
    // (at 2 MiB/s a fast machine finished it between two looks).
    slow.rate = Some(32 * 1024);
    s.put("/slow.bin", slow);
    s.put("/small.bin", MockFile::new(pattern(1000, 3)));
    let dir = folder("cli");
    let m = Manager::open(&dir).unwrap();
    m.use_trash_folder(&dir.join("Trash"));
    assert_eq!(control::send(&dir, &Request { command: "list".into(), ..Default::default() }).unwrap_err(), control::NOT_RUNNING);
    control::serve(&m, dir.join("files")).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join(control::FILE)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "only the user can read the token");
    }

    let small = s.url("/small.bin");
    let added = ask(&dir, &["add", &small]);
    assert!(added.ok && added.message.as_deref().unwrap().contains("saving to"), "{added:?}");
    let list = ask(&dir, &["list"]).downloads.unwrap();
    assert_eq!(list.len(), 1);
    let id = list[0].id;
    wait_for(&dir, id, "finished");
    assert_eq!(std::fs::read(dir.join("files/small.bin")).unwrap().len(), 1000);

    assert!(ask(&dir, &["note", &id.to_string(), "for", "the", "laptop"]).ok);
    let found = ask(&dir, &["list", "--search", "LAPTOP"]).downloads.unwrap();
    assert_eq!(found.iter().map(|d| d.note.as_str()).collect::<Vec<_>>(), ["for the laptop"]);
    assert!(ask(&dir, &["list", "--filter", "unfinished"]).downloads.unwrap().is_empty());
    assert!(!ask(&dir, &["list", "--filter", "nonsense"]).ok);

    let other = dir.join("elsewhere");
    let queued = ask(&dir, &["add", &s.url("/slow.bin"), "--queue", "--folder", other.to_str().unwrap()]);
    assert!(queued.message.as_deref().unwrap().contains("waiting in the queue"), "{queued:?}");
    let slow = ask(&dir, &["list", "--search", "slow"]).downloads.unwrap()[0].clone();
    assert_eq!((slow.state.as_str(), slow.folder.as_str()), ("waiting", other.to_str().unwrap()));
    assert!(ask(&dir, &["resume", &slow.id.to_string()]).ok);
    wait_for(&dir, slow.id, "downloading");
    assert!(ask(&dir, &["pause", &slow.id.to_string()]).ok);
    wait_for(&dir, slow.id, "paused");

    // Export Links: each download's name with its link and mirrors under it, as a tree; all, or those asked for.
    s.put("/mirror/slow.bin", MockFile::new(data.clone()));
    m.add_mirrors(slow.id, &[s.url("/mirror/slow.bin")]);
    let tree = ask(&dir, &["export"]).message.unwrap();
    assert_eq!(tree, format!(".\n├── small.bin\n│   └── {small}\n└── slow.bin\n    ├── {}\n    └── {}", s.url("/slow.bin"), s.url("/mirror/slow.bin")));
    let one = ask(&dir, &["export", &slow.id.to_string()]).message.unwrap();
    assert!(one.starts_with(".\n└── slow.bin\n") && !one.contains("small.bin"), "{one}");
    assert_eq!(ask(&dir, &["export", "999999"]).error.as_deref(), Some("No download 999999"));

    let wrong = ask(&dir, &["pause", "999999"]);
    assert_eq!(wrong.error.as_deref(), Some("There's no download with id 999999."));
    assert!(!ask(&dir, &["add", "gopher://example.com/a"]).ok, "a link Herb's DM can't fetch is refused");

    assert!(ask(&dir, &["remove", &id.to_string()]).ok);
    assert!(dir.join("files/small.bin").exists(), "remove without --delete-files keeps the file");
    assert_eq!(ask(&dir, &["list"]).downloads.unwrap().len(), 1);
    let gone = ask(&dir, &["remove", &slow.id.to_string(), "--delete-files"]);
    assert_eq!(gone.message.as_deref(), Some(format!("Removed 1 download from the list and moved their files to the {}.", hd_core::manager::TRASH).as_str()));
    assert!(ask(&dir, &["list"]).downloads.unwrap().is_empty());
    assert!(std::fs::read_dir(dir.join("Trash")).unwrap().count() > 0, "the partial file went to the Trash");

    // A request with someone else's token is refused.
    let port: Value = serde_json::from_slice(&std::fs::read(dir.join(control::FILE)).unwrap()).unwrap();
    let stream = std::net::TcpStream::connect(("127.0.0.1", port["port"].as_u64().unwrap() as u16)).unwrap();
    std::io::Write::write_all(&mut &stream, b"{\"token\":\"guess\",\"command\":\"list\"}\n").unwrap();
    let mut reply = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut reply).unwrap();
    assert!(reply.contains("token is wrong") && !reply.contains("slow.bin"), "{reply}");

    assert!(m.quit(Duration::from_secs(5)));
    assert!(!dir.join(control::FILE).exists(), "quitting closes the door");
}

#[test]
fn the_mcp_server_lists_its_tools_and_calls_them() {
    let dir = folder("mcp");
    let m = Manager::open(&dir).unwrap();
    let call = |message: Value| -> Value { serde_json::from_str(&cli::mcp_reply(&message.to_string(), &dir).unwrap()).unwrap() };

    let init = call(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                           "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    assert!(cli::mcp_reply(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(), &dir).is_none());

    let tools = call(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["list_downloads", "export_links", "add_downloads", "pause_downloads", "resume_downloads", "remove_downloads", "scan_page", "set_note"]);

    // Before the app listens, a tool says so instead of failing the protocol.
    let closed = call(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "list_downloads", "arguments": {}}}));
    assert_eq!(closed["result"]["isError"], true);
    assert_eq!(closed["result"]["content"][0]["text"], control::NOT_RUNNING);

    control::serve(&m, dir.join("files")).unwrap();
    let added = call(json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                            "params": {"name": "add_downloads", "arguments": {"urls": ["http://127.0.0.1:9/a.iso"], "queue": true}}}));
    assert_eq!(added["result"]["isError"], false, "{added}");
    let listed = call(json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": {"name": "list_downloads", "arguments": {"filter": "paused"}}}));
    let list: Value = serde_json::from_str(listed["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(list[0]["name"], "a.iso");
    let id = list[0]["id"].as_u64().unwrap();
    let noted = call(json!({"jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": {"name": "set_note", "arguments": {"id": id, "note": "iso"}}}));
    assert_eq!(noted["result"]["content"][0]["text"], "Description saved.");
    assert_eq!(m.rows()[0].note, "iso");
    let unknown = call(json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": "format_disk", "arguments": {}}}));
    assert_eq!(unknown["error"]["code"], -32602);
    let nothing = call(json!({"jsonrpc": "2.0", "id": 8, "method": "resources/list"}));
    assert_eq!(nothing["error"]["code"], -32601);
}

#[test]
fn the_command_line_parses_its_words() {
    let parse = |args: &[&str]| cli::parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    let (r, json) = parse(&["list", "--filter", "finished", "--json"]).unwrap();
    assert_eq!((r.command.as_str(), r.filter.as_deref(), json), ("list", Some("finished"), true));
    assert_eq!(parse(&["remove", "3", "4", "--delete-files"]).unwrap().0.ids, [3, 4]);
    assert!(parse(&["remove", "3", "--delete-files"]).unwrap().0.delete_files);
    assert_eq!(parse(&["note", "3", ""]).unwrap().0.text, "");
    assert!(parse(&["pause", "x"]).is_err());
    assert!(parse(&["pause", "3", "--queue"]).is_err());
    assert!(parse(&["fly"]).is_err());
    let relative = parse(&["add", "http://a/b", "--folder", "here"]).unwrap().0.folder.unwrap();
    assert!(std::path::Path::new(&relative).is_absolute());
}

/// One native messaging exchange: the length in the computer's byte order, then JSON.
fn framed(messages: &[Value]) -> Vec<u8> {
    let mut out = Vec::new();
    for m in messages {
        let body = m.to_string().into_bytes();
        out.extend((body.len() as u32).to_ne_bytes());
        out.extend(body);
    }
    out
}

fn unframed(mut bytes: &[u8]) -> Vec<Value> {
    let mut out = Vec::new();
    while bytes.len() >= 4 {
        let n = u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize;
        out.push(serde_json::from_slice(&bytes[4..4 + n]).unwrap());
        bytes = &bytes[4 + n..];
    }
    out
}

#[test]
fn the_browser_extension_hands_over_a_download_with_its_cookies() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/file.bin", MockFile::new(pattern(5000, 9)));
    let dir = folder("native");
    let m = Manager::open(&dir).unwrap();
    let talk = |messages: &[Value]| {
        let mut out = Vec::new();
        assert_eq!(cli::native(&mut framed(messages).as_slice(), &mut out, &dir), 0);
        unframed(&out)
    };

    let closed = talk(&[json!({"command": "ping"})]);
    assert_eq!(closed[0]["error"], control::NOT_RUNNING, "the extension lets the browser keep it");
    // The right-click menu's add asks for the app (§13): hdm tries to open it in the background instead of saying it
    // isn't running (here there's no app beside the test, so opening it fails, saying so).
    let menu = talk(&[
        json!({"command": "add", "urls": [s.url("/file.bin")]}),
        json!({"command": "add", "urls": [s.url("/file.bin")], "open": true}),
    ]);
    assert_eq!(menu[0]["error"], control::NOT_RUNNING, "a plain add leaves a closed app alone");
    assert!(menu[1]["error"].as_str().unwrap().contains("isn't next to hdm"), "{}", menu[1]);

    control::serve(&m, dir.join("files")).unwrap();
    let answers = talk(&[
        json!({"command": "ping"}),
        json!({"command": "add", "urls": [s.url("/missing.bin")], "check": true}),
        json!({"command": "add", "urls": [s.url("/file.bin")], "check": true, "cookies": "session=abc", "referer": "http://127.0.0.1/page"}),
        json!({"command": "remove", "ids": [1]}),
    ]);
    assert_eq!(answers[0]["ok"], true);
    assert!(answers[1]["error"].as_str().unwrap().contains("can't download"), "{}", answers[1]);
    assert_eq!(answers[2]["ok"], true, "{}", answers[2]);
    assert!(answers[3]["error"].as_str().unwrap().contains("can't ask for “remove”"), "only add and ping pass");
    assert_eq!(m.rows().len(), 1, "the missing link wasn't added");
    match m.vault().for_host("127.0.0.1") {
        hd_core::vault::Lookup::Found(sign_in) => {
            assert_eq!((sign_in.cookies.as_str(), sign_in.referer.as_str()), ("session=abc", "http://127.0.0.1/page"))
        }
        _ => panic!("the browser's cookies weren't kept for the site"),
    }
    assert!(!dir.join("sign-ins.json").exists(), "nor written to disk");
    // The extension's Downloads and its Take over downloads switch (§13.1, §13.2) pass too, the list read only.
    let id = m.rows()[0].id;
    let answers = talk(&[
        json!({"command": "list", "filter": "all", "search": "x"}),
        json!({"command": "control", "action": "pause", "ids": [id]}),
        json!({"command": "control", "action": "start-queue"}),
        json!({"command": "browser", "browser": "Vivaldi", "on": false}),
    ]);
    assert_eq!(answers[0]["downloads"].as_array().map(Vec::len), Some(1), "always the recent list: {}", answers[0]);
    assert_eq!(answers[0]["queue"], false, "the queue is stopped: {}", answers[0]);
    assert_eq!((answers[1]["ok"].clone(), answers[2]["ok"].clone()), (json!(true), json!(true)), "{answers:?}");
    assert!(m.queue_running());
    assert_eq!(answers[3]["on"], false, "{}", answers[3]);
    assert!(!m.settings().takeover.browser_on("Vivaldi"));
    assert!(m.quit(Duration::from_secs(5)));
}

// Android's in-app browser runs the extension with no `hdm` between it and the list: the app answers its messages.
#[test]
fn the_in_app_browsers_messages_are_answered_by_the_list_itself() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut guarded = MockFile::new(pattern(5000, 9));
    guarded.requires = vec![("cookie".into(), "session=abc".into()), ("referer".into(), "http://127.0.0.1/page".into())];
    s.put("/guarded.bin", guarded);
    let dir = folder("in-app");
    let m = Manager::open(&dir).unwrap();
    let ask = |message: Value| control::handle_browser(&m, &dir.join("files"), &serde_json::from_value::<Request>(message).unwrap());

    let bare = ask(json!({"command": "add", "urls": [s.url("/guarded.bin")], "check": true}));
    assert!(bare.error.as_deref().unwrap().contains("can't download"), "{bare:?}");
    let added = ask(json!({"command": "add", "urls": [s.url("/guarded.bin")], "check": true, "cookies": "session=abc",
                           "referer": "http://127.0.0.1/page"}));
    assert!(added.ok, "{added:?}");
    let id = m.rows()[0].id;
    let until = Instant::now() + Duration::from_secs(30);
    while !matches!(m.rows()[0].status, hd_core::manager::Status::Finished) {
        assert!(Instant::now() < until, "the guarded file never finished: {:?}", m.rows()[0].status);
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(std::fs::read(dir.join("files/guarded.bin")).unwrap(), pattern(5000, 9), "download {id}");
    assert!(ask(json!({"command": "open"})).ok, "the app is open already");
    assert!(ask(json!({"command": "remove", "ids": [id]})).error.unwrap().contains("can't ask for “remove”"));
    // android-bugs.md: an embedded player's stream at /m3u8/<id> whose playlist, too, wants the player's token. The
    // check before adding asks with the player's headers, as the download does.
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    let token = |data: Vec<u8>| {
        let mut f = MockFile::new(data);
        f.requires = vec![("x-token".into(), "t1".into())];
        f
    };
    s.put("/m3u8/abc", token(std::fs::read(media.join("index.m3u8")).unwrap()));
    for n in 0..3 {
        s.put(&format!("/m3u8/s{n}.ts"), token(std::fs::read(media.join(format!("s{n}.ts"))).unwrap()));
    }
    let stream = ask(json!({"command": "add", "urls": [s.url("/m3u8/abc")], "check": true, "stream": true, "name": "player.mp4", "mkv": true,
                            "referer": "http://127.0.0.1/player", "headers": [["X-Token", "t1"]]}));
    assert!(stream.ok, "{stream:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while !m.rows().iter().any(|r| r.name == "player.mkv" && matches!(r.status, hd_core::manager::Status::Finished)) {
        assert!(Instant::now() < until, "the guarded stream never finished: {:?}", m.rows().iter().map(|r| (&r.name, &r.status)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
    // A whole MP4 file's sound (the format choice): downloaded, then saved as .aac.
    let whole = hd_core::test_crate_dir().join("tests/media/progressive/h264-aac.mp4");
    s.put("/clip.mp4", MockFile::new(std::fs::read(whole).unwrap()));
    let sound = ask(json!({"command": "add", "urls": [s.url("/clip.mp4")], "name": "clip.mp4", "sound_only": true}));
    assert!(sound.ok, "{sound:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while !m.rows().iter().any(|r| r.name == "clip.aac" && matches!(r.status, hd_core::manager::Status::Finished)) {
        assert!(Instant::now() < until, "the whole file's sound never finished: {:?}", m.rows().iter().map(|r| (&r.name, &r.status)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!dir.join("files/clip.mp4").exists());
    let preview = ask(json!({"command": "preview", "urls": [s.url("/missing.m3u8")]}));
    assert!(!preview.ok && preview.error.is_some(), "a preview is made here and says why it failed: {preview:?}");

    // A download a page starts reaches New Download, which checks the link with the page's cookies and address.
    control::remember_page_sign_in(&m, "https://files.example.org/a.zip", "k=v", "https://example.org/get");
    match m.vault().for_host("files.example.org") {
        hd_core::vault::Lookup::Found(sign_in) => assert_eq!((sign_in.cookies.as_str(), sign_in.referer.as_str()), ("k=v", "https://example.org/get")),
        _ => panic!("the page's cookies weren't kept for the link's site"),
    }
    assert!(!dir.join("sign-ins.json").exists(), "nor written to disk");
    assert!(m.quit(Duration::from_secs(5)));
}

/// bugs.md 2026-12-03: a Dailymotion video failed. Its master playlist answers anyone but its player 403 (the app
/// can't read it), while its quality and sound playlists and their pieces answer anyone; the browser reads the master
/// and hands its text over. The kept copy's relative addresses (a line, and a sound playlist's `URI="…"`) are made
/// whole against the master's address, and the video downloads with its sound.
#[test]
fn a_master_playlist_only_the_browser_may_read_is_downloaded_from_its_text() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/split");
    let mut refused = MockFile::new(std::fs::read(media.join("master.m3u8")).unwrap());
    refused.requires = vec![("x-only-the-player".into(), "yes".into())];
    s.put("/dm/manifest/master.m3u8", refused);
    for name in ["0.m3u8", "1.m3u8", "0_s0.ts", "0_s1.ts", "0_s2.ts", "1_s0.ts", "1_s1.ts", "1_s2.ts", "1_s3.ts"] {
        s.put(&format!("/dm/manifest/{name}"), MockFile::new(std::fs::read(media.join(name)).unwrap()));
    }
    let dir = folder("browser-master");
    let m = Manager::open(&dir).unwrap();
    let ask = |message: Value| control::handle_browser(&m, &dir.join("files"), &serde_json::from_value::<Request>(message).unwrap());
    let master = s.url("/dm/manifest/master.m3u8");
    let refused = ask(json!({"command": "add", "urls": [master], "check": true, "stream": true, "name": "dm.mp4"}));
    assert!(!refused.ok && refused.error.is_some(), "the app can't read it: {refused:?}");
    let text = std::fs::read_to_string(media.join("master.m3u8")).unwrap();
    let added = ask(json!({"command": "add", "urls": [master], "manifest": text, "check": true, "stream": true, "name": "dm.mp4"}));
    assert!(added.ok, "{added:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while !m.rows().iter().any(|r| r.name == "dm.mp4" && matches!(r.status, hd_core::manager::Status::Finished)) {
        assert!(Instant::now() < until, "never finished: {:?}", m.rows().iter().map(|r| (&r.name, &r.status)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
    // A playlist without the address it came from can't be made whole, and text that is neither kind is refused.
    let lost = ask(json!({"command": "add", "urls": [], "manifest": "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n0.m3u8\n", "stream": true}));
    assert!(lost.error.as_deref().is_some_and(|e| e.contains("address it came from")), "{lost:?}");
    let neither = ask(json!({"command": "add", "urls": [master], "manifest": "hello", "stream": true}));
    assert!(neither.error.as_deref().is_some_and(|e| e.contains("isn't a DASH manifest or an HLS playlist")), "{neither:?}");
    // A playlist of 4 MB or more isn't kept (a page's text can't make the app write without end).
    let huge = format!("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n{}\n", "a".repeat(4 * 1024 * 1024));
    let too_big = ask(json!({"command": "add", "urls": [master], "manifest": huge, "stream": true, "name": "big.mp4"}));
    assert!(too_big.error.as_deref().is_some_and(|e| e.contains("too big")), "{too_big:?}");
    // Short lines under the limit that would grow past 16 MB once each is a whole address aren't kept either.
    let swelling = format!("#EXTM3U\n{}", "a\n".repeat(1_000_000));
    assert!(swelling.len() < 4 * 1024 * 1024);
    let swelled = ask(json!({"command": "add", "urls": [master], "manifest": swelling, "stream": true, "name": "swell.mp4"}));
    assert!(swelled.error.as_deref().is_some_and(|e| e.contains("too big")), "{swelled:?}");
    let just = format!("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n{}\n", "a".repeat(4 * 1024 * 1024 - 40));
    assert!(just.len() <= 4 * 1024 * 1024);
    let fits = ask(json!({"command": "add", "urls": [master], "manifest": just, "stream": true, "name": "fits.mp4", "queue": true}));
    assert!(fits.ok, "one just under the limit is kept: {fits:?}");
    let kept = std::fs::read_dir(dir.join("manifests")).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect::<Vec<_>>();
    let copy = kept.iter().find(|k| k.starts_with("#EXTM3U") && k.contains("GROUP-ID")).expect("the master's copy is kept");
    assert!(copy.contains(&format!("URI=\"{}\"", s.url("/dm/manifest/1.m3u8"))) && copy.contains(&s.url("/dm/manifest/0.m3u8")), "{copy}");
    let file = std::fs::read(dir.join("files/dm.mp4")).unwrap();
    assert!(file.len() > 10_000, "{} bytes", file.len());
    assert!(m.quit(Duration::from_secs(5)));
}

/// bugs.md 2026-12-06: TikTok sends some videos as a picture track and a sound track, each a file that answers only
/// with the site's cookie. The browser extension hands the two over as a manifest with the picture's address and the
/// browser's cookies: the cookies are kept for that address's site before the manifest takes its place, so both
/// tracks download and are joined.
#[test]
fn a_manifest_handed_over_with_its_address_keeps_the_browsers_cookies_for_that_site() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/dash-ondemand");
    for name in ["video.mp4", "audio.mp4"] {
        let mut f = MockFile::new(std::fs::read(media.join(name)).unwrap());
        f.ranges = true;
        f.requires = vec![("cookie".into(), "tt_chain_token=secret".into())];
        s.put(&format!("/tt/{name}"), f);
    }
    let (video, audio) = (s.url("/tt/video.mp4"), s.url("/tt/audio.mp4"));
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.000S"><Period><AdaptationSet contentType="video" mimeType="video/mp4"><Representation id="video" bandwidth="60000" width="160" height="90"><BaseURL>{video}</BaseURL><SegmentBase indexRange="797-908"><Initialization range="0-796"/></SegmentBase></Representation></AdaptationSet><AdaptationSet contentType="audio" mimeType="audio/mp4"><Representation id="audio" bandwidth="32000"><BaseURL>{audio}</BaseURL><SegmentBase indexRange="728-803"><Initialization range="0-727"/></SegmentBase></Representation></AdaptationSet></Period></MPD>"#
    );
    let dir = folder("browser-tracks");
    let m = Manager::open(&dir).unwrap();
    let ask = |message: Value| control::handle_browser(&m, &dir.join("files"), &serde_json::from_value::<Request>(message).unwrap());
    let added = ask(json!({"command": "add", "urls": [video], "manifest": manifest, "check": true, "stream": true, "name": "tt.mp4",
                          "cookies": "tt_chain_token=secret", "referer": "https://www.tiktok.com/foryou"}));
    assert!(added.ok, "{added:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while !m.rows().iter().any(|r| r.name == "tt.mp4" && matches!(r.status, hd_core::manager::Status::Finished)) {
        assert!(Instant::now() < until, "never finished: {:?}", m.rows().iter().map(|r| (&r.name, &r.status)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
    let file = std::fs::read(dir.join("files/tt.mp4")).unwrap();
    let text = String::from_utf8_lossy(&file);
    assert!(text.contains("vide") && text.contains("soun"), "a picture track and a sound track");
    assert!(m.quit(Duration::from_secs(5)));
}

// Android's app makes the list's previews in one process, several at once: each must get its own temp files.
#[test]
fn previews_made_at_once_in_one_process_each_get_their_own() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    for folder in ["h264-ts", "hevc-ts"] {
        let media = hd_core::test_crate_dir().join("tests/media").join(folder);
        for name in ["index.m3u8", "s0.ts", "s1.ts", "s2.ts"] {
            s.put(&format!("/{folder}/{name}"), MockFile::new(std::fs::read(media.join(name)).unwrap()));
        }
    }
    let dir = folder("previews");
    let m = Manager::open(&dir).unwrap();
    let preview = |folder: &str| {
        let r: Request = serde_json::from_value(json!({"command": "preview", "urls": [s.url(&format!("/{folder}/index.m3u8"))]})).unwrap();
        control::handle_browser(&m, &dir.join("files"), &r)
    };
    let alone = (preview("h264-ts").preview.unwrap().mp4, preview("hevc-ts").preview.unwrap().mp4);
    for _ in 0..4 {
        let (a, b) = std::thread::scope(|t| {
            let a = t.spawn(|| preview("h264-ts"));
            let b = t.spawn(|| preview("hevc-ts"));
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_eq!(a.preview.expect("the first preview").mp4, alone.0, "the first stream's own picture");
        assert_eq!(b.preview.expect("the second preview").mp4, alone.1, "the second stream's own picture");
    }
    assert!(m.quit(Duration::from_secs(5)));
}

/// An embedded player's stream whose playlist, too, wants the player's token: the check before adding asks with the
/// player's headers, as the download does.
#[test]
fn the_check_before_adding_asks_with_the_players_headers() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    let token = |data: Vec<u8>| {
        let mut f = MockFile::new(data);
        f.requires = vec![("x-token".into(), "t1".into())];
        f
    };
    s.put("/m3u8/abc", token(std::fs::read(media.join("index.m3u8")).unwrap()));
    for n in 0..3 {
        s.put(&format!("/m3u8/s{n}.ts"), token(std::fs::read(media.join(format!("s{n}.ts"))).unwrap()));
    }
    let dir = folder("player-headers");
    let m = Manager::open(&dir).unwrap();
    let ask = |message: Value| control::handle(&m, &dir.join("files"), &serde_json::from_value::<Request>(message).unwrap());
    let bare = ask(json!({"command": "add", "urls": [s.url("/m3u8/abc")], "check": true, "stream": true, "name": "bare.mp4"}));
    assert!(bare.error.as_deref().is_some_and(|e| e.contains("can't download")), "{bare:?}");
    let stream = ask(json!({"command": "add", "urls": [s.url("/m3u8/abc")], "check": true, "stream": true, "name": "player.mp4",
                            "referer": "http://127.0.0.1/player", "headers": [["X-Token", "t1"]]}));
    assert!(stream.ok, "{stream:?}");
    let until = Instant::now() + Duration::from_secs(30);
    while !m.rows().iter().any(|r| r.name == "player.mp4" && matches!(r.status, hd_core::manager::Status::Finished)) {
        assert!(Instant::now() < until, "the guarded stream never finished: {:?}", m.rows().iter().map(|r| (&r.name, &r.status)).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn the_extension_adds_a_stream_by_its_type_named_after_its_page() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    // The playlist at an address that doesn't say it's one; its pieces beside it.
    s.put("/clip/play", MockFile::new(std::fs::read(media.join("index.m3u8")).unwrap()));
    for n in 0..3 {
        s.put(&format!("/clip/s{n}.ts"), MockFile::new(std::fs::read(media.join(format!("s{n}.ts"))).unwrap()));
    }
    let dir = folder("page-stream");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let mut out = Vec::new();
    let message = json!({"command": "add", "urls": [s.url("/clip/play")], "check": true, "queue": true, "stream": true,
                         "name": "My Trip: part 1/2 | Videos.mp4"});
    assert_eq!(cli::native(&mut framed(&[message]).as_slice(), &mut out, &dir), 0);
    assert_eq!(unframed(&out)[0]["ok"], true, "{}", unframed(&out)[0]);
    let row = m.rows().into_iter().next().unwrap();
    assert_eq!(row.name, "My Trip part 1 2 Videos.mp4", "a page title made fit for a file name");
    assert_eq!(row.status, hd_core::manager::Status::Waiting, "added to the queue");
    m.start_queue();
    let until = Instant::now() + Duration::from_secs(30);
    while m.rows()[0].status != hd_core::manager::Status::Finished {
        assert!(Instant::now() < until, "never finished: {:?}", m.rows()[0].status);
        std::thread::sleep(Duration::from_millis(50));
    }
    let bytes = std::fs::read(dir.join("files/My Trip part 1 2 Videos.mp4")).unwrap();
    assert_eq!(&bytes[4..8], b"ftyp", "joined into an MP4 although its address had no .m3u8");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_stream_whose_pieces_want_the_browser_downloads_as_the_browser_asked() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    s.put("/guarded/index.m3u8", MockFile::new(std::fs::read(media.join("index.m3u8")).unwrap()));
    // The pieces are only given to a browser on the film's page (as guarded streams do): its User-Agent and Referer.
    for n in 0..3 {
        let mut piece = MockFile::new(std::fs::read(media.join(format!("s{n}.ts"))).unwrap());
        piece.requires = vec![("user-agent".into(), "Mozilla/5.0 (Test) Browser/1".into()), ("referer".into(), "https://films.example/movie/feed".into())];
        s.put(&format!("/guarded/s{n}.ts"), piece);
    }
    let dir = folder("dressed");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let add = |extra: Value| {
        let mut message = json!({"command": "add", "urls": [s.url("/guarded/index.m3u8")], "check": true, "stream": true});
        message.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let mut out = Vec::new();
        assert_eq!(cli::native(&mut framed(&[message]).as_slice(), &mut out, &dir), 0);
        unframed(&out)[0].clone()
    };
    let wait = |name: &str| -> hd_core::manager::Status {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let row = m.rows().into_iter().find(|r| r.name == name).unwrap();
            if matches!(row.status, hd_core::manager::Status::Finished | hd_core::manager::Status::Failed(_)) || Instant::now() > until {
                return row.status;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // Plainly: the pieces are refused.
    assert_eq!(add(json!({"name": "plain.mp4"}))["ok"], true);
    assert!(matches!(wait("plain.mp4"), hd_core::manager::Status::Failed(_)), "a guarded piece refused a downloader");
    // (The same link added again would join it as a mirror: it goes first.)
    let plain = m.rows().into_iter().find(|r| r.name == "plain.mp4").unwrap().id;
    m.remove(&[plain], false);
    // As the browser asked: it downloads.
    let answer = add(json!({"name": "dressed.mp4", "user_agent": "Mozilla/5.0 (Test) Browser/1", "referer": "https://films.example/movie/feed"}));
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(wait("dressed.mp4"), hd_core::manager::Status::Finished);
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_stream_whose_player_sent_no_referer_goes_without_one() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    s.put("/player/index.m3u8", MockFile::new(std::fs::read(media.join("index.m3u8")).unwrap()));
    // A player in an embedded frame that sends no Referer, only its Origin: its server refuses any page named.
    for n in 0..3 {
        let mut piece = MockFile::new(std::fs::read(media.join(format!("s{n}.ts"))).unwrap());
        piece.requires = vec![("origin".into(), "https://player.films.example".into())];
        piece.forbids = vec!["referer".into()];
        s.put(&format!("/player/s{n}.ts"), piece);
    }
    let dir = folder("no-referer");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let add = |extra: Value| {
        let mut message = json!({"command": "add", "urls": [s.url("/player/index.m3u8")], "check": true, "stream": true});
        message.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let mut out = Vec::new();
        assert_eq!(cli::native(&mut framed(&[message]).as_slice(), &mut out, &dir), 0);
        unframed(&out)[0].clone()
    };
    let wait = |name: &str| -> hd_core::manager::Status {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let row = m.rows().into_iter().find(|r| r.name == name).unwrap();
            if matches!(row.status, hd_core::manager::Status::Finished | hd_core::manager::Status::Failed(_)) || Instant::now() > until {
                return row.status;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // The tab's page as Referer (what the extension sent before 1.23): refused, 403.
    assert_eq!(add(json!({"name": "page.mp4", "referer": "https://films.example/watch/1"}))["ok"], true);
    assert!(matches!(wait("page.mp4"), hd_core::manager::Status::Failed(e) if e.contains("403")));
    let page = m.rows().into_iter().find(|r| r.name == "page.mp4").unwrap().id;
    m.remove(&[page], false);
    // Exactly as the player asked: no Referer, its Origin.
    let answer = add(json!({"name": "player.mp4", "referer": "", "origin": "https://player.films.example"}));
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(wait("player.mp4"), hd_core::manager::Status::Finished);
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_stream_whose_pieces_want_the_players_fetch_headers_gets_them() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let media = hd_core::test_crate_dir().join("tests/media/h264-ts");
    s.put("/cf/index.m3u8", MockFile::new(std::fs::read(media.join("index.m3u8")).unwrap()));
    // As a Cloudflare rule against hotlinking: pieces only to a fetch from the player's own page.
    for n in 0..3 {
        let mut piece = MockFile::new(std::fs::read(media.join(format!("s{n}.ts"))).unwrap());
        piece.requires = vec![("sec-fetch-site".into(), "same-origin".into()), ("sec-fetch-mode".into(), "cors".into()), ("accept".into(), "*/*".into())];
        piece.forbids = vec!["referer".into()];
        s.put(&format!("/cf/s{n}.ts"), piece);
    }
    let dir = folder("fetch-headers");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let add = |extra: Value| {
        let mut message = json!({"command": "add", "urls": [s.url("/cf/index.m3u8")], "check": true, "stream": true, "referer": "", "origin": ""});
        message.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let mut out = Vec::new();
        assert_eq!(cli::native(&mut framed(&[message]).as_slice(), &mut out, &dir), 0);
        unframed(&out)[0].clone()
    };
    let wait = |name: &str| -> hd_core::manager::Status {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let row = m.rows().into_iter().find(|r| r.name == name).unwrap();
            if matches!(row.status, hd_core::manager::Status::Finished | hd_core::manager::Status::Failed(_)) || Instant::now() > until {
                return row.status;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    assert_eq!(add(json!({"name": "bare.mp4"}))["ok"], true);
    assert!(matches!(wait("bare.mp4"), hd_core::manager::Status::Failed(_)), "refused without the player's headers");
    let bare = m.rows().into_iter().find(|r| r.name == "bare.mp4").unwrap().id;
    m.remove(&[bare], false);
    // With them (a Cookie or Range among them is left to the app), it downloads.
    let headers = json!([["Accept", "*/*"], ["Sec-Fetch-Site", "same-origin"], ["Sec-Fetch-Mode", "cors"], ["Sec-Fetch-Dest", "empty"],
                         ["Cookie", "x=1"], ["Range", "bytes=0-"]]);
    let answer = add(json!({"name": "player.mp4", "headers": headers}));
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(wait("player.mp4"), hd_core::manager::Status::Finished);
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_naming_rules_subfolder_is_made_inside_the_save_folder() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    s.put("/song.mp3", MockFile::new(pattern(3000, 4)));
    let dir = folder("subfolder");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let mut out = Vec::new();
    let message = json!({"command": "add", "urls": [s.url("/song.mp3")], "check": true, "name": "Band - Song.mp3",
                         "subfolder": "../Music/Live"});
    assert_eq!(cli::native(&mut framed(&[message]).as_slice(), &mut out, &dir), 0);
    assert_eq!(unframed(&out)[0]["ok"], true, "{}", unframed(&out)[0]);
    let id = m.rows()[0].id;
    let until = Instant::now() + Duration::from_secs(30);
    while m.rows()[0].status != hd_core::manager::Status::Finished {
        assert!(Instant::now() < until, "never finished");
        std::thread::sleep(Duration::from_millis(50));
    }
    let row = m.rows().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!(row.path.as_deref(), Some(dir.join("files/Music/Live/Band - Song.mp3").as_path()), "“..” can't leave the folder");
    assert!(m.quit(Duration::from_secs(5)));
}

#[test]
fn a_second_launch_asks_the_running_copy_to_show_its_window_with_its_files_and_token() {
    static SHOWN: std::sync::Mutex<Vec<(Vec<String>, Option<String>)>> = std::sync::Mutex::new(Vec::new());
    let dir = folder("show");
    let m = Manager::open(&dir).unwrap();
    control::serve(&m, dir.join("files")).unwrap();
    let show = Request { command: "show".into(), ..Default::default() };
    assert!(!control::send(&dir, &show).unwrap().ok, "a copy with no window to show says so");
    control::on_show(|files, token| SHOWN.lock().unwrap().push((files, token)));
    assert!(control::send(&dir, &show).unwrap().ok);
    // Open With, or a drop on the icon, while a copy runs: the running copy gets the files (§5.4).
    let files = vec!["/tmp/links one.txt".to_string(), "C:\\links.html".to_string()];
    assert!(control::send(&dir, &Request { files: files.clone(), ..show.clone() }).unwrap().ok);
    // Started from GNOME's launcher: its activation token goes along, so the running copy can raise its window.
    assert!(control::send(&dir, &Request { activation: Some("gnome-token".into()), ..show }).unwrap().ok);
    assert_eq!(*SHOWN.lock().unwrap(), vec![(vec![], None), (files, None), (vec![], Some("gnome-token".into()))]);
}

// A browser download asked again by the app can answer with a web page in place of the file (a form's result asked
// as a plain GET gives the form or its login page): the app refuses it, so the browser keeps its own download
// (bugs.d/fix-addon-takeover.md). A link handed over any other way, such as the right-click menu, is added as before.
#[test]
fn the_browsers_own_download_is_refused_when_the_app_would_get_a_page() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let s = rt.block_on(MockServer::start()).unwrap();
    let mut login = MockFile::new(b"<html><form>Sign in</form></html>".to_vec());
    login.headers = vec!["Content-Type: text/html; charset=utf-8".into()];
    s.put("/statement", login.clone());
    s.put("/page.html", login);
    s.put("/file.bin", MockFile::new(pattern(5000, 3)));
    let dir = folder("takeover-page");
    let m = Manager::open(&dir).unwrap();
    let ask = |message: Value| control::handle(&m, &dir.join("files"), &serde_json::from_value::<Request>(message).unwrap());
    let refused = ask(json!({"command": "add", "urls": [s.url("/statement")], "check": true, "takeover": true}));
    assert!(refused.error.as_deref().is_some_and(|e| e.contains("web page")), "{refused:?}");
    assert!(m.rows().is_empty(), "nothing was added");
    let file = ask(json!({"command": "add", "urls": [s.url("/file.bin")], "check": true, "takeover": true, "name": "Browser's name.bin"}));
    assert!(file.ok, "{file:?}");
    let menu = ask(json!({"command": "add", "urls": [s.url("/page.html")], "check": true}));
    assert!(menu.ok, "{menu:?}");
    let names: Vec<String> = m.rows().iter().map(|r| r.name.clone()).collect();
    assert!(names.contains(&"Browser's name.bin".to_string()), "{names:?}");
    assert!(m.quit(Duration::from_secs(5)));
}

