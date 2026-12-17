use super::*;
use rusqlite::{Connection, OpenFlags};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};

fn label(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
pub fn kind(p: &Path) -> &'static str {
    match p
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .as_str()
    {
        "unitypackage" => "Пакет",
        x if x.len() == 3
            && x.starts_with('z')
            && x.as_bytes()[1..].iter().all(u8::is_ascii_digit) =>
        {
            "Том архива"
        }
        "zip" | "7z" | "rar" | "tgz" => "Архив",
        "mp4" | "webm" | "mov" => "Видео",
        "pdf" => "Документ",
        "unity" => "Сцена",
        "prefab" => "Префаб",
        "fbx" | "obj" | "glb" | "gltf" | "vrm" | "pmx" => "Модель",
        "blend" | "spp" | "psd" | "kra" | "clip" | "xcf" | "sbsar" => "Исходник",
        "mat" => "Материал",
        "png" | "jpg" | "jpeg" | "webp" | "tga" | "tif" | "tiff" | "exr" | "bmp" | "hdr" => {
            "Текстура"
        }
        "shader" | "shadergraph" => "Шейдер",
        "anim" | "controller" | "overridecontroller" => "Анимация",
        "wav" | "mp3" | "ogg" | "flac" => "Звук",
        "asset" => "Unity Asset",
        _ => "",
    }
}
fn valid(s: &str) -> bool {
    s.len() == 41
        && s.starts_with("avtr_")
        && s.as_bytes()[5..].iter().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                *c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}
