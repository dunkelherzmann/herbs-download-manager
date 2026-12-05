//! Hands the app its version: `version.txt` when a build script wrote one (the Flatpak and Windows builds, which
//! have no `sh` or no git history), else VERSION plus the commits since it changed (scripts/version.sh). On
//! Windows it also puts the icon and the version into the program file.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../VERSION");
    println!("cargo:rerun-if-changed=../version.txt");
    println!("cargo:rerun-if-changed=../.git/logs/HEAD");
    let written = std::fs::read_to_string("../version.txt").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let counted = || {
        Command::new("sh")
            .arg("../scripts/version.sh")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let version = written.or_else(counted).unwrap_or_else(|| format!("{}.0", std::fs::read_to_string("../VERSION").unwrap_or_default().trim()));
    println!("cargo:rustc-env=HDM_VERSION={version}");

    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("ProductName", "Herb\u{2019}s Download Manager");
        resource.set("FileDescription", "Herb\u{2019}s Download Manager");
        resource.set("LegalCopyright", "Herbert Cisneros");
        let number: String = version.chars().take_while(|c| *c != '+').collect();
        resource.set("ProductVersion", &version);
        resource.set("FileVersion", &version);
        let mut parts = number.split('.').map(|n| n.parse::<u64>().unwrap_or(0));
        let packed = (0..4).fold(0u64, |acc, _| (acc << 16) | parts.next().unwrap_or(0).min(0xFFFF));
        resource.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        resource.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
        resource.compile().expect("the Windows icon resource");
    }
}
