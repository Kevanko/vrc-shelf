// SPDX-License-Identifier: MPL-2.0
use log::{Level, Log, Metadata, Record};
use regex::Regex;
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
};

pub const LEVELS: [Level; 4] = [Level::Info, Level::Warn, Level::Error, Level::Debug];
pub fn title(level: Level) -> &'static str {
    match level {
        Level::Error => "Ошибка",
        Level::Warn => "Внимание",
        Level::Info => "Событие",
        _ => "Отладка",
    }
}

fn clean(text: &str) -> String {
    static URL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(?:https?|vcc|alcom)://\S+").unwrap());
    static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)(authorization|cookie|bearer\s|password|secret|api[-_]?key|token|headers|signature)[\s"':=]+.*"#).unwrap()
    });
    let msg = text
        .lines()
        .map(|line| PRIVATE.replace_all(line, "[скрыто]"))
        .collect::<Vec<_>>()
        .join(" ");
    URL.replace_all(&msg, "[ссылка]")
        .chars()
        .filter(|c| !c.is_control())
        .take(2048)
        .collect()
}
#[derive(Clone)]
pub struct Entry {
    pub time: String,
    pub level: Level,
    pub message: String,
}
impl Entry {
    pub fn new(level: Level, msg: &str) -> Self {
        Self {
            time: jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string(),
            level,
            message: clean(msg),
        }
    }
    pub fn line(&self) -> String {
        format!("{}  {}  {}", self.time, title(self.level), self.message)
    }
}
struct Forward(SyncSender<Entry>);
impl Log for Forward {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= Level::Debug && m.target().starts_with("vrc_get")
    }
    fn log(&self, r: &Record) {
        if self.enabled(r.metadata()) {
            let _ = self
                .0
                .try_send(Entry::new(r.level(), &format!("VPM · {}", r.args())));
        }
    }
    fn flush(&self) {}
}
pub struct Journal {
    pub dir: PathBuf,
    pub events: Receiver<Entry>,
    output: SyncSender<Entry>,
}
impl Journal {
    pub fn start() -> Self {
        let dir = vrc_get_vpm::io::DefaultEnvironmentIo::new_default()
            .resolve(Path::new("vrc-get/gui-logs"));
        let (sender, events) = sync_channel(1024);
        let (output, entries) = sync_channel::<Entry>(1024);
        let path = dir.clone();
        std::thread::spawn(move || {
            let Ok(mut file) = open(&path) else { return };
            let mut size = 0;
            for e in entries {
                let line = e.line();
                size += line.len() + 1;
                if size > 4 * 1024 * 1024 || writeln!(file, "{line}").is_err() {
                    break;
                }
            }
        });
        if log::set_logger(Box::leak(Box::new(Forward(sender)))).is_ok() {
            log::set_max_level(log::LevelFilter::Debug);
        }
        Self {
            dir,
            events,
            output,
        }
    }
    pub fn write(&self, e: &Entry) {
        let _ = self.output.try_send(e.clone());
    }
}
fn open(dir: &Path) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(dir)?;
    let name = format!(
        "shelf-{}-{}.log",
        jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S"),
        std::process::id()
    );
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join(name))
}
#[test]
fn log_file_and_redaction() {
    let tmp = tempfile::tempdir().unwrap();
    let mut f = open(tmp.path()).unwrap();
    let row = Entry::new(
        Level::Error,
        "Ошибка https://host/private?token=abc\nAuthorization: Bearer abc\napi_key=xyz",
    );
    writeln!(f, "{}", row.line()).unwrap();
    drop(f);
    let path = std::fs::read_dir(tmp.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("Ошибка"));
    for key in ["abc", "xyz", "private", "host"] {
        assert!(!text.contains(key))
    }
}
