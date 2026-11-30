//! The app's version for `hd_core::version()`: written by each platform's build script into `version.txt` at the
//! repository's root ("0.1.113", or "0.1.113+branch.2" for a build main hasn't got, from scripts/version.sh), or given as HDM_VERSION; VERSION's
//! number and "+dev" when neither is there (a plain `cargo test`).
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
}
