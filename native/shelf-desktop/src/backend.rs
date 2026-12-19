// SPDX-License-Identifier: MPL-2.0
use super::*;
use base64::Engine;
use std::fs;
use std::sync::mpsc::{Receiver, Sender, channel};
pub type Reply = (Value, Result<Value, String>);
pub struct Worker {
    pub home: PathBuf,
    tx: Sender<Value>,
    pub watch_projects: Sender<Vec<String>>,
    pub activity: Receiver<ProjectActivity>,
    art: Sender<(String, Value)>,
    pub images: Receiver<(String, Option<egui::ColorImage>)>,
    pub events: Receiver<Reply>,
}
fn home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        })
        .join("com.kevanko.vrc-shelf/shelf")
}
pub(crate) fn decode(data: &str) -> Option<egui::ColorImage> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.split_once(',')?.1)
        .ok()?;
    let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if w as u64 * h as u64 > 32000000 {
        return None;
    }
    let img = image::load_from_memory(&bytes)
        .ok()?
        .thumbnail(460, 360)
        .to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}
#[derive(Default, Clone, PartialEq, Debug)]
pub struct ProjectActivity {
    pub active: std::collections::BTreeMap<String, i64>,
    pub opened: std::collections::BTreeMap<String, i64>,
}
pub fn editor_active(lock: &Path) -> bool {
    #[cfg(windows)]
    {
        matches!(fs::File::open(lock),Err(e) if matches!(e.raw_os_error(),Some(32|33)))
    }
    #[cfg(not(windows))]
    {
        lock.is_file()
    }
}
impl ProjectActivity {
    pub fn load(file: &Path) -> Self {
        Self {
            opened: serde_json::from_value(read(file)).unwrap_or_default(),
            ..Default::default()
        }
    }
    pub fn refresh(&mut self, paths: &[String], file: &Path) -> bool {
        let mut active = std::collections::BTreeMap::new();
        let mut dirty = false;
        for path in paths {
            let lock = Path::new(path).join("Temp/UnityLockfile");
            let Ok(meta) = lock.metadata() else { continue };
            if !meta.is_file() || !editor_active(&lock) {
                continue;
            }
            let key = crate::ui::norm(path);
            let opened = self.active.get(&key).copied().unwrap_or_else(|| {
                meta.created()
                    .into_iter()
                    .chain(meta.modified())
                    .max()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|t| t.as_millis() as i64)
                    .unwrap_or_default()
            });
            active.insert(key.clone(), opened);
            if self.opened.get(&key) != Some(&opened) {
                self.opened.insert(key, opened);
                dirty = true;
            }
        }
        if dirty && let Err(e) = self.save(file) {
            log::warn!("Failed to save project activity: {e}");
        }
        let changed = self.active != active;
        self.active = active;
        changed
    }
    fn save(&self, file: &Path) -> std::io::Result<()> {
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut tmp, &self.opened)?;
        tmp.persist(file)?;
        Ok(())
    }
}
impl Worker {
    pub fn start(ctx: &egui::Context) -> Self {
        let home = home();
        let (watch_projects, rx_paths) = channel::<Vec<String>>();
        let (send_activity, activity) = channel();
        let file = home.join("opened-projects.json");
        let ctx_activity = ctx.clone();
        std::thread::spawn(move || {
            let mut state = ProjectActivity::load(&file);
            let mut paths = Vec::new();
            loop {
                let reset = match rx_paths.recv_timeout(std::time::Duration::from_secs(1)) {
                    Ok(p) => {
                        paths = p;
                        while let Ok(new) = rx_paths.try_recv() {
                            paths = new;
                        }
                        true
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => false,
                };
                if state.refresh(&paths, &file) || reset {
                    if send_activity.send(state.clone()).is_err() {
                        break;
                    }
                    ctx_activity.request_repaint();
                }
            }
        });
        let (tx, rx) = channel::<Value>();
        let (reply, events) = channel();
        let (art, pictures) = channel::<(String, Value)>();
        let (display, images) = channel();
        let dir = home.clone();
        let ui = ctx.clone();
        std::thread::spawn(move || {
            for (key, q) in pictures {
                let img = commands::local(&dir, &q)
                    .ok()
                    .and_then(|r| decode(s(&r, "image")));
                if display.send((key, img)).is_err() {
                    break;
                }
                ui.request_repaint()
            }
        });
        let dir = home.clone();
        let ui = ctx.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .unwrap();
            for q in rx {
                let op = s(&q, "op");
                let res = if matches!(op, "create" | "copy") {
                    create(&q).map_err(|e| e.to_string())
                } else if op.starts_with("vpm_") {
                    rt.block_on(vpm::execute(&q, &dir))
                        .map_err(|e| e.to_string())
                } else if matches!(
                    op,
                    "store" | "product" | "cover" | "auto" | "check" | "download" | "install"
                ) {
                    rt.block_on(commands::network(&dir, &q))
                } else {
                    commands::local(&dir, &q)
                };
                if reply.send((q, res)).is_err() {
                    break;
                }
                ui.request_repaint()
            }
        });
        Self {
            home,
            watch_projects,
            activity,
            tx,
            art,
            images,
            events,
        }
    }
    pub fn send(&self, q: Value) {
        let _ = self.tx.send(q);
    }
    pub fn image(&self, id: String, q: Value) {
        let _ = self.art.send((id, q));
    }
    pub fn cancel(&self) {
        if self.home.join("scanning.json").is_file() {
            let _ = fs::write(self.home.join("cancel.scan"), b"stop");
        }
    }
}
include!(concat!(env!("OUT_DIR"), "/templates.rs"));
pub(crate) fn create(q: &Value) -> Result<Value, Box<dyn std::error::Error>> {
    let base = Path::new(s(q, "base"));
    let name = s(q, "name").trim();
    if !base.is_absolute()
        || !base.is_dir()
        || base
            .ancestors()
            .any(|d| d.join("ProjectSettings/ProjectVersion.txt").exists())
        || name.is_empty()
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
    {
        return Err("Проверьте папку и название проекта".into());
    }
    let dest = base.join(name);
    if dest.try_exists()? {
        return Err("Папка уже существует".into());
    }
    let tmp = tempfile::Builder::new()
        .prefix(".shelf-new-")
        .tempdir_in(base)?;
    let target = tmp.path();
    let template = &q["template"];
    if template.is_object()
        && (!arr(template, "versions").contains(&q["version"]) || template["error"].is_string())
    {
        return Err("Проверьте версию шаблона".into());
    }
    if q["op"] == "copy" || template["folder"].is_string() {
        let src = Path::new(if template["folder"].is_string() {
            s(template, "folder")
        } else {
            s(q, "project")
        });
        if !src.is_absolute()
            || !src.join("ProjectSettings/ProjectVersion.txt").is_file()
            || src.join("Temp/UnityLockfile").exists()
        {
            return Err("Для копирования выберите закрытый проект".into());
        }
        let mut todo = vec![];
        for part in ["Assets", "Packages", "ProjectSettings"] {
            let path = src.join(part);
            if path.is_dir() {
                todo.push(path)
            }
        }
        while let Some(dir) = todo.pop() {
            if dir.symlink_metadata()?.is_symlink() {
                return Err("В проекте обнаружена ссылка".into());
            }
            fs::create_dir_all(target.join(dir.strip_prefix(src)?))?;
            for f in fs::read_dir(&dir)? {
                let file = f?;
                let m = file.metadata()?;
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if m.file_attributes() & 0x400 != 0 {
                        return Err("Нельзя копировать точки подключения".into());
                    }
                }
                if m.is_symlink() {
                    return Err("В проекте обнаружена ссылка".into());
                }
                if m.is_dir() {
                    todo.push(file.path())
                } else if m.is_file() {
                    fs::copy(file.path(), target.join(file.path().strip_prefix(src)?))?;
                }
            }
        }
    } else {
        let version = s(q, "version");
        if vrc_get_vpm::version::UnityVersion::parse(version).is_none() {
            return Err("Укажите версию Unity".into());
        }
        let kind = q["kind"].as_u64().unwrap_or_default();
        for part in ["Assets", "Packages", "ProjectSettings"] {
            fs::create_dir_all(target.join(part))?
        }
        if kind == 2 {
            fs::write(
                target.join("ProjectSettings/ProjectVersion.txt"),
                format!("m_EditorVersion: {version}\n"),
            )?;
            fs::write(
                target.join("Packages/manifest.json"),
                r#"{"dependencies":{}}"#,
            )?;
        } else {
            let key = format!("{}-{version}", if kind == 0 { "avatars" } else { "worlds" });
            for &(id, rel, data) in TEMPLATES {
                if id == key {
                    let f = target.join(rel);
                    fs::create_dir_all(f.parent().unwrap())?;
                    fs::write(f, data)?
                }
            }
            if !target.join("ProjectSettings/ProjectVersion.txt").is_file() {
                return Err("Нет подходящего шаблона для этой версии Unity".into());
            }
        }
    }
    if q["op"] != "copy" {
        let config = target.join("ProjectSettings/ProjectSettings.asset");
        if config.exists() {
            let src = fs::read_to_string(&config)?;
            let id = uuid::Uuid::new_v4().simple().to_string();
            let edited = src
                .lines()
                .map(|l| {
                    if l.trim_start().starts_with("productName:") {
                        format!("  productName: {}", json!(name))
                    } else if l.trim_start().starts_with("productGUID:") {
                        format!("  productGUID: {id}")
                    } else {
                        l.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(config, edited)?
        }
        templates::apply(target, template)?;
    }
    if dest.try_exists()? {
        return Err("Папка уже существует".into());
    }
    fs::rename(target, &dest)?;
    Ok(json!({"path":dest}))
}

#[test]
fn templates_and_copy() {
    let temp = tempfile::tempdir().unwrap();
    let ids = TEMPLATES
        .iter()
        .map(|t| t.0)
        .collect::<std::collections::BTreeSet<_>>();
    assert!(ids.len() >= 8);
    for id in ids {
        let (ty, ver) = id.split_once('-').unwrap();
        let q = json!({"op":"create","name":id,"version":ver,"base":temp.path(),"kind":u8::from(ty=="worlds")});
        create(&q).unwrap();
        assert!(create(&q).is_err());
        let p = temp.path().join(id);
        assert!(
            fs::read_to_string(p.join("ProjectSettings/ProjectVersion.txt"))
                .unwrap()
                .contains(ver)
        );
        fs::create_dir(p.join("Library")).unwrap();
        let dest = format!("Копия {id}");
        create(&json!({"op":"copy","base":temp.path(),"name":dest,"project":p})).unwrap();
        assert!(!temp.path().join(&dest).join("Library").exists());
        assert!(
            temp.path()
                .join(dest)
                .join("Packages/manifest.json")
                .is_file()
        );
    }
}

#[test]
fn template_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let home = root.join("profile");
    let run = |q: Value| templates::catalog(root, &home, &q);
    let def = json!({"$type":"com.anatawa12.vrc-get.custom-template","formatVersion":"1.0","displayName":"Example","base":templates::BASES[0],"id":"test.avatar","unityVersion":"2022.x.x","vpmDependencies":{"com.test.asset":"1.0.0"}});
    let saved = run(json!({"op":"vpm_template_save","definition":def})).unwrap();
    assert_eq!(saved[0]["versions"].as_array().unwrap().len(), 2);
    fn pack(p: &Path, path: &str, data: &[u8]) {
        const ID: &str = "aaaaaaabaaaaaaabaaaaaaabaaaaaaab";
        let out = flate2::write::GzEncoder::new(
            std::fs::File::create(p).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(out);
        for (name, bytes) in [
            ("pathname", path.as_bytes()),
            ("asset", data),
            ("asset.meta", format!("guid: {ID}\n").as_bytes()),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(bytes.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, format!("{ID}/{name}"), bytes)
                .unwrap()
        }
        tar.into_inner().unwrap().finish().unwrap();
    }
    let mut child = def.clone();
    let pkg = root.join("Пакет [test].unitypackage");
    pack(&pkg, "Assets/Example.txt", b"template");
    child["unityPackages"] = json!([pkg]);
    child["base"] = json!("test.avatar");
    child["id"] = json!("test.child");
    child["displayName"] = json!("Child");
    let saved = run(json!({"op":"vpm_template_save","definition":child})).unwrap();
    let template = &saved[0];
    assert_eq!(template["id"], "test.child");
    let mut q = json!({"op":"create","base":root,"name":"Custom","kind":template["kind"],"version":"6000.0.67f1","template":template});
    assert!(create(&q).is_err());
    assert!(!root.join("Custom").exists());
    q["version"] = json!("2022.3.22f1");
    create(&q).unwrap();
    assert!(
        read(root.join("Custom/Packages/vpm-manifest.json"))["dependencies"]["com.test.asset"]
            .is_object()
    );
    assert_eq!(
        std::fs::read(root.join("Custom/Assets/Example.txt")).unwrap(),
        b"template"
    );
    let mut action = json!({"op":"vpm_template_remove","id":"test.avatar","hash":saved[1]["hash"]});
    assert!(run(action.clone()).is_err());
    action["id"] = template["id"].clone();
    action["hash"] = template["hash"].clone();
    action["op"] = json!("vpm_template_export");
    action["dest"] = json!(root.join("out.alcomtemplate"));
    run(action.clone()).unwrap();
    assert!(run(action.clone()).is_err());
    action["op"] = json!("vpm_template_remove");
    assert_eq!(run(action).unwrap().as_array().unwrap().len(), 1);
    let folder = root.join("Templates/Test");
    for sub in ["Assets", "ProjectSettings", "Packages"] {
        fs::create_dir_all(folder.join(sub)).unwrap();
    }
    fs::write(
        folder.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 2022.3.22f1",
    )
    .unwrap();
    fs::write(folder.join("package.json"), "{}").unwrap();
    fs::write(folder.join("Assets/test.txt"), "Example").unwrap();
    let templates = run(json!({"op":"vpm_templates"})).unwrap();
    q["name"] = json!("VCC");
    q["template"] = templates[1].clone();
    create(&q).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("VCC/Assets/test.txt")).unwrap(),
        "Example"
    );
}
