use super::*;
use std::io::Read;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;
const ZIP: &str = r"C:\Program Files\7-Zip\7z.exe";

pub fn reveal_reference(root: &Path, hex: &str) -> Result<Value, String> {
    let error = "Файл зависимости недоступен";
    if hex.len() > 4096
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(error.into());
    }
    let bytes: Result<Vec<_>, _> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect();
    let rel = String::from_utf8(bytes.map_err(|_| error)?).map_err(|_| error)?;
    let folder = rel.split('/').next().unwrap_or_default();
    if !matches!(folder, "Assets" | "Packages" | "ProjectSettings")
        || rel.contains([':', '\\'])
        || rel.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(error.into());
    }
    let path = root.join(rel.as_str());
    if !path.is_file()
        || !path
            .canonicalize()
            .map_err(err)?
            .starts_with(root.canonicalize().map_err(err)?.join(folder))
    {
        return Err(error.into());
    }
    Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .args(if cfg!(windows) {
        vec![Path::new("/select,"), path.as_path()]
    } else {
        vec![path.parent().unwrap_or(&path)]
    })
    .spawn()
    .map_err(err)?;
    Ok(json!(true))
}
pub fn archive(p: &Path) -> Result<Value, String> {
    let f = fs::File::open(p).map_err(err)?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f).take(4 << 30));
    let mut names = std::collections::BTreeMap::new();
    let mut pics = Vec::new();
    for e in ar.entries().map_err(err)?.take(100000) {
        let e = e.map_err(err)?;
        let path = e.path().map_err(err)?.into_owned();
        let Some(id) = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
        else {
            continue;
        };
        if id.len() != 32 || !id.bytes().all(|v| v.is_ascii_hexdigit()) {
            continue;
        }
        if path.ends_with("pathname") {
            let mut s = String::new();
            e.take(2048).read_to_string(&mut s).map_err(err)?;
            names.insert(id.to_string(), s);
        } else if path.ends_with("preview.png") && e.size() < 2_000_000 && pics.len() < 150 {
            let mut buf = vec![];
            e.take(2_000_000).read_to_end(&mut buf).map_err(err)?;
            if buf.starts_with(b"\x89PNG") {
                let key = format!("{}-{}", e_size_key(&buf), id);
                fs::write(home().join(&key), buf).map_err(err)?;
                pics.push((id.to_string(), key));
            }
        }
    }
    let all: Vec<_> = names
        .iter()
        .map(|(id, name)| json!([name, pics.iter().find(|(k, _)| k == id).map(|p| &p.1), id]))
        .collect();
    Ok(json!(all))
}
fn e_size_key(b: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut h);
    h.finish()
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn zip() -> Command {
    let mut c = Command::new(std::env::var_os("SHELF_7Z").unwrap_or_else(|| ZIP.into()));
    c.creation_flags(0x08000000);
    c
}
fn execute(c: &mut Command) -> Result<(), String> {
    let r = c.output().map_err(err)?;
    if r.status.success() {
        Ok(())
    } else {
        Err(format!(
            "7-Zip {:?} {}",
            r.status.code(),
            String::from_utf8_lossy(&r.stderr)
                .chars()
                .take(400)
                .collect::<String>()
        ))
    }
}
#[cfg(test)]
fn backups() -> PathBuf {
    std::env::current_dir()
        .unwrap()
        .join(".scratch")
        .join(format!("test-{}", std::process::id()))
}
#[cfg(not(test))]
fn backups() -> PathBuf {
    std::env::var_os("SHELF_BACKUPS")
        .map(PathBuf::from)
        .unwrap_or_else(|| managed().join("Backups"))
}
fn prefix(p: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let origins = read(&home().join("origins.json"));
    let old = origins[p.to_string_lossy().as_ref()]
        .as_str()
        .map(Path::new)
        .unwrap_or(p);
    old.hash(&mut h);
    format!(
        "{}-{:x}-",
        p.file_name().unwrap().to_string_lossy(),
        h.finish()
    )
}
pub fn history(p: &Path) -> Vec<Value> {
    let mut list = vec![];
    for e in fs::read_dir(backups()).into_iter().flatten().flatten() {
        let path = e.path();
        let Some(ext @ ("zip" | "7z" | "delta")) = path.extension().and_then(|v| v.to_str()) else {
            continue;
        };
        let mut parent = None;
        if let Some(t) = path
            .file_stem()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix(&prefix(p)))
            .and_then(|s| {
                if ext == "delta" {
                    let (id, base) = s.split_once('~')?;
                    parent = Some(base.parse::<u64>().ok()?);
                    id.parse::<u64>().ok()
                } else {
                    s.parse::<u64>().ok()
                }
            })
        {
            let meta = read(&path.with_extension("json"));
            list.push(json!([
                t,
                e.metadata().map(|m| m.len()).unwrap_or_default(),
                ext,
                meta["version"],
                meta["reason"],
                parent,
                meta["changed"],
                meta["removed"]
            ]))
        }
    }
    list.sort_by_key(|v| std::cmp::Reverse(v[0].as_u64()));
    list
}
const PARTS: [&str; 3] = ["Assets", "Packages", "ProjectSettings"];
pub fn closed(p: &Path) -> Result<(), String> {
    if !p.join("ProjectSettings/ProjectVersion.txt").is_file()
        || PARTS.iter().any(|d| !p.join(d).is_dir())
    {
        return Err("Нет полного проекта Unity".into());
    }
    if p.join("Temp/UnityLockfile").exists() {
        return Err("Сначала закройте проект в Unity. Найден UnityLockfile".into());
    }
    Ok(())
}
fn check_links(p: &Path) -> Result<(), String> {
    #[cfg(windows)]
    use std::os::windows::fs::MetadataExt;
    for d in PARTS {
        for entry in walkdir::WalkDir::new(p.join(d)).follow_root_links(false) {
            let e = entry.map_err(err)?;
            if e.metadata().map_err(err)?.file_attributes() & 0x400 != 0 {
                return Err(format!("Обнаружена ссылка: {}", e.path().display()));
            }
        }
    }
    Ok(())
}
fn version(p: &Path, t: u64) -> Result<PathBuf, String> {
    let base = backups().join(format!("{}{t}", prefix(p)));
    for ext in ["zip", "7z"] {
        let f = base.with_file_name(format!("{}{t}.{ext}", prefix(p)));
        if f.is_file() {
            return Ok(f);
        }
    }
    if let Some(parent) = history(p)
        .iter()
        .find(|r| r[0] == t)
        .and_then(|r| r[5].as_u64())
    {
        let path = backups().join(format!("{}{t}~{parent}.delta", prefix(p)));
        if path.is_file() {
            return Ok(path);
        }
    }
    Err("Бекап не найден".into())
}
fn next_backup(p: &Path) -> (PathBuf, u64) {
    let list = history(p);
    let t = now().max(list.first().and_then(|v| v[0].as_u64()).unwrap_or_default() + 1);
    let seq = list
        .iter()
        .filter_map(|v| v[3].as_u64())
        .max()
        .unwrap_or(list.len() as u64)
        + 1;
    let out = backups().join(format!("{}{t}.zip", prefix(p)));
    (out, seq)
}
pub fn diff(a: &App, i: usize, body: &[u8]) -> Result<Value, String> {
    use std::{io::Write, process::Stdio};
    if body.len() > 4_000_000 {
        return Err("Слишком большой выбор".into());
    }
    let request: Value = serde_json::from_slice(body).map_err(err)?;
    let p = PathBuf::from(
        a.data.read().unwrap().info["projects"][i]["path"]
            .as_str()
            .ok_or("Нет проекта")?,
    );
    let source = version(&p, request["source"].as_u64().ok_or("Выбери версию")?)?;
    let target = match request["target"].as_u64() {
        Some(t) if t != 0 => version(&p, t)?,
        _ => PathBuf::new(),
    };
    if request["op"] == "apply" {
        closed(&p)?;
        check_links(&p)?;
    }
    let (out, seq) = next_backup(&p);
    let script = std::env::current_exe()
        .map_err(err)?
        .parent()
        .unwrap()
        .join("../scripts/version_diff.py");
    let mut child = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .arg(p)
        .arg(source)
        .arg(target)
        .arg(out)
        .arg(seq.to_string())
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(err)?;
    child.stdin.take().unwrap().write_all(body).map_err(err)?;
    let result = child.wait_with_output().map_err(err)?;
    serde_json::from_slice(&result.stdout)
        .map_err(|_| "Не удалось прочитать сравнение версий".into())
}
fn manual(a: &App, p: &Path, mode: &str) -> Result<Value, String> {
    let (out, seq) = next_backup(p);
    let previous = history(p)
        .into_iter()
        .find(|r| r[2] == "zip" || r[2] == "delta")
        .and_then(|r| r[0].as_u64())
        .map(|t| version(p, t))
        .transpose()?
        .unwrap_or_default();
    let script = std::env::current_exe()
        .map_err(err)?
        .parent()
        .unwrap()
        .join(if cfg!(test) {
            concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/versions.py")
        } else {
            "../scripts/versions.py"
        });
    *a.batch.lock().unwrap() = "Составляю список файлов…".into();
    let mut proc = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .arg(p)
        .arg(out)
        .arg(seq.to_string())
        .arg(mode)
        .arg(previous)
        .creation_flags(0x08000000)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(err)?;
    use std::io::{BufRead, BufReader};
    let mut result = Value::Null;
    for line in BufReader::new(proc.stdout.take().unwrap()).lines() {
        let msg: Value = serde_json::from_str(&line.map_err(err)?).map_err(err)?;
        if let Some(step) = msg["progress"].as_str() {
            *a.batch.lock().unwrap() = step.into()
        } else {
            result = msg
        }
    }
    if !proc.wait().map_err(err)?.success() || result.is_null() {
        return Err("Бекап не завершён. Проверь Python и папку версий".into());
    }
    if let Some(e) = result["error"].as_str() {
        return Err(e.to_string());
    }
    Ok(result)
}
#[cfg(test)]
pub fn snapshot(p: &Path) -> Result<Value, String> {
    capture(p, "manual")
}
pub fn capture(p: &Path, reason: &str) -> Result<Value, String> {
    closed(p)?;
    check_links(p)?;
    fs::create_dir_all(backups()).map_err(err)?;
    let list = history(p);
    let t = now().max(list.first().and_then(|v| v[0].as_u64()).unwrap_or(0) + 1);
    let seq = 1 + list
        .iter()
        .filter_map(|v| v[3].as_u64())
        .max()
        .unwrap_or(list.len() as u64);
    let out = backups().join(format!("{}{t}.zip", prefix(p)));
    let tmp = out.with_extension("partial");
    if tmp.exists() || out.exists() {
        return Err("Незавершённый архив. Проверьте папку бекапов".into());
    }
    let result = execute(
        zip()
            .current_dir(p)
            .args([
                "a",
                "-tzip",
                "-mx=5",
                "-mmt=3",
                "-bso0",
                "-xr!*.tmp",
                "-mcu=on",
                "-xr!~$*",
                "-xr!Thumbs.db",
            ])
            .arg(&tmp)
            .args(PARTS),
    )
    .and_then(|_| execute(zip().args(["t", "-bso0", "-p-"]).arg(&tmp)));
    if let Err(e) = result {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    fs::rename(tmp, &out).map_err(err)?;
    fs::write(
        out.with_extension("json"),
        json!({"version":seq,"reason":reason,"time":t}).to_string(),
    )
    .map_err(err)?;
    Ok(json!(history(p)))
}
fn extract(p: &Path, t: u64, dest: &Path) -> Result<(), String> {
    let archive = version(p, t)?;
    fs::create_dir(dest).map_err(err)?;
    if archive.extension().is_some_and(|ext| ext == "delta") {
        let script = std::env::current_exe()
            .map_err(err)?
            .parent()
            .unwrap()
            .join("../scripts/versions.py");
        let output = Command::new(crate::setup::python())
            .args(["-I", "-B", "-X", "utf8"])
            .arg(script)
            .arg("extract")
            .arg(&archive)
            .arg(dest)
            .creation_flags(0x08000000)
            .output()
            .map_err(err)?;
        let result: Value = serde_json::from_slice(&output.stdout).map_err(err)?;
        if let Some(msg) = result["error"].as_str() {
            return Err(msg.into());
        }
        if !output.status.success() || !result["files"].is_number() {
            return Err("Ошибка извлечения версии".into());
        }
    } else {
        execute(
            zip()
                .current_dir(dest)
                .args(["x", "-aos", "-bso0", "-p-"])
                .arg(archive),
        )?;
    }
    closed(dest)?;
    check_links(dest)
}
fn restore(p: &Path, t: u64) -> Result<Value, String> {
    let dest = backups().join(format!("Restored-{}-{}", prefix(p), now()));
    extract(p, t, &dest)?;
    Ok(json!(dest))
}
fn switch(p: &Path, t: u64) -> Result<Value, String> {
    closed(p)?;
    version(p, t)?;
    let work = p.with_file_name(format!(".shelf-switch-{}-{}", std::process::id(), now()));
    fs::create_dir(&work).map_err(err)?;
    let new = work.join("new");
    let old = work.join("old");
    fs::create_dir(&old).map_err(err)?;
    let prep = extract(p, t, &new)
        .and_then(|_| capture(p, "auto"))
        .and_then(|_| closed(p));
    if let Err(e) = prep {
        let _ = fs::remove_dir_all(&work);
        return Err(e);
    }
    let mut moved = Vec::new();
    for dir in PARTS {
        for (from, to) in [(p.join(dir), old.join(dir)), (new.join(dir), p.join(dir))] {
            if let Err(e) = fs::rename(&from, &to) {
                let mut failed = false;
                for (src, dst) in moved.into_iter().rev() {
                    if fs::rename(dst, src).is_err() {
                        failed = true
                    }
                }
                if !failed {
                    let _ = fs::remove_dir_all(&work);
                }
                return Err(format!(
                    "Переключение прервано: {e}. Отмена: {}. {}",
                    if failed {
                        "требуется проверка"
                    } else {
                        "выполнена"
                    },
                    work.display()
                ));
            }
            moved.push((from, to))
        }
    }
    fs::remove_dir_all(&work)
        .map_err(|e| format!("Версия восстановлена. Остатки в {}: {e}", work.display()))?;
    Ok(json!(history(p)))
}
fn discard(p: &Path, t: u64) -> Result<Value, String> {
    let f = version(p, t)?;
    for item in fs::read_dir(backups()).map_err(err)? {
        let name = item.map_err(err)?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix(p)) && name.ends_with(&format!("~{t}.delta")) {
            return Err("Этот ZIP нужен для восстановления других версий".into());
        }
    }
    fs::remove_file(&f).map_err(err)?;
    let _ = fs::remove_file(f.with_extension("json"));
    Ok(json!(history(p)))
}

