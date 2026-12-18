// SPDX-License-Identifier: MPL-2.0
//! Resolve local VCC folders and inherited custom templates before project creation.
use super::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use vrc_get_vpm::{
    UnityProject,
    io::DefaultProjectIo,
    version::{DependencyRange, UnityVersion, VersionRange},
};
#[path = "../../vrc-get-gui/src/templates/alcom_template.rs"]
mod format;
use format::{AlcomTemplate, parse_alcom_template, serialize_alcom_template};
const RESERVED_TEMPLATE_PREFIX: &str = "com.anatawa12.vrc-get";
const UNNAMED_TEMPLATE_PREFIX: &str = "com.anatawa12.vrc-get.user.";
const VCC_TEMPLATE_PREFIX: &str = "com.anatawa12.vrc-get.vcc.";
pub const BASES: [&str; 3] = [
    "com.anatawa12.vrc-get.vrchat.avatars",
    "com.anatawa12.vrc-get.vrchat.worlds",
    "com.anatawa12.vrc-get.blank",
];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn read_template(path: &Path) -> Result<AlcomTemplate> {
    if !path.symlink_metadata()?.is_file() || path.metadata()?.len() > 2_097_152 {
        return Err("Ожидается файл шаблона до 2 МБ".into());
    }
    let t = parse_alcom_template(&fs::read(path)?)?;
    if t.display_name.trim().is_empty() {
        return Err("Укажите название шаблона".into());
    }
    Ok(t)
}
fn entries(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    let mut paths = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    Ok(paths)
}
fn resolve<'a>(
    mut t: &'a AlcomTemplate,
    all: &'a BTreeMap<String, AlcomTemplate>,
    versions: &[String],
) -> Result<Value> {
    let mut seen = HashSet::new();
    let mut files = vec![];
    let mut deps = BTreeMap::<String, VersionRange>::new();
    let mut supported = versions.to_vec();
    let kind = loop {
        if !seen.insert(t.base.clone()) || seen.len() > 64 {
            return Err("Циклическая цепочка шаблонов".into());
        }
        if let Some(range) = &t.unity_version {
            supported
                .retain(|v| UnityVersion::parse(v).is_some_and(|x| range.matches(&x.as_semver())));
        }
        files.splice(0..0, t.unity_packages.clone());
        for (k, v) in &t.vpm_dependencies {
            if k.is_empty()
                || !k
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                || k == "."
                || k == ".."
            {
                return Err("Недопустимый ID пакета".into());
            }
            deps.entry(k.clone())
                .and_modify(|r| *r = r.intersect(v))
                .or_insert_with(|| v.clone());
        }
        if let Some(kind) = BASES.iter().position(|k| *k == t.base) {
            break kind;
        }
        t = all.get(&t.base).ok_or("Базовый шаблон не найден")?;
    };
    if kind != 2 {
        supported.retain(|v| {
            crate::backend::TEMPLATES
                .iter()
                .any(|(id, _, _)| id.ends_with(&format!("-{v}")))
        });
    }
    if supported.is_empty() {
        return Err("Нет подходящей версии Unity".into());
    }
    Ok(json!({"kind":kind,"versions":supported,"files":files,"deps":deps}))
}
pub(crate) fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Нет папки")?)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path)?;
    Ok(())
}
pub fn catalog(root: &Path, home: &Path, q: &Value) -> Result<Value> {
    let dir = root.join("vrc-get/templates");
    let stars = home.join("template-stars.json");
    let mut fav = read(&stars);
    let mut all = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut rows = vec![];
    for p in entries(&dir)? {
        if p.extension().and_then(|v| v.to_str()) != Some("alcomtemplate") {
            continue;
        }
        match read_template(&p) {
            Ok(t) => {
                let id = t.id.clone().unwrap_or_else(|| format!("@{}", p.display()));
                if all.contains_key(&id) {
                    rows.push(
                        json!({"name":t.display_name,"path":p,"error":"Повторяется ID шаблона"}),
                    );
                    continue;
                }
                sources.insert(id.clone(), p);
                all.insert(id, t);
            }
            Err(e) => rows.push(json!({"name":p.file_name().unwrap_or_default().to_string_lossy(),"path":p,"error":e.to_string()})),
        }
    }
    let op = s(q, "op");
    let id = s(q, "id");
    if op == "vpm_template_save" {
        let t = if let Some(source) = q["source"].as_str() {
            read_template(Path::new(source))?
        } else {
            parse_alcom_template(&serde_json::to_vec(&q["definition"])?)?
        };
        if t.display_name.trim().is_empty() {
            return Err("Укажите название".into());
        }
        if let Some(k) = &t.id
            && all.contains_key(k)
            && k != id
        {
            return Err("Шаблон с этим ID уже существует".into());
        }
        fs::create_dir_all(&dir)?;
        let data = serialize_alcom_template(t)?;
        if id.is_empty() {
            write_new(
                &dir.join(format!("{}.alcomtemplate", uuid::Uuid::new_v4())),
                &data,
            )?;
        } else {
            let path = sources.get(id).ok_or("Шаблон не найден")?;
            check(path, q)?;
            let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
            std::io::Write::write_all(&mut tmp, &data)?;
            tmp.as_file().sync_all()?;
            tmp.persist(path)?;
        }
    } else if matches!(op, "vpm_template_remove" | "vpm_template_export") {
        let p = sources.get(id).ok_or("Шаблон не найден")?;
        check(p, q)?;
        if op == "vpm_template_export" {
            write_new(Path::new(s(q, "dest")), &fs::read(p)?)?;
        } else {
            if all.values().any(|t| t.base == id) {
                return Err("Другие шаблоны зависят от этого".into());
            }
            fs::remove_file(p)?;
        }
    } else if op == "vpm_template_star" {
        fs::create_dir_all(home)?;
        if !fav.is_object() {
            fav = json!({})
        }
        fav[id] = json!(q["favorite"] == true);
        let tmp = tempfile::NamedTempFile::new_in(home)?;
        serde_json::to_writer(tmp.as_file(), &fav)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&stars)?;
    }
    if matches!(op, "vpm_template_save" | "vpm_template_remove") {
        return catalog(
            root,
            home,
            &json!({"op":"vpm_templates","versions":q["versions"]}),
        );
    }
    let mut versions = vec![
        "2022.3.22f1".to_owned(),
        "6000.0.67f1".into(),
        "2022.3.6f1".into(),
        "2019.4.31f1".into(),
    ];
    for v in arr(q, "versions").iter().filter_map(Value::as_str) {
        if !versions.iter().any(|x| x == v) && UnityVersion::parse(v).is_some() {
            versions.push(v.into())
        }
    }
    for (id, t) in &all {
        let p = &sources[id];
        let mut row =
            resolve(t, &all, &versions).unwrap_or_else(|e| json!({"error":e.to_string()}));
        row["path"] = json!(p);
        row["name"] = json!(t.display_name);
        row["id"] = json!(id);
        row["definition"] = serde_json::from_slice(&serialize_alcom_template(t.clone())?)?;
        row["hash"] = json!(digest(p)?);
        rows.push(row);
    }
    for p in entries(&root.join("Templates"))? {
        if !p.symlink_metadata()?.is_dir()
            || !p.join("package.json").is_file()
            || !p.join("Assets").is_dir()
        {
            continue;
        }
        let Ok(txt) = fs::read_to_string(p.join("ProjectSettings/ProjectVersion.txt")) else {
            continue;
        };
        let Some(ver) = txt
            .lines()
            .find_map(|l| l.strip_prefix("m_EditorVersion:"))
            .map(str::trim)
        else {
            continue;
        };
        if UnityVersion::parse(ver).is_none() {
            continue;
        }
        let name = p.file_name().unwrap().to_string_lossy();
        rows.push(json!({"id":format!("{VCC_TEMPLATE_PREFIX}{name}"),"name":name,"folder":p,"path":p,"versions":[ver]}));
    }
    for row in &mut rows {
        let star = fav[s(row, "id")] == true;
        row["favorite"] = json!(star);
    }
    rows.sort_by_key(|r| (r["favorite"] != true, s(r, "name").to_lowercase()));
    Ok(json!(rows))
}
fn digest(p: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    Ok(hex::encode(Sha256::digest(fs::read(p)?)))
}
fn check(p: &Path, q: &Value) -> Result<()> {
    if digest(p)? != q["hash"] {
        return Err("Шаблон изменился. Обновите список".into());
    }
    Ok(())
}
pub fn apply(target: &Path, template: &Value) -> Result<()> {
    if template.is_null() {
        return Ok(());
    }
    if !arr(template, "files").is_empty() {
        let tmp = tempfile::tempdir()?;
        for file in arr(template, "files") {
            let path = Path::new(file.as_str().ok_or("Некорректный путь")?);
            if !path.is_absolute()
                || path.to_string_lossy().starts_with(r"\")
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("unitypackage"))
            {
                return Err("Выберите локальный файл UnityPackage".into());
            }
            commands::local(tmp.path(), &json!({"op":"pick","paths":[file]}))?;
            let mut q = json!({"op":"add","project":target,"path":file,"member":""});
            let plan = commands::local(tmp.path(), &q)?;
            if plan["blocked"] == true
                || arr(&plan, "rows").iter().any(|r| r["status"] == "changed")
            {
                return Err("Конфликт файлов шаблона".into());
            }
            if arr(&plan, "rows").iter().any(|r| r["status"] == "add") {
                q["token"] = plan["token"].clone();
                commands::local(tmp.path(), &q)?;
            }
        }
    }
    if let Some(deps) = template["deps"].as_object().filter(|d| !d.is_empty()) {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        rt.block_on(async {
            let mut project = UnityProject::load(DefaultProjectIo::new(target.into())).await?;
            for (name, version) in deps {
                project.add_dependency_raw(
                    name,
                    DependencyRange::from_version_range(serde_json::from_value(version.clone())?),
                );
            }
            project.save().await?;
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
    }
    Ok(())
}
