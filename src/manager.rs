use super::*;
use semver::Version;
use std::collections::BTreeMap;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::process::Command;

pub fn inbox(mode: &str, paths: &[PathBuf]) -> Result<Value, String> {
    let root = &managed().join("Assets");
    if !managed().join("Assets").is_dir() {
        return Err("Нет папки библиотеки".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let incoming = &managed().join("Import");
    fs::create_dir_all(incoming).map_err(|e| e.to_string())?;
    if mode == "projectlist" {
        let mut roots = vec![];
        let mut it = walkdir::WalkDir::new(managed().join("Projects"))
            .follow_root_links(false)
            .max_depth(5)
            .into_iter();
        while let Some(item) = it.next() {
            let entry = item.map_err(|e| e.to_string())?;
            if !entry.file_type().is_dir() {
                continue;
            }
            if entry.file_name().to_string_lossy().starts_with('.') {
                it.skip_current_dir();
                continue;
            }
            let path = entry.path();
            if path.join("ProjectSettings/ProjectVersion.txt").is_file()
                && path.join("Assets").is_dir()
            {
                roots.push(path.to_path_buf());
                it.skip_current_dir();
            }
        }
        roots.sort();
        return Ok(json!(roots));
    }
    if mode == "open" || mode == "projects" {
        let root = if mode == "open" {
            incoming
        } else {
            &managed().join("Projects")
        };
        Command::new(if cfg!(windows) {
            "explorer.exe"
        } else {
            "xdg-open"
        })
        .arg(root)
        .spawn()
        .map_err(|e| e.to_string())?;
        return Ok(json!(true));
    }
    if matches!(
        mode,
        "files"
            | "folder"
            | "drop"
            | "import"
            | "layout"
            | "links"
            | "relocate"
            | "location"
            | "choose"
            | "external"
            | "attach"
            | "discover"
            | "sources"
            | "disks"
            | "destination"
            | "mergeplan"
            | "consolidate"
            | "welcome"
    ) || mode.starts_with("detach-")
        || mode.starts_with("vault-")
    {
        let script = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .unwrap()
            .join("../scripts/inbox.py");
        let proc = Command::new(crate::setup::python())
            .args(["-I", "-B", "-X", "utf8"])
            .arg(script)
            .arg(mode)
            .args(paths)
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| e.to_string())?;
        return serde_json::from_slice(&proc.stdout).map_err(|e| e.to_string());
    }
    let mut items = BTreeMap::new();
    let root = if mode == "incoming" { incoming } else { root };
    for result in walkdir::WalkDir::new(root)
        .follow_root_links(false)
        .into_iter()
        .filter_entry(|e| {
            !(e.file_name().to_string_lossy().starts_with(".shelf-stage-")
                || (e.file_type().is_dir()
                    && e.path()
                        .join("ProjectSettings/ProjectVersion.txt")
                        .is_file())
                || matches!(
                    e.file_name().to_str(),
                    Some("Library" | "Temp" | ".git" | "Logs")
                ))
        })
    {
        let entry = result.map_err(|e| e.to_string())?;
        if entry.file_name().eq_ignore_ascii_case("desktop.ini")
            || entry
                .path()
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("lnk"))
            || !entry.file_type().is_file()
        {
            continue;
        }
        let meta = entry.metadata().map_err(|e| e.to_string())?;
        let key = entry
            .path()
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|x| x.as_millis())
            .unwrap_or_default();
        items.insert(key, json!([meta.len(), modified]));
    }
    Ok(json!(items))
}

