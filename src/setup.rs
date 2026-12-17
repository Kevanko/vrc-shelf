#[cfg(not(windows))]
use super::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};
static ROOT: OnceLock<PathBuf> = OnceLock::new();
static MANAGED: OnceLock<PathBuf> = OnceLock::new();
pub fn library_root() -> &'static Path {
    ROOT.get_or_init(|| std::env::temp_dir().join("shelf-tests"))
}
pub fn managed() -> &'static Path {
    MANAGED.get_or_init(|| library_root().join("VRC Shelf"))
}
pub fn python() -> PathBuf {
    if cfg!(target_os = "linux") {
        return PathBuf::from("/usr/bin/python3");
    }
    let embedded = std::env::current_exe()
        .unwrap()
        .with_file_name("../runtime/python.exe");
    if embedded.is_file() {
        return embedded;
    }
    let path = std::env::current_exe()
        .unwrap()
        .with_file_name("../.venv/Scripts/python.exe");
    if path.is_file() {
        path
    } else {
        PathBuf::from("python.exe")
    }
}
pub fn start() -> bool {
    #[cfg(target_os = "linux")]
    {
        let config = PathBuf::from(std::env::var_os("HOME").unwrap()).join(".config");
        std::env::set_var("APPDATA", &config);
        std::env::set_var("LOCALAPPDATA", &config);
        std::env::set_var(
            "SHELF_7Z",
            if Path::new("/usr/bin/7zz").exists() {
                "7zz"
            } else {
                "7z"
            },
        );
    }
    let zip = std::env::current_exe().unwrap().with_file_name("7z.exe");
    if zip.is_file() {
        std::env::set_var("SHELF_7Z", zip);
    }
    let mut cmd = Command::new(python());
    cmd.args(["-I", "-B", "-X", "utf8"])
        .arg(
            std::env::current_exe()
                .unwrap()
                .with_file_name("../scripts/setup_library.py"),
        )
        .creation_flags(0x08000000);
    if std::env::args_os().any(|a| a == "--choose") {
        cmd.arg("--choose");
    }
    if !std::env::args_os().any(|a| a == "--index" || a == "--choose" || a == "--check-view") {
        cmd.env("SHELF_CHECK_RELEASE", env!("CARGO_PKG_VERSION"));
    }
    if let Ok(out) = cmd.output() {
        if out.status.success() {
            if let Ok([root, cache, backups]) = serde_json::from_slice::<[PathBuf; 3]>(&out.stdout)
            {
                std::env::set_var("SHELF_ROOT", &root);
                std::env::set_var("SHELF_HOME", cache);
                std::env::set_var("SHELF_BACKUPS", backups);
                return ROOT.set(root).is_ok();
            }
        }
        if out.status.code() == Some(2) {
            return false;
        }
    }
    let _=Command::new("powershell.exe").args(["-NoProfile","-Command","Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.MessageBox]::Show('Run Install.cmd from the extracted source directory and check Python 3.14.', 'VRC Shelf')"]).creation_flags(0x08000000).status();
    false
}