fn identical(left: &Path, right: &Path) -> std::io::Result<bool> {
    let mut a = fs::File::open(left)?;
    let mut b = fs::File::open(right)?;
    let mut n = a.metadata()?.len();
    if n != b.metadata()?.len() {
        return Ok(false);
    }
    let mut x = vec![0; 131072];
    let mut y = x.clone();
    while n > 0 {
        let take = n.min(x.len() as u64) as usize;
        a.read_exact(&mut x[..take])?;
        b.read_exact(&mut y[..take])?;
        if x[..take] != y[..take] {
            return Ok(false);
        }
        n -= take as u64;
    }
    Ok(true)
}
pub fn action(a: &App, op: &str, i: usize, j: usize) -> Result<Value, String> {
    let data = a.data.read().unwrap();
    let project = &data.info["projects"][i];
    let item = data.item(i);
    if op == "compare" {
        let other = data.item(j);
        let l = Path::new(item[0].as_str().ok_or("Нет файла")?);
        let r = Path::new(other[0].as_str().ok_or("Нет файла")?);
        drop(data);
        return identical(l, r).map(Value::Bool).map_err(err);
    }
    let path = if matches!(op, "show" | "archive" | "inspect") {
        &item[0]
    } else {
        &project["path"]
    };
    let p = PathBuf::from(path.as_str().ok_or("Обновите каталог")?);
    drop(data);
    match op {
        "unity" => {
            closed(&p)?;
            let settings =
                fs::read_to_string(p.join("ProjectSettings/ProjectVersion.txt")).map_err(err)?;
            let v = settings
                .lines()
                .next()
                .and_then(|s| s.strip_prefix("m_EditorVersion: "))
                .unwrap_or_default()
                .trim();
            if !v.starts_with("20") || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') {
                return Err("Проверьте версию Unity".into());
            }
            #[cfg(not(windows))]
            let editor = PathBuf::from(std::env::var_os("HOME").unwrap())
                .join("Unity/Hub/Editor")
                .join(v)
                .join("Editor/Unity");
            #[cfg(windows)]
            let editor = Path::new(r"C:\Program Files\Unity\Hub\Editor")
                .join(v)
                .join("Editor/Unity.exe");
            if !editor.is_file() {
                return Err(format!("Unity {v} не найдена в папке Hub"));
            }
            Command::new(editor)
                .arg("-projectPath")
                .arg(&p)
                .spawn()
                .map_err(err)?;
        }
        "vcc" => {
            Command::new(
                [
                    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                        .join("Programs/VRChat Creator Companion/CreatorCompanion.exe"),
                    PathBuf::from(
                        r"C:\Program Files\VRChat Creator Companion\CreatorCompanion.exe",
                    ),
                ]
                .into_iter()
                .find(|p| p.is_file())
                .ok_or("VCC не найден. Проверь установку Creator Companion.")?,
            )
            .spawn()
            .map_err(err)?;
        }
        "folder" | "show" => {
            if !p.exists() {
                return Err("Файл перемещён".into());
            }
            let mut cmd = Command::new(if cfg!(windows) {
                "explorer.exe"
            } else {
                "xdg-open"
            });
            if p.is_file() && cfg!(windows) {
                cmd.arg("/select,");
            }
            cmd.arg(if cfg!(windows) || p.is_dir() {
                p.as_path()
            } else {
                p.parent().unwrap_or(&p)
            })
            .spawn()
            .map_err(err)?;
        }
        "archive" => return archive(&p),
        "inspect" => {
            let out = zip()
                .args(["l", "-ba", "-slt", "-sccUTF-8", "-p-"])
                .arg(p)
                .output()
                .map_err(err)?;
            if !out.status.success() {
                return Err("Не удалось прочитать архив".into());
            }
            return Ok(json!(String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter_map(|line| line.strip_prefix("Path = "))
                .take(5000)
                .collect::<Vec<_>>()));
        }
        "history" => return Ok(json!(history(&p))),
        "backup" | "compress" => {
            return manual(a, &p, if op == "backup" { "fast" } else { "compressed" })
        }
        "scheduled" => {
            if !(2..=50).contains(&j) || !p.join("Temp/UnityLockfile").is_file() {
                return Err("Нет открытого проекта для автобекапа".into());
            }
            let saved = manual(a, &p, "scheduled")?;
            if saved["time"].is_u64() {
                let versions = history(&p);
                for old in versions.iter().filter(|x| x[4] == "scheduled").skip(j) {
                    if let Some(t) = old[0].as_u64() {
                        if !versions.iter().any(|r| r[5] == t) {
                            discard(&p, t)?;
                        }
                    }
                }
            }
            return Ok(saved);
        }
        "switch" => return switch(&p, j as u64),
        "discard" => return discard(&p, j as u64),
        "restore" => return restore(&p, j as u64),
        _ => return Err("Неизвестная операция".into()),
    }
    Ok(Value::Bool(true))
}
pub fn picture(p: &Path) -> Option<Vec<u8>> {
    if fs::metadata(p).ok()?.len() > 70_000_000 {
        return None;
    }
    let mut reader = image::ImageReader::open(p)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(160 << 20);
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(600, 400);
    let mut buf = std::io::Cursor::new(vec![]);
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    // Protect source projects from regressions in backup/restore and cache exclusions.
    #[test]
    fn restores_unicode_project_without_touching_original() {
        let test = backups();
        assert!(!test.exists());
        let p = test.join("Аватар [FT]");
        for dir in ["Assets", "Packages", "ProjectSettings", "Library"] {
            fs::create_dir_all(p.join(dir)).unwrap();
            fs::write(p.join(dir).join("test"), "original").unwrap()
        }
        assert!(identical(&p.join("Assets/test"), &p.join("Packages/test")).unwrap());
        fs::write(p.join("ProjectSettings/ProjectVersion.txt"), "2022").unwrap();
        fs::write(p.join("Assets/skip.tmp"), "tmp").unwrap();
        let h = snapshot(&p).unwrap();
        assert_eq!(h.as_array().unwrap().len(), 1);
        assert_eq!(h[0][2], "zip");
        let bad = backups().join(format!("{}1.zip", prefix(&p)));
        fs::write(&bad, b"invalid archive").unwrap();
        assert!(switch(&p, 1).is_err());
        assert_eq!(
            fs::read_to_string(p.join("Assets/test")).unwrap(),
            "original"
        );
        fs::remove_file(bad).unwrap();
        fs::write(p.join("Assets/test"), "changed").unwrap();
        let v = restore(&p, h[0][0].as_u64().unwrap()).unwrap();
        let dest = Path::new(v.as_str().unwrap());
        assert!(!identical(&p.join("Assets/test"), &dest.join("Assets/test")).unwrap());
        for dir in ["Assets", "Packages", "ProjectSettings"] {
            assert_eq!(
                fs::read_to_string(dest.join(dir).join("test")).unwrap(),
                "original"
            )
        }
        assert!(!dest.join("Library").exists());
        assert!(!dest.join("Assets/skip.tmp").exists());
        let t = h[0][0].as_u64().unwrap();
        let dependent = backups().join(format!("{}{}~{t}.delta", prefix(&p), t + 1));
        fs::write(&dependent, "guard fixture").unwrap();
        assert_eq!(version(&p, t + 1).unwrap(), dependent);
        assert_eq!(history(&p)[0][5], t);
        assert!(discard(&p, t).is_err());
        discard(&p, t + 1).unwrap();
        let second = switch(&p, t).unwrap();
        assert_eq!(
            fs::read_to_string(p.join("Assets/test")).unwrap(),
            "original"
        );
        assert_eq!(second[0][4], "auto");
        switch(&p, second[0][0].as_u64().unwrap()).unwrap();
        assert_eq!(discard(&p, t).unwrap().as_array().unwrap().len(), 2);
        fs::create_dir(p.join("Temp")).unwrap();
        fs::write(p.join("Temp/UnityLockfile"), "").unwrap();
        assert!(snapshot(&p).is_err());
        assert_eq!(
            fs::read_to_string(p.join("Assets/test")).unwrap(),
            "changed"
        );
        // Simulate an editor lock and verify rotation never discards manual history.
        let app = App::default();
        app.data.write().unwrap().info = json!({"when":42,"projects":[{"path":p}]});
        let retained = history(&p);
        for i in 1..=4 {
            fs::write(p.join("Assets/test"), format!("auto {i}")).unwrap();
            let saved = action(&app, "scheduled", 0, 2).unwrap();
            assert_eq!(saved["reason"], "scheduled");
        }
        let rows = history(&p);
        assert!(retained.iter().all(|r| rows.contains(r)));
        assert_eq!(rows.len(), retained.len() + 2);
        assert_eq!(action(&app, "scheduled", 0, 2).unwrap()["unchanged"], true);
        assert_eq!(history(&p), rows);
        assert!(test
            .canonicalize()
            .unwrap()
            .starts_with(Path::new(".scratch").canonicalize().unwrap()));
        fs::remove_dir_all(test).unwrap();
    }
}
