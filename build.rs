use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=src/shelf.ico");
    println!("cargo:rerun-if-changed=src/app.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("shelf.res");
    let rc = env::var_os("RC").map(PathBuf::from).unwrap_or_else(|| {
        for root in [r"C:\Program Files (x86)\Windows Kits\10\bin"] {
            if let Some(rc) = std::fs::read_dir(root)
                .into_iter()
                .flatten()
                .flatten()
                .map(|d| d.path().join("x64/rc.exe"))
                .filter(|p| p.exists())
                .max()
            {
                return rc;
            }
        }
        PathBuf::from("rc.exe")
    });
    let result = Command::new(rc)
        .current_dir("src")
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("app.rc")
        .status()
        .unwrap();
    assert!(result.success());
    println!("cargo:rustc-link-arg={}", out.display())
}
