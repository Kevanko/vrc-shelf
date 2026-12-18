// SPDX-License-Identifier: MPL-2.0
use super::*;
use base64::Engine;
use std::{
    collections::{BTreeSet, HashSet},
    io::{BufReader, Write},
    path::PathBuf,
    time::Instant,
};
use tempfile::TempDir;
const GIB: u64 = 1 << 30;
fn require(ok: bool, msg: &str) -> Result<()> {
    if !ok {
        return Err(err(msg));
    }
    Ok(())
}
fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
fn ext(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn allowed(p: &Path) -> bool {
    matches!(
        ext(p).as_str(),
        "unitypackage"
            | "zip"
            | "fbx"
            | "blend"
            | "spp"
            | "spsm"
            | "psd"
            | "rar"
            | "7z"
            | "prefab"
            | "obj"
            | "glb"
            | "gltf"
    )
}
fn clean(p: &Path) -> bool {
    p.is_absolute()
        && !text(p).starts_with("\\\\")
        && !p
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        && p.ancestors().all(|x| match fs::symlink_metadata(x) {
            Ok(m) => !linked(&m),
            Err(e) => e.kind() == io::ErrorKind::NotFound,
        })
}
fn valid_part(s: &str) -> bool {
    safe_name(s)
        && !s.starts_with(' ')
        && !s.chars().any(|c| c.is_control() || "<>|?*\"".contains(c))
}
fn valid_path(name: &str) -> bool {
    (name.starts_with("Assets/") || name.starts_with("Packages/"))
        && name.split('/').all(valid_part)
        && !name.to_ascii_lowercase().ends_with(".meta")
}
fn guid(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
}
fn meta_guid(b: &[u8]) -> String {
    String::from_utf8_lossy(b)
        .lines()
        .filter_map(|s| s.strip_prefix("guid:"))
        .map(str::trim)
        .find(|s| guid(s))
        .unwrap_or("")
        .into()
}
fn stream_hash(mut src: impl Read, mut out: impl Write) -> Result<String> {
    let mut digest = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
        out.write_all(&buf[..n])?
    }
    Ok(hex::encode(digest.finalize()))
}
fn digest(p: &Path) -> Result<String> {
    stream_hash(File::open(p)?, io::sink())
}
pub(super) fn image(bytes: &[u8]) -> Option<String> {
    let kind = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    Some(format!(
        "data:image/{kind};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}
fn sidecar(p: &Path, member: &str) -> Option<PathBuf> {
    for base in [
        p.with_file_name(Path::new(member).file_name().unwrap_or_default()),
        p.to_owned(),
    ] {
        if !base.is_file() && base.is_dir() {
            continue;
        }
        if !valid_part(base.file_name()?.to_str()?) {
            continue;
        }
        for suffix in ["png", "jpg", "jpeg", "webp"] {
            let file = base.with_extension(suffix);
            if regular(&file) {
                return Some(file);
            }
        }
    }
    None
}
fn stopped(home: &Path) -> Result<()> {
    require(
        !home.join("cancel.scan").exists(),
        "Поиск остановлен. Предыдущий каталог сохранён.",
    )
}
#[derive(Default)]
struct Entry {
    path: Option<String>,
    meta: Option<String>,
    asset: Option<String>,
    size: u64,
    pic: Vec<u8>,
}
fn unpack(home: &Path, pack: &Path, stage: Option<&Path>) -> Result<BTreeMap<String, Entry>> {
    use std::io::BufRead;
    let mut src = BufReader::new(File::open(pack)?);
    let stream: Box<dyn Read> = if src.fill_buf()?.starts_with(&[31, 139]) {
        Box::new(flate2::read::MultiGzDecoder::new(src))
    } else {
        Box::new(src)
    };
    let mut archive = tar::Archive::new(stream.take(8 * GIB));
    let mut records = BTreeMap::<String, Entry>::new();
    let mut pictures = 12 << 20;
    for (i, f) in archive.entries()?.enumerate() {
        if i % 128 == 0 && stage.is_none() {
            stopped(home)?
        }
        let mut f = f?;
        require(
            i < 180000 && f.raw_file_position() < 7 * GIB && f.size() < 7 * GIB,
            "Превышен лимит архива",
        )?;
        if f.header().entry_type().is_dir() {
            continue;
        }
        require(f.header().entry_type().is_file(), "Ссылка внутри пакета")?;
        let name = String::from_utf8_lossy(&f.path_bytes()).into_owned();
        let Some((id, part)) = name.trim_start_matches("./").split_once('/') else {
            continue;
        };
        if !guid(id) || !matches!(part, "pathname" | "asset" | "asset.meta" | "preview.png") {
            continue;
        }
        let row = records.entry(id.into()).or_default();
        let len = f.size();
        match part {
            "preview.png" => {
                if stage.is_none() && len <= pictures && len <= 2 << 20 {
                    pictures -= len;
                    f.read_to_end(&mut row.pic)?;
                }
            }
            "pathname" => {
                require(
                    len < 4096 && row.path.is_none(),
                    "Недопустимое или повторное имя",
                )?;
                let mut s = String::new();
                f.read_to_string(&mut s)?;
                let path = s
                    .trim_start_matches('\u{feff}')
                    .trim_matches(['\0', '\r', '\n']);
                let path = path
                    .strip_suffix("\n00")
                    .unwrap_or(path)
                    .trim_end_matches('\r');
                require(
                    valid_path(path) || matches!(path, "Assets" | "Packages"),
                    "Небезопасный путь в пакете",
                )?;
                row.path = Some(path.into());
            }
            _ => {
                let meta = part == "asset.meta";
                let slot = if meta { &mut row.meta } else { &mut row.asset };
                require(slot.is_none(), "Повтор файла в архиве")?;
                let mut head = vec![0; if meta { len.min(4096) as usize } else { 0 }];
                f.read_exact(&mut head)?;
                if meta {
                    require(meta_guid(&head) == id, "Некорректный GUID")?
                }
                *slot = Some(if let Some(dest) = stage {
                    let mut out = File::create_new(dest.join(format!("{id}{part}")))?;
                    let sha = stream_hash(head.as_slice().chain(&mut f), &mut out)?;
                    require(out.metadata()?.len() == len, "Неполный файл")?;
                    sha
                } else {
                    String::new()
                });
                row.size += len;
            }
        }
    }
    let mut tail = archive.into_inner();
    io::copy(&mut tail, &mut io::sink())?;
    require(tail.limit() > 0, "Слишком большой пакет")?;
    records.retain(|_, r| r.path.is_some() || r.asset.is_some() || r.meta.is_some());
    for row in records.values() {
        require(
            row.path.is_some()
                && (row.asset.is_none()
                    || row.meta.is_some() && valid_path(row.path.as_deref().unwrap())),
            "Нет имени или метаданных",
        )?
    }
    require(
        records.values().any(|r| r.asset.is_some()),
        "Нет файлов Unity",
    )?;
    Ok(records)
}
fn materialize(p: &Path, member: &str, tmp: &TempDir) -> Result<PathBuf> {
    if member.is_empty() {
        return Ok(p.to_owned());
    }
    let mut zip = ZipArchive::new(File::open(p)?)?;
    let mut file = zip.by_name(member)?;
    let len = file.size();
    require(
        len <= 4 * GIB && !file.is_symlink(),
        "Недопустимый пакет в ZIP",
    )?;
    let dest = tmp.path().join("nested.unitypackage");
    require(
        io::copy(
            &mut file.by_ref().take(len + 1),
            &mut File::create_new(&dest)?,
        )? == len,
        "Неполный ZIP",
    )?;
    Ok(dest)
}
fn inspect(home: &Path, p: &Path, m: &str) -> Result<Value> {
    let tmp = tempfile::tempdir_in(home)?;
    let pack = materialize(p, m, &tmp)?;
    let sha = digest(&pack)?;
    let rows = unpack(home, &pack, None)?;
    let mut deps = BTreeSet::new();
    let mut missing = 0;
    let mut best = None;
    let mut count = 0;
    for r in rows.values() {
        let path = r.path.as_deref().unwrap();
        let lower = path.to_lowercase();
        if let Some(pkg) = path.strip_prefix("Packages/") {
            deps.insert(pkg.split('/').next().unwrap());
        }
        if r.asset.is_some() {
            count += 1
        } else if r.meta.is_none()
            && matches!(ext(Path::new(path)).as_str(), "hlsl" | "cginc" | "shader")
        {
            missing += 1
        }
        if !r.pic.is_empty() {
            let rank = if lower.ends_with(".prefab") {
                100
            } else if ["preview", "cover", "thumb"]
                .iter()
                .any(|s| lower.contains(s))
            {
                90
            } else if lower.ends_with(".fbx") {
                80
            } else if ["mask", "normal", "rough", "metal"]
                .iter()
                .any(|s| lower.contains(s))
            {
                0
            } else {
                20
            };
            let score = (rank, r.pic.len());
            if best.as_ref().is_none_or(|(old, _)| score > *old)
                && let Some(data) = image(&r.pic)
            {
                best = Some((score, json!({"image":data,"source":path})))
            }
        }
    }
    if let Some((_, data)) = &best {
        save(&home.join("previews").join(format!("{sha}.json")), data)?
    }
    let mut item = json!({"sha":sha,"files":count,"dependencies":deps,"art":best.is_some(),"size":pack.metadata()?.len()});
    if missing > 0 {
        item["notice"] = json!(format!(
            "В пакете только ссылки на файлы шейдера ({missing}). Материалы могут отображаться неверно."
        ))
    }
    Ok(item)
}
fn nanos(t: Result<SystemTime>) -> u64 {
    t.ok()
        .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
        .unwrap_or_default()
        .as_nanos() as u64
}
fn group(home: &Path, p: &Path, old: &Value) -> Result<Value> {
    let meta = p.metadata()?;
    let stamp = json!([meta.len(), nanos(meta.modified()), nanos(meta.created()), 3]);
    if old["stamp"] == stamp
        && old["items"].as_array().is_some_and(|a| {
            !a.is_empty() && (old["reviewed"] == true || a.iter().all(|i| i["error"].is_null()))
        })
    {
        return Ok(old.clone());
    }
    let mut members = vec![];
    if ext(p) == "zip" {
        let z = ZipArchive::new(File::open(p)?).map_err(|_| err("Не читается каталог ZIP"))?;
        members = z
            .file_names()
            .filter(|x| x.to_lowercase().ends_with(".unitypackage"))
            .map(str::to_owned)
            .collect();
        require(
            members.len() <= 500 && members.iter().collect::<HashSet<_>>().len() == members.len(),
            "Неоднозначный или слишком большой ZIP",
        )?;
    } else if ext(p) == "unitypackage" {
        members.push(String::new())
    }
    let mut items = vec![];
    if members.is_empty() {
        items.push(json!({"path":p,"member":"","name":p.file_stem().unwrap().to_string_lossy(),"size":meta.len(),"source":true,"files":1,"sha":format!("source:{}",hash(&text(p)))}))
    }
    for m in members {
        stopped(home)?;
        let mut item = inspect(home, p, &m)
            .unwrap_or_else(|e| json!({"error":e.to_string(),"size":meta.len()}));
        item["path"] = json!(p);
        item["member"] = json!(m);
        item["name"] = json!(
            if m.is_empty() { p } else { Path::new(&m) }
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
        );
        items.push(item)
    }
    Ok(json!({"stamp":stamp,"items":items,"reviewed":true}))
}
fn project(p: &Path) -> Result<Value> {
    let file = p.join("ProjectSettings/ProjectVersion.txt");
    require(
        clean(&file) && regular(&file) && dir_ok(&p.join("Assets")),
        "Неполный проект Unity",
    )?;
    let v = fs::read_to_string(file)?;
    let version = v
        .split_once("m_EditorVersion:")
        .and_then(|(_, v)| v.trim().lines().next())
        .ok_or_else(|| err("Нет версии Unity"))?;
    let mut missing = vec![];
    let mut kind = "Unity";
    let packages = p.join("Packages");
    if clean(&packages.join("vpm-manifest.json")) {
        let manifest = read(packages.join("vpm-manifest.json"));
        if let Some(deps) = manifest
            .as_ref()
            .ok()
            .and_then(|v| v["dependencies"].as_object())
        {
            if deps.contains_key("com.vrchat.worlds") {
                kind = "World"
            } else if deps.contains_key("com.vrchat.avatars") {
                kind = "Avatar"
            }
            for k in deps.keys() {
                if !valid_part(k) || !packages.join(k).join("package.json").is_file() {
                    missing.push(k.clone())
                }
            }
        } else if manifest.is_err() {
            missing.push("vpm-manifest.json".into())
        }
    }
    Ok(
        json!({"path":p,"version":version,"kind":kind,"name":p.file_name().unwrap_or_default().to_string_lossy(),"missing":missing}),
    )
}
fn volumes() -> Vec<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        let mask = unsafe { GetLogicalDrives() };
        return (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("{}:\\", (b'A' + i) as char))
            .filter(|s| {
                let v = windows::core::HSTRING::from(s);
                matches!(unsafe { GetDriveTypeW(&v) }, 2 | 3)
            })
            .collect();
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_owned()]
    }
}
struct Progress<'a>(&'a Path);
impl Drop for Progress<'_> {
    fn drop(&mut self) {
        for file in ["scanning.json", "cancel.scan"] {
            let _ = fs::remove_file(self.0.join(file));
        }
    }
}
fn inside(p: &Path) -> bool {
    p.ancestors()
        .skip(1)
        .any(|x| x.join("ProjectSettings/ProjectVersion.txt").is_file())
}
fn scan(home: &Path, cfg: &Value, drives: &[String], force: bool) -> Result<Value> {
    let _guard = Progress(home);
    stopped(home)?;
    let status = home.join("scanning.json");
    save(&status, &json!({"files":0,"projects":0}))?;
    let mut last = Instant::now();
    let old = if force {
        Value::Null
    } else {
        read(home.join("index.json"))?
    };
    let mut cache = serde_json::Map::new();
    let mut projects = vec![];
    let mut warnings = vec![];
    let mut seen = HashSet::new();
    let mut todo: Vec<_> = strings(&cfg["roots"])
        .chain(drives.iter().map(String::as_str))
        .chain(strings(&cfg["files"]))
        .map(PathBuf::from)
        .collect();
    for p in &todo {
        require(clean(p), "Путь библиотеки содержит ссылку или недоступен")?
    }
    while let Some(p) = todo.pop() {
        if last.elapsed().as_millis() >= 250 {
            stopped(home)?;
            save(
                &status,
                &json!({"files":cache.len(),"projects":projects.len()}),
            )?;
            last = Instant::now()
        }
        if !seen.insert(normal(&text(&p))) {
            continue;
        }
        if !p.is_dir() {
            if !p.is_file() {
                warnings.push(format!("Путь недоступен · {}", p.display()));
                continue;
            }
            if !allowed(&p)
                || !regular(&p)
                || PathBuf::from(format!("{}.meta", p.display())).exists()
            {
                continue;
            }
            let key = text(&p);
            match group(home, &p, &old["cache"][&key]) {
                Ok(g) => {
                    cache.insert(key, g);
                }
                Err(e) => warnings.push(format!("{key} · {e}")),
            }
            continue;
        }
        if p.join("ProjectSettings/ProjectVersion.txt").is_file() {
            match project(&p) {
                Ok(project) => projects.push(project),
                Err(e) => warnings.push(format!("{} · {e}", p.display())),
            }
            continue;
        }
        let entries = match fs::read_dir(&p) {
            Ok(e) => e,
            Err(e) => {
                warnings.push(format!("{} · {e}", p.display()));
                continue;
            }
        };
        for ent in entries {
            let Ok(ent) = ent else { continue };
            let path = ent.path();
            let Ok(m) = ent.metadata() else { continue };
            if linked(&m) || path == home {
                continue;
            }
            if m.is_dir() {
                let name = ent.file_name().to_string_lossy().to_lowercase();
                if name.starts_with('.')
                    || matches!(
                        name.as_str(),
                        "temp"
                            | "obj"
                            | "logs"
                            | "node_modules"
                            | "appdata"
                            | "program files"
                            | "program files (x86)"
                            | "windows"
                            | "backups"
                            | "trash"
                            | "system volume information"
                            | "$recycle.bin"
                    )
                {
                    continue;
                }
            } else if !allowed(&path) {
                continue;
            }
            todo.push(path)
        }
    }
    stopped(home)?;
    let result = json!({"cache":cache,"projects":projects,"warnings":warnings});
    save(&home.join("index.json"), &result)?;
    Ok(result)
}
fn catalog(home: &Path, q: &Value) -> Result<Value> {
    let config = home.join("folders.json");
    let mut cfg = read(&config)?;
    let op = q["op"].as_str().unwrap();
    let mut roots: Vec<String> = strings(&cfg["roots"]).map(str::to_owned).collect();
    let mut files: Vec<String> = strings(&cfg["files"]).map(str::to_owned).collect();
    let mut hidden: BTreeSet<String> = strings(&cfg["hidden"]).map(str::to_owned).collect();
    let mut auto = cfg["drives"] == true;
    let path = q["path"].as_str().unwrap_or("");
    match op {
        "attach" | "pick" | "drop" => {
            for s in strings(&q["paths"]).chain(q["path"].as_str()) {
                let p = Path::new(s);
                require(
                    clean(p) && !inside(p),
                    "Выберите локальный проект целиком, папку или файл вне проекта",
                )?;
                let list = if p.is_dir() && op != "pick" {
                    &mut roots
                } else {
                    require(
                        op != "attach"
                            && regular(p)
                            && allowed(p)
                            && !Path::new(&format!("{s}.meta")).exists(),
                        "Выберите пакет, архив или исходник вне проекта Unity",
                    )?;
                    &mut files
                };
                if !list.iter().any(|a| normal(a) == normal(s)) {
                    list.push(s.into())
                }
                hidden.remove(s);
            }
        }
        "detach" => roots.retain(|p| p != path),
        "forget" => files.retain(|p| p != path),
        "drives" => auto = q["enabled"] == true,
        "hide" => {
            require(
                !read(home.join("index.json"))?["cache"][path].is_null(),
                "Обновите список файлов",
            )?;
            hidden.insert(path.to_owned());
        }
        "unhide" => {
            hidden.remove(path);
        }
        _ => {}
    }
    let drives = if auto { volumes() } else { vec![] };
    cfg = json!({"roots":roots,"files":files,"hidden":hidden,"drives":auto});
    let mut index = if matches!(op, "cached" | "hide" | "unhide") {
        read(home.join("index.json"))?
    } else {
        let _ = fs::remove_file(home.join("cancel.scan"));
        scan(home, &cfg, &drives, q["force"] == true)?
    };
    if !matches!(op, "cached" | "scan") {
        save(&config, &cfg)?
    }
    let mut items = vec![];
    for group in index["cache"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, x)| x)
    {
        for i in group["items"].as_array().into_iter().flatten() {
            let path = i["path"].as_str().unwrap_or_default();
            if hidden.contains(path) {
                continue;
            }
            let mut item = i.clone();
            item["modifiedMs"]=json!(group["stamp"][1].as_u64().unwrap_or_default()/1_000_000);
            if let Some(id) = i["sha"].as_str() {
                let key = id.replace(':', "-");
                if key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                    && ["legacy", "artwork", "covers"]
                        .iter()
                        .any(|f| home.join(f).join(format!("{key}.json")).is_file())
                {
                    item["art"] = json!(true)
                } else if i["art"] != true
                    && let Some(p) = sidecar(Path::new(path), i["member"].as_str().unwrap_or(""))
                {
                    item["sidecar"] = json!(nanos(p.metadata()?.modified()).to_string())
                }
            }
            items.push(item)
        }
    }
    #[cfg(shelf_desktop)]
    if op == "cached" && !auto && roots.is_empty() && files.is_empty() && !config.exists() {
        cfg["availableDrives"] = json!(volumes());
    }
    cfg["volumes"] = json!(drives);
    cfg["items"] = Value::Array(items);
    for key in ["projects", "warnings"] {
        cfg[key] = index.get_mut(key).map(Value::take).unwrap_or(json!([]))
    }
    Ok(cfg)
}
#[path = "shelf_transfer.rs"]
mod transfer;
pub(super) fn dispatch(home: &Path, q: &Value) -> Result<Value> {
    fs::create_dir_all(home)?;
    match q["op"].as_str() {
        Some("add" | "replace" | "remove" | "undo" | "history") => transfer::run(home, q),
        _ => catalog(home, q),
    }
}
fn local_image(p: &Path) -> Option<String> {
    if !matches!(ext(p).as_str(), "png" | "jpg" | "jpeg" | "webp")
        || !regular(p)
        || !clean(p)
        || p.metadata().ok()?.len() > 8 << 20
    {
        return None;
    }
    image(&fs::read(p).ok()?)
}
pub(super) fn artwork(home: &Path, q: &Value, key: &str) -> Result<Value> {
    let custom = home.join("artwork").join(format!("{key}.json"));
    if q["op"] == "set_art" {
        if let Some(path) = q["path"].as_str().filter(|s| !s.is_empty()) {
            let data = local_image(Path::new(path))
                .ok_or_else(|| err("Выберите PNG, JPEG или WebP до 8 МБ"))?;
            save(
                &custom,
                &json!({"image":data,"source":"Ваша обложка","custom":true}),
            )?
        } else if regular(&custom) {
            fs::remove_file(&custom)?
        }
    }
    let root = Path::new(q["project"].as_str().unwrap_or_default());
    let gallery = matches!(q["op"].as_str(), Some("gallery" | "pin"));
    if !gallery && let Some(value) = art(home, q)? {
        return Ok(value);
    }
    if let Some(p) = q["package"].as_str() {
        let path = Path::new(p);
        let idx = if ext(path) == "zip" {
            read(home.join("index.json"))?
        } else {
            Value::Null
        };
        let member = idx["cache"][p]["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["sha"] == q["sha"])
            .and_then(|r| r["member"].as_str())
            .unwrap_or("");
        if let Some(file) = sidecar(path, member)
            && let Some(data) = local_image(&file)
        {
            return Ok(json!({"image":data,"source":file.file_name().unwrap().to_string_lossy()}));
        }
        let old = read(home.join("legacy").join(format!("{key}.json")))?;
        if old["image"].is_string() {
            return Ok(old);
        }
        return read(home.join("previews").join(format!("{key}.json")));
    }
    if !clean(root) || !regular(&root.join("ProjectSettings/ProjectVersion.txt")) {
        return Ok(json!({}));
    }
    if !gallery {
        for folder in [
            "",
            "Assets",
            "ProjectSettings",
            "Assets/Images",
            "Assets/Thumbnails",
        ] {
            for stem in [
                "cover",
                "preview",
                "thumbnail",
                "banner",
                root.file_name().and_then(|s| s.to_str()).unwrap_or(""),
                "icon",
            ] {
                for ext in ["png", "jpg", "jpeg", "webp"] {
                    let p = root.join(folder).join(format!("{stem}.{ext}"));
                    if let Some(data) = local_image(&p) {
                        return Ok(json!({"image":data,"source":p.strip_prefix(root).unwrap()}));
                    }
                }
            }
        }
    }
    let mut shots = vec![];
    for folder in ["Assets/Screenshots", "Screenshots", "Assets/Thumbnails"] {
        let dir = root.join(folder);
        if !clean(&dir) {
            continue;
        }
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if regular(&p)
                && matches!(ext(&p).as_str(), "jpg" | "jpeg" | "png" | "webp")
                && let Ok(meta) = e.metadata()
                && (1..=8 << 20).contains(&meta.len())
            {
                shots.push((nanos(meta.modified()), p))
            }
        }
    }
    shots.sort_by(|a, b| b.cmp(a));
    if shots.is_empty() {
        return Ok(json!({}));
    }
    if !gallery {
        for (_, p) in shots.iter().take(10) {
            if let Some(data) = local_image(p) {
                return Ok(json!({"image":data,"source":p.strip_prefix(root).unwrap()}));
            }
        }
        return Ok(json!({}));
    }
    let index = q["index"]
        .as_i64()
        .unwrap_or(0)
        .rem_euclid(shots.len() as i64) as usize;
    let p = &shots[index].1;
    let data = local_image(p).ok_or_else(|| err("Недоступный снимок"))?;
    let source = text(p.strip_prefix(root).unwrap());
    let mut row = json!({"image":data,"source":source,"index":index,"total":shots.len()});
    if q["op"] == "pin" {
        require(q["source"] == source, "Список снимков изменился")?;
        row["custom"] = json!(true);
        save(&custom, &row)?
    }
    Ok(row)
}
#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "abcdefabcdefabcdefabcdefabcdefab";
    fn pack(p: &Path, path: &str, data: &[u8]) {
        let out =
            flate2::write::GzEncoder::new(File::create(p).unwrap(), flate2::Compression::fast());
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
    fn fixture() -> (TempDir, PathBuf, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("profile");
        let root = tmp.path().join("Проект [test]");
        for part in ["Assets", "ProjectSettings", "Temp"] {
            fs::create_dir_all(root.join(part)).unwrap()
        }
        fs::write(
            root.join("ProjectSettings/ProjectVersion.txt"),
            "m_EditorVersion: 2022.3.22f1",
        )
        .unwrap();
        let p = tmp.path().join("model.unitypackage");
        pack(&p, "Assets/Dir/Test.prefab", b"old");
        #[cfg(shelf_desktop)]
        {
            let fresh = dispatch(&home, &json!({"op":"cached"})).unwrap();
            assert!(fresh["availableDrives"].is_array());
            assert!(!home.join("folders.json").exists());
        }
        let q = json!({"op":"attach","paths":[tmp.path(),root]});
        let out = dispatch(&home, &q).unwrap();
        let cached = dispatch(&home, &json!({"op":"cached"})).unwrap();
        assert!(cached["availableDrives"].is_null());
        assert_eq!(cached["projects"], out["projects"]);
        assert_eq!(cached["items"], out["items"]);
        assert_eq!(out["projects"].as_array().unwrap().len(), 1);
        assert_eq!(out["items"][0]["files"], 1, "{out}");
        (tmp, home, root, p)
    }
    fn apply(home: &Path, mut q: Value) -> Value {
        let plan = dispatch(home, &q).unwrap();
        q["token"] = plan["token"].clone();
        dispatch(home, &q).unwrap()
    }
    #[test]
    fn profile_compatibility() {
        let (tmp, h, r, p) = fixture();
        let key = digest(&p).unwrap();
        let f = tmp.path().join("cover.png");
        fs::write(&f, b"\x89PNG\r\n\x1a\ntest").unwrap();
        let art = handle(&h, &json!({"op":"set_art","path":f,"sha":key}))
            .unwrap()
            .unwrap();
        assert_eq!(art["custom"], true);
        let art = handle(&h, &json!({"op":"art","sha":key})).unwrap().unwrap();
        assert!(
            art["image"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png;")
        );
        handle(&h, &json!({"op":"stars","stars":[key]})).unwrap();
        let src = tmp.path().join("model.spp");
        fs::write(&src, "data").unwrap();
        let cached = handle(&h, &json!({"op":"scan"})).unwrap().unwrap();
        assert_eq!(cached["items"].as_array().unwrap().len(), 2);
        assert_eq!(
            handle(&h, &json!({"op":"stars"})).unwrap().unwrap(),
            json!([key])
        );
        let sizes = handle(&h, &json!({"op":"storage","paths":[r]}))
            .unwrap()
            .unwrap();
        assert_eq!(sizes["folders"][text(tmp.path())]["projects"], 0);
        assert_eq!(sizes["folders"][text(&r)]["projects"], 1);
        assert_eq!(sizes["disks"][anchor(&r)]["projects"], 1);
        #[cfg(shelf_desktop)]
        {
            assert!(sizes["folders"][text(tmp.path())]["view"].is_null());
            assert!(sizes["sizes"][normal(&text(&r))]["bytes"].is_u64());
            assert!(sizes["disks"][anchor(&r)]["assetBytes"].as_u64().unwrap()>0);
        }
        #[cfg(not(shelf_desktop))]
        assert!(
            sizes["folders"][text(tmp.path())]["view"]
                .as_str()
                .unwrap()
                .contains("Проекты")
        );
    }
    #[test]
    fn external_library_and_nested_sources(){
        let (temp,home,root,p)=fixture();
        let folder=temp.path().join("Library");
        fs::create_dir(&folder).unwrap();
        let file=folder.join("external.unitypackage");
        pack(&file,"Assets/Dir/External.prefab",b"outside");
        let body=fs::read(&file).unwrap();
        let cache=root.join("Library");
        fs::create_dir(&cache).unwrap();
        pack(&cache.join("cache.unitypackage"),"Assets/Cache.prefab",b"cache");
        let paths=json!([folder,file]);
        let catalog=dispatch(&home,&json!({"op":"drop","paths":paths})).unwrap();
        assert_eq!(catalog["items"].as_array().unwrap().len(),2);
        let one=dispatch(&home,&json!({"op":"detach","path":temp.path()})).unwrap();
        assert_eq!(one["items"].as_array().unwrap().len(),1);
        assert_eq!(one["projects"].as_array().unwrap().len(),1);
        dispatch(&home,&json!({"op":"detach","path":folder})).unwrap();
        let none=dispatch(&home,&json!({"op":"forget","path":file})).unwrap();
        assert!(none["items"].as_array().unwrap().is_empty());
        assert_eq!(fs::read(file).unwrap(),body);
        assert!(p.is_file()&&root.is_dir());
    }
    #[test]
    fn transfer_cycle() {
        let (_temp, home, root, p) = fixture();
        let f = root.join("Assets/Dir/Test.prefab");
        let mut q = json!({"project":root,"op":"add","path":p});
        let first = apply(&home, q.clone());
        assert_eq!(first["count"], 1);
        assert_eq!(fs::read(&f).unwrap(), b"old");
        assert_eq!(dispatch(&home, &q).unwrap()["rows"][0]["status"], "same");
        fs::write(&f, "changed").unwrap();
        q["op"] = json!("replace");
        let preview = dispatch(&home, &q).unwrap();
        assert_eq!(preview["rows"][0]["beforeLine"], "changed");
        let res = apply(&home, q.clone());
        assert_eq!(fs::read(&f).unwrap(), b"old");
        apply(&home, json!({"op":"undo","project":root,"id":res["id"]}));
        assert_eq!(fs::read(&f).unwrap(), b"changed");
        apply(&home, q.clone());
        q["op"] = json!("remove");
        let scene = root.join("Assets/test.unity");
        fs::write(&scene, format!("test\nguid: {ID}")).unwrap();
        let plan = dispatch(&home, &q).unwrap();
        assert_eq!(plan["blocked"], true);
        assert_eq!(plan["rows"][0]["refs"][0]["line"], 2);
        fs::remove_file(scene).unwrap();
        let res = apply(&home, q);
        assert!(!f.exists());
        apply(&home, json!({"op":"undo","project":root,"id":res["id"]}));
        assert_eq!(fs::read(&f).unwrap(), b"old")
    }
    #[test]
    fn reverse_diff_and_external_references(){
        let (_temp,home,root,p)=fixture();
        let mut q=json!({"project":root,"op":"add","path":p});
        apply(&home,q.clone());
        let prefab=root.join("Assets/Dir/Test.prefab");
        let meta=root.join("Assets/Dir/Test.prefab.meta");
        let meta_before=fs::read(&meta).unwrap();
        let prefix="  common: 1\n".repeat(26000);
        let custom=format!("{prefix}  m_Name: Before");
        fs::write(&prefab,&custom).unwrap();
        pack(&p,"Assets/Dir/Test.prefab",format!("{prefix}  m_Name: After").as_bytes());
        dispatch(&home,&json!({"op":"scan","force":true})).unwrap();
        q["op"]=json!("replace");
        let change=apply(&home,q.clone());
        let reverse=json!({"op":"undo","project":root,"id":change["id"]});
        let preview=dispatch(&home,&reverse).unwrap();
        assert_eq!(preview["rows"][0]["line"],26001);
        assert_eq!(preview["rows"][0]["beforeLine"],"  m_Name: After");
        assert_eq!(preview["rows"][0]["afterLine"],"  m_Name: Before");
        apply(&home,reverse);
        assert_eq!(fs::read(&prefab).unwrap(),custom.as_bytes());
        assert_eq!(fs::read(&meta).unwrap(),meta_before);
        apply(&home,q.clone());
        q["op"]=json!("remove");
        q["token"]=dispatch(&home,&q).unwrap()["token"].clone();
        fs::write(root.join("Assets/Scene.unity"),format!("{}\nguid: {}"," ".repeat(65530),ID.to_ascii_uppercase())).unwrap();
        assert!(dispatch(&home,&q).is_err());
        q["token"]=Value::Null;
        let blocked=dispatch(&home,&q).unwrap();
        assert_eq!(blocked["blocked"],true);
        assert_eq!(blocked["rows"][0]["refs"][0]["line"],2);
        assert!(prefab.is_file()&&meta.is_file());
    }
    #[test]
    fn stale_and_locked() {
        let (_t, h, r, p) = fixture();
        let mut q = json!({"project":r,"op":"add","path":p});
        q["token"] = dispatch(&h, &q).unwrap()["token"].clone();
        let lock = r.join("Temp/UnityLockfile");
        fs::write(&lock, "").unwrap();
        assert!(dispatch(&h, &q).is_err());
        fs::remove_file(lock).unwrap();
        fs::write(&p, "changed").unwrap();
        assert!(dispatch(&h, &q).is_err());
        pack(&p, "Assets/../evil", b"bad");
        let v = dispatch(&h, &json!({"op":"scan","force":true})).unwrap();
        assert!(v["items"][0]["error"].is_string());
        assert!(!r.join("evil").exists())
    }
    #[test]
    fn nested_drop_cancel_and_restore() {
        let (tmp, h, r, p) = fixture();
        let zip = tmp.path().join("nested.zip");
        let mut w = ZipWriter::new(File::create(&zip).unwrap());
        w.start_file("nested/test.unitypackage", SimpleFileOptions::default())
            .unwrap();
        w.write_all(&fs::read(&p).unwrap()).unwrap();
        w.finish().unwrap();
        let v = dispatch(&h, &json!({"op":"drop","paths":[zip]})).unwrap();
        assert_eq!(v["items"].as_array().unwrap().len(), 2);
        apply(
            &h,
            json!({"op":"add","path":zip,"project":r,"member":"nested/test.unitypackage"}),
        );
        let old = digest(&h.join("index.json")).unwrap();
        fs::write(h.join("cancel.scan"), "").unwrap();
        assert!(scan(&h, &read(h.join("folders.json")).unwrap(), &[], true).is_err());
        assert_eq!(old, digest(&h.join("index.json")).unwrap());
        assert_eq!(
            dispatch(&h, &json!({"op":"hide","path":zip})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            dispatch(&h, &json!({"op":"unhide","path":zip})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
}