pub fn packages() -> Value {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("VRChatCreatorCompanion/Repos");
    let mut result = packages_in(&dir);
    let settings = read(&dir.parent().unwrap().join("settings.json"));
    for entry in settings["userPackageFolders"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(path) = entry.as_str() {
            let item = read(&Path::new(path).join("package.json"));
            if let (Some(name), Some(ver)) = (item["name"].as_str(), item["version"].as_str()) {
                if !name.is_empty()
                    && name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                    && Version::parse(ver).is_ok()
                {
                    let row = &mut result[name];
                    if row.is_null() {
                        *row = json!({"name":item["displayName"],"repo":"Локальные VCC","versions":[],"desc":item["description"]});
                    }
                    let mut vs: Vec<Version> = row["versions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| Version::parse(s.as_str()?).ok())
                        .collect();
                    vs.push(Version::parse(ver).unwrap());
                    vs.sort_unstable_by(|a, b| b.cmp(a));
                    vs.dedup();
                    row["versions"] = json!(vs.iter().map(ToString::to_string).collect::<Vec<_>>());
                    row["version"] = json!(vs
                        .iter()
                        .find(|v| v.pre.is_empty())
                        .map(ToString::to_string));
                }
            }
        }
    }
    result
}
fn packages_in(dir: &Path) -> Value {
    let mut out: BTreeMap<String, Value> = BTreeMap::new();
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        if file.path().extension().is_none_or(|x| x != "json") {
            continue;
        }
        let d = read(&file.path());
        let repo = if d["repo"].is_object() {
            &d["repo"]
        } else {
            &d
        };
        if let Some(list) = repo["packages"].as_object() {
            for (name, pkg) in list {
                if name.is_empty()
                    || name.starts_with('-')
                    || !name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                {
                    continue;
                }
                let Some(all) = pkg["versions"].as_object() else {
                    continue;
                };
                let mut versions: Vec<Version> =
                    all.keys().filter_map(|s| Version::parse(s).ok()).collect();
                if let Some(previous) = out.get(name) {
                    versions.extend(
                        previous["versions"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|s| Version::parse(s.as_str()?).ok()),
                    )
                }
                versions.sort_unstable_by(|a, b| b.cmp(a));
                versions.dedup();
                let Some(latest) = versions.first() else {
                    continue;
                };
                let stable = versions.iter().find(|v| v.pre.is_empty());
                let ver = stable.unwrap_or(latest).to_string();
                // The latest stable release may belong to a different source.
                let v = all.get(&ver).unwrap_or(&Value::Null);
                let mut row = out.remove(name).unwrap_or_default();
                let mut sources = row["byVersion"].take();
                for (id, m) in all {
                    if Version::parse(id).is_ok() {
                        sources[id] = json!({"repo":repo["name"],"unity":m["unity"],"requires":m["vpmDependencies"]});
                    }
                }
                if !v.is_null() {
                    row = json!({"name":v["displayName"],"unity":v["unity"],"repo":repo["name"],"changes":v["changelogUrl"],"desc":v["description"].as_str().unwrap_or("").chars().take(240).collect::<String>()});
                }
                let choices: Vec<_> = versions.iter().map(ToString::to_string).collect();
                row["byVersion"] = sources;
                row["versions"] = json!(choices);
                row["version"] = json!(stable.map(ToString::to_string));
                out.insert(name.clone(), row);
            }
        }
    }
    json!(out)
}
#[test]
fn merges_overlapping_sources_without_losing_the_stable_release() {
    let dir = PathBuf::from(".scratch").join(format!("vpm-merge-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (n, release) in ["1.0.0", "2.0.0"].iter().enumerate() {
        let value = json!({"name":release,"packages":{"test.package":{"versions":{(*release):{"displayName":"Test"},"3.0.0-beta.1":{}}}}});
        fs::write(dir.join(format!("{n}.json")), value.to_string()).unwrap();
    }
    let result = packages_in(&dir);
    for n in 0..2 {
        fs::remove_file(dir.join(format!("{n}.json"))).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    assert_eq!(
        result["test.package"]["byVersion"]["1.0.0"]["repo"],
        "1.0.0"
    );
    assert_eq!(result["test.package"]["repo"], "2.0.0");
    assert_eq!(result["test.package"]["version"], "2.0.0");
    assert_eq!(
        result["test.package"]["versions"],
        json!(["3.0.0-beta.1", "2.0.0", "1.0.0"])
    );
}
pub fn run_cli(op: &str, p: Option<&Path>, name: &str, ver: &str) -> Result<Value, String> {
    execute_cli(op, p, name, ver, true)
}
#[test]
#[ignore = "requires vrc-get and VCC repository indexes"]
fn live_batch_fixture() {
    let root = std::env::current_dir()
        .unwrap()
        .join(".scratch")
        .join(format!("test-{}", std::process::id()));
    assert!(!root.exists());
    let p = root.join("Demo");
    for m in ["Assets", "Packages", "ProjectSettings"] {
        fs::create_dir_all(p.join(m)).unwrap()
    }
    fs::write(
        p.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 2022.3.22f1\n",
    )
    .unwrap();
    fs::write(
        p.join("Packages/vpm-manifest.json"),
        r#"{"dependencies":{},"locked":{}}"#,
    )
    .unwrap();
    fs::write(p.join("Packages/manifest.json"), r#"{"dependencies":{}}"#).unwrap();
    let app = App::default();
    app.data.write().unwrap().info = json!({"when":42,"projects":[{"path":p}]});
    assert!(batch(&app, &p, "install~bad~1.0.0").is_err());
    let url =
        "/batch/0/0/install~dev.vrlabs.final-ik-stub~1.9.3,install~dev.vrlabs.av3manager~2.1.0";
    let run =
        |token| serde_json::from_slice::<Value>(route(&app, url, Some(token), &[]).body()).unwrap();
    assert!(run(41)["error"].is_string());
    fs::create_dir(p.join("Temp")).unwrap();
    fs::write(p.join("Temp/UnityLockfile"), "test").unwrap();
    assert!(run(42)["error"].as_str().unwrap().contains("UnityLockfile"));
    fs::remove_file(p.join("Temp/UnityLockfile")).unwrap();
    let request = url.rsplit('/').next().unwrap();
    let review = preview(&app, &p, request).unwrap();
    assert_eq!(review["conflicts"], json!([]), "{review}");
    assert!(review["changes"].as_array().unwrap().len() >= 2);
    assert!(!p.join("Packages/dev.vrlabs.av3manager").exists());
    let status = run(42);
    assert_eq!(status["matched"], 2, "{status}");
    assert!(run(42)["error"].is_string());
    assert_eq!(
        fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "zip"))
            .count(),
        1
    );
    let result = batch(&app, &p, "upgrade~dev.vrlabs.av3manager~2.1.2").unwrap();
    assert_eq!(result["matched"], 1, "{result}");
    fs::remove_dir_all(root).unwrap()
}
fn execute_cli(
    op: &str,
    p: Option<&Path>,
    name: &str,
    ver: &str,
    backup: bool,
) -> Result<Value, String> {
    let path = if cfg!(test) {
        PathBuf::from("outputs/vrc-get.exe")
    } else {
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("vrc-get.exe")
    };
    if !path.is_file() {
        return Err("Рядом с Shelf нет vrc-get.exe".into());
    }
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000).arg(op);
    if let Some(p) = p {
        if !p.join("Packages/vpm-manifest.json").is_file() {
            return Err("Проект без VPM".into());
        }
        if !matches!(
            op,
            "resolve" | "install" | "upgrade" | "downgrade" | "remove"
        ) {
            return Err("Нет такой операции".into());
        }
        if op == "remove" && name == "com.vrchat.core.vpm-resolver" {
            return Err("Пакет восстановления VPM защищён от удаления".into());
        }
        if op != "resolve" {
            let state = catalog::vpm_state(p);
            if state[name].is_object() && state[name]["source"] != "VPM" {
                return Err("Пакетом управляет Unity или он встроен в проект".into());
            }
            let all = packages();
            if !all[name].is_object()
                || !all[name]["versions"]
                    .as_array()
                    .is_some_and(|v| v.iter().any(|x| x == ver))
            {
                return Err("Обновите список пакетов".into());
            }
            cmd.arg(name);
            if op != "remove" {
                cmd.arg(ver);
                if ver.contains('-') {
                    cmd.arg("--prerelease");
                }
            }
        }
        if op != "resolve" {
            cmd.arg("--yes");
        }
        cmd.args(["--no-update", "--project"]).arg(p);
        if backup {
            actions::capture(p, "vpm")?;
        } else {
            actions::closed(p)?;
        }
    } else if op != "update" {
        return Err("Укажите проект".into());
    }
    let r = cmd.output().map_err(|e| e.to_string())?;
    if !r.status.success() {
        return Err(format!(
            "vrc-get: {}. Проверьте версии, совместимость Unity и доступность репозитория.",
            r.status
        ));
    }
    Ok(json!(true))
}
pub fn worker(task: &str) -> Result<Value, String> {
    let script = if task == "posters" {
        "posters.py"
    } else if task == "public" {
        "media.py"
    } else {
        "library.py"
    };
    let folder = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .unwrap()
        .join("../scripts");
    let r = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(folder.join(script))
        .arg("--incremental")
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !r.status.success() {
        return Err(format!(
            "{script}: ошибка чтения метаданных. Проверьте Python и Pillow"
        ));
    }
    Ok(json!(true))
}
pub fn trash(item: &Value) -> Result<Value, String> {
    let src = PathBuf::from(item[0].as_str().ok_or("Нет файла")?);
    if !item[3].is_null() || !matches!(item[1].as_str(), Some("Архив" | "Пакет")) || !src.is_file()
    {
        return Err("Защищённый файл проекта".into());
    }
    let safe = src.canonicalize().map_err(|e| e.to_string())?;
    if ![managed().join("Assets")]
        .iter()
        .filter_map(|x| Path::new(x).canonicalize().ok())
        .any(|x| safe.starts_with(x))
        || safe
            .ancestors()
            .any(|d| d.join("ProjectSettings/ProjectVersion.txt").exists())
        || PathBuf::from(format!("{}.meta", src.display())).exists()
    {
        return Err("Файл вне отдельной библиотеки".into());
    }
    let bucket = managed()
        .join("Trash")
        .join(format!("{}-{}", now(), std::process::id()));
    fs::create_dir_all(bucket.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::create_dir(&bucket).map_err(|e| e.to_string())?;
    fs::write(bucket.join("source.json"), json!(src).to_string()).map_err(|e| e.to_string())?;
    fs::rename(&src, bucket.join(src.file_name().unwrap())).map_err(|e| e.to_string())?;
    Ok(json!(true))
}
pub fn open(url: &str) -> Result<Value, String> {
    let host = url
        .strip_prefix("https://")
        .and_then(|u| u.split('/').next())
        .unwrap_or_default();
    if !matches!(
        host,
        "boosty.to"
            | "www.patreon.com"
            | "assetstore.unity.com"
            | "www.poiyomi.com"
            | "modularmember.wzyss.dev"
            | "vrchat.com"
            | "jinxxy.com"
            | "gumroad.com"
            | "github.com"
            | "booth.pm"
    ) && !host.ends_with(".gumroad.com")
        && !host.ends_with(".booth.pm")
    {
        return Err("Неизвестный адрес".into());
    }
    if url.contains(['"', '\\', '\n', '\r', ' ']) {
        return Err("Некорректный адрес".into());
    }
    Command::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .arg(url)
    .spawn()
    .map_err(|e| e.to_string())?;
    Ok(json!(true))
}

pub fn add_repo(hex: &str) -> Result<Value, String> {
    let error = "Нужен публичный HTTPS-адрес репозитория без ключей и параметров";
    if hex.len() > 2048
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(error.into());
    }
    let bytes: Result<Vec<_>, _> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect();
    let url = String::from_utf8(bytes.map_err(|_| error)?).map_err(|_| error)?;
    let rest = url.strip_prefix("https://").ok_or(error)?;
    let host = rest.split('/').next().unwrap_or_default();
    if !host.contains('.')
        || !host.bytes().any(|c| c.is_ascii_alphabetic())
        || !rest
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-/~".contains(&c))
    {
        return Err(error.into());
    }
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("vrc-get.exe");
    let res = Command::new(exe)
        .args(["repo", "add", &url])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !res.status.success() {
        return Err("Проверьте адрес и убедитесь, что репозиторий ещё не добавлен".into());
    }
    Ok(json!(true))
}

