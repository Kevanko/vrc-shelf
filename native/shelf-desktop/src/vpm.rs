// SPDX-License-Identifier: MPL-2.0
use super::*;
use std::collections::BTreeMap;
use vrc_get_vpm::{
    PackageCollection as _, UnityProject,
    environment::{
        AddUserPackageResult, PackageCollection, PackageInstaller, ProjectManagement, Settings,
        add_remote_repo,
    },
    io::{DefaultEnvironmentIo, DefaultProjectIo},
    unity_project::{AddPackageOperation, pending_project_changes::PackageChange},
};
type Output = Result<Value, Box<dyn std::error::Error>>;
fn source_label(pkg: vrc_get_vpm::PackageInfo<'_>) -> &str {
    match pkg.repo() {
        Some(r) => r
            .name()
            .filter(|n| !n.is_empty())
            .or_else(|| r.url()?.host_str())
            .unwrap_or("Репозиторий"),
        None => "Локальный",
    }
}
fn repo_key(pkg: vrc_get_vpm::PackageInfo<'_>) -> String {
    use sha2::{Digest, Sha256};
    let Some(repo) = pkg.repo() else {
        return "local".into();
    };
    let raw = repo
        .id()
        .or_else(|| repo.url().map(|u| u.as_str()))
        .unwrap_or_else(|| source_label(pkg));
    Sha256::digest(raw.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn source_key(pkg: vrc_get_vpm::PackageInfo<'_>) -> String {
    use sha2::{Digest, Sha256};
    let repo = pkg.repo();
    let mut hash = Sha256::new();
    for field in [
        repo.and_then(|r| r.id()),
        repo.and_then(|r| r.url()).map(|u| u.as_str()),
        pkg.package_json().url().map(|u| u.as_str()),
        pkg.package_json().zip_sha_256(),
    ] {
        hash.update(field.unwrap_or_default().as_bytes());
        hash.update([0]);
    }
    if let Some(path) = pkg.local_package_path() {
        hash.update(path.as_os_str().as_encoded_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
pub async fn execute(q: &Value, home: &Path) -> Output {
    execute_with(q, home, DefaultEnvironmentIo::new_default()).await
}
async fn execute_with(q: &Value, home: &Path, io: DefaultEnvironmentIo) -> Output {
    std::fs::create_dir_all(io.resolve(Path::new("vrc-get")))?;
    let op = s(q, "op");
    if op.starts_with("vpm_template") {
        return templates::catalog(&io.resolve(Path::new("")), home, q);
    }
    let path = s(q, "project");
    let p = Path::new(path);
    if op == "vpm_discover" {
        let candidates = vrc_get_vpm::unity_hub::load_unity_by_loading_unity_hub_files().await?;
        let mut rows = vec![];
        for c in candidates {
            let exe = vrc_get_vpm::unity_hub::get_executable_path(&c.path);
            if exe.is_absolute() && exe.is_file() {
                rows.push(json!({"path":exe,"version":c.version.to_string()}))
            }
        }
        return Ok(json!(rows));
    }
    let override_path = home.join("unity-launch.json");
    if op == "vpm_launch_defaults" {
        let config = parse_launch(s(q, "args"), s(q, "env"))?;
        std::fs::create_dir_all(home)?;
        let mut tmp = tempfile::NamedTempFile::new_in(home)?;
        serde_json::to_writer_pretty(&mut tmp, &config)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&override_path)?;
        return Ok(config);
    }
    let mut settings = Settings::load(&io).await?;
    if matches!(op, "vpm_editor_add" | "vpm_editor_remove") {
        let mut db = vrc_get_vpm::environment::VccDatabaseConnection::connect(&io).await?;
        let exe = s(q, "path");
        if op == "vpm_editor_add" {
            if !Path::new(exe).is_file() || !is_editor(exe) {
                return Err("Выберите исполняемый файл редактора Unity".into());
            }
            let v = vrc_get_vpm::version::UnityVersion::parse(s(q, "version"))
                .ok_or("Неверная версия Unity")?;
            db.add_unity_installation(exe, v)?;
        } else if let Some(item) = db
            .get_unity_installations()
            .iter()
            .find(|x| x.path() == Some(exe))
        {
            db.remove_unity_installation(item)
        }
        db.save(&io).await?;
        return Ok(json!(true));
    }
    if op == "vpm_editors" {
        let db = vrc_get_vpm::environment::VccDatabaseConnection::connect(&io).await?;
        return Ok(json!(
            db.get_unity_installations()
                .iter()
                .map(|u| json!({"path":u.path(),"version":u.version().map(|v|v.to_string())}))
                .collect::<Vec<_>>()
        ));
    }
    if op == "vpm_projects" {
        let db = ProjectManagement::start_no_migration(&io).await?;
        let projects:Vec<_>=db.get_projects().iter().map(|r|json!({
 "name":r.display_name().unwrap_or(r.name()),"path":r.path(),"kind":format!("{:?}",r.project_type()),
 "version":r.unity_version().map(|v|v.to_string()),"favorite":r.favorite(),"created":r.crated_at().as_unix_milliseconds(),"date":r.last_modified().as_unix_milliseconds(),
 "editor":r.unity_path(),"revision":r.unity_revision(),"args":r.custom_unity_args(),"registered":true
 })).collect();
        return Ok(json!({"appearance":({
                let gui=read(io.resolve(Path::new("vrc-get/gui-config.json")));
                json!({"logsLevel":gui["logsLevel"],"theme":gui["theme"],"guiCompact":gui["guiCompact"],"guiAnimation":gui["guiAnimation"]})
            }),"launch":if override_path.exists(){read(&override_path)}else{
                let legacy=read(io.resolve(Path::new("vrc-get/gui-config.json")));
                json!({"args":legacy["defaultUnityArguments"],"env":legacy["unityEnvironmentVariables"]})
            },"projects":projects,"configDir":io.resolve(Path::new("")),"hub":settings.unity_hub_path(),"backup":settings.project_backup_path(),"default":settings.default_project_path(),"beta":settings.show_prerelease_packages()}));
    }
    if matches!(
        op,
        "vpm_add"
            | "vpm_forget"
            | "vpm_star"
            | "vpm_project_settings"
            | "vpm_name"
            | "vpm_editor"
            | "vpm_args"
            | "vpm_opened"
    ) {
        let mut db = ProjectManagement::start(&io).await?;
        match op {
            "vpm_add" => {
                let mut items = vec![];
                for name in q["paths"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let dir = Path::new(name);
                    if !dir.is_absolute()
                        || !dir.join("Assets").is_dir()
                        || !dir.join("ProjectSettings/ProjectVersion.txt").is_file()
                    {
                        return Err("Папка не содержит проект Unity".into());
                    }
                    if db.find_project(name)?.is_none() {
                        items.push(UnityProject::load(DefaultProjectIo::new(dir.into())).await?)
                    }
                }
                if !items.is_empty() {
                    db.add_projects(&items).await?;
                }
            }
            "vpm_forget" => {
                if let Some(item) = db.find_project(path)? {
                    db.remove_projects(&[item]).await?
                }
            }
            "vpm_star" => {
                db.set_favorite(path, q["favorite"] == true).await?;
            }
            "vpm_project_settings" => {
                let editor = s(q, "editor");
                if !editor.is_empty()
                    && (!Path::new(editor).is_file()
                        || !crate::ui::leaf(editor).eq_ignore_ascii_case(if cfg!(windows) {
                            "Unity.exe"
                        } else {
                            "Unity"
                        }))
                {
                    return Err("Проверьте путь к редактору Unity".into());
                }
                if db.find_project(path)?.is_none() {
                    return Err("Проект больше не зарегистрирован в VCC".into());
                }
                if let Some(name) = q["name"].as_str() {
                    db.set_display_name(path, (!name.trim().is_empty()).then_some(name.trim()))
                        .await?;
                }
                if q.get("editor").is_some() {
                    db.set_unity_path(path, (!editor.is_empty()).then_some(editor))
                        .await?;
                }
                if let Some(args) = q["args"].as_str() {
                    let args = args
                        .lines()
                        .filter(|x| !x.is_empty())
                        .map(str::to_owned)
                        .collect::<Vec<_>>();
                    db.set_custom_unity_args(path, (!args.is_empty()).then_some(&args))
                        .await?;
                }
            }
            "vpm_name" => {
                db.set_display_name(path, q["name"].as_str().filter(|x| !x.trim().is_empty()))
                    .await?;
            }
            "vpm_editor" => {
                db.set_unity_path(path, q["editor"].as_str()).await?;
            }
            "vpm_opened" => {
                db.update_project_last_modified(path).await?;
            }
            _ => {
                let args: Vec<String> = s(q, "args")
                    .lines()
                    .filter(|x| !x.is_empty())
                    .map(str::to_owned)
                    .collect();
                db.set_custom_unity_args(path, (!args.is_empty()).then_some(&args))
                    .await?;
            }
        }
        return Ok(json!(true));
    }
    if op == "vpm_sources" {
        let repos:Vec<_>=settings.get_user_repos().iter().enumerate().map(|(i,r)|json!({"index":i,"name":r.name().or(r.id()).unwrap_or("VPM"),"url":r.url().map(|u|u.as_str()),"path":r.local_path()})).collect();
        return Ok(
            json!({"repos":repos,"official":!settings.ignore_official_repository(),"curated":!settings.ignore_curated_repository(),"local":settings.user_package_folders()}),
        );
    }
    if op == "vpm_export_repos" {
        templates::write_new(
            Path::new(s(q, "dest")),
            settings.export_repositories().as_bytes(),
        )?;
        return Ok(json!(true));
    }
    if matches!(op, "vpm_preview_repos" | "vpm_import_repos") {
        use sha2::{Digest, Sha256};
        use std::io::Read;
        let mut text = s(q, "link").to_owned();
        if text.starts_with("alcom:") {
            text = crate::links::parse(&text)
                .and_then(|v| v["link"].as_str().map(str::to_owned))
                .ok_or("Некорректная ссылка")?;
        }
        if text.is_empty() {
            let file = std::fs::File::open(s(q, "path"))?;
            file.take(1048577).read_to_string(&mut text)?;
        }
        if text.len() > 1048576 {
            return Err("Список больше 1 МБ".into());
        }
        let parsed = vrc_get_vpm::repositories_file::RepositoriesFile::parse(
            text.trim_start_matches('\u{feff}'),
        );
        let mut seen: std::collections::HashSet<_> = settings
            .get_user_repos()
            .iter()
            .filter_map(|r| r.url().cloned())
            .collect();
        let mut rows = vec![];
        let mut repos = vec![];
        let mut skipped = parsed.unparseable_lines().len();
        for r in parsed.parsed().repositories() {
            let u = r.url();
            if u.scheme() != "https"
                || !u.username().is_empty()
                || u.password().is_some()
                || u.fragment().is_some()
                || !seen.insert(u.clone())
            {
                skipped += 1;
                continue;
            }
            rows.push(json!({"url":u.origin().ascii_serialization(),"headers":r.headers().len()}));
            repos.push(r);
        }
        let hash = Sha256::digest(format!("{text}\0{rows:?}"))
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if op == "vpm_preview_repos" {
            return Ok(json!({"rows":rows,"skipped":skipped,"hash":hash}));
        }
        if q["confirm"] != hash || repos.is_empty() {
            return Err("Проверьте список ещё раз".into());
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(15))
            .build()?;
        for r in repos {
            add_remote_repo(
                &mut settings,
                r.url().clone(),
                None,
                r.headers().clone(),
                &io,
                &client,
            )
            .await
            .map_err(|_| {
                format!(
                    "Не удалось подключить {}",
                    r.url().origin().ascii_serialization()
                )
            })?;
        }
        settings.save(&io).await?;
        return Ok(json!(true));
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!("VRC-Shelf/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(90))
        .build()?;
    if matches!(
        op,
        "vpm_builtin"
            | "vpm_repo"
            | "vpm_local"
            | "vpm_reorder"
            | "vpm_remove_source"
            | "vpm_config"
    ) {
        let file = Path::new(s(q, "path"));
        match op {
            "vpm_builtin" => {
                if let Some(enabled) = q["official"].as_bool() {
                    settings.set_ignore_official_repository(!enabled)
                }
                if let Some(enabled) = q["curated"].as_bool() {
                    settings.set_ignore_curated_repository(!enabled)
                }
            }
            "vpm_reorder" => {
                let i = q["index"].as_u64().ok_or("Нет источника")? as usize;
                let j = q["target"].as_u64().ok_or("Нет позиции")? as usize;
                let list = settings.get_user_repos();
                if i.abs_diff(j) != 1
                    || list.get(i).is_none_or(|r| r.local_path() != file)
                    || list
                        .get(j)
                        .is_none_or(|r| r.local_path() != Path::new(s(q, "other")))
                {
                    return Err("Список источников изменился".into());
                }
                let mut order: Vec<_> = (0..list.len()).collect();
                order.swap(i, j);
                settings.reorder_user_repos_by_indices(&order);
            }
            "vpm_config" => {
                if let Some(v) = q["beta"].as_bool() {
                    settings.set_show_prerelease_packages(v)
                }
                if let Some(v) = q["hub"].as_str() {
                    if !Path::new(v).is_file() {
                        return Err("Unity Hub не найден".into());
                    }
                    settings.set_unity_hub_path(v)
                }
                if let Some(v) = q["backup"].as_str() {
                    settings.set_project_backup_path(v)
                }
                if let Some(v) = q["default"].as_str() {
                    settings.set_default_project_path(v)
                }
            }
            "vpm_repo" => {
                let url = url::Url::parse(s(q, "url").trim())?;
                if url.scheme() != "https" {
                    return Err("Используйте HTTPS".into());
                }
                add_remote_repo(&mut settings, url, None, Default::default(), &io, &client).await?;
            }
            "vpm_local" => {
                if !matches!(
                    settings.add_user_package(file, &io).await,
                    AddUserPackageResult::Success
                ) {
                    return Err("Папка уже подключена или нет package.json".into());
                }
            }
            _ => {
                if let Some(i) = q["index"].as_u64() {
                    if !settings
                        .get_user_repos()
                        .get(i as usize)
                        .is_some_and(|r| r.local_path() == file)
                    {
                        return Err("Список источников изменился".into());
                    }
                    settings.remove_repo_at_index(i as usize);
                } else {
                    settings.remove_user_package(file)
                }
            }
        }
        settings.save(&io).await?;
        return Ok(json!(true));
    }
    if !p.is_absolute()
        || !p.join("Assets").is_dir()
        || !p.join("ProjectSettings/ProjectVersion.txt").is_file()
    {
        return Err("Проект недоступен".into());
    }
    let mut project = UnityProject::load(DefaultProjectIo::new(p.into())).await?;
    let collection =
        PackageCollection::load(&settings, &io, (q["refresh"] == true).then_some(&client)).await?;
    if op == "vpm_change_unity" {
        use vrc_get_vpm::{
            ProjectType,
            environment::{RealProjectInformation, ValidRealProjectInformation},
        };
        let exe = s(q, "editor");
        let target = validate_transition(q, project.unity_version())?;
        if !is_editor(exe) || !Path::new(exe).is_absolute() || !Path::new(exe).is_file() {
            return Err("Редактор недоступен. Проверьте установки Unity".into());
        }
        {
            let db = vrc_get_vpm::environment::VccDatabaseConnection::connect(&io).await?;
            if !db
                .get_unity_installations()
                .iter()
                .any(|e| e.path() == Some(exe) && e.version() == Some(target))
            {
                return Err("Установка Unity изменилась. Выберите редактор заново".into());
            }
        }
        let source = project.unity_version();
        let migrate = matches!(
            project.detect_project_type().await,
            ProjectType::Avatars | ProjectType::Worlds | ProjectType::VpmStarter
        );
        let migration = if migrate {
            unity_migration(source, target)?
        } else {
            None
        };
        ensure_idle(p)?;
        let dest = if q["mode"] == "copy" {
            let copy = backend::create(
                &json!({"op":"copy","project":path,"base":p.parent().ok_or("Нет папки")?,"name":q["name"]}),
            )?;
            s(&copy, "path").to_owned()
        } else {
            commands::local(home, &json!({"op":"backup","project":path}))?;
            path.to_owned()
        };
        let dir = Path::new(&dest);
        ensure_idle(p)?;
        ensure_idle(dir)?;
        let mut work = UnityProject::load(DefaultProjectIo::new(dir.into())).await?;
        validate_transition(q, work.unity_version())?;
        let logs = home.join("logs");
        std::fs::create_dir_all(&logs)?;
        let log = logs.join(format!(
            "unity-{}.log",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        ));
        if let Some(step) = migration {
            let installer = PackageInstaller::new(&io, Some(&client));
            work.migrate_unity(step, &collection, &installer).await?;
        }
        ensure_idle(dir)?;
        let status = migration_command(exe, dir, &log).status()?;
        if !status.success()
            || UnityProject::load(DefaultProjectIo::new(dir.into()))
                .await?
                .unity_version()
                != target
        {
            return Err(format!(
                "Unity не подтвердила переход. Проект {dest}. Журнал {}",
                log.display()
            )
            .into());
        }
        let mut db = ProjectManagement::start(&io).await?;
        if db.find_project(&dest)?.is_none() {
            db.add_projects(&[UnityProject::load(DefaultProjectIo::new(dir.into())).await?])
                .await?;
        } else if let Some(info) =
            ValidRealProjectInformation::load_from_fs(&io, dest.clone()).await?
        {
            db.sync_with_real_projects_information(RealProjectInformation::Valid(info))
                .await?;
        }
        db.set_unity_path(&dest, Some(exe)).await?;
        return Ok(json!({"path":dest,"version":target.to_string(),"log":log}));
    }
    if op == "vpm_packages" {
        let gui = read(io.resolve(Path::new("vrc-get/gui-config.json")));

        let mut list = BTreeMap::new();
        for pkg in collection.get_all_packages() {
            if pkg.is_yanked() || pkg.name().starts_with("com.unity.") {
                continue;
            }
            let item=list.entry(pkg.name().to_owned()).or_insert_with(||json!({"name":pkg.name(),"title":pkg.display_name().unwrap_or(pkg.name()),"versions":[]}));
            let hidden = match pkg.repo() {
                Some(repo) => repo.id().is_some_and(|id| {
                    gui["guiHiddenRepositories"]
                        .as_array()
                        .is_some_and(|ids| ids.iter().any(|v| v == id))
                }),
                None => gui["hideLocalUserPackages"] == true,
            };
            item["versions"].as_array_mut().unwrap().push(json!({"version":pkg.version().to_string(),"beta":pkg.version().is_pre(),"compatible":vrc_get_vpm::VersionSelector::latest_for(Some(project.unity_version()),true).satisfies(pkg.package_json()),"changes":pkg.package_json().changelog_url().map(|u|u.as_str()),"repo":source_label(pkg),"repoId":repo_key(pkg),"hidden":hidden,"source":source_key(pkg),"aliases":pkg.aliases(),"deps":pkg.vpm_dependencies().keys().collect::<Vec<_>>()}));
        }
        for pkg in project.all_installed_packages() {
            if pkg.name().starts_with("com.unity.") {
                continue;
            }
            let item=list.entry(pkg.name().to_owned()).or_insert_with(||json!({"name":pkg.name(),"title":pkg.display_name().unwrap_or(pkg.name()),"versions":[]}));
            item["aliases"] = json!(pkg.aliases());
            item["installed"] = json!(pkg.version().to_string());
            item["locked"] = json!(project.is_locked(pkg.name()));
        }
        for row in list.values_mut() {
            let v = row["versions"].as_array_mut().unwrap();
            v.sort_by_cached_key(|v| {
                std::cmp::Reverse(semver::Version::parse(s(v, "version")).ok())
            });
            v.dedup_by(|a, b| a["version"] == b["version"] && a["source"] == b["source"])
        }
        return Ok(json!(list.into_values().collect::<Vec<_>>()));
    }
    if op != "vpm_plan" {
        return Err("Неизвестная команда VPM".into());
    }
    let migrate = q["mode"] == "migrate";
    if !migrate
        && matches!(
            project.detect_project_type().await,
            vrc_get_vpm::ProjectType::LegacyAvatars
                | vrc_get_vpm::ProjectType::LegacyWorlds
                | vrc_get_vpm::ProjectType::LegacySdk2
                | vrc_get_vpm::ProjectType::UpmAvatars
                | vrc_get_vpm::ProjectType::UpmWorlds
                | vrc_get_vpm::ProjectType::UpmStarter
        )
    {
        return Err("Сначала переведите проект на VPM".into());
    }
    let changes = match s(q, "mode") {
        "migrate" => {
            project
                .plan_vpm_migration(&collection, q["beta"] == true)
                .await?
        }
        "remove" | "reinstall" => {
            let names = if let Some(names) = q["names"].as_array() {
                names.iter().filter_map(Value::as_str).collect::<Vec<_>>()
            } else {
                vec![s(q, "name")]
            };
            if names.is_empty()
                || names
                    .iter()
                    .any(|id| id.is_empty() || !project.is_locked(id))
            {
                return Err("Пакет уже удалён или не управляется VPM".into());
            }
            if q["mode"] == "remove" {
                project.remove_request(&names).await?
            } else {
                project.reinstall_request(&collection, &names).await?
            }
        }
        "resolve" => project.resolve_request(&collection).await?,
        "install" => {
            let mut requested = vec![];
            for (name, version) in q["packages"].as_object().ok_or("Не выбраны пакеты")?
            {
                requested.push(
                    collection
                        .find_packages(name)
                        .find(|pkg| {
                            !pkg.is_yanked()
                                && *version == pkg.version().to_string()
                                && q["sources"][name]
                                    .as_str()
                                    .is_none_or(|key| key == source_key(*pkg))
                                && vrc_get_vpm::VersionSelector::latest_for(
                                    Some(project.unity_version()),
                                    q["beta"] == true,
                                )
                                .satisfies(pkg.package_json())
                        })
                        .ok_or("Версия или источник изменились. Обновите список пакетов")?,
                )
            }
            project
                .add_package_request(
                    &collection,
                    &requested,
                    AddPackageOperation::AutoDetected,
                    q["beta"] == true,
                )
                .await?
        }
        _ => return Err("Неизвестная операция VPM".into()),
    };
    let mut plan = change_summary(&changes, s(q, "mode"));
    for row in plan["rows"].as_array_mut().unwrap() {
        if let Some(pkg) = project.get_installed_package(s(row, "id")) {
            row["previous"] = json!(pkg.version().to_string());
            if row["title"].is_null() {
                row["title"] = json!(pkg.display_name());
            }
        }
    }
    if let Some(sources) = q["sources"].as_object() {
        for (id, key) in sources {
            if let Some(actual) = plan["sources"].get(id)
                && actual != key
            {
                return Err(
                    format!("Для {id} выбран другой источник. Проверьте зависимости").into(),
                );
            }
        }
    }
    if migrate {
        plan["project"] = json!(path);
        plan["copy"] = q["copy"].clone();
        if let Some(name) = q["copy"].as_str() {
            if name.is_empty()
                || name == "."
                || name == ".."
                || name.ends_with(['.', ' '])
                || name
                    .chars()
                    .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
            {
                return Err("Недопустимое имя копии".into());
            }
            let dest = p.parent().ok_or("Нет родительской папки")?.join(name);
            if dest.try_exists()? {
                return Err("Папка копии уже существует".into());
            }
            plan["dest"] = json!(dest);
        }
    }
    if !q["confirm"].is_null() {
        if q["confirm"] != plan || plan["blocked"] == true {
            return Err("Состав изменился. Повторите проверку".into());
        }
        let closed = || !p.join("Temp/UnityLockfile").exists();
        if !closed() {
            return Err("Для изменения пакетов закройте проект".into());
        }
        let installer = PackageInstaller::new(&io, Some(&client));
        if let Some(dest) = plan["dest"].as_str() {
            let tmp = tempfile::Builder::new()
                .prefix(".shelf-migration-")
                .tempdir_in(p.parent().ok_or("Нет папки")?)?;
            let copy = backend::create(
                &json!({"op":"copy","project":path,"base":tmp.path(),"name":"Project"}),
            )?;
            let target = Path::new(s(&copy, "path"));
            let mut clone = UnityProject::load(DefaultProjectIo::new(target.into())).await?;
            let cloned = clone
                .plan_vpm_migration(&collection, q["beta"] == true)
                .await?;
            if !closed()
                || change_summary(&cloned, "migrate") != change_summary(&changes, "migrate")
            {
                return Err("Копия отличается от плана. Повторите проверку".into());
            }
            clone.apply_vpm_migration(&installer, cloned).await?;
            if Path::new(dest).try_exists()? {
                return Err("Папка уже существует".into());
            }
            std::fs::rename(target, dest)?;
            return Ok(plan);
        }
        commands::local(home, &json!({"op":"backup","project":path}))?;
        if !closed() {
            return Err("Проект открыт во время бекапа".into());
        }
        if migrate {
            let mut verified = UnityProject::load(DefaultProjectIo::new(p.into())).await?;
            let next = verified
                .plan_vpm_migration(&collection, q["beta"] == true)
                .await?;
            if !closed() || change_summary(&next, "migrate") != change_summary(&changes, "migrate")
            {
                return Err("Состав изменился. Повторите проверку".into());
            }
            verified.apply_vpm_migration(&installer, next).await?;
            use vrc_get_vpm::environment::{RealProjectInformation, ValidRealProjectInformation};
            let mut db = ProjectManagement::start(&io).await?;
            if db.find_project(path)?.is_some()
                && let Some(info) =
                    ValidRealProjectInformation::load_from_fs(&io, path.to_owned()).await?
            {
                db.sync_with_real_projects_information(RealProjectInformation::Valid(info))
                    .await?;
            }
        } else {
            project.apply_pending_changes(&installer, changes).await?;
        }
    }
    Ok(plan)
}
fn change_summary(
    changes: &vrc_get_vpm::unity_project::PendingProjectChanges<'_>,
    mode: &str,
) -> Value {
    let mut sources = BTreeMap::new();
    let mut lines = vec![];
    let mut rows = BTreeMap::new();
    let mut problems = vec![];
    let mut legacy = vec![];
    for (id, change) in changes.package_changes() {
        let mut row = json!({"id":id});
        match change {
            PackageChange::Remove(_) => {
                row["remove"] = json!(true);
                lines.push(format!("Удалить · {id}"))
            }
            PackageChange::Install(c) => {
                if let Some(info) = c.install_package() {
                    row["title"] = json!(info.display_name());
                    row["version"] = json!(info.version().to_string());
                    row["repo"] = json!(source_label(info));
                    row["url"] = json!(info.package_json().changelog_url().map(|u| u.as_str()));
                    row["deps"] = json!(
                        info.vpm_dependencies()
                            .iter()
                            .map(|(k, v)| (k.to_string(), v.to_string()))
                            .collect::<BTreeMap<_, _>>()
                    );
                    sources.insert(id.to_string(), source_key(info));
                    lines.push(format!(
                        "{} · {id} · {} · {}",
                        if mode == "reinstall" {
                            "Переустановить"
                        } else {
                            "Установить"
                        },
                        info.version(),
                        source_label(info)
                    ))
                }
                if let Some(v) = c.to_dependencies() {
                    row["require"] = json!(v.to_string());
                    lines.push(format!("Зависимость · {id} · {v}"))
                }
            }
        }
        if row.as_object().unwrap().len() > 1 {
            rows.insert(id.to_string(), row);
        }
    }
    for (file, _) in changes
        .remove_legacy_files()
        .iter()
        .chain(changes.remove_legacy_folders())
    {
        legacy.push(file.display().to_string());
        lines.push(format!("Убрать устаревший файл · {}", file.display()))
    }
    for (id, c) in changes.conflicts() {
        let mut reasons = vec![];
        if c.conflicts_with_unity() {
            reasons.push("версия Unity проекта не поддерживается".to_string());
        }
        for (text, items) in [
            ("несовместимые требования", c.conflicting_packages()),
            ("уже есть локальные папки", c.unlocked_names()),
        ] {
            let mut names = items.iter().map(|v| v.to_string()).collect::<Vec<_>>();
            names.sort();
            if !names.is_empty() {
                reasons.push(format!("{text} · {}", names.join(", ")));
            }
        }
        if reasons.is_empty() {
            reasons.push("конфликт зависимостей".into());
        }
        problems.push(format!("{id} — {}", reasons.join(" · ")))
    }
    for (id, v) in changes.skipped_missing() {
        problems.push(format!("Не найден пакет {id} · {v}"))
    }
    problems.sort();
    legacy.sort();
    lines.extend(problems.iter().cloned());
    lines.sort();
    let plan = json!({"rows":rows.into_values().collect::<Vec<_>>(),"problems":problems,"legacy":legacy,"lines":lines,"sources":sources,"blocked":!changes.conflicts().is_empty()||!changes.skipped_missing().is_empty()||lines.is_empty()});
    plan
}

#[test]
fn empty_vcc_database() {
    let temp = tempfile::tempdir().unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for op in ["vpm_projects", "vpm_editors", "vpm_sources"] {
        let io = DefaultEnvironmentIo::new(temp.path().into());
        let r = rt
            .block_on(execute_with(&json!({"op":op}), temp.path(), io))
            .unwrap();
        if op == "vpm_projects" {
            assert_eq!(r["projects"], json!([]));
        }
    }
}

#[test]
fn offline_vpm_cycle() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("profile");
    let root = temp.path().join("Test");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let run = |q: Value| {
        rt.block_on(execute_with(
            &q,
            &home,
            DefaultEnvironmentIo::new(temp.path().join("vcc").into_boxed_path()),
        ))
        .unwrap()
    };
    for sub in ["Assets", "ProjectSettings", "Packages"] {
        std::fs::create_dir_all(root.join(sub)).unwrap();
    }
    std::fs::write(
        root.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 2022.3.22f1\n",
    )
    .unwrap();
    std::fs::write(
        root.join("Packages/manifest.json"),
        r#"{"dependencies":{}}"#,
    )
    .unwrap();
    let legacy = temp.path().join("vcc/vrc-get/gui-config.json");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let raw = br#"{"defaultUnityArguments":["-old"],"unityEnvironmentVariables":{"KEY":"one"}}"#;
    std::fs::write(&legacy, raw).unwrap();
    assert_eq!(
        run(json!({"op":"vpm_projects"}))["launch"]["args"][0],
        "-old"
    );
    let prefs = run(json!({"op":"vpm_launch_defaults","args":"-new","env":"KEY=two"}));
    assert_eq!(run(json!({"op":"vpm_projects"}))["launch"], prefs);
    assert_eq!(std::fs::read(legacy).unwrap(), raw);
    let preview = run(
        json!({"op":"vpm_preview_repos","link":"https://example.org/repo?secret=123\nhttps://example.org/repo?secret=123\nhttp://a.org\nbad"}),
    );
    assert_eq!(preview["rows"].as_array().unwrap().len(), 1);
    assert_eq!(preview["skipped"], 3);
    assert!(!preview.to_string().contains("secret"));
    let dest = temp.path().join("export.txt");
    run(json!({"op":"vpm_export_repos","dest":dest}));
    assert!(dest.is_file());
    run(json!({"op":"vpm_builtin","curated":false}));
    assert_eq!(run(json!({"op":"vpm_sources"}))["curated"], false);
    run(json!({"op":"vpm_add","paths":[root]}));
    run(
        json!({"op":"vpm_project_settings","project":root,"name":"Custom name","args":"-logFile\nD:/Test Folder/log.txt"}),
    );
    let after = run(json!({"op":"vpm_projects"}));
    assert_eq!(after["projects"][0]["name"], "Custom name");
    assert_eq!(after["projects"][0]["args"][1], "D:/Test Folder/log.txt");
    run(json!({"op":"vpm_star","project":root,"favorite":true}));
    assert_eq!(
        run(json!({"op":"vpm_projects"}))["projects"][0]["favorite"],
        true
    );
    for (name, deps) in [
        ("com.test.shelf.core", json!({})),
        (
            "com.test.shelf.main",
            json!({"com.test.shelf.core":"1.0.0"}),
        ),
    ] {
        let path = temp.path().join(name);
        std::fs::create_dir(&path).unwrap();
        std::fs::write(
            path.join("package.json"),
            json!({"name":name,"version":"1.0.0","vpmDependencies":deps}).to_string(),
        )
        .unwrap();
        run(json!({"op":"vpm_local","path":path}));
    }
    let list = run(json!({"op":"vpm_packages","project":root}));
    assert_eq!(list.as_array().unwrap().len(), 2);
    for mode in ["install", "reinstall", "remove"] {
        let mut q = json!({"op":"vpm_plan","project":root,"mode":mode,"packages":{"com.test.shelf.main":"1.0.0"},"name":"com.test.shelf.main"});
        if mode == "install" {
            let item = list
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["name"] == "com.test.shelf.main")
                .unwrap();
            let key = &item["versions"][0]["source"];
            assert_eq!(key.as_str().unwrap().len(), 64);
            q["sources"] = json!({"com.test.shelf.main":key});
            let mut bad = q.clone();
            bad["sources"]["com.test.shelf.main"] = json!("changed");
            assert!(
                rt.block_on(execute_with(
                    &bad,
                    &home,
                    DefaultEnvironmentIo::new(temp.path().join("vcc").into_boxed_path())
                ))
                .is_err()
            );
        }
        if mode != "install" {
            q["names"] = json!(["com.test.shelf.main", "com.test.shelf.core"]);
        }
        let plan = run(q.clone());
        assert_eq!(plan["blocked"], false, "{plan}");
        if mode == "install" {
            assert_eq!(plan["rows"].as_array().unwrap().len(), 2);
            assert_eq!(plan["rows"][1]["deps"]["com.test.shelf.core"], "1.0.0");
        } else {
            assert_eq!(plan["rows"][0]["previous"], "1.0.0");
        }
        q["confirm"] = plan;
        run(q);
        assert_eq!(
            root.join("Packages/com.test.shelf.main/package.json")
                .is_file(),
            mode != "remove"
        );
    }
    assert_eq!(
        commands::local(&home, &json!({"op":"versions","project":root}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

fn parse_launch(args: &str, env: &str) -> Output {
    let mut vars = serde_json::Map::new();
    let mut names = std::collections::HashSet::new();
    for line in env.lines().filter(|l| !l.trim().is_empty()) {
        let (key, value) = line
            .split_once('=')
            .ok_or("Укажите переменные в формате ИМЯ=значение")?;
        let key = key.trim();
        if key.is_empty()
            || line.contains('\0')
            || !names.insert(if cfg!(windows) {
                key.to_lowercase()
            } else {
                key.to_string()
            })
        {
            return Err("Пустое или повторяющееся имя переменной".into());
        }
        vars.insert(key.to_owned(), json!(value));
    }
    if args.contains('\0') {
        return Err("Недопустимый символ в параметрах".into());
    }
    Ok(json!({"args":args.lines().filter(|l|!l.is_empty()).collect::<Vec<_>>(),"env":vars}))
}
pub fn launch_command(exe: &str, project: &Value, defaults: &Value) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-projectPath", s(project, "path")]);
    let args = if project["args"].is_array() {
        project
    } else {
        defaults
    };
    cmd.args(arr(args, "args").iter().filter_map(Value::as_str));
    if let Some(vars) = defaults["env"].as_object() {
        for (k, v) in vars {
            if let Some(value) = v.as_str() {
                cmd.env(k, value);
            }
        }
    }
    cmd
}
#[test]
fn command_only_no_launch() {
    let defaults = parse_launch("-logFile\nD:/New folder/a.log", "FOO=a=b").unwrap();
    let mut proj = json!({"path":"Test [1]"});
    let cmd = launch_command("not-an-editor", &proj, &defaults);
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            "-projectPath",
            "Test [1]",
            "-logFile",
            "D:/New folder/a.log"
        ]
    );
    assert_eq!(cmd.get_envs().next().unwrap().1.unwrap(), "a=b");
    proj["args"] = json!(["-custom"]);
    assert_eq!(
        launch_command("dummy", &proj, &defaults)
            .get_args()
            .last()
            .unwrap(),
        "-custom"
    );
    assert!(parse_launch("", "=x").is_err());
    assert!(parse_launch("", "A=x\nA=y").is_err());
}

#[test]
fn legacy_migration() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("profile");
    let root = tmp.path().join("SDK3");
    let pkg = tmp.path().join("SDK");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let run = |q: &Value| {
        rt.block_on(execute_with(
            q,
            &home,
            DefaultEnvironmentIo::new(tmp.path().join("vcc").into_boxed_path()),
        ))
    };
    for dir in [
        "Assets/VRCSDK/Plugins",
        "Packages",
        "ProjectSettings",
        "Temp",
    ] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(
        root.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 2022.3.22f1\n",
    )
    .unwrap();
    std::fs::write(
        root.join("ProjectSettings/ProjectSettings.asset"),
        "disableOldInputManagerSupport: 1\n",
    )
    .unwrap();
    std::fs::write(root.join("Packages/manifest.json"), "{}").unwrap();
    std::fs::write(root.join("Assets/VRCSDK/Plugins/VRCSDK3A.dll"), b"fixture").unwrap();
    std::fs::create_dir(&pkg).unwrap();
    std::fs::write(
        pkg.join("package.json"),
        json!({"name":"com.vrchat.avatars","version":"3.8.0","unity":"2022.3"}).to_string(),
    )
    .unwrap();
    run(&json!({"op":"vpm_local","path":pkg})).unwrap();
    run(&json!({"op":"vpm_add","paths":[root]})).unwrap();
    let mut q = json!({"op":"vpm_plan","mode":"migrate","copy":"Migrated","project":root});
    let plan = run(&q).unwrap();
    assert_eq!(plan["blocked"], false, "{plan}");
    q["confirm"] = plan;
    let lock = root.join("Temp/UnityLockfile");
    std::fs::write(&lock, "").unwrap();
    assert!(run(&q).is_err());
    assert!(!tmp.path().join("Migrated").exists());
    std::fs::remove_file(lock).unwrap();
    run(&q).unwrap();
    assert!(
        tmp.path()
            .join("Migrated/Packages/com.vrchat.avatars/package.json")
            .is_file()
    );
    assert!(!root.join("Packages/com.vrchat.avatars").exists());
    assert!(
        std::fs::read_to_string(root.join("ProjectSettings/ProjectSettings.asset"))
            .unwrap()
            .contains(": 1")
    );
    q["copy"] = Value::Null;
    q["confirm"] = Value::Null;
    q["confirm"] = run(&q).unwrap();
    run(&q).unwrap();
    assert!(
        root.join("Packages/com.vrchat.avatars/package.json")
            .is_file()
    );
    assert_eq!(
        run(&json!({"op":"vpm_projects"})).unwrap()["projects"][0]["kind"],
        "Avatars"
    );
    assert_eq!(
        commands::local(&home, &json!({"op":"versions","project":root}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

use vrc_get_vpm::{unity_project::UnityMigration, version::UnityVersion};
pub fn check_project_version(path: &str, version: &str) -> Result<(), String> {
    let file = Path::new(path).join("ProjectSettings/ProjectVersion.txt");
    let text = std::fs::read_to_string(file)
        .map_err(|_| "Не удалось прочитать версию проекта".to_string())?;
    let found = text
        .trim_start_matches('\u{feff}')
        .lines()
        .find_map(|s| s.strip_prefix("m_EditorVersion:"))
        .map(str::trim)
        .unwrap_or("");
    if found.is_empty() || found != version {
        return Err(format!(
            "На диске Unity {found}. Обновите список проектов перед запуском."
        ));
    }
    Ok(())
}
pub fn is_editor(exe: &str) -> bool {
    crate::ui::leaf(exe).eq_ignore_ascii_case(if cfg!(windows) { "Unity.exe" } else { "Unity" })
}
fn ensure_idle(p: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if p.join("Temp/UnityLockfile").try_exists()? {
        return Err("Закройте проект перед сменой версии Unity".into());
    }
    Ok(())
}
fn validate_transition(
    q: &Value,
    source: UnityVersion,
) -> Result<UnityVersion, Box<dyn std::error::Error>> {
    if q["confirm"] != true
        || !matches!(s(q, "mode"), "copy" | "backup")
        || q["from"] != source.to_string()
    {
        return Err("Проверьте версию проекта и подтвердите переход заново".into());
    }
    let target: UnityVersion =
        UnityVersion::parse(s(q, "target")).ok_or("Неизвестная версия Unity")?;
    if source == target {
        return Err("Проект уже использует эту версию".into());
    }
    if target < source && q["mode"] != "copy" {
        return Err("Переход на старую версию доступен только в копии".into());
    }
    Ok(target)
}
fn unity_migration(
    from: UnityVersion,
    to: UnityVersion,
) -> Result<Option<&'static UnityMigration>, Box<dyn std::error::Error>> {
    Ok(match (from.major(), to.major()) {
        (2019, 2022) => Some(UnityMigration::UNITY_2022),
        (2022, 6000) if to.minor() == 0 => Some(UnityMigration::UNITY_6000_0),
        (a, b) if b > a => {
            return Err("Для VRChat переходите последовательно через Unity 2022 и 6000.0".into());
        }
        _ => None,
    })
}
fn migration_command(exe: &str, path: &Path, log: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-quit", "-batchmode", "-logFile"])
        .arg(log)
        .arg("-projectPath")
        .arg(path);
    cmd
}
#[test]
fn transition_guards_without_editor() {
    let old = UnityVersion::parse("2019.4.31f1").unwrap();
    let new = UnityVersion::parse("2022.3.22f1").unwrap();
    let mut q = json!({"mode":"copy","from":"2019.4.31f1","target":"2022.3.22f1"});
    assert!(validate_transition(&q, old).is_err());
    q["confirm"] = json!(true);
    assert_eq!(validate_transition(&q, old).unwrap(), new);
    assert!(validate_transition(&q, new).is_err());
    assert!(unity_migration(old, new).unwrap().is_some());
    assert!(unity_migration(old, UnityVersion::parse("6000.0.67f1").unwrap()).is_err());
    q["target"] = json!("2019.4.31f1");
    q["from"] = json!("2022.3.22f1");
    q["mode"] = json!("backup");
    assert!(validate_transition(&q, new).is_err());
    q["mode"] = json!("copy");
    assert_eq!(validate_transition(&q, new).unwrap(), old);
    let t = tempfile::tempdir().unwrap();
    std::fs::create_dir(t.path().join("Temp")).unwrap();
    std::fs::write(t.path().join("Temp/UnityLockfile"), "").unwrap();
    assert!(ensure_idle(t.path()).is_err());
    std::fs::create_dir(t.path().join("ProjectSettings")).unwrap();
    let f = t.path().join("ProjectSettings/ProjectVersion.txt");
    std::fs::write(&f, "m_EditorVersion: 2022.3.22f1\r\n").unwrap();
    assert!(check_project_version(t.path().to_str().unwrap(), "2022.3.22f1").is_ok());
    assert!(check_project_version(t.path().to_str().unwrap(), "2019.4.31f1").is_err());
    let c = migration_command("no-editor", Path::new("test [1]"), Path::new("output.log"));
    assert_eq!(
        c.get_args().collect::<Vec<_>>(),
        [
            "-quit",
            "-batchmode",
            "-logFile",
            "output.log",
            "-projectPath",
            "test [1]"
        ]
    );
}