fn avatar(id: &str, db: Option<&Connection>) -> Value {
    let mut a = json!({"id":id});
    if let Some(Ok((name, url, desc))) = db.map(|d| {
        d.query_row(
            "SELECT name,thumbnail_image_url,description FROM cache_avatar WHERE id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1).unwrap_or_default(),
                    r.get::<_, String>(2).unwrap_or_default(),
                ))
            },
        )
    }) {
        a["name"] = json!(name);
        a["desc"] = json!(desc.chars().take(500).collect::<String>());
        if let Some(Ok(version)) = db.map(|d| {
            d.query_row("SELECT version FROM cache_avatar WHERE id=?", [id], |r| {
                r.get::<_, i64>(0)
            })
        }) {
            a["version"] = json!(version);
        }
        let parts: Vec<_> = url.split('/').collect();
        if let Some(i) = parts
            .iter()
            .position(|s| s.starts_with("file_") && valid(&s.replacen("file_", "avtr_", 1)))
        {
            let dir = roaming().join("VRCX/ImageCache").join(parts[i]);
            if let Some(v) = parts.get(i + 1).and_then(|v| v.parse::<u32>().ok()) {
                let p = dir.join(format!("{v}.png"));
                if p.is_file() {
                    a["pic"] = json!(p)
                }
                if url == format!("https://api.vrchat.cloud/api/1/image/{}/{v}/256", parts[i]) {
                    a["url"] = json!(url)
                }
            }
        }
    }
    a
}
fn read_scene(
    p: &Path,
    ids: &mut BTreeMap<String, Vec<String>>,
    refs: &mut BTreeSet<String>,
) -> std::io::Result<()> {
    let mut f = BufReader::new(fs::File::open(p)?);
    let mut s = String::new();
    let mut prop = false;
    loop {
        s.clear();
        if f.read_line(&mut s)? == 0 {
            break;
        }
        let line = s.trim();
        if line.starts_with("blueprintId:") || (prop && line.starts_with("value:")) {
            let id = line.split_once(':').unwrap().1.trim();
            if valid(id) || id.starts_with("wrld_") && valid(&id.replacen("wrld_", "avtr_", 1)) {
                let list = ids.entry(id.to_string()).or_default();
                let scene = label(p);
                if !list.contains(&scene) {
                    list.push(scene)
                }
            }
        }
        prop = line.ends_with("propertyPath: blueprintId");
        if line.starts_with("m_SourcePrefab:") {
            if let Some((_, tail)) = line.split_once("guid: ") {
                refs.insert(tail.split(',').next().unwrap_or("").into());
            }
        }
    }
    Ok(())
}
pub(crate) fn guid(p: &Path) -> Option<String> {
    let mut m = p.as_os_str().to_owned();
    m.push(".meta");
    BufReader::new(fs::File::open(m).ok()?)
        .lines()
        .take(5)
        .flatten()
        .find_map(|s| s.strip_prefix("guid: ").map(str::to_string))
}
pub fn vpm_state(root: &Path) -> Value {
    let manifest = read(&root.join("Packages/vpm-manifest.json"));
    let upm = read(&root.join("Packages/manifest.json"));
    let mut result = json!({});
    if let Some(obj) = upm["dependencies"].as_object() {
        for id in obj.keys() {
            result[id] = json!({"source":"Unity"});
        }
    }
    for field in ["dependencies", "locked"] {
        if let Some(obj) = manifest[field].as_object() {
            for (id, v) in obj {
                if !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                    || matches!(id.as_str(), "" | "." | "..")
                {
                    continue;
                }
                let version = v
                    .as_str()
                    .or_else(|| v["version"].as_str())
                    .unwrap_or_default();
                result[id]["source"] = json!("VPM");
                result[id][field] = json!(version);
            }
        }
    }
    for entry in fs::read_dir(root.join("Packages"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let pkg = read(&entry.path().join("package.json"));
        if let (Some(id), Some(ver)) = (pkg["name"].as_str(), pkg["version"].as_str()) {
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                if result[id].is_null() {
                    result[id] = json!({"source":"Local"})
                }
                result[id]["actual"] = json!(ver);
            }
        }
    }
    result
}
pub fn confirmed(state: &Value, id: &str, ver: &str) -> bool {
    let row = &state[id];
    row["source"] == "VPM"
        && row["actual"] == ver
        && row["locked"].as_str().is_none_or(|v| v == ver)
}
pub fn package_list(root: &Path) -> Value {
    let mut out = BTreeMap::new();
    for name in ["Packages/manifest.json", "Packages/vpm-manifest.json"] {
        let data = read(&root.join(name));
        for field in ["dependencies", "locked"] {
            if let Some(obj) = data[field].as_object() {
                for (k, v) in obj {
                    let ver = v.as_str().or_else(|| v["version"].as_str()).unwrap_or("—");
                    out.insert(
                        k.clone(),
                        if ver.starts_with("file:") {
                            "локальный".into()
                        } else if ver.contains("://") {
                            "Git".into()
                        } else {
                            ver.to_owned()
                        },
                    );
                }
            }
        }
    }
    for entry in fs::read_dir(root.join("Packages"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let pkg = read(&entry.path().join("package.json"));
        if let (Some(id), Some(version)) = (pkg["name"].as_str(), pkg["version"].as_str()) {
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                out.insert(id.to_owned(), version.to_owned());
            }
        }
    }
    json!(out)
}
#[cfg(test)]
#[test]
fn manifest_is_not_an_installation() {
    let row = json!({"pkg":{"source":"VPM","locked":"1.0.0"}});
    assert!(!confirmed(&row, "pkg", "1.0.0"));
    let row = json!({"pkg":{"source":"VPM","locked":"1.0.0","actual":"2.0.0"}});
    assert!(!confirmed(&row, "pkg", "2.0.0"));
    assert!(!confirmed(&row, "pkg", "1.0.0"));
    let row = json!({"pkg":{"source":"VPM","locked":"1.0.0","actual":"1.0.0"}});
    assert!(confirmed(&row, "pkg", "1.0.0"));
}
struct Scanner<'a> {
    db: Option<Connection>,
    projects: Vec<Value>,
    cached: Value,
    next: Value,
    items: Vec<Value>,
    errors: usize,
    incomplete: bool,
    seen: usize,
    app: &'a App,
}
impl Scanner<'_> {
    fn visit(&mut self, dir: &Path, mut owner: Option<usize>, depth: usize) -> u64 {
        if depth > 100 || self.app.cancel.load(Ordering::Relaxed) {
            return 0;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            self.incomplete = true;
            self.errors += 1;
            return 0;
        };
        let project = dir.join("ProjectSettings/ProjectVersion.txt");
        let start = self.items.len();
        let before = self.seen;
        let is_project = owner.is_none() && project.is_file();
        if is_project {
            owner = Some(self.projects.len());
            self.projects.push(Value::Null);
        }
        let mut bytes = 0;
        let mut sizes = BTreeMap::new();
        let mut newest = 0u64;
        let mut top = Vec::new();
        for e in entries {
            if self.app.cancel.load(Ordering::Relaxed) {
                return 0;
            }
            let Ok(e) = e else {
                self.incomplete = true;
                self.errors += 1;
                continue;
            };
            let Ok(m) = e.metadata() else {
                self.incomplete = true;
                self.errors += 1;
                continue;
            };
            #[cfg(windows)]
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                continue;
            }
            let p = e.path();
            let name = label(&p);
            if m.is_dir() {
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "vrchatcache"
                        | ".git"
                        | "node_modules"
                        | "library"
                        | "temp"
                        | "logs"
                        | "obj"
                        | "graphify-out"
                        | ".vs"
                        | "vrcshelf-backups"
                ) {
                    continue;
                }
                if (dir.join(".library").is_file()
                    && matches!(
                        name.to_ascii_lowercase().as_str(),
                        "backups" | "trash" | "import"
                    ))
                    || p == managed().join("Import")
                    || p == managed().join("Backups")
                    || p == managed().join("Trash")
                    || name.starts_with(".creating-")
                    || name.starts_with(".shelf-stage-")
                    || name.starts_with(".shelf-switch-")
                    || (p.starts_with(managed().join("Assets"))
                        && p.join("ProjectSettings/ProjectVersion.txt").is_file())
                {
                    continue;
                }
                let size = self.visit(&p, owner, depth + 1);
                if is_project {
                    sizes.insert(name, size);
                }
                bytes += size;
            } else {
                bytes += m.len();
                self.seen += 1;
                if self.seen.is_multiple_of(4096) {
                    self.app.progress.store(self.seen, Ordering::Relaxed)
                }
                let k = kind(&p);
                if k.is_empty()
                    && !p.ends_with("_PoiyomiShaders/package.json")
                    && !p.ends_with("Dragon/READ-ME.txt")
                {
                    continue;
                }
                let date = m
                    .modified()
                    .ok()
                    .and_then(|v| v.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map(|v| v.as_secs())
                    .unwrap_or_default();
                self.items.push(json!([
                    p,
                    if k.is_empty() {
                        "Метаданные"
                    } else {
                        k
                    },
                    m.len(),
                    owner,
                    date
                ]));
            }
        }
        if let Some(i) = owner.filter(|_| is_project) {
            let mut ids = BTreeMap::new();
            let mut stamps: BTreeMap<String, u64> = BTreeMap::new();
            let mut shader = Value::Null;
            let mut dragon = String::new();
            let mut dragon_version = String::new();
            let mut prefab_hashes = BTreeMap::new();
            let mut scenes = vec![];
            let mut refs = BTreeSet::new();
            let mut count = 0;
            let mut cover = None;
            for (j, item) in self.items.iter().enumerate().skip(start) {
                let path = Path::new(item[0].as_str().unwrap());
                if !path.starts_with(dir.join("Assets")) {
                    continue;
                }
                newest = newest.max(item[4].as_u64().unwrap_or_default());
                top.push((item[2].as_u64().unwrap(), j));
                if path.ends_with("_PoiyomiShaders/package.json") {
                    shader = read(path)
                }
                if path.ends_with("Dragon/READ-ME.txt") {
                    let line = fs::read_to_string(path).unwrap_or_default();
                    if let Some(v) = line.trim().strip_prefix("Nardoragon v") {
                        dragon_version = v
                            .lines()
                            .next()
                            .unwrap_or("")
                            .trim()
                            .chars()
                            .take(16)
                            .collect();
                        dragon = path
                            .parent()
                            .unwrap()
                            .strip_prefix(dir.join("Assets"))
                            .unwrap()
                            .display()
                            .to_string()
                    }
                }
                if item[1] == "Префаб" || item[1] == "Сцена" {
                    stamps.insert(label(path), item[4].as_u64().unwrap_or_default());
                }
                match item[1].as_str().unwrap() {
                    "Сцена"
                        if {
                            scenes.push(path.to_path_buf());
                            read_scene(path, &mut ids, &mut refs).is_err()
                        } =>
                    {
                        self.errors += 1
                    }
                    "Префаб" => count += 1,
                    "Текстура" => {
                        if matches!(
                            label(path).to_lowercase().as_str(),
                            "thumbnail.png"
                                | "cover.png"
                                | "avatar.jpg"
                                | "preview.jpg"
                                | "thumbnail.jpg"
                                | "cover.jpg"
                        ) {
                            cover = Some(j)
                        }
                    }
                    _ => (),
                }
            }
            top.sort_unstable_by(|a, b| b.cmp(a));
            top.truncate(20);
            let mut linked = Vec::new();
            let mut prefab_ids = vec![];
            let mut stats: BTreeMap<String, (usize, u64)> = BTreeMap::new();
            for row in &self.items[start..] {
                let stat = stats
                    .entry(row[1].as_str().unwrap_or("").to_string())
                    .or_default();
                stat.0 += 1;
                stat.1 += row[2].as_u64().unwrap_or_default();
            }
            let base_dirs: Vec<_> = fs::read_dir(dir.join("Assets"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| {
                    let s = n.to_lowercase();
                    !s.ends_with(".meta")
                        && [
                            "novabeast_v",
                            "rexouiumrig",
                            "nardoragon",
                            "naali",
                            "delphy",
                        ]
                        .iter()
                        .any(|k| s.starts_with(k))
                })
                .collect();

            let mut identities = BTreeMap::new();
            for (j, item) in self.items.iter().enumerate().skip(start).filter(|(_, v)| {
                v[1] == "Префаб"
                    && Path::new(v[0].as_str().unwrap()).starts_with(dir.join("Assets"))
            }) {
                prefab_ids.push(j);
                let path = Path::new(item[0].as_str().unwrap());
                let k = item[0].as_str().unwrap();
                #[cfg(windows)]
                use std::os::windows::fs::MetadataExt;
                let stamp = fs::metadata(path)
                    .map(|x| x.last_write_time())
                    .unwrap_or_default();
                let cached = &self.cached[k];
                let record = if cached[0] == stamp && cached[1] == item[2] && stamp != 0 {
                    cached.clone()
                } else if let Ok(bytes) = fs::read(path) {
                    use sha2::{Digest, Sha256};
                    let mut nested = BTreeMap::new();
                    if bytes.contains(&b'_') && bytes.windows(5).any(|s| s == b"avtr_") {
                        let _ = read_scene(path, &mut nested, &mut BTreeSet::new());
                    }
                    json!([
                        stamp,
                        item[2],
                        format!("{:x}", Sha256::digest(&bytes)),
                        nested.keys().filter(|id| valid(id)).collect::<Vec<_>>()
                    ])
                } else {
                    self.errors += 1;
                    Value::Null
                };
                if let Some(hash) = record[2].as_str() {
                    prefab_hashes.insert(j, hash.to_owned());
                }
                if let Some(found) = record[3].as_array() {
                    for id in found.iter().filter_map(Value::as_str) {
                        ids.entry(id.to_owned()).or_default().push(label(path))
                    }
                }
                self.next[k] = record;
                if let Some(g) = guid(Path::new(item[0].as_str().unwrap())) {
                    if refs.contains(&g) {
                        linked.push(j)
                    }
                    identities.insert(j, g);
                }
            }
            let world = ids
                .iter()
                .filter(|(k, _)| k.starts_with("wrld_"))
                .max_by_key(|(_, s)| s.len())
                .map(|(id, scenes)| json!({"id":id,"scenes":scenes}));
            ids.retain(|id, _| id.starts_with("avtr_"));
            let mut avatars: Vec<_> = ids
                .into_iter()
                .map(|(id, scenes)| {
                    let mut a = avatar(&id, self.db.as_ref());
                    a["stamp"] = json!(scenes
                        .iter()
                        .filter_map(|s| stamps.get(s))
                        .max()
                        .copied()
                        .unwrap_or_default());
                    if let Some(db) = self.db.as_ref() {
                        if let Ok(updated) = db.query_row(
                            "SELECT updated_at FROM cache_avatar WHERE id=?",
                            [&id],
                            |r| r.get::<_, String>(0),
                        ) {
                            a["updated"] = json!(updated)
                        }
                    }
                    a["scenes"] = json!(scenes);
                    a
                })
                .collect();
            avatars.sort_by(|a, b| {
                b["updated"]
                    .as_str()
                    .cmp(&a["updated"].as_str())
                    .then(b["stamp"].as_u64().cmp(&a["stamp"].as_u64()))
            });
            let version = fs::read_to_string(project)
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or("")
                .split_whitespace()
                .last()
                .unwrap_or("")
                .to_string();
            self.projects[i] = json!({"hashes":prefab_hashes,"dragon":dragon,"baseVersion":dragon_version,"shader":shader,"stats":stats,"baseDirs":base_dirs,"prefabIds":prefab_ids,"ids":identities,"scenes":scenes,"files":self.seen-before,"newest":newest,"world":world,"path":dir,"name":label(dir),"bytes":bytes,"sizes":sizes,"top":top,"avatars":avatars,"cover":cover,"prefabs":count,"linked":linked,"version":version,"packages":package_list(dir),"vpm":vpm_state(dir),"assets":dir.join("Assets").is_dir()});
            self.app.count.store(i + 1, Ordering::Relaxed);
        }
        bytes
    }
}
pub fn scan(root: &Path, app: &App) -> Value {
    let mut s = Scanner {
        db: Connection::open_with_flags(
            roaming().join("VRCX/VRCX.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .ok(),
        projects: vec![],
        cached: if cfg!(test) {
            Value::Null
        } else {
            read(&home().join("prefab-index.json"))
        },
        next: json!({}),
        items: vec![],
        errors: 0,
        incomplete: false,
        seen: 0,
        app,
    };
    s.visit(root, None, 0);
    if !cfg!(test) {
        let mut scanned = vec![root.to_owned()];
        for item in read(&home().join("sources.json"))
            .as_array()
            .into_iter()
            .flatten()
        {
            let Some(name) = item.as_str() else { continue };
            let extra = Path::new(name);
            if !extra.is_absolute()
                || extra.parent().is_none()
                || !extra.is_dir()
                || extra
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
                || scanned
                    .iter()
                    .any(|p| extra.starts_with(p) || p.starts_with(extra))
            {
                continue;
            }
            #[cfg(windows)]
            use std::os::windows::fs::MetadataExt;
            if extra
                .ancestors()
                .any(|p| fs::symlink_metadata(p).map_or(true, |m| m.file_attributes() & 0x400 != 0))
            {
                continue;
            }
            s.visit(extra, None, 0);
            scanned.push(extra.to_owned());
        }
        let mut unique = std::collections::HashSet::new();
        for name in read(&home().join("discovery.json"))
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let path = Path::new(name);
            if !path.is_absolute()
                || path.parent().is_none()
                || path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
                || scanned
                    .iter()
                    .any(|p| path.starts_with(p) || p.starts_with(path))
                || !unique.insert(path.to_owned())
                || path.ancestors().any(|p| {
                    fs::symlink_metadata(p).map_or(true, |m| {
                        #[cfg(windows)]
                        {
                            use std::os::windows::fs::MetadataExt;
                            m.file_attributes() & 0x400 != 0
                        }
                        #[cfg(not(windows))]
                        {
                            m.is_symlink()
                        }
                    })
                })
                || path
                    .ancestors()
                    .skip(1)
                    .any(|p| p.join("ProjectSettings/ProjectVersion.txt").exists())
            {
                continue;
            }
            if path.join("Assets").is_dir()
                && path.join("ProjectSettings/ProjectVersion.txt").is_file()
            {
                s.visit(path, None, 0);
            } else if path.is_file()
                && matches!(kind(path), "Пакет" | "Архив")
                && !Path::new(&format!("{name}.meta")).exists()
            {
                if let Ok(m) = path.metadata() {
                    let date = m
                        .modified()
                        .ok()
                        .and_then(|v| v.duration_since(SystemTime::UNIX_EPOCH).ok())
                        .map(|v| v.as_secs())
                        .unwrap_or_default();
                    s.items.push(json!([path, kind(path), m.len(), null, date]));
                    s.seen += 1;
                }
            }
        }
    }
    if !cfg!(test) {
        sessions(&mut s.projects);
        if !app.cancel.load(Ordering::Relaxed) && !s.projects.is_empty() {
            let _ = fs::write(home().join("prefab-index.json"), s.next.to_string());
        }
    }
    let mut previews = BTreeMap::new();
    for e in fs::read_dir(home()).into_iter().flatten().flatten() {
        let name = label(&e.path());
        if !name.starts_with("scene-") || !name.ends_with(".json") {
            continue;
        }
        let mut report = read(&e.path());
        if let Some(p) = s
            .projects
            .iter_mut()
            .find(|p| p["path"] == report["project"])
        {
            if let Some(items) = report["previews"].take().as_array() {
                for item in items {
                    if let (Some(k), Some(g)) = (item["path"].as_str(), item["guid"].as_str()) {
                        previews.insert(k.to_owned(), g.to_owned());
                    }
                }
            }
            p["report"] = report;
        }
    }
    let mut quick = BTreeMap::new();
    for (j, v) in s.items.iter().enumerate() {
        if v[3].is_null() && (v[1] == "Пакет" || v[1] == "Архив") {
            quick.insert(j, v);
        }
    }
    for p in &s.projects {
        for item in p["top"].as_array().into_iter().flatten() {
            let j = item[1].as_u64().unwrap() as usize;
            quick.insert(j, &s.items[j]);
        }
        for item in p["prefabIds"].as_array().into_iter().flatten() {
            let j = item.as_u64().unwrap() as usize;
            quick.insert(j, &s.items[j]);
        }
    }
    let mut result = json!({"incomplete":s.incomplete,"quick":quick,"previews":previews,"projects":s.projects,"total":s.items.len(),"errors":s.errors,"seen":s.seen,"when":now(),"db":s.db.is_some(),"root":root});
    result["items"] = Value::Array(s.items);
    result
}

#[cfg(windows)]
fn editor_pids() -> Option<Vec<u32>> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    // Read a process snapshot only. The handle is closed on every successful acquisition.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut row: PROCESSENTRY32W = std::mem::zeroed();
        row.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = Vec::new();
        let mut more = Process32FirstW(snap, &mut row);
        while more != 0 {
            if row.szExeFile[9] == 0
                && String::from_utf16_lossy(&row.szExeFile[..9]).eq_ignore_ascii_case("Unity.exe")
            {
                found.push(row.th32ProcessID);
            }
            more = Process32NextW(snap, &mut row);
        }
        CloseHandle(snap);
        found.sort_unstable();
        Some(found)
    }
}
#[cfg(not(windows))]
pub fn active_editors() -> Value {
    let mut result = json!({});
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .bytes()
            .all(|b| b.is_ascii_digit())
        {
            continue;
        }
        let Ok(args) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let parts: Vec<_> = args.split(|x| *x == 0).collect();
        if parts.first().is_none_or(|x| !x.ends_with(b"/Unity")) {
            continue;
        }
        for pair in parts.windows(2) {
            if pair[0].eq_ignore_ascii_case(b"-projectPath") {
                let k = String::from_utf8_lossy(pair[1]).to_lowercase();
                result[k] = json!(entry
                    .metadata()
                    .ok()
                    .and_then(|x| x.modified().ok())
                    .and_then(|x| x.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map_or(0, |x| x.as_secs()));
            }
        }
    }
    result
}
#[cfg(windows)]
pub fn active_editors() -> Value {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(Vec<u32>, Value)>> = Mutex::new(None);
    let mut slot = CACHE.lock().unwrap();
    let Some(pids) = editor_pids() else {
        return Value::Null;
    };
    if let Some((ids, v)) = slot.as_ref() {
        if ids == &pids {
            return v.clone();
        }
    }
    if pids.is_empty() {
        *slot = Some((pids, json!({})));
        return json!({});
    }
    let value = query_editors();
    if value.is_object() {
        *slot = Some((pids, value.clone()))
    }
    value
}
#[cfg(windows)]
fn query_editors() -> Value {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    let cmd = r#"[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$x=@{};Get-CimInstance Win32_Process -Filter "Name='Unity.exe'" | ForEach-Object { if($_.CommandLine -match '(?i)-projectPath\s+(?:"([^"]+)"|(\S+))'){ $p=($Matches[1]+$Matches[2]).Replace('/','\').TrimEnd('\').ToLowerInvariant();$x[$p]=([DateTimeOffset]$_.CreationDate).ToUnixTimeSeconds() }};ConvertTo-Json -Compress $x"#;
    let current: Value = std::process::Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .output()
        .ok()
        .and_then(|r| serde_json::from_slice(&r.stdout).ok())
        .unwrap_or_default();
    current
}
fn sessions(projects: &mut [Value]) {
    let current = active_editors();
    let file = home().join("opened.json");
    let hub = read(&home().join("hub-opens.json"));
    let mut history = read(&file);
    if !history.is_object() {
        history = json!({})
    }
    for p in projects {
        let path = p["path"].as_str().unwrap_or_default().to_owned();
        let k = path.to_lowercase();
        let open = current[&k].as_u64();
        if let Some(t) = open.or_else(|| hub[&k].as_u64().max(history[&k].as_u64())) {
            history[&k] = json!(t)
        }
        p["open"] = json!(open.is_some());
        p["estimate"] = json!(history[&k].is_null());
        let stamp = fs::metadata(Path::new(&path).join("Library/LastSceneManagerSetup.txt"))
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        let last = fs::read_dir(Path::new(&path).join("Logs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                f.metadata()
                    .ok()?
                    .modified()
                    .ok()?
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs())
            })
            .max();
        p["opened"] = json!(history[&k].as_u64().or(stamp.max(last)).unwrap_or_default());
    }
    let _ = fs::write(file, history.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    // Guard the distinction between scene IDs, Assets prefabs and package files.
    #[test]
    fn finds_scene_ids_and_direct_project_links() {
        let root = std::env::current_dir()
            .unwrap()
            .join(".scratch")
            .join(format!("catalog-{}", std::process::id()));
        assert!(!root.exists());
        for d in ["ProjectSettings", "Assets", "Packages", "Library"] {
            fs::create_dir_all(root.join(d)).unwrap()
        }
        fs::write(
            root.join("ProjectSettings/ProjectVersion.txt"),
            "m_EditorVersion: 2022.3.22f1",
        )
        .unwrap();
        for d in ["Assets", "Packages", "Library"] {
            fs::write(root.join(d).join("fox.prefab"), "").unwrap();
            fs::write(root.join(d).join("fox.prefab.meta"), "guid: abc\n").unwrap();
        }
        fs::write(root.join("Assets/demo.unity"),"  blueprintId: avtr_00000000-0000-0000-0000-000000000001\n  propertyPath: blueprintId\n  value: avtr_00000000-0000-0000-0000-000000000002\n  m_SourcePrefab: {fileID: 1, guid: abc, type: 3}").unwrap();
        fs::write(
            root.join("Assets/fox.prefab"),
            "propertyPath: blueprintId\nvalue: avtr_00000000-0000-0000-0000-000000000003",
        )
        .unwrap();
        let v = scan(&root, &App::default());
        let p = &v["projects"][0];
        assert_eq!(p["prefabs"], 1);
        assert_eq!(p["prefabIds"].as_array().unwrap().len(), 1);
        assert_eq!(v["quick"].as_object().unwrap().len(), 2);
        assert_eq!(p["stats"]["Префаб"][0], 2);
        assert_eq!(p["avatars"].as_array().unwrap().len(), 3);
        assert_eq!(p["linked"].as_array().unwrap().len(), 1);
        assert_eq!(v["total"], 3);
        assert!(root
            .canonicalize()
            .unwrap()
            .starts_with(Path::new(".scratch").canonicalize().unwrap()));
        fs::remove_dir_all(root).unwrap()
    }
}