fn simulate(p: &Path, plan: &str) -> Result<Value, String> {
    let script = if cfg!(test) {
        PathBuf::from("scripts/vpm_plan.py")
    } else {
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("../scripts/vpm_plan.py")
    };
    let proc = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .arg(p)
        .arg(plan)
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    let result: Value =
        serde_json::from_slice(&proc.stdout).map_err(|_| "Не удалось рассчитать зависимости")?;
    if let Some(msg) = result["error"].as_str() {
        return Err(msg.into());
    }
    Ok(result)
}
pub fn preview(a: &App, p: &Path, plan: &str) -> Result<Value, String> {
    *a.package_review.lock().unwrap() = None;
    let result = simulate(p, plan)?;
    if result["conflicts"] == json!([])
        && result["changes"].as_array().is_some_and(|c| !c.is_empty())
    {
        *a.package_review.lock().unwrap() = Some((p.to_owned(), plan.into(), result.clone()));
    }
    Ok(result)
}
pub fn apply_review(a: &App, p: &Path, plan: &str) -> Result<Value, String> {
    actions::closed(p)?;
    let stale = "Состав проекта изменился. Рассчитай зависимости заново.";
    let (path, text, review) = a.package_review.lock().unwrap().take().ok_or(stale)?;
    if path != p || text != plan || simulate(p, "stamp")?["state"] != review["state"] {
        return Err(stale.into());
    }
    let mut result = if !plan.contains(',') {
        let fields = plan.split('~').collect::<Vec<_>>();
        let [op, name, ver] = fields.as_slice() else {
            return Err(stale.into());
        };
        run_cli(op, Some(p), name, ver)?;
        json!({"total":1,"matched":1,"issue":""})
    } else {
        batch(a, p, plan)?
    };
    let actual = catalog::vpm_state(p);
    let missed: Vec<_> = review["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| {
            let id = row["id"].as_str()?;
            (actual[id]["actual"] != row["new"]).then_some(id)
        })
        .collect();
    if !missed.is_empty() {
        result["issue"] = json!(format!(
            "{} Итог отличается от плана · {}. Бекап доступен в истории.",
            result["issue"].as_str().unwrap_or_default(),
            missed.join(", ")
        ));
        if result["total"] == 1 {
            result["matched"] = json!(0)
        }
    }
    Ok(result)
}
pub fn batch(a: &App, p: &Path, plan: &str) -> Result<Value, String> {
    a.cancel.store(false, Ordering::Relaxed);
    *a.batch.lock().unwrap() = "Проверяю список пакетов…".into();
    let mut tasks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let all = packages();
    let before = catalog::package_list(p);
    let state = catalog::vpm_state(p);
    if !p.join("Packages/vpm-manifest.json").is_file() {
        return Err("Нет VPM-манифеста".into());
    }
    for item in plan.split(',') {
        let fields = item.split('~').collect::<Vec<_>>();
        let [op, name, ver] = fields.as_slice() else {
            return Err("Некорректная очередь".into());
        };
        let (op, name, ver) = (*op, *name, *ver);
        let installed = before[name].as_str();
        if tasks.len() >= 100 {
            return Err("За один раз можно изменить до 100 пакетов".into());
        }
        if !seen.insert(name)
            || name.starts_with("com.unity.")
            || !all[name]["versions"]
                .as_array()
                .is_some_and(|v| v.iter().any(|s| s == ver))
            || !match op {
                "install" => installed.is_none(),
                "upgrade" => installed
                    .filter(|old| catalog::confirmed(&state, name, old))
                    .and_then(|s| Version::parse(s).ok())
                    .is_some_and(|v| Version::parse(ver).is_ok_and(|new| new > v)),
                _ => false,
            }
        {
            return Err(format!("Проверьте версию и обновите индекс: {name}"));
        }
        tasks.push((op, name, ver))
    }
    *a.batch.lock().unwrap() = "Создаю и проверяю бекап…".into();
    actions::capture(p, "vpm")?;
    let mut issue = String::new();
    for (completed, &(op, name, ver)) in tasks.iter().enumerate() {
        if a.cancel.load(Ordering::Relaxed) {
            issue = "Очередь остановлена".into();
            break;
        }
        *a.batch.lock().unwrap() = format!("{} из {} · {name} {ver}", completed + 1, tasks.len());
        let current = catalog::package_list(p);
        if !catalog::confirmed(&catalog::vpm_state(p), name, ver) {
            if current[name]
                .as_str()
                .and_then(|x| Version::parse(x).ok())
                .is_some_and(|v| Version::parse(ver).is_ok_and(|target| v > target))
            {
                issue = format!("{name} уже обновлён зависимостью до более новой версии");
                break;
            }
            if let Err(e) = execute_cli(op, Some(p), name, ver, false) {
                issue = format!("{name} · {e}");
                break;
            }
        }
        if !catalog::confirmed(&catalog::vpm_state(p), name, ver) {
            issue = format!("Версия {name} не совпадает с файлами пакета");
            break;
        }
    }
    let after = catalog::vpm_state(p);
    let matched = tasks
        .iter()
        .filter(|(_, name, ver)| catalog::confirmed(&after, name, ver))
        .count();
    if matched != tasks.len() && issue.is_empty() {
        issue = "Версии изменились при разрешении зависимостей".into()
    }
    Ok(json!({"matched":matched,"total":tasks.len(),"issue":issue}))
}
pub fn matches() -> Value {
    let mut map = serde_json::Map::new();
    for e in fs::read_dir(home().join("matches"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = e.path();
        if let Some(k) = path
            .file_stem()
            .and_then(|x| x.to_str())
            .filter(|x| x.len() == 64 && path.extension().is_some_and(|ext| ext == "json"))
        {
            map.insert(k.into(), read(&path));
        }
    }
    Value::Object(map)
}
pub fn asset_worker(path: &str, op: &str, arg: &str) -> Result<Vec<u8>, String> {
    let file = if op == "kit" {
        "kit.py"
    } else if op == "mesh" {
        "mesh.py"
    } else {
        "discover.py"
    };
    if arg.len() > 600 || !arg.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Слишком длинный запрос".into());
    }
    let script = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .unwrap()
        .join("../scripts")
        .join(file);
    let out = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .arg(path)
        .arg(arg)
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err(if op == "mesh" {
            "Не удалось прочитать модель. Проверьте формат FBX и модуль mesh-runtime."
        } else {
            "Не удалось выполнить поиск по названию."
        }
        .into());
    }
    Ok(out.stdout)
}

