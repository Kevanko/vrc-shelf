fn main() {
    println!("cargo:rustc-check-cfg=cfg(shelf_desktop)");
    println!("cargo:rustc-cfg=shelf_desktop");

    let root = std::path::Path::new("../vrc-get-gui/project-templates");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut src = String::from("pub const TEMPLATES: &[(&str,&str,&[u8])] = &[");
    for line in std::fs::read_to_string(root.join("list.txt"))
        .unwrap()
        .lines()
    {
        let Some((id, _)) = line.split_once(':') else {
            continue;
        };
        let base = root.join(id);
        let mut pending = vec![base.clone()];
        while let Some(dir) = pending.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    pending.push(p);
                    continue;
                }
                let rel = p
                    .strip_prefix(&base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                src.push_str(&format!(
                    "({id:?},{rel:?},include_bytes!({:?})),",
                    p.canonicalize().unwrap()
                ));
            }
        }
    }
    src.push_str("];");
    std::fs::write(
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("templates.rs"),
        src,
    )
    .unwrap();
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../vrc-get-gui/icons/icon.ico");
        winres::WindowsResource::new()
            .set_icon("../vrc-get-gui/icons/icon.ico")
            .set("ProductName", "VRC Shelf")
            .set("FileDescription", "VRC Shelf")
            .compile()
            .unwrap();
    }
}
