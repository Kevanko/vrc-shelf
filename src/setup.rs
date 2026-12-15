use std::{
    os::windows::process::CommandExt,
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
