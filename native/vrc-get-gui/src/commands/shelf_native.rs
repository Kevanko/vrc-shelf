// SPDX-License-Identifier: MPL-2.0
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};
type Result<T> = io::Result<T>;
fn err(message: &str) -> io::Error {
    io::Error::other(message)
}
fn hash(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn normal(s: &str) -> String {
    if cfg!(windows) {
        s.replace('/', "\\").to_lowercase()
    } else {
        s.into()
    }
}
fn read(p: impl AsRef<Path>) -> Result<Value> {
    match fs::read(p) {
        Ok(b) => Ok(serde_json::from_slice(&b)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e),
    }
}
fn save(p: &Path, v: &Value) -> Result<()> {
    let parent = p.parent().ok_or_else(|| err("Нет папки"))?;
    fs::create_dir_all(parent)?;
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut f, v)?;
    f.as_file().sync_all()?;
    f.persist(p).map_err(|e| e.error)?;
    Ok(())
}
fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
fn regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| !linked(&m) && m.is_file())
}
fn art_key(q: &Value) -> Result<String> {
    let sha = q["sha"].as_str();
    let key = if let Some(id) = sha {
        let raw = id.strip_prefix("source:").unwrap_or(id);
        if raw.len() != 64 || !raw.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(err("Неверный идентификатор"));
        }
        id.replace(':', "-")
    } else {
        hash(&normal(
            q["project"].as_str().ok_or_else(|| err("Нет проекта"))?,
        ))
    };
    Ok(key)
}
fn art(home: &Path, q: &Value) -> Result<Option<Value>> {
    let key = art_key(q)?;
    let sha = q["sha"].as_str();
    let path = |folder: &str| home.join(folder).join(format!("{key}.json"));
    let custom = read(path("artwork"))?;
    if custom["image"].is_string() {
        return Ok(Some(custom));
    }
    if sha.is_some() {
        let cover = read(path("covers"))?;
        if cover["data"].is_string() {
            return Ok(Some(json!({"image":cover["data"],"source":"Gumroad"})));
        }
    }
    let migrated = read(path("legacy"))?;
    if migrated["image"].is_string()
        && !(migrated["source"] == "package" && q["package"].is_string())
    {
        return Ok(Some(migrated));
    }
    if sha.is_none() || q["package"].is_string() {
        return Ok(None);
    }
    Ok(Some(read(path("previews"))?))
}
fn safe_name(s: &str) -> bool {
    let stem = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    !s.is_empty()
        && !s.ends_with(['.', ' '])
        && !s.contains(['\\', '/', ':', '\0'])
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
}
fn dir_ok(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !linked(&m))
}
fn inventory(root: &Path) -> Result<BTreeMap<String, (u64, SystemTime, bool)>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![
        "Assets".to_string(),
        "Packages".into(),
        "ProjectSettings".into(),
    ];
    while let Some(rel) = pending.pop() {
        let dir = root.join(&rel);
        if !dir_ok(&dir) {
            return Err(err("Отсутствует папка проекта или обнаружена ссылка"));
        }
        files.insert(format!("{rel}/"), (0, UNIX_EPOCH, true));
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let name = e
                .file_name()
                .into_string()
                .map_err(|_| err("Неверное имя"))?;
            let m = fs::symlink_metadata(e.path())?;
            if linked(&m) || !safe_name(&name) {
                return Err(err("Ссылка или неподдерживаемое имя в проекте"));
            }
            let key = format!("{rel}/{name}");
            if m.is_dir() {
                pending.push(key);
                continue;
            }
            let lower = name.to_lowercase();
            if lower.ends_with(".tmp")
                || lower.ends_with(".temp")
                || lower == "thumbs.db"
                || lower.starts_with("~$")
            {
                continue;
            }
            if !m.is_file() {
                return Err(err("Необычный тип файла"));
            }
            files.insert(key, (m.len(), m.modified()?, false));
        }
    }
    Ok(files)
}
fn vcc_name(name: &str, project: &str) -> bool {
    let Some(s) = name
        .strip_prefix(project)
        .and_then(|s| s.strip_prefix('-'))
        .and_then(|s| s.strip_suffix(".zip"))
    else {
        return false;
    };
    s.len() == 19
        && s.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 | 13 | 16 => b == b'-',
            10 => b == b'T',
            _ => b.is_ascii_digit(),
        })
}
fn vcc_created(name:&str)->Option<u64>{
    let stem=name.strip_suffix(".zip")?;
    let stamp=stem.get(stem.len().checked_sub(19)?..)?;
    let dt=jiff::civil::DateTime::strptime("%Y-%m-%dT%H-%M-%S",stamp).ok()?;
    dt.to_zoned_datetime(jiff::tz::TimeZone::system()).ok()?.timestamp().as_nanosecond().try_into().ok()
}
fn list(folder: &Path, project: &Path, vcc: Option<&str>) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for (dir, external) in [(folder, false), (Path::new(vcc.unwrap_or("")), true)] {
        if !dir.is_absolute() || !dir.is_dir() {
            continue;
        }
        for e in fs::read_dir(dir)? {
            let p = e?.path();
            let name = p.file_name().unwrap().to_string_lossy();
            if !regular(&p) || p.extension().and_then(|x| x.to_str()) != Some("zip") {
                continue;
            }
            if external {
                if !vcc_name(&name, project.file_name().unwrap().to_str().unwrap_or("")) {
                    continue;
                }
            } else if !name.starts_with("version-") {
                continue;
            }
            let meta = fs::metadata(&p)?;
            let mut row = if external {
                json!({})
            } else {
                read(p.with_extension("json")).unwrap_or(json!({}))
            };
            if !row.is_object() {
                row = json!({})
            }
            row["id"] = json!(hash(&p.to_string_lossy()));
            row["path"] = json!(p);
            row["external"] = json!(external);
            row["bytes"] = json!(meta.len());
            let modified=meta.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
            let created=if external {vcc_created(&name)} else {row["time"].as_u64()};
            row["modified"]=json!(modified);
            row["time"]=json!(created.unwrap_or(modified));
            rows.push(row);
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r["time"].as_u64()));
    Ok(rows)
}
fn capture(root: &Path, folder: &Path, number: usize, level:i64) -> Result<Value> {
    let before = inventory(root)?;
    fs::create_dir_all(folder)?;
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    let mut zip = ZipWriter::new(temp.as_file_mut());
    let mut count = 0;
    for (name, (bytes, _, directory)) in &before {
        if *directory {
            zip.add_directory(name, SimpleFileOptions::default())?;
            continue;
        }
        let path = root.join(name);
        if !regular(&path) {
            return Err(err("Состав изменился"));
        }
        zip.start_file(
            name,
            SimpleFileOptions::default()
                .large_file(*bytes >= u32::MAX as u64)
                .compression_method(if level==0 {zip::CompressionMethod::Stored}else{zip::CompressionMethod::Deflated})
                .compression_level((level!=0).then_some(level)),
        )?;
        if io::copy(&mut File::open(path)?, &mut zip)? != *bytes {
            return Err(err("Размер файла изменился"));
        }
        count += 1;
    }
    zip.finish()?.sync_all()?;
    if before != inventory(root)? {
        return Err(err(
            "Во время бекапа файлы изменились. Повторите после сохранения.",
        ));
    }
    let mut verify = ZipArchive::new(temp.reopen()?)?;
    for i in 0..verify.len() {
        let mut f = verify.by_index(i)?;
        let expected = f.size();
        if io::copy(&mut f, &mut io::sink())? != expected {
            return Err(err("Ошибка проверки ZIP"));
        }
    }
    drop(verify);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    let target = folder.join(format!("version-{now}.zip"));
    let result =
        json!({"version":number,"time":now,"bytes":temp.as_file().metadata()?.len(),"files":count});
    temp.persist_noclobber(&target).map_err(|e| e.error)?;
    save(&target.with_extension("json"), &result)?;
    Ok(result)
}
fn restore(root: &Path, archive: &Path) -> Result<Value> {
    let parent = root
        .parent()
        .ok_or_else(|| err("У проекта нет родительской папки"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let dest = parent.join(format!(
        "{} - restored-{stamp}",
        root.file_name().unwrap().to_string_lossy()
    ));
    if dest.try_exists()? {
        return Err(err("Папка уже существует"));
    }
    let stage = tempfile::Builder::new()
        .prefix(".shelf-")
        .tempdir_in(parent)?;
    let mut zip = ZipArchive::new(File::open(archive)?)?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let name = file.name().trim_end_matches('/');
        if !matches!(
            name.split('/').next(),
            Some("Assets" | "Packages" | "ProjectSettings")
        ) {
            continue;
        }
        if file.is_symlink() || file.enclosed_name().is_none() || !name.split('/').all(safe_name) {
            return Err(err("Небезопасный путь в архиве"));
        }
        let out = stage.path().join(name);
        if file.is_dir() {
            fs::create_dir_all(out)?;
            continue;
        }
        total = total
            .checked_add(file.size())
            .ok_or_else(|| err("Архив слишком большой"))?;
        if total > 512 * 1024u64.pow(3) {
            return Err(err("Слишком большой объём распаковки"));
        }
        fs::create_dir_all(out.parent().unwrap())?;
        let mut dest_file = File::create_new(out)?;
        let expected = file.size();
        if io::copy(
            &mut file.by_ref().take(expected.saturating_add(1)),
            &mut dest_file,
        )? != expected
        {
            return Err(err("Архив повреждён"));
        }
    }
    if !stage.path().join("Assets").is_dir()
        || !regular(&stage.path().join("ProjectSettings/ProjectVersion.txt"))
    {
        return Err(err("В архиве нет полного проекта Unity"));
    }
    fs::rename(stage.path(), &dest)?;
    Ok(json!({"path":dest}))
}

fn footprint(root: &Path) -> (u64, bool) {
    let mut pending = vec![root.to_owned()];
    let mut total = 0;
    let mut partial = false;
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            partial = true;
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                partial = true;
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                partial = true;
                continue;
            };
            if linked(&meta) {
                continue;
            }
            if meta.is_dir() {
                pending.push(entry.path())
            } else if meta.is_file() {
                total += meta.len()
            }
        }
    }
    (total, partial)
}
fn strings<'a>(v: &'a Value) -> impl Iterator<Item = &'a str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
fn bucket() -> Value {
    json!({"assets":0,"projects":0,"assetBytes":0,"projectBytes":0,"partial":false})
}
fn anchor(path: &Path) -> String {
    path.ancestors()
        .last()
        .unwrap_or(path)
        .to_string_lossy()
        .to_string()
}
fn usage(home: &Path, q: &Value) -> Result<Value> {
    let cfg = read(home.join("folders.json"))?;
    let index = read(home.join("index.json"))?;
    let mut folders = json!({});
    let mut disks = json!({});
    let mut sizes = json!({});
    let roots: Vec<_> = strings(&cfg["roots"]).map(Path::new).collect();
    for r in &roots {
        let key = r.to_string_lossy();
        folders[key.as_ref()] = bucket();
        folders[key.as_ref()]["offline"] = json!(!r.is_dir());
        disks[anchor(r)] = bucket();
    }
    let mut add = |p: &Path, project: bool, n: u64, partial: bool| {
        let drive = anchor(p);
        let update = |b: &mut Value| {
            if b.is_null() {
                *b = bucket();
            }
            let (a, k) = if project {
                ("projects", "projectBytes")
            } else {
                ("assets", "assetBytes")
            };
            b[a] = json!(b[a].as_u64().unwrap_or_default() + 1);
            b[k] = json!(b[k].as_u64().unwrap_or_default() + n);
            if partial {
                b["partial"] = json!(true);
            }
        };
        update(&mut disks[drive]);
        if let Some(root) = roots
            .iter()
            .filter(|r| p.starts_with(r))
            .max_by_key(|r| r.as_os_str().len())
        {
            update(&mut folders[root.to_string_lossy().as_ref()]);
        }
    };
    let mut projects = BTreeMap::new();
    for s in index["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["path"].as_str())
        .chain(strings(&q["paths"]))
    {
        let root = Path::new(s);
        if root.is_absolute()
            && dir_ok(root)
            && regular(&root.join("ProjectSettings/ProjectVersion.txt"))
        {
            projects.insert(normal(s), root);
        }
    }
    for (key, root) in &projects {
        let (bytes, partial) = footprint(root);
        sizes[key] = json!({"bytes":bytes,"partial":partial});
        if !root
            .ancestors()
            .skip(1)
            .any(|p| projects.contains_key(&normal(&p.to_string_lossy())))
        {
            add(root, true, bytes, partial)
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (name, g) in index["cache"].as_object().into_iter().flatten() {
        let path = Path::new(name);
        if !seen.insert(normal(name))
            || path
                .ancestors()
                .any(|p| projects.contains_key(&normal(&p.to_string_lossy())))
        {
            continue;
        }
        add(
            path,
            false,
            g["stamp"][0].as_u64().unwrap_or_default(),
            false,
        )
    }
    let devices = sysinfo::Disks::new_with_refreshed_list().map_err(|e| err(&e.to_string()))?;
    for d in &devices {
        let id = anchor(d.mount_point());
        if !disks[&id].is_null() || cfg["drives"] == true {
            if disks[&id].is_null() {
                disks[&id] = bucket()
            }
            disks[&id]["free"] = json!(d.available_space());
            disks[&id]["total"] = json!(d.total_space());
        }
    }
    let out = json!({"disks":disks,"folders":folders,"sizes":sizes});
    save(&home.join("usage.json"), &out)?;
    Ok(out)
}
#[path = "shelf_catalog.rs"]
mod catalog;
#[path = "shelf_network.rs"]
pub(super) mod network;
#[cfg(not(shelf_desktop))]
#[path = "shelf_views.rs"]
mod views;
pub(super) fn handle(home: &Path, q: &Value) -> Result<Option<Value>> {
    let op = q["op"].as_str().unwrap_or_default();
    let result = match op {
        "art" | "set_art" | "pin" | "gallery" => catalog::artwork(home, q, &art_key(q)?)?,
        "storage" | "storage_cached" => {
            #[allow(unused_mut)]
            let mut out = if op == "storage" {
                usage(home, q)?
            } else {
                read(home.join("usage.json"))?
            };
            #[cfg(not(shelf_desktop))]
            views::storage(&mut out);
            out
        }
        "cached" | "scan" | "drop" | "pick" | "drives" | "forget" | "attach" | "detach"
        | "hide" | "unhide" | "add" | "replace" | "remove" | "undo" | "history" => {
            catalog::dispatch(home, q)?
        }

        "products" => read(home.join("products.json"))?,
        "stars" => {
            let p = home.join("favorites.json");
            if let Some(key)=q.get("favorite"){
                let key=key.as_str().filter(|v|!v.is_empty()).ok_or_else(||err("Не указан ассет"))?;
                let enabled=q["enabled"].as_bool().ok_or_else(||err("Не указано состояние избранного"))?;
                let mut favorites=read(&p)?;
                if favorites.get("items").is_none(){favorites["items"]=json!([]);}
                let list=favorites["items"].as_array_mut().ok_or_else(||err("Не удалось прочитать избранное"))?;
                list.retain(|v|v!=key);
                if enabled{list.push(json!(key));}
                save(&p,&favorites)?;
            }else if let Some(stars) = q.get("stars") {
                if !stars
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_string))
                {
                    return Err(err("Неверный список избранного"));
                }
                save(&p, &json!({"items":stars}))?;
            }
            read(p)?.get("items").cloned().unwrap_or(json!([]))
        }
        "preferences" => {
            let p = home.join("preferences.json");
            let mut prefs = read(&p)?;
            let mut changed = false;
            for k in [
                "setupSkipped",
                "launchImport",
                "syncProjects",
                "collapseCopies",
                "hideBroken",
                "watch",
                "listView",
                "projectGrid",
                "guiAnimation",
                "guiCompact",
            ] {
                if q[k].is_boolean() {
                    prefs[k] = q[k].clone();
                    changed = true
                }
            }
            if let Some(levels)=q["logsLevel"].as_array() && levels.iter().all(|l|matches!(l.as_str(),Some("Info"|"Warn"|"Error"|"Debug"))){
                prefs["logsLevel"]=q["logsLevel"].clone();
                changed=true;
            }
            if let Some(map)=q["packageVisibility"].as_object()
                && map.iter().all(|(id,value)|value.is_boolean() && (id=="local" || (id.len()==64 && id.bytes().all(|b|b.is_ascii_hexdigit())))){
                prefs["packageVisibility"]=q["packageVisibility"].clone();
                changed=true;
            }
            if matches!(q["theme"].as_str(),Some("dark"|"light"|"system")) {
                prefs["theme"]=q["theme"].clone();
                changed=true;
            }
            for (key,valid) in [("zoom",&[85,100,115,125,150][..]), ("compression",&[0,1,6,9][..])] {
                if let Some(value)=q[key].as_u64() && valid.contains(&value) {
                    prefs[key]=json!(value);changed=true;
                }
            }
            if changed {
                save(&p, &prefs)?
            }
            prefs
        }
        "versions" | "backup_view" | "backup" | "restore" => {
            let path = q["project"]
                .as_str()
                .ok_or_else(|| err("Выберите проект"))?;
            let root = Path::new(path);
            if !root.is_absolute()
                || !dir_ok(root)
                || !regular(&root.join("ProjectSettings/ProjectVersion.txt"))
                || !dir_ok(&root.join("Assets"))
            {
                return Err(err("Проект недоступен"));
            }
            let folder = home.join("versions").join(hash(path));
            let rows = list(&folder, root, q["vcc"].as_str())?;
            match op {
                "versions" => json!(rows),
                #[cfg(shelf_desktop)]
                "backup_view" => json!(rows),
                #[cfg(not(shelf_desktop))]
                "backup_view" => views::backups(&rows, q["selected"].as_str()),
                "backup" => capture(
                    root,
                    &folder,
                    rows.iter().filter(|x| x["external"] == false).filter_map(|x|x["version"].as_u64()).max().unwrap_or(0)
                        .max(rows.iter().filter(|x| x["external"] == false).count() as u64).checked_add(1).ok_or_else(||err("Неверный номер версии"))?.try_into().map_err(|_|err("Неверный номер версии"))?,
                    read(home.join("preferences.json"))?["compression"].as_i64().filter(|v|matches!(v,0|1|6|9)).unwrap_or(1),
                )?,
                _ => {
                    let row = rows
                        .iter()
                        .find(|r| r["id"] == q["id"])
                        .ok_or_else(|| err("Бекап не найден"))?;
                    if q.get("expectedModified").is_some_and(|v|!v.is_null() && v!=&row["modified"]) || q.get("expectedTime").is_some_and(|v|v!=&row["time"])||q.get("expectedBytes").is_some_and(|v|v!=&row["bytes"]){
                        return Err(err("Архив изменился. Обновите список бекапов"));
                    }
                    restore(root, Path::new(row["path"].as_str().unwrap()))?
                }
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_preferences_and_compression(){
        let t=tempfile::tempdir().unwrap();
        let home=t.path().join("home");
        let project=t.path().join("sample");
        for sub in ["Assets","Packages","ProjectSettings"]{fs::create_dir_all(project.join(sub)).unwrap();}
        fs::write(project.join("ProjectSettings/ProjectVersion.txt"),"2022").unwrap();
        handle(&home,&json!({"op":"preferences","theme":"light","guiCompact":true,"guiAnimation":false})).unwrap();
        handle(&home,&json!({"op":"preferences","theme":"invalid","packageVisibility":{"local":false}})).unwrap();
        for level in [0,1,6,9]{
            handle(&home,&json!({"op":"preferences","zoom":115,"compression":level})).unwrap();
            let prefs=handle(&home,&json!({"op":"preferences"})).unwrap().unwrap();
            assert_eq!(prefs["theme"],"light");
            assert_eq!(prefs["packageVisibility"]["local"],false);
            assert_eq!(prefs["guiCompact"],true);
            assert_eq!(prefs["guiAnimation"],false);
            assert_eq!(prefs["zoom"],115);assert_eq!(prefs["compression"],level);
            handle(&home,&json!({"op":"backup","project":project})).unwrap();
        }
    }
    #[test]
    fn roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Проект [test]");
        for part in [
            "Assets",
            "Packages",
            "ProjectSettings",
            "Library",
            "_Backups",
        ] {
            fs::create_dir_all(root.join(part)).unwrap()
        }
        fs::write(root.join("ProjectSettings/ProjectVersion.txt"), "2022").unwrap();
        fs::write(root.join("Assets/model.txt"), "old").unwrap();
        fs::write(root.join("Library/no"), "cache").unwrap();
        fs::write(root.join("Assets/private.tmp"), "skip").unwrap();
        let home = tmp.path().join("home");
        let mut q = json!({"op":"backup","project":root});
        assert_eq!(handle(&home, &q).unwrap().unwrap()["files"], 2);
        fs::write(root.join("Assets/model.txt"), "new").unwrap();
        q["op"] = json!("versions");
        let rows = handle(&home, &q).unwrap().unwrap();
        let archive = tmp.path().join(format!(
            "{}-2026-12-18T07-33-49.zip",
            root.file_name().unwrap().to_string_lossy()
        ));
        fs::copy(rows[0]["path"].as_str().unwrap(), &archive).unwrap();
        q["vcc"] = json!(tmp.path());
        let both = handle(&home, &q).unwrap().unwrap();
        assert_eq!(both.as_array().unwrap().len(), 2);
        let external=both.as_array().unwrap().iter().find(|r|r["external"]==true).unwrap();
        let local=jiff::Timestamp::from_nanosecond(external["time"].as_u64().unwrap() as i128).unwrap().to_zoned_datetime(jiff::tz::TimeZone::system());
        assert_eq!(local.strftime("%Y-%m-%dT%H-%M-%S").to_string(),"2026-12-18T07-33-49");
        q["id"] = both
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["external"] == true)
            .unwrap()["id"]
            .clone();
        q["op"] = json!("restore");
        let mut stale=q.clone();
        stale["expectedBytes"]=json!(0);
        assert!(handle(&home,&stale).is_err());
        let out = handle(&home, &q).unwrap().unwrap();
        let dest = Path::new(out["path"].as_str().unwrap());
        assert_eq!(fs::read(root.join("Assets/model.txt")).unwrap(), b"new");
        assert_eq!(fs::read(dest.join("Assets/model.txt")).unwrap(), b"old");
        assert!(!dest.join("Library").exists() && !dest.join("Assets/private.tmp").exists());
        let meta=Path::new(rows[0]["path"].as_str().unwrap()).with_extension("json");
        save(&meta,&json!({"version":7})).unwrap();
        q["op"]=json!("backup");
        assert_eq!(handle(&home,&q).unwrap().unwrap()["version"],8);
    }
    #[test]
    fn vcc_match_and_names() {
        assert!(vcc_name("Sample-Avatar-2026-12-18T07-33-49.zip", "Sample-Avatar"));
        assert!(!vcc_name("Sample-Avatar-2026-12-18T07-33-49.zip", "Sample"));
        for s in ["..", "C:", "COM1", "a/b", "a\\b", "NUL.foo"] {
            assert!(!safe_name(s))
        }
    }
    #[test]
    fn stars_and_art() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        let key = hash("test");
        handle(home, &json!({"op":"stars","stars":[key]})).unwrap();
        assert_eq!(
            handle(home, &json!({"op":"stars"})).unwrap().unwrap(),
            json!([key])
        );
        save(
            &home.join("legacy").join(format!("{key}.json")),
            &json!({"image":"fixture"}),
        )
        .unwrap();
        assert_eq!(
            handle(home, &json!({"op":"art","sha":key}))
                .unwrap()
                .unwrap()["image"],
            "fixture"
        );
    }
}
