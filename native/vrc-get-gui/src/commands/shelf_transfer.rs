// SPDX-License-Identifier: MPL-2.0
use super::*;
fn local(root: &Path, s: &str) -> Result<PathBuf> {
    let path = root.join(s);
    require(
        s.starts_with("Assets/") && s.split('/').all(valid_part) && clean(&path),
        "Недопустимый путь или ссылка в проекте",
    )?;
    Ok(path)
}
fn relative(root: &Path, path: &Path) -> String {
    text(path.strip_prefix(root).unwrap()).replace('\\', "/")
}
fn unlocked(root: &Path) -> Result<()> {
    require(
        clean(&root.join("Temp")) && !root.join("Temp/UnityLockfile").try_exists()?,
        "Сохраните сцену и закройте Unity перед изменением проекта",
    )
}
fn state(p: &Path) -> Result<String> {
    if !p.try_exists()? {
        Ok("-".into())
    } else {
        require(regular(p), "Вместо файла обнаружена папка или ссылка")?;
        digest(p)
    }
}
fn files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![];
    let mut pending = vec![root.to_owned()];
    require(clean(root), "Ссылка в проекте")?;
    while let Some(p) = pending.pop() {
        for entry in fs::read_dir(p)? {
            let e = entry?;
            let m = e.metadata()?;
            require(!linked(&m), "В проекте есть ссылка. Изменение остановлено")?;
            if m.is_dir() {
                pending.push(e.path())
            } else if m.is_file() {
                files.push(e.path())
            }
        }
    }
    files.sort();
    Ok(files)
}
type Index = BTreeMap<String, Vec<String>>;
fn index(root: &Path) -> Result<Index> {
    let mut map = Index::new();
    for p in files(&root.join("Assets"))? {
        if ext(&p) != "meta" {
            continue;
        }
        let mut bytes = vec![];
        File::open(&p)?.take(4096).read_to_end(&mut bytes)?;
        let id = meta_guid(&bytes);
        if !id.is_empty() {
            map.entry(id)
                .or_default()
                .push(relative(root, &p.with_extension("")))
        }
    }
    Ok(map)
}
fn references(root: &Path, rows: &mut [Value], changes: &[Value]) -> Result<()> {
    let targets: BTreeMap<String, usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r["status"] == "remove")
        .map(|(i, r)| (r["guid"].as_str().unwrap().into(), i))
        .collect();
    if targets.is_empty() {
        return Ok(());
    }
    let removed: HashSet<_> = changes
        .iter()
        .filter(|c| c["after"] == "-")
        .map(|c| c["path"].as_str().unwrap())
        .collect();
    for part in ["Assets", "Packages", "ProjectSettings"] {
        let dir = root.join(part);
        if !dir.try_exists()? {
            continue;
        }
        for p in files(&dir)? {
            let path = relative(root, &p);
            if removed.contains(path.as_str())
                || matches!(
                    ext(&p).as_str(),
                    "jpg"
                        | "png"
                        | "fbx"
                        | "psd"
                        | "tga"
                        | "wav"
                        | "mp3"
                        | "mp4"
                        | "dll"
                        | "zip"
                        | "unitypackage"
                )
            {
                continue;
            }
            let mut buf = vec![0; 65536 + 128];
            let mut stream = File::open(p)?;
            let mut start = 0;
            let mut line = 1;
            let mut found = HashSet::new();
            loop {
                let n = stream.read(&mut buf[start..])?;
                let end = start + n;
                let stop = if n == 0 { end } else { end.saturating_sub(128) };
                for j in 0..stop {
                    if buf[j] == b'\n' {
                        line += 1
                    }
                    if buf[j] != b'g' || !buf[j..end].starts_with(b"guid:") {
                        continue;
                    }
                    let mut k = j + 5;
                    while k < end && buf[k].is_ascii_whitespace() {
                        k += 1
                    }
                    if k + 32 > end {
                        continue;
                    }
                    let Ok(key) = std::str::from_utf8(&buf[k..k + 32]) else {
                        continue;
                    };
                    if let Some(&i) = targets.get(&key.to_ascii_lowercase())
                        && found.insert(i)
                    {
                        rows[i]["status"] = json!("used");
                        if rows[i]["refs"].is_null() {
                            rows[i]["refs"] = json!([])
                        }
                        rows[i]["refs"]
                            .as_array_mut()
                            .unwrap()
                            .push(json!({"path":path,"line":line}))
                    }
                }
                if n == 0 {
                    break;
                }
                buf.copy_within(stop..end, 0);
                start = end - stop;
            }
        }
    }
    Ok(())
}
fn history(home: &Path, root: &Path) -> Result<Vec<Value>> {
    let dir = home.join("transfers");
    let mut rows = vec![];
    let mut undone = HashSet::new();
    if !dir.is_dir() {
        return Ok(rows);
    }
    for d in fs::read_dir(dir)? {
        let d = d?;
        let key = d.file_name().to_string_lossy().to_string();
        let file = d.path().join("done.json");
        if !key.bytes().all(|c| c.is_ascii_digit()) || !regular(&file) || !clean(&file) {
            continue;
        }
        let row = read(file)?;
        if row["id"] == key && row["project"] == text(root) {
            if let Some(id) = row["undoOf"].as_str() {
                undone.insert(id.to_owned());
            }
            rows.push(row)
        }
    }
    for r in &mut rows {
        r["undone"] = json!(undone.contains(r["id"].as_str().unwrap()))
    }
    rows.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
    Ok(rows)
}
fn field<'a>(c: &'a Value, k: &str) -> Result<&'a str> {
    c[k].as_str().ok_or_else(|| err("Неполные данные операции"))
}
fn backup_key(c: &Value) -> Result<&str> {
    let key = field(c, "backup")?;
    require(
        key.get(..32).is_some_and(guid) && matches!(key.get(32..), Some("asset" | "asset.meta")),
        "Неверный ключ журнала",
    )?;
    Ok(key)
}
fn check_state(root: &Path, c: &Value) -> Result<PathBuf> {
    let path = field(c, "path")?;
    let p = local(root, path)?;
    require(
        state(&p)? == field(c, "before")?,
        "Файл изменился. Обновите сравнение",
    )?;
    if let Some(h) = c["guard"].as_str() {
        require(
            state(&local(root, &format!("{path}.meta"))?)? == h,
            "Метаданные изменились",
        )?
    }
    Ok(p)
}
fn apply(
    home: &Path,
    root: &Path,
    source: &Path,
    plan: &Value,
    changes: &[Value],
) -> Result<Value> {
    unlocked(root)?;
    let id = nanos(Ok(SystemTime::now())).to_string();
    let log = home.join("transfers").join(&id);
    fs::create_dir_all(log.parent().unwrap())?;
    fs::create_dir(&log)?;
    save(&log.join("plan.json"), plan)?;
    save(&log.join("changes.json"), &json!(changes))?;
    let temp = root.join("Temp");
    fs::create_dir_all(&temp)?;
    let staging = tempfile::Builder::new()
        .prefix("Shelf-")
        .tempdir_in(&temp)?;
    let mut unique = HashSet::new();
    for (i, c) in changes.iter().enumerate() {
        let p = check_state(root, c)?;
        let key = backup_key(c)?;
        require(unique.insert(normal(&text(&p))), "Повтор пути")?;
        if c["before"] != "-" {
            let h = stream_hash(File::open(p)?, File::create_new(log.join(key))?)?;
            require(c["before"] == h, "Оригинал изменился")?
        }
        if c["after"] != "-" {
            let input = source.join(key);
            require(
                clean(&input) && regular(&input),
                "Нет данных для восстановления",
            )?;
            let h = stream_hash(
                File::open(input)?,
                File::create_new(staging.path().join(format!("new{i}")))?,
            )?;
            require(c["after"] == h, "Ошибка проверки файла")?
        }
    }
    let stage = staging.keep();
    let mut touched: Vec<(PathBuf, Option<PathBuf>, bool)> = vec![];
    let mut created = vec![];
    let result = (|| -> Result<Value> {
        for (i, c) in changes.iter().enumerate() {
            unlocked(root)?;
            let p = check_state(root, c)?;
            let parent = if c["folder"] == true {
                p.with_extension("")
            } else {
                p.parent().unwrap().to_owned()
            };
            require(clean(&parent), "Путь изменён")?;
            for d in parent
                .ancestors()
                .take_while(|d| !d.exists())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                fs::create_dir(d)?;
                created.push(d.to_owned())
            }
            let old = if c["before"] != "-" {
                let backup = stage.join(format!("old{i}"));
                fs::rename(&p, &backup)?;
                Some(backup)
            } else {
                None
            };
            touched.push((p.clone(), old, false));
            if c["after"] != "-" {
                require(!p.try_exists()?, "Целевой файл уже существует")?;
                fs::rename(stage.join(format!("new{i}")), &p)?;
                touched.last_mut().unwrap().2 = true;
            }
        }
        let count = changes
            .iter()
            .filter(|c| !c["path"].as_str().unwrap().ends_with(".meta"))
            .count();
        save(
            &log.join("done.json"),
            &json!({"project":root,"id":id,"count":count,"mode":plan["mode"],"package":plan["package"],"when":nanos(Ok(SystemTime::now()))/1000000000,"undoOf":plan["undoOf"]}),
        )?;
        Ok(json!({"id":id,"log":log,"count":count}))
    })();
    if result.is_err() {
        for (i, (p, old, written)) in touched.iter().enumerate().rev() {
            if *written {
                require(
                    state(p)? == changes[i]["after"],
                    "Файл изменён извне. Оригиналы в журнале",
                )?;
                fs::rename(p, stage.join(format!("new{i}")))?
            }
            if let Some(old) = old {
                require(!p.try_exists()?, "Путь занят. Оригиналы в журнале")?;
                fs::rename(old, p)?
            }
        }
        for d in created.iter().rev() {
            let _ = fs::remove_dir(d);
        }
    }
    let _ = fs::remove_dir_all(stage);
    result
}
fn process(
    home: &Path,
    root: &Path,
    q: &Value,
    mut plan: Value,
    changes: Vec<Value>,
    source: &Path,
) -> Result<Value> {
    let rows = plan["rows"].as_array_mut().unwrap();
    references(root, rows, &changes)?;
    let blocked = rows
        .iter()
        .any(|r| matches!(r["status"].as_str(), Some("used" | "conflict")));
    plan["blocked"] = json!(blocked);
    plan["opened"] = json!(false);
    let token = hash(&serde_json::to_string(&(&plan, &changes))?);
    plan["token"] = json!(token);
    if q["token"].as_str().unwrap_or("").is_empty() {
        return Ok(plan);
    }
    require(
        !blocked && q["token"] == token && changes.iter().any(|c| c["folder"] != true),
        "План изменился или есть конфликты. Проверьте изменения заново",
    )?;
    apply(home, root, source, &plan, &changes)
}
fn undo(home: &Path, root: &Path, q: &Value, idx: &Index) -> Result<Value> {
    let id = field(q, "id")?;
    require(
        history(home, root)?
            .iter()
            .any(|r| r["id"] == id && r["undone"] == false),
        "Операция недоступна",
    )?;
    let log = home.join("transfers").join(id);
    let old = read(log.join("plan.json"))?;
    let mut rows = BTreeMap::new();
    let mut changes = vec![];
    for c in read(log.join("changes.json"))?
        .as_array()
        .ok_or_else(|| err("Повреждён журнал"))?
    {
        if c["folder"] == true {
            continue;
        }
        let mut rev = c.clone();
        rev["after"] = c["before"].clone();
        rev["before"] = c["after"].clone();
        let key = backup_key(c)?;
        let guid = &key[..32];
        let s = field(c, "path")?;
        let name = s.strip_suffix(".meta").unwrap_or(s);
        let status = if rev["after"] == "-" {
            "remove"
        } else if rev["before"] == "-" {
            "add"
        } else {
            "replace"
        };
        let row = rows
            .entry(name.to_string())
            .or_insert_with(|| json!({"path":name,"guid":guid,"status":status,"size":0}));
        if check_state(root, &rev).is_err()
            || if status == "add" {
                idx.contains_key(guid)
            } else {
                !idx.get(guid).is_some_and(|v| v == &[name])
            }
        {
            row["status"] = json!("conflict")
        }
        if rev["after"] != "-" {
            require(
                regular(&log.join(key)) && digest(&log.join(key))? == rev["after"],
                "Повреждён оригинал",
            )?;
            if status == "replace" && row["status"] != "conflict" && !s.ends_with(".meta") {
                diff(row, &local(root, s)?, &log.join(key))?;
            }
        }
        changes.push(rev)
    }
    process(
        home,
        root,
        q,
        json!({"project":root,"package":old["package"],"mode":"undo","undoOf":id,"scripts":old["scripts"],"rows":rows.into_values().collect::<Vec<_>>()}),
        changes,
        &log,
    )
}
fn diff(row: &mut Value, a: &Path, b: &Path) -> Result<()> {
    use std::io::{BufRead, BufReader};
    fn text_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> Result<Option<bool>> {
        line.clear();

        let n = reader.take(65537).read_until(b'\n', line)?;
        if n > 65536 || line.contains(&0) {
            return Ok(None);
        }
        if std::str::from_utf8(line).is_err() {
            return Ok(None);
        }
        while matches!(line.last(), Some(b'\r' | b'\n')) {
            line.pop();
        }
        Ok(Some(n > 0))
    }
    let mut left = BufReader::new(File::open(a)?.take(16 * 1024 * 1024));
    let mut right = BufReader::new(File::open(b)?.take(16 * 1024 * 1024));
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for line in 1.. {
        let (Some(x), Some(y)) = (
            text_line(&mut left, &mut before)?,
            text_line(&mut right, &mut after)?,
        ) else {
            break;
        };
        if !x && !y {
            break;
        }
        if x != y || before != after {
            row["line"] = json!(line);
            row["beforeLine"] = json!(
                String::from_utf8_lossy(&before)
                    .chars()
                    .take(160)
                    .collect::<String>()
            );
            row["afterLine"] = json!(
                String::from_utf8_lossy(&after)
                    .chars()
                    .take(160)
                    .collect::<String>()
            );
            break;
        }
    }
    Ok(())
}
pub(super) fn run(home: &Path, q: &Value) -> Result<Value> {
    let root = Path::new(field(q, "project")?);
    require(clean(root), "Недопустимый проект")?;
    project(root)?;
    let op = field(q, "op")?;
    if op == "history" {
        return Ok(json!(history(home, root)?));
    }
    unlocked(root)?;
    let idx = index(root)?;
    if op == "undo" {
        return undo(home, root, q, &idx);
    }
    require(
        matches!(op, "add" | "remove" | "replace"),
        "Неизвестный режим",
    )?;
    let path = field(q, "path")?;
    let p = Path::new(path);
    let member = q["member"].as_str().unwrap_or("");
    let cfg = read(home.join("folders.json"))?;
    require(
        clean(p)
            && regular(p)
            && (strings(&cfg["files"]).any(|s| s == path)
                || strings(&cfg["roots"]).any(|s| p.starts_with(s))
                || cfg["drives"] == true && volumes().iter().any(|d| p.starts_with(d))),
        "Пакет вне библиотеки",
    )?;
    let catalog = read(home.join("index.json"))?;
    let entry = catalog["cache"][path]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["member"] == member && r["source"] != true && r["error"].is_null())
        .ok_or_else(|| err("Пакет недоступен. Обновите каталог"))?;
    let tmp = tempfile::tempdir_in(home)?;
    let pack = materialize(p, member, &tmp)?;
    let sha = digest(&pack)?;
    require(entry["sha"] == sha, "Пакет изменился. Обновите каталог")?;
    let entries = unpack(home, &pack, Some(tmp.path()))?;
    require(digest(&pack)? == sha, "Пакет изменился во время чтения")?;
    let mut folders = BTreeMap::new();
    let mut rows = vec![];
    let mut changes = vec![];
    let mut seen = HashSet::new();
    let mut scripts = false;
    for (id, r) in &entries {
        let s = r.path.as_deref().unwrap();
        require(
            !s.starts_with("Packages/"),
            "Используйте управление зависимостями проекта",
        )?;
        if r.asset.is_none()
            && r.meta.is_some()
            && s != "Assets"
            && let Some(old) = idx.get(id)
        {
            require(
                old.len() == 1 && local(root, &old[0])?.is_dir(),
                "Конфликт GUID папки",
            )?;
            folders.insert(s.to_owned(), old[0].clone());
        }
    }
    for (id, r) in entries {
        let Some(meta) = r.meta else { continue };
        let mut name = r.path.unwrap();
        if name == "Assets" {
            continue;
        }
        let old = idx.get(&id);
        for a in Path::new(&name).ancestors().skip(1) {
            if let Some(mapped) = folders.get(&text(a)) {
                name = format!("{}{}", mapped, &name[text(a).len()..]);
                break;
            }
        }
        if r.asset.is_some()
            && let Some(v) = old
            && v.len() == 1
            && local(root, &v[0])?.is_file()
        {
            name = v[0].clone()
        }
        let f = local(root, &name)?;
        let m = local(root, &format!("{name}.meta"))?;
        require(seen.insert(normal(&name)), "Повтор пути")?;
        let Some(asset) = r.asset else {
            if op != "remove" && old.is_none() && !m.exists() && !f.is_file() {
                changes.push(json!({"path":format!("{name}.meta"),"backup":format!("{id}asset.meta"),"folder":true,"before":"-","after":meta}))
            }
            continue;
        };
        let mut before = "-".to_owned();
        let mut before_meta = "-".to_owned();
        let status = if old.is_some_and(|v| v.len() == 1) && regular(&f) && regular(&m) {
            before = digest(&f)?;
            before_meta = digest(&m)?;
            if op == "replace" && before != asset {
                "replace"
            } else if before != asset || op == "remove" && before_meta != meta {
                "changed"
            } else if op == "remove" {
                "remove"
            } else {
                "same"
            }
        } else if old.is_some() || f.exists() || m.exists() {
            "conflict"
        } else if op == "remove" {
            "absent"
        } else {
            "add"
        };
        let mut row = json!({"path":name,"status":status,"guid":id,"size":r.size,"modified":status=="changed"});
        if status == "replace" {
            diff(&mut row, &f, &tmp.path().join(format!("{id}asset")))?
        }
        rows.push(row);
        if matches!(status, "add" | "remove" | "replace") {
            scripts |= matches!(
                ext(&f).as_str(),
                "cs" | "dll" | "asmdef" | "asmref" | "exe" | "bat" | "ps1" | "js"
            );
            let guard = if status == "replace" {
                Some(&before_meta)
            } else {
                None
            };
            changes.push(json!({"path":name,"backup":format!("{id}asset"),"before":before,"after":if status=="remove"{"-"}else{&asset},"folder":false,"guard":guard}));
            if status != "replace" {
                changes.push(json!({"path":format!("{name}.meta"),"backup":format!("{id}asset.meta"),"before":before_meta,"after":if status=="remove"{"-"}else{&meta},"folder":false}))
            }
        }
    }
    let display = if member.is_empty() {
        path.into()
    } else {
        format!("{path} / {member}")
    };
    process(
        home,
        root,
        q,
        json!({"project":root,"package":display,"mode":op,"rows":rows,"scripts":scripts,"sha":sha}),
        changes,
        tmp.path(),
    )
}