pub fn transfer(
    path: &str,
    pack: &str,
    mode: &str,
    token: &str,
    apply: bool,
) -> Result<Value, String> {
    if !matches!(
        mode,
        "add"
            | "remove"
            | "bundle"
            | "purge"
            | "extended"
            | "replace"
            | "history"
            | "undo"
            | "folder"
    ) || mode == "undo" && (pack.is_empty() || !pack.bytes().all(|c| c.is_ascii_digit()))
        || apply && (token.len() != 64 || !token.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("План недействителен".into());
    }
    let script = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .unwrap()
        .join("../scripts/transfer.py");
    let out = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .args([path, pack, mode, token])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&out.stdout).map_err(|_| "Не удалось прочитать пакет".into())
}

pub fn work(a: &App, i: usize, body: &[u8]) -> Result<Value, String> {
    use std::{io::Write, process::Stdio};
    if body.len() > 32000 {
        return Err("Слишком длинный запрос".into());
    }
    let path = if i == usize::MAX {
        String::new()
    } else {
        a.data.read().unwrap().info["projects"][i]["path"]
            .as_str()
            .ok_or("Проект недоступен")?
            .to_owned()
    };
    let script = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .unwrap()
        .join("../scripts/project_tools.py");
    let mut child = Command::new(crate::setup::python())
        .args(["-I", "-B", "-X", "utf8"])
        .arg(script)
        .arg(path)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body)
        .map_err(|e| e.to_string())?;
    let result = child.wait_with_output().map_err(|e| e.to_string())?;
    serde_json::from_slice(&result.stdout).map_err(|_| "Не удалось прочитать ответ".into())
}
