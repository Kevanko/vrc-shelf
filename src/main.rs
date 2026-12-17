#![windows_subsystem = "windows"]
mod setup;
#[cfg(windows)]
mod tray;
#[cfg(not(windows))]
trait CommandExt {
    fn creation_flags(&mut self, flags: u32) -> &mut Self;
}
#[cfg(not(windows))]
impl CommandExt for std::process::Command {
    fn creation_flags(&mut self, _: u32) -> &mut Self {
        self
    }
}
#[cfg(not(windows))]
trait MetadataExt {
    fn file_attributes(&self) -> u32;
    fn last_write_time(&self) -> u64;
}
#[cfg(not(windows))]
impl MetadataExt for fs::Metadata {
    fn file_attributes(&self) -> u32 {
        if self.is_symlink() {
            1024
        } else {
            0
        }
    }
    fn last_write_time(&self) -> u64 {
        self.modified()
            .ok()
            .and_then(|v| v.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |v| v.as_nanos() as u64)
    }
}
use setup::{library_root, managed};
mod actions;
mod catalog;
mod index;
mod manager;
mod usage;
use index::Index;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, RwLock,
    },
    time::SystemTime,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{http::Response, WebViewBuilder};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
fn roaming() -> PathBuf {
    std::env::var_os("APPDATA").unwrap().into()
}
fn home() -> PathBuf {
    std::env::var_os("SHELF_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("shelf-tests"))
}
fn read(p: &Path) -> Value {
    fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
#[derive(Default)]
struct App {
    data: RwLock<Index>,
    progress: AtomicUsize,
    count: AtomicUsize,
    cancel: AtomicBool,
    scan: AtomicBool,
    census_failed: AtomicBool,
    job: Mutex<()>,
    thumb: Mutex<()>,
    batch: Mutex<String>,
    package_review: Mutex<Option<(PathBuf, String, Value)>>,
    mesh: Mutex<()>,
    drops: Mutex<Vec<PathBuf>>,
    photos: Mutex<Vec<PathBuf>>,
    intake: Mutex<()>,
    lookup: Mutex<()>,
}
fn route(a: &App, url: &str, auth: Option<u64>, body: &[u8]) -> Response<Vec<u8>> {
    let send = |mime: &str, v: Vec<u8>| {
        Response::builder()
            .header("Content-Type", mime)
            .header("Cache-Control", "no-store")
            .header("X-Content-Type-Options", "nosniff")
            .body(v)
            .unwrap()
    };
    if url == "/logo.png" {
        return send("image/png", include_bytes!("logo.png").to_vec());
    }
    if url == "/" {
        return send(
            "text/html; charset=utf-8",
            include_str!("index.html")
                .replace("/*LIBRARY*/", include_str!("library.js"))
                .replace("/*VIEWS*/", include_str!("views.js"))
                .replace("/*FEATURES*/", include_str!("features.js"))
                .replace("/*WORKSPACE*/", include_str!("workspace.js"))
                .replace("/*DESK*/", include_str!("desk.js"))
                .replace(
                    "/*THEME*/",
                    concat!(include_str!("theme.css"), include_str!("desk.css")),
                )
                .replace(
                    "__SHELF_DIRECTORY__",
                    &json!(managed()).to_string().replace('<', r"\u003c"),
                )
                .into_bytes(),
        );
    }
    let mut parts = url.trim_matches('/').split('/');
    let op = parts.next().unwrap_or("");
    let id = parts.next().unwrap_or("");
    let i = id.parse().unwrap_or(usize::MAX);
    let j = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    if op == "media" && id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return send(
            "image/jpeg",
            fs::read(home().join("media").join(format!("{id}.jpg"))).unwrap_or_default(),
        );
    }
    if matches!(op, "pic" | "avatar" | "embedded" | "prefab") {
        let _lock = a.thumb.lock().unwrap();
        let data = a.data.read().unwrap();
        let p = match op {
            "prefab" if id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()) => {
                Some(home().join(format!("prefab-{id}.png")))
            }
            "pic" if data.item(i)[1] == "Текстура" => {
                data.item(i)[0].as_str().map(PathBuf::from)
            }
            "avatar" => data.info["projects"][i]["avatars"][j]["pic"]
                .as_str()
                .map(PathBuf::from),
            "embedded"
                if id.len() > 32 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') =>
            {
                Some(home().join(id))
            }
            _ => None,
        };
        drop(data);
        return send(
            "image/png",
            p.and_then(|p| actions::picture(&p)).unwrap_or_default(),
        );
    }
    if auth.is_none() {
        return send("text/plain", vec![]);
    }
    let locked = (op == "inbox"
        && (matches!(id, "links" | "relocate" | "consolidate" | "welcome")
            || id.starts_with("vault-")))
        || matches!(
            op,
            "scan"
                | "vpmpreview"
                | "switch"
                | "discard"
                | "restore"
                | "backup"
                | "scheduled"
                | "compress"
                | "diff"
                | "work"
                | "batch"
                | "trash"
                | "repoadd"
                | "repos"
                | "usage"
                | "unity"
                | "undo"
                | "transfer"
        );
    let _guard = if locked {
        match a.job.try_lock() {
            Ok(g) => Some(g),
            Err(_) => {
                return send(
                    "application/json",
                    json!({"error":"Операция уже выполняется"})
                        .to_string()
                        .into_bytes(),
                )
            }
        }
    } else {
        None
    };
    if matches!(
        op,
        "switch"
            | "vpmpreview"
            | "discard"
            | "restore"
            | "backup"
            | "scheduled"
            | "compress"
            | "diff"
            | "work"
            | "batch"
            | "trash"
            | "undo"
            | "transfer"
            | "plan"
            | "unity"
    ) && auth != a.data.read().unwrap().info["when"].as_u64()
    {
        return send(
            "application/json",
            json!({"error":"Каталог изменился. Обновите список перед операцией."})
                .to_string()
                .into_bytes(),
        );
    }
    if matches!(op, "kit" | "kitopen") {
        let item = a.data.read().unwrap().item(i);
        if let Some(path) = item[0]
            .as_str()
            .filter(|_| item[3].is_null() && (item[1] == "Пакет" || item[1] == "Архив"))
        {
            let arg = if op == "kit" { 0 } else { j };
            return send(
                "application/json",
                manager::asset_worker(path, "kit", &arg.to_string())
                    .unwrap_or_else(|_| b"[]".to_vec()),
            );
        }
    }
    if matches!(op, "mesh" | "lookup") {
        let item = a.data.read().unwrap().item(i);
        if let Some(path) = item[0]
            .as_str()
            .filter(|_| item[1] == "Пакет" || item[1] == "Модель")
        {
            let lock = if op == "mesh" { &a.mesh } else { &a.lookup };
            let Ok(_lock) = lock.try_lock() else {
                return send(
                    "application/json",
                    serde_json::to_vec(
                        &json!({"error":"Дождись завершения предыдущего просмотра или поиска"}),
                    )
                    .unwrap(),
                );
            };
            let arg = if op == "mesh" {
                j.to_string()
            } else {
                parts.next().unwrap_or_default().to_owned()
            };
            let result = manager::asset_worker(path, op, &arg);
            return send(
                "application/json",
                result.unwrap_or_else(|e| serde_json::to_vec(&json!({"error":e})).unwrap()),
            );
        }
    }
    let val = match op {
        "coverage" => {
            let cache = home().join("install-v1");
            if a.census_failed.load(Ordering::Relaxed) {
                return send("application/json", br#"{"failedWorker":true}"#.to_vec());
            }
            return send(
                "application/json",
                fs::read(cache.join("status.json")).unwrap_or_else(|_| b"{}".to_vec()),
            );
        }
        "priority" | "missing" if id.len() == 64 && id.bytes().all(|v| v.is_ascii_hexdigit()) => {
            let cache = home().join("install-v1");
            if op == "priority" {
                let _ = fs::create_dir_all(&cache);
                Ok(json!(fs::write(
                    cache.join("priority.json"),
                    json!({"sha":id}).to_string()
                )
                .is_ok()))
            } else {
                let missing = read(&cache.join(format!("{id}.missing")));
                // Keep insertion order of filenames, the positions are assigned by the reader.
                let raw =
                    fs::read_to_string(cache.join(format!("{id}.package"))).unwrap_or_default();
                Ok(json!({"when":missing["when"],"rows":missing["rows"][j.to_string()],"raw":raw}))
            }
        }
        "work" => manager::work(a, i, body),
        "diff" => actions::diff(a, i, body),
        "versions" => {
            let data = a.data.read().unwrap();
            let rows: Vec<_> = data.info["projects"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| actions::history(Path::new(p["path"].as_str().unwrap_or_default())))
                .collect();
            Ok(json!(rows))
        }
        "closeMode" => {
            let path = home().join("tray-on-close");
            match id {
                "exit" => {
                    let _ = fs::remove_file(&path);
                }
                "tray" => {
                    if let Err(err) = fs::write(&path, []) {
                        return send(
                            "application/json",
                            json!({"error":err.to_string()}).to_string().into_bytes(),
                        );
                    }
                }
                _ => {}
            }
            Ok(json!(path.exists()))
        }
        "inbox" => {
            if let Ok(_lock) = a.intake.try_lock() {
                manager::inbox(id, &[])
            } else {
                Err("Импорт уже идёт".into())
            }
        }
        "dropped" => {
            if let Ok(_lock) = a.intake.try_lock() {
                let paths = std::mem::take(&mut *a.drops.lock().unwrap());
                if paths.is_empty() {
                    Ok(json!([]))
                } else {
                    manager::inbox("drop", &paths)
                }
            } else {
                Err("Импорт уже идёт".into())
            }
        }
        "dropimage" => {
            if let Some(path) = a.photos.lock().unwrap().get(i) {
                let mime = match path
                    .extension()
                    .and_then(|x| x.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "jpg" | "jpeg" => "image/jpeg",
                    "png" => "image/png",
                    "gif" => "image/gif",
                    "webp" => "image/webp",
                    _ => "",
                };
                if !mime.is_empty() && path.metadata().is_ok_and(|m| m.len() <= 32 * 1024 * 1024) {
                    return send(mime, fs::read(path).unwrap_or_default());
                }
            }
            Err("Не удалось открыть фото".into())
        }
        "editors" => Ok(catalog::active_editors()),
        "revealref" => {
            let data = a.data.read().unwrap();
            if let Some(root) = data.info["projects"][i]["path"].as_str() {
                actions::reveal_reference(Path::new(root), parts.next().unwrap_or_default())
            } else {
                Err("Проект недоступен".into())
            }
        }
        "changes" | "undoplan" | "undo" => {
            let data = a.data.read().unwrap();
            if let Some(path) = data.info["projects"][i]["path"].as_str() {
                let id = parts.next().unwrap_or_default();
                let token = if op == "undo" {
                    parts.next().unwrap_or_default()
                } else {
                    ""
                };
                manager::transfer(
                    path,
                    id,
                    if op == "changes" { "history" } else { "undo" },
                    token,
                    op == "undo",
                )
            } else {
                Err("Проект недоступен".into())
            }
        }
        "transfer" | "plan" => {
            let data = a.data.read().unwrap();
            let file = data.item(i);
            let pack = file[0].as_str().unwrap_or_default();
            if let Some(path) = data.info["projects"][j]["path"].as_str().filter(|_| {
                (file[1] == "Пакет" && file[3].is_null())
                    || (file[1] == "Префаб" && file[3].as_u64() == Some(j as u64))
            }) {
                let mode = parts.next().unwrap_or_default();
                let token = if op == "transfer" {
                    parts.next().unwrap_or_default()
                } else {
                    ""
                };
                if (file[1] == "Префаб" && mode == "folder")
                    || file[1] == "Пакет"
                        && matches!(
                            mode,
                            "add" | "remove" | "bundle" | "purge" | "extended" | "replace"
                        )
                {
                    manager::transfer(path, pack, mode, token, op == "transfer")
                } else {
                    Err("Недопустимый режим".into())
                }
            } else {
                Err("Проверьте проект и пакет".into())
            }
        }
        "posters" => manager::worker("posters"),
        "batchstatus" => Ok(json!(*a.batch.lock().unwrap())),
        "batchstop" => {
            a.cancel.store(true, Ordering::Relaxed);
            Ok(json!(true))
        }
        "batch" | "vpmpreview" => {
            let path = a.data.read().unwrap().info["projects"][i]["path"]
                .as_str()
                .map(PathBuf::from);
            if let Some(p) = path {
                let plan = parts.next().unwrap_or_default();
                if op == "vpmpreview" {
                    manager::preview(a, &p, plan)
                } else {
                    manager::apply_review(a, &p, plan)
                }
            } else {
                Err("Нет проекта".into())
            }
        }

        "extra" => Ok(
            json!({"posters":read(&home().join("posters.json")),"matches":manager::matches(),"public":read(&home().join("public.json")),"catalog":read(&home().join("catalog.json")),"redirects":read(&home().join("redirects.json")),"prefabs":read(&home().join("prefabs.json"))}),
        ),
        "public" | "library" => manager::worker(op),
        "usage" => usage::analyze(a, i),
        "listing" => Ok(manager::packages()),
        "repoadd" => manager::add_repo(id),
        "repos" => manager::run_cli("update", None, "", ""),
        "trash" => manager::trash(&a.data.read().unwrap().item(i)),
        "link" => manager::open(&format!("https://{}", url.trim_start_matches("/link/"))),
        "items" => return send("application/json", a.data.read().unwrap().all()),
        "data" => {
            return send(
                "application/json",
                serde_json::to_vec(&a.data.read().unwrap().info).unwrap(),
            )
        }
        "status" => Ok(json!([
            a.progress.load(Ordering::Relaxed),
            a.count.load(Ordering::Relaxed)
        ])),
        "cancel" => {
            a.cancel.store(true, Ordering::Relaxed);
            Ok(json!(true))
        }
        "scan" if !a.scan.swap(true, Ordering::SeqCst) => {
            a.cancel.store(false, Ordering::Relaxed);
            a.progress.store(0, Ordering::Relaxed);
            a.count.store(0, Ordering::Relaxed);
            let root = library_root();
            let v = catalog::scan(root, a);
            let res = if a.cancel.load(Ordering::Relaxed) {
                Err("Поиск остановлен".into())
            } else if v["incomplete"] == true
                && a.data.read().unwrap().info["total"]
                    .as_u64()
                    .unwrap_or_default()
                    > 0
            {
                Err(
                    "Часть папок недоступна. Сохранён предыдущий каталог. Повтори обновление."
                        .into(),
                )
            } else if !root.is_dir() {
                Err("Папка библиотеки недоступна".into())
            } else {
                Index::save(v)
                    .map(|new| {
                        *a.data.write().unwrap() = new;
                        json!(true)
                    })
                    .map_err(|e| e.to_string())
            };
            a.scan.store(false, Ordering::SeqCst);
            res
        }
        "scan" => Err("Поиск уже запущен".into()),
        "archive" | "inspect" => match a.job.try_lock() {
            Ok(_guard) => actions::action(a, op, i, j),
            Err(_) => Err("Дождитесь окончания операции с архивом".into()),
        },
        _ => actions::action(a, op, i, j),
    };
    send(
        "application/json",
        serde_json::to_vec(&val.unwrap_or_else(|e| json!({"error":e}))).unwrap(),
    )
}
#[cfg(not(windows))]
fn logo(px: u32) -> Option<tao::window::Icon> {
    let img = image::load_from_memory(include_bytes!("logo.png"))
        .ok()?
        .resize_exact(px, px, image::imageops::FilterType::Lanczos3)
        .into_rgba8();
    tao::window::Icon::from_rgba(img.into_raw(), px, px).ok()
}
#[cfg(windows)]
fn logo(px: u32) -> Option<tao::window::Icon> {
    use tao::{dpi::PhysicalSize, platform::windows::IconExtWindows};
    tao::window::Icon::from_resource(1, Some(PhysicalSize::new(px, px))).ok()
}
fn installation_worker(app: Arc<App>) {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    use std::{process::Command, time::Duration};
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let script = exe.with_file_name("../scripts/installation_index.py");
    let mut previous = None;
    loop {
        let when = app.data.read().unwrap().info["when"].as_u64();
        let state = (
            when,
            fs::metadata(home().join("catalog.json"))
                .and_then(|m| m.modified())
                .ok(),
        );
        if when.is_some()
            && state.1.is_some()
            && Some(state) != previous
            && !app.scan.load(Ordering::Relaxed)
        {
            let code = Command::new(crate::setup::python())
                .args(["-I", "-B", "-X", "utf8"])
                .arg(&script)
                .creation_flags(0x08004000)
                .status()
                .ok()
                .and_then(|s| s.code());
            if code != Some(17) {
                previous = Some(state);
                app.census_failed.store(code != Some(0), Ordering::Relaxed);
            }
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--reopen") {
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() != Some("--index") && tray::activate() {
        return;
    }
    if !setup::start() {
        return;
    }
    fs::create_dir_all(home()).unwrap();
    let app = Arc::new(App::default());
    if std::env::args().nth(1).as_deref() == Some("--index") {
        route(&app, "/scan", Some(0), &[]);
        return;
    }
    *app.data.write().unwrap() = Index::load(&home().join("index.json")).unwrap_or_default();
    let census = app.clone();
    std::thread::spawn(move || installation_worker(census));
    let events = EventLoopBuilder::<String>::with_user_event().build();
    #[cfg(target_os = "linux")]
    let mut can_hide = false;
    #[cfg(target_os = "linux")]
    {
        let proxy = events.create_proxy();
        std::thread::spawn(move || {
            use std::io::BufRead;
            let Ok(mut child) = std::process::Command::new(setup::python())
                .args(["-I", "-B", "/usr/lib/vrc-shelf/scripts/linux_tray.py"])
                .stdout(std::process::Stdio::piped())
                .spawn()
            else {
                return;
            };
            for line in std::io::BufReader::new(child.stdout.take().unwrap())
                .lines()
                .map_while(Result::ok)
            {
                if matches!(line.as_str(), "show" | "exit" | "ready") {
                    let _ = proxy.send_event(format!("!tray:{line}"));
                }
            }
            let _ = child.wait();
            let _ = proxy.send_event("!tray:lost".into());
        });
    }
    let notice = events.create_proxy();
    let restart = events.create_proxy();
    #[cfg(windows)]
    use tao::platform::windows::WindowBuilderExtWindows;
    let builder = WindowBuilder::new()
        .with_title("VRC Shelf")
        .with_window_icon(logo(32));
    #[cfg(windows)]
    let builder = builder.with_taskbar_icon(logo(32));
    let win = builder
        .with_inner_size(LogicalSize::new(1340., 850.))
        .with_min_inner_size(LogicalSize::new(740., 550.))
        .build(&events)
        .unwrap();
    #[cfg(windows)]
    use tao::platform::windows::WindowExtWindows;
    #[cfg(windows)]
    tray::install(win.hwnd());
    let mut context = wry::WebContext::new(Some(home().join("WebView")));
    let app_exit = app.clone();
    let drop_app = app.clone();
    let validate = std::env::args().any(|a| a == "--check-view");
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_initialization_script(if validate {r#"
            window.addEventListener('error',e=>window.ipc.postMessage('check:error '+e.message));
            window.addEventListener('unhandledrejection',e=>window.ipc.postMessage('check:rejected '+e.reason));
            window.addEventListener('DOMContentLoaded',()=>{
              let n=0;
              const timer=setInterval(()=>{
                let row=document.querySelector('article[data-project] h3');
                if(row && row.getBoundingClientRect().width>0){
                  window.ipc.postMessage('check:project '+row.textContent);
                  clearInterval(timer);
                }else if(++n===40){
                  window.ipc.postMessage('check:missing '+document.body.innerText.slice(0,240));
                  clearInterval(timer);
                }
              },250);
            });
        "#}else{""})
        .with_ipc_handler(move |req| {
            if validate && req.body().starts_with("check:"){eprintln!("{}",req.body());return;}
            if let Some(msg) = req.body().strip_prefix("notify:") {
                let _ = restart.send_event(format!("!notify:{msg}"));
            } else if req.body() == "restart" {
                let _ = restart.send_event("!restart".into());
            }
        })
        .with_drag_drop_handler(move |event| {
            let js = match event {
                wry::DragDropEvent::Enter { .. } => {
                    "document.body.classList.add('receiving')".to_string()
                }
                wry::DragDropEvent::Leave => {
                    "document.body.classList.remove('receiving')".to_string()
                }
                wry::DragDropEvent::Drop { paths, .. } => {
                    let images = paths.iter().all(|p| {
                        p.extension().and_then(|x| x.to_str()).is_some_and(|s| {
                            matches!(
                                s.to_ascii_lowercase().as_str(),
                                "png" | "jpeg" | "jpg" | "webp" | "gif"
                            )
                        })
                    });
                    let count = paths.len();
                    if images {
                        *drop_app.photos.lock().unwrap() = paths;
                    } else {
                        drop_app.drops.lock().unwrap().extend(paths);
                    }
                    format!(
                        "document.body.classList.remove('receiving');receiveDrop({})",
                        if images { count } else { 0 }
                    )
                }
                _ => return true,
            };
            let _ = notice.send_event(js);
            true
        })
        .with_asynchronous_custom_protocol("shelf".into(), move |_, req, res| {
            let a = app.clone();
            std::thread::spawn(move || {
                res.respond(route(
                    &a,
                    req.uri().path(),
                    req.headers()
                        .get("x-shelf")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse().ok()),
                    req.body(),
                ));
            });
        })
        .with_navigation_handler(|s| {
            s == "http://shelf.localhost/" || s == "shelf://localhost/" || s == "shelf://localhost"
        })
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_url("shelf://localhost")
        .build(&win)
        .unwrap();
    events.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        if let Event::UserEvent(js) = &e {
            #[cfg(target_os = "linux")]
            if let Some(cmd) = js.strip_prefix("!tray:") {
                match cmd {
                    "ready" => can_hide = true,
                    "exit"
                        if app_exit.job.try_lock().is_ok()
                            && app_exit.intake.try_lock().is_ok() =>
                    {
                        *flow = ControlFlow::Exit
                    }
                    _ => {
                        if cmd == "lost" {
                            if !can_hide {
                                return;
                            }
                            can_hide = false;
                        }
                        win.set_visible(true);
                        win.set_focus();
                    }
                }
                return;
            }
            if let Some(msg) = js.strip_prefix("!notify:") {
                #[cfg(windows)]
                tray::notify(win.hwnd(), msg);
                #[cfg(not(windows))]
                let _ = std::process::Command::new("notify-send")
                    .args(["--", "VRC Shelf", msg])
                    .spawn();
            } else if js == "!restart" {
                if let (Ok(_job), Ok(_intake)) =
                    (app_exit.job.try_lock(), app_exit.intake.try_lock())
                {
                    if let Ok(exe) = std::env::current_exe() {
                        if std::process::Command::new(exe)
                            .arg("--reopen")
                            .spawn()
                            .is_ok()
                        {
                            *flow = ControlFlow::Exit;
                        }
                    }
                } else {
                    let _ = view
                        .evaluate_script("toast('Новая папка откроется после выхода через трей')");
                }
            } else {
                let _ = view.evaluate_script(js);
            }
        }
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = e
        {
            #[cfg(target_os = "linux")]
            if can_hide && home().join("tray-on-close").exists() {
                win.set_visible(false);
                return;
            }
            #[cfg(windows)]
            if tray::hide_on_close() {
                win.set_visible(false);
                return;
            }
            if app_exit.job.try_lock().is_ok() && app_exit.intake.try_lock().is_ok() {
                *flow = ControlFlow::Exit
            } else {
                let _ = view.evaluate_script(
                    "toast('Идёт запись файлов. Дождись завершения и закрой окно снова.')",
                );
            }
        }
    })
}
