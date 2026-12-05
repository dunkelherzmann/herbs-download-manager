//! The app's version for `hd_core::version()`: written by each platform's build script into `version.txt` at the
//! repository's root ("0.1.113", or "0.1.113+branch.2" for a build main hasn't got, from scripts/version.sh), or given as HDM_VERSION; VERSION's
//! number and "+dev" when neither is there (a plain `cargo test`). On Windows it also puts the version details into
//! `hdm.exe`.
fn main() {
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
