//! The app's version for `hd_core::version()`: written by each platform's build script into `version.txt` at the
//! repository's root ("0.1.113", or "0.1.113+branch.2" for a build main hasn't got, from scripts/version.sh), or given as HDM_VERSION; VERSION's
//! number and "+dev" when neither is there (a plain `cargo test`). On Windows it also puts the version details into
//! `hdm.exe`.
//!
//! It also writes each built-in language with its area files merged in (`core/languages/<area>.<code>.json`, see
//! src/language_merge.rs) to OUT_DIR, where language.rs includes them.
include!("src/language_merge.rs");

fn languages() {
    println!("cargo:rerun-if-changed=languages");
    println!("cargo:rerun-if-changed=src/language_merge.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let mut names: Vec<String> = std::fs::read_dir("languages")
        .expect("core/languages")
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    for name in &names {
        let Some((code, None)) = language_file(name) else { continue };
        let read = |n: &str| std::fs::read_to_string(format!("languages/{n}")).unwrap_or_else(|e| panic!("languages/{n}: {e}"));
        let areas: Vec<String> = names.iter().filter(|n| matches!(language_file(n), Some((c, Some(_))) if c == code)).map(|n| read(n)).collect();
        let refs: Vec<&str> = areas.iter().map(String::as_str).collect();
        let merged = merge_language(&read(name), &refs).unwrap_or_else(|e| panic!("languages/{name} and its areas: {e}"));
        std::fs::write(out.join(name), merged).expect("a merged language in OUT_DIR");
    }
    for name in &names {
        match language_file(name) {
            Some((code, Some(_))) if !names.contains(&format!("{code}.json")) => panic!("languages/{name}: no {code}.json to add it to"),
            None => panic!("languages/{name}: name it <code>.json or <area>.<code>.json"),
            _ => {}
        }
    }
}

fn main() {
    languages();
    println!("cargo:rerun-if-env-changed=HDM_VERSION");
    println!("cargo:rerun-if-changed=../VERSION");
    println!("cargo:rerun-if-changed=../version.txt");
    let version = std::env::var("HDM_VERSION")
        .ok()
        .or_else(|| std::fs::read_to_string("../version.txt").ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty() && v.starts_with(|c: char| c.is_ascii_digit()))
        .filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-')))
        .unwrap_or_else(|| format!("{}.0+dev", std::fs::read_to_string("../VERSION").unwrap_or_default().trim()));
    println!("cargo:rustc-env=HDM_APP_VERSION={version}");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set("ProductName", "Herb\u{2019}s Download Manager");
        resource.set("FileDescription", "Herb\u{2019}s Download Manager command line");
        resource.set("LegalCopyright", "Herbert Cisneros");
        resource.set("OriginalFilename", "hdm.exe");
        resource.set("ProductVersion", &version);
        resource.set("FileVersion", &version);
        let number = version.split('+').next().unwrap_or_default();
        let mut parts = number.split('.').map(|n| n.parse::<u64>().unwrap_or(0));
        let packed = (0..4).fold(0u64, |acc, _| (acc << 16) | parts.next().unwrap_or(0).min(0xFFFF));
        resource.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        resource.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
        // For hdm.exe alone: linked into the library, it would collide with the app's own (app/build.rs).
        resource.compile_for("hdm").expect("hdm.exe's version details");
    }
}
