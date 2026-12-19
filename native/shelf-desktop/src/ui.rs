// SPDX-License-Identifier: MPL-2.0
use super::*;
use backend::Worker;
use eframe::egui;
use egui::*;
use egui_phosphor::regular as ic;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::{Duration, Instant},
};
mod dialogs;
use dialogs::{backup_summary, backup_title};
mod library;
mod projects;
mod settings;
#[derive(Clone, Copy)]
struct Palette {
    bg: Color32,
    card: Color32,
    panel: Color32,
    line: Color32,
    fg: Color32,
    sub: Color32,
    pur: Color32,
    soft: Color32,
    green: Color32,
    red: Color32,
}
const DARK: Palette = Palette {
    bg: Color32::from_rgb(9, 10, 17),
    card: Color32::from_rgb(25, 27, 42),
    panel: Color32::from_rgb(35, 38, 58),
    line: Color32::from_rgb(54, 57, 82),
    fg: Color32::from_rgb(238, 238, 249),
    sub: Color32::from_rgb(171, 176, 203),
    pur: Color32::from_rgb(180, 154, 255),
    soft: Color32::from_rgb(51, 41, 81),
    green: Color32::from_rgb(82, 204, 189),
    red: Color32::from_rgb(255, 144, 157),
};
const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(244, 244, 251),
    card: Color32::from_rgb(255, 255, 255),
    panel: Color32::from_rgb(233, 235, 246),
    line: Color32::from_rgb(207, 208, 225),
    fg: Color32::from_rgb(28, 28, 48),
    sub: Color32::from_rgb(79, 83, 110),
    pur: Color32::from_rgb(89, 55, 171),
    soft: Color32::from_rgb(227, 218, 254),
    green: Color32::from_rgb(0, 106, 89),
    red: Color32::from_rgb(177, 34, 65),
};
fn palette(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}
fn shade(ui: &Ui, dark: Color32, light: Color32) -> Color32 {
    if ui.visuals().dark_mode { dark } else { light }
}
fn bytes(n: u64) -> String {
    let mut f = n as f64;
    let mut u = "Б";
    for x in ["КиБ", "МиБ", "ГиБ", "ТиБ"] {
        if f < 1024. {
            break;
        }
        f /= 1024.;
        u = x
    }
    format!(
        "{} {}",
        format!("{f:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', ","),
        u
    )
}
fn date(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%d.%m.%Y  %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
fn small(ui: &mut Ui, msg: impl Into<String>) {
    ui.add(Label::new(RichText::new(msg).size(12.).color(palette(ui).sub)).truncate());
}
fn label(ui: &mut Ui, msg: impl Into<String>) {
    ui.add(Label::new(RichText::new(msg).size(15.).strong().color(palette(ui).fg)).truncate());
}
fn btn(ui: &mut Ui, t: &str, mode: u8) -> Response {
    button_width(ui, t, mode, 0.)
}
fn button_width(ui: &mut Ui, t: &str, mode: u8, min_width: f32) -> Response {
    padded_button(ui, t, mode, min_width, 10.)
}
fn padded_button(ui: &mut Ui, t: &str, mode: u8, min_width: f32, padding: f32) -> Response {
    let (bg, fg) = match mode {
        1 => (palette(ui).pur, palette(ui).bg),
        2 => (palette(ui).soft, palette(ui).fg),
        3 => (Color32::TRANSPARENT, palette(ui).red),
        4 => (Color32::TRANSPARENT, palette(ui).pur),
        _ => (Color32::TRANSPARENT, palette(ui).fg),
    };
    let single = t.chars().count() == 1;
    let font = FontId::proportional(if single { 20. } else { 14. });
    let text = ui.painter().layout_no_wrap(t.to_owned(), font, fg);
    let size = vec2(
        if single {
            36.
        } else {
            (text.size().x + padding * 2.).max(36.).max(min_width)
        },
        36.,
    );
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let hover = r.hovered() || r.has_focus();
    let fill = if r.is_pointer_button_down_on() {
        if mode == 1 {
            shade(
                ui,
                Color32::from_rgb(151, 118, 247),
                Color32::from_rgb(58, 31, 126),
            )
        } else {
            shade(
                ui,
                Color32::from_rgb(72, 54, 112),
                Color32::from_rgb(200, 187, 242),
            )
        }
    } else if hover {
        match mode {
            1 => shade(
                ui,
                Color32::from_rgb(205, 186, 255),
                Color32::from_rgb(112, 80, 196),
            ),
            2 => shade(
                ui,
                Color32::from_rgb(71, 56, 112),
                Color32::from_rgb(210, 199, 246),
            ),
            3 => shade(
                ui,
                Color32::from_rgb(78, 36, 55),
                Color32::from_rgb(255, 219, 228),
            ),
            _ => shade(
                ui,
                Color32::from_rgb(43, 39, 68),
                Color32::from_rgb(232, 225, 251),
            ),
        }
    } else {
        bg
    };
    ui.painter().rect_filled(rect, 9., fill);
    if r.has_focus() {
        ui.painter().rect_stroke(
            rect,
            9.,
            Stroke::new(1.5_f32, palette(ui).pur),
            StrokeKind::Inside,
        );
    }
    ui.painter()
        .galley(rect.center() - text.size() / 2., text, fg);
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, r.enabled(), t));
    r.on_hover_cursor(CursorIcon::PointingHand)
}
fn menu_item(ui: &mut Ui, glyph: &str, text: &str, danger: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(282., 38.), Sense::click());
    let color = if danger {
        palette(ui).red
    } else {
        palette(ui).fg
    };
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(
            rect,
            7.,
            if r.is_pointer_button_down_on() {
                shade(
                    ui,
                    Color32::from_rgb(79, 60, 127),
                    Color32::from_rgb(204, 189, 247),
                )
            } else if danger {
                shade(
                    ui,
                    Color32::from_rgb(78, 36, 55),
                    Color32::from_rgb(255, 219, 228),
                )
            } else {
                palette(ui).soft
            },
        );
    }
    ui.painter().text(
        rect.left_center() + vec2(20., 0.),
        Align2::CENTER_CENTER,
        glyph,
        FontId::proportional(19.),
        if danger {
            palette(ui).red
        } else {
            palette(ui).pur
        },
    );
    ui.painter().text(
        rect.left_center() + vec2(40., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(14.),
        color,
    );
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, r.enabled(), text));
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn action(ui: &mut Ui, t: &str, mode: u8) -> bool {
    btn(ui, t, mode).clicked()
}
fn icon(ui: &mut Ui, t: &str, hint: &str, mode: u8) -> bool {
    btn(ui, t, mode).on_hover_text(hint).clicked()
}
fn wrap(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(palette(ui).card)
        .corner_radius(12)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
fn right(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), body);
}
fn theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe".into(), FontData::from_owned(data).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
    apply_appearance(ctx, false, false, true);
}
fn apply_appearance(ctx: &Context, light: bool, compact: bool, animation: bool) {
    ctx.set_theme(if light { Theme::Light } else { Theme::Dark });
    let colors = if light { LIGHT } else { DARK };
    let mut style = (*ctx.style()).clone();
    style.animation_time = if animation { 0.12 } else { 0. };
    style.visuals = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    style.visuals.interact_cursor = Some(CursorIcon::PointingHand);
    let v = &mut style.visuals;
    v.panel_fill = colors.bg;
    v.window_fill = colors.card;
    v.extreme_bg_color = colors.bg;
    v.faint_bg_color = colors.panel;
    v.override_text_color = Some(colors.fg);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0f32, colors.line);
    v.window_stroke = Stroke::new(1.0f32, colors.line);
    v.window_corner_radius = 14.into();
    v.selection.bg_fill = colors.soft;
    v.selection.stroke = Stroke::new(1.0f32, colors.pur);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = 8.into();
        w.bg_stroke = Stroke::new(1.0f32, colors.line);
        w.weak_bg_fill = colors.panel;
        w.bg_fill = colors.panel;
        w.fg_stroke = Stroke::new(1.5f32, colors.fg);
    }
    v.widgets.hovered.weak_bg_fill = colors.soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0f32, colors.pur);
    v.widgets.active.bg_fill = colors.pur;
    style.spacing.item_spacing = vec2(8., if compact { 4. } else { 7. });
    style.spacing.icon_width = 18.;
    style.spacing.icon_spacing = 8.;
    style.spacing.button_padding = vec2(10., 6.);
    style.spacing.interact_size.y = 32.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(24.));
    ctx.set_style(style)
}
const NAV: [(&str, &str); 5] = [
    (ic::LIST, "Проекты"),
    (ic::CUBE, "Ассеты"),
    (ic::PACKAGE, "Ресурсы"),
    (ic::GEAR, "Настройки"),
    (ic::TEXT_ALIGN_LEFT, "Логи"),
];
const TABS: [&str; 9] = [
    "Все",
    "Пакеты",
    "Исходники",
    "Избранное",
    "Дубли",
    "Ошибки",
    "Проекты",
    "История",
    "Бекапы",
];
fn matches(hay: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let hay = hay.to_lowercase();
    let q = query.to_lowercase();
    if hay.contains(&q) {
        return true;
    }
    let a = "qwertyuiop[]asdfghjkl;'zxcvbnm,.";
    let b = "йцукенгшщзхъфывапролджэячсмитьбю";
    let alt = q
        .chars()
        .map(|c| {
            a.chars()
                .zip(b.chars())
                .find_map(|(x, y)| {
                    if c == x {
                        Some(y)
                    } else if c == y {
                        Some(x)
                    } else {
                        None
                    }
                })
                .unwrap_or(c)
        })
        .collect::<String>();
    q.chars().count() > 1 && q != alt && hay.contains(&alt)
}
pub(crate) fn leaf(p: &str) -> &str {
    p.rsplit(['\\', '/']).next().unwrap_or("")
}
pub(crate) fn norm(p: &str) -> String {
    if cfg!(windows) {
        p.replace('/', "\\").to_lowercase()
    } else {
        p.into()
    }
}
#[derive(Default)]
struct Data {
    catalog: Value,
    projects: Vec<Value>,
    db: Value,
    storage: Value,
    stars: HashSet<String>,
    prefs: Value,
    products: Value,
    repos: Value,
    templates: Value,
    updates: Value,
    history: Vec<Value>,
    backups: Vec<Value>,
    packages: Vec<Value>,
    editors: Vec<Value>,
    log: Vec<journal::Entry>,
}
#[derive(Default)]
struct Dialog {
    previous: Option<Box<Dialog>>,
    locations: Vec<String>,
    versions: Vec<Value>,
    selected_backup: Option<Value>,
    backup_status: String,
    restored: String,
    cover: bool,
    editor: String,
    kind: String,
    item: Value,
    input: String,
    extra: String,
    plan: Value,
    request: Value,
    hits: Vec<Value>,
    shot: Value,
}
struct ReturnView {
    page: usize,
    tab: usize,
    query: String,
    num: usize,
    project: String,
    pinned: bool,
    deps: HashSet<String>,
    filter: usize,
    repo: String,
    reveal: bool,
}
#[derive(Default)]
struct State {
    prefs_pending: usize,
    stars_pending: usize,
    returns: Vec<ReturnView>,
    appearance: Option<(bool, bool, bool)>,
    page: usize,
    tab: usize,
    query: String,
    project: String,
    grid: bool,
    project_grid: bool,
    pinned_project: bool,
    activity: backend::ProjectActivity,
    project_sort: usize,
    project_reverse: bool,
    writes: usize,
    sort: usize,
    reverse: bool,
    num: usize,
    page_input: String,
    deps: HashSet<String>,
    selected: BTreeMap<String, String>,
    repo_filter: String,
    log_paused: bool,
    package_anchor: String,
    reveal_sources: bool,
    prompted_version: String,
    updating: bool,
    safe_updates: bool,
    show_incompatible: bool,
    beta: bool,
    resources: usize,
    filter: usize,
    dialog: Dialog,
    error: String,
    notice: String,
    busy: usize,
    scans: usize,
    scan: bool,
    dialog_epoch: u64,
    dirty: bool,
    visible: Vec<usize>,
    progress: Value,
}
pub struct Shelf {
    incoming: Option<std::sync::mpsc::Receiver<String>>,
    worker: Option<Worker>,
    data: Data,
    st: State,
    journal: Option<journal::Journal>,
    logo: TextureHandle,
    images: HashMap<String, Option<TextureHandle>>,
    tick: Instant,
    last_scan: Instant,
    next_check: Instant,
    launching: HashMap<String, Instant>,
    #[cfg(test)]
    launch_requests: Vec<std::process::Command>,
}
impl Shelf {
    pub fn new(ctx: &Context, first: String) -> Self {
        let mut app = Self::init(ctx, true);
        app.incoming = Some(links::listen(ctx.clone(), first));
        app
    }
    fn init(ctx: &Context, live: bool) -> Self {
        theme(ctx);
        let logo =
            ::image::load_from_memory(include_bytes!("../../vrc-get-gui/components/shelf.png"))
                .unwrap()
                .thumbnail(96, 96)
                .to_rgba8();
        let logo = ctx.load_texture(
            "shelf",
            ColorImage::from_rgba_unmultiplied(
                [logo.width() as usize, logo.height() as usize],
                logo.as_raw(),
            ),
            TextureOptions::LINEAR,
        );
        let mut app = Self {
            incoming: None,
            journal: live.then(journal::Journal::start),
            worker: live.then(|| Worker::start(ctx)),
            data: Data::default(),
            st: State {
                dirty: true,
                ..Default::default()
            },
            images: HashMap::new(),
            logo,
            tick: Instant::now(),
            last_scan: Instant::now(),
            launching: HashMap::new(),
            #[cfg(test)]
            launch_requests: Vec::new(),
            next_check: Instant::now() + Duration::from_secs(900),
        };
        if live {
            for op in [
                "preferences",
                "stars",
                "products",
                "storage_cached",
                "vpm_projects",
                "cached",
                "vpm_sources",
                "vpm_editors",
                "auto",
            ] {
                app.send(json!({"op":op}))
            }
        }
        app
    }
    fn mutating(q: &Value) -> bool {
        match s(q, "op") {
            "add" | "replace" | "remove" | "undo" => q.get("token").is_some(),
            "vpm_plan" => q.get("confirm").is_some(),
            "preferences" | "stars" => q.as_object().is_some_and(|o| o.len() > 1),
            "vpm_preview_repos" | "vpm_discover" | "vpm_editors" | "vpm_projects"
            | "vpm_packages" | "vpm_sources" | "vpm_templates" | "check" | "auto" | "cached"
            | "storage_cached" | "storage" | "products" | "versions" | "history" | "gallery"
            | "store" | "scan" => false,
            _ => true,
        }
    }
    fn send(&mut self, mut q: Value) {
        if let Some(w) = &self.worker {
            if self.st.updating {
                return;
            }
            if q["op"] == "install" {
                if self.st.busy > 0 || self.st.scan {
                    self.st.error = "Дождитесь завершения текущей операции".into();
                    return;
                }
                self.st.updating = true;
            }
            if matches!(
                s(&q, "op"),
                "scan" | "drop" | "pick" | "attach" | "detach" | "forget" | "drives"
            ) {
                if self.st.scan && q["op"] == "scan" {
                    self.st.notice = "Поиск уже выполняется".into();
                    return;
                }
                self.st.scans += 1;
                self.st.scan = true;
                self.last_scan = Instant::now()
            }
            if Self::mutating(&q) {
                self.st.writes += 1;
            }
            if s(&q, "op").starts_with("vpm_template")
                || matches!(
                    s(&q, "op"),
                    "versions"
                        | "add"
                        | "replace"
                        | "remove"
                        | "undo"
                        | "vpm_plan"
                        | "gallery"
                        | "store"
                        | "backup"
                        | "restore"
                        | "product"
                        | "vpm_star"
                        | "vpm_change_unity"
                        | "vpm_project_settings"
                        | "vpm_name"
                        | "vpm_config"
                        | "vpm_args"
                        | "vpm_editor"
                        | "vpm_add"
                        | "vpm_forget"
                        | "vpm_repo"
                        | "vpm_preview_repos"
                        | "vpm_export_repos"
                        | "vpm_import_repos"
                        | "vpm_builtin"
                        | "vpm_local"
                        | "vpm_reorder"
                        | "vpm_remove_source"
                        | "vpm_launch_defaults"
                        | "vpm_discover"
                        | "vpm_editor_add"
                        | "vpm_editor_remove"
                        | "create"
                        | "copy"
                )
            {
                q["_dialog"] = json!(self.st.dialog_epoch);
            }
            if q["op"] == "stars" {
                self.st.stars_pending += 1;
            }
            if q["op"] == "preferences" {
                self.st.prefs_pending += 1;
            }
            self.st.busy += 1;
            w.send(q)
        }
    }
    fn record(&mut self, entry: journal::Entry) {
        if let Some(j) = &self.journal {
            j.write(&entry);
        }
        if self.data.log.len() >= 500 {
            self.data.log.remove(0);
        }
        self.data.log.push(entry);
    }
    fn log(&mut self, msg: String) {
        self.record(journal::Entry::new(log::Level::Info, &msg))
    }
    fn fail(&mut self, msg: String) {
        self.record(journal::Entry::new(log::Level::Error, &msg));
        self.st.error = msg
    }
    fn popup(&mut self, k: &str, item: Value) {
        self.st.error.clear();
        self.st.dialog_epoch += 1;
        self.st.dialog = Dialog {
            kind: k.to_owned(),
            item,
            ..Default::default()
        }
    }
    fn import_step(&mut self, kind: &str, item: Value) {
        let prior = std::mem::take(&mut self.st.dialog);
        self.popup(kind, item);
        if matches!(
            prior.kind.as_str(),
            "Ассет" | "Добавить в проект" | "Удалить из проекта" | "Сравнить и заменить"
        ) {
            self.st.dialog.previous = Some(Box::new(prior));
        } else if prior.kind == "Изменения" {
            self.st.dialog.previous = prior.previous;
        }
    }
    fn import_back(&mut self) {
        if let Some(prior) = self.st.dialog.previous.take() {
            self.st.dialog_epoch += 1;
            self.st.error.clear();
            self.st.dialog = *prior;
        }
    }
    fn close(&mut self) {
        self.st.dialog_epoch += 1;
        self.st.dialog = Dialog::default()
    }
    fn drill_down(&mut self, page: usize) {
        let s = &mut self.st;
        let view = ReturnView {
            page: s.page,
            tab: s.tab,
            query: s.query.clone(),
            num: s.num,
            project: s.project.clone(),
            pinned: s.pinned_project,
            deps: s.deps.clone(),
            filter: s.filter,
            repo: s.repo_filter.clone(),
            reveal: s.reveal_sources,
        };
        s.returns.push(view);
        self.reset_view(page);
    }
    fn back(&mut self) {
        let Some(view) = self.st.returns.pop() else {
            self.go(0);
            return;
        };
        self.reset_view(view.page);
        self.st.tab = view.tab;
        self.st.query = view.query;
        self.st.num = view.num;
        self.st.deps = view.deps;
        self.st.filter = view.filter;
        self.st.repo_filter = view.repo;
        self.st.reveal_sources = view.reveal;
        if self.data.projects.iter().any(|p| p["path"] == view.project) {
            if self.st.project != view.project {
                self.data.history.clear();
                self.data.backups.clear();
            }
            self.st.project = view.project;
            self.st.pinned_project = view.pinned;
        } else if view.page == 5 {
            self.back();
            return;
        } else {
            self.st.pinned_project = false;
        }
        if view.page == 5 {
            self.data.packages.clear();
            self.packages(false);
        } else {
            self.load_tab()
        }
    }
    fn go(&mut self, page: usize) {
        self.st.returns.clear();
        self.reset_view(page)
    }
    fn reset_view(&mut self, page: usize) {
        self.st.deps.clear();
        if page != 1 {
            self.st.pinned_project = false;
        }
        self.st.page = page;
        self.st.query.clear();
        self.st.filter = 0;
        self.st.repo_filter.clear();
        self.st.package_anchor.clear();
        self.st.reveal_sources = false;
        self.st.selected.clear();
        self.st.num = 0;
        self.st.page_input.clear();
        self.st.dirty = true;
        self.st.notice.clear();
        self.st.error.clear();
        self.close()
    }
    fn tab(&mut self, tab: usize) {
        if self.st.page == 1 && tab < 6 && self.st.pinned_project {
            self.reset_view(1)
        } else {
            self.go(1)
        }
        self.st.tab = tab;
        if tab >= 6 {
            self.st.pinned_project = false;
        }
        self.load_tab()
    }
    fn load_tab(&mut self) {
        if !self.st.project.is_empty() && self.st.page == 1 && self.st.tab >= 7 {
            self.send(json!({"op":if self.st.tab==7{"history"}else{"versions"},"project":self.st.project,"vcc":self.data.db["backup"]}))
        }
    }
    fn sort_recent(&mut self) {
        let activity = &self.st.activity;
        self.data.projects.sort_by_cached_key(|p| {
            let k = norm(s(p, "path"));
            std::cmp::Reverse((
                activity.active.contains_key(&k),
                activity.opened.get(&k).copied(),
                p["date"].as_i64(),
            ))
        });
    }
    fn merge(&mut self) {
        let mut seen = HashSet::new();
        self.data.projects = arr(&self.data.db, "projects")
            .iter()
            .chain(arr(&self.data.catalog, "projects"))
            .filter(|p| seen.insert(norm(s(p, "path"))))
            .cloned()
            .collect();
        if let Some(worker) = &self.worker {
            let _ = worker.watch_projects.send(
                self.data
                    .projects
                    .iter()
                    .map(|p| s(p, "path").to_owned())
                    .collect(),
            );
        }
        self.sort_recent();
        if !self
            .data
            .projects
            .iter()
            .any(|p| s(p, "path") == self.st.project)
        {
            self.st.pinned_project = false;
            self.st.project = self
                .data
                .projects
                .first()
                .map(|p| s(p, "path").to_owned())
                .unwrap_or_default();
            self.data.history.clear();
            self.data.backups.clear();
        }
        self.st.dirty = true;
    }
    fn usage(&mut self) {
        self.send(json!({"op":"storage","paths":self.data.projects.iter().map(|p|s(p,"path")).collect::<Vec<_>>()}))
    }
    fn response(&mut self, ctx: &Context, q: Value, result: Result<Value, String>) {
        if Self::mutating(&q) {
            self.st.writes = self.st.writes.saturating_sub(1);
        }
        self.st.busy = self.st.busy.saturating_sub(1);
        if q["op"] == "install" {
            self.st.updating = false;
        }
        if q["op"] == "stars" {
            self.st.stars_pending = self.st.stars_pending.saturating_sub(1);
            if self.st.stars_pending > 0 && result.is_ok() {
                return;
            }
            if result.is_err() && Self::mutating(&q) && self.st.stars_pending == 0 {
                self.send(json!({"op":"stars"}));
            }
        }
        if q["op"] == "preferences" {
            self.st.prefs_pending = self.st.prefs_pending.saturating_sub(1);
            if self.st.prefs_pending > 0 && result.is_ok() {
                return;
            }
            if result.is_err() && Self::mutating(&q) && self.st.prefs_pending == 0 {
                self.send(json!({"op":"preferences"}));
            }
        }
        let op = s(&q, "op");
        if matches!(
            op,
            "scan" | "drop" | "pick" | "detach" | "attach" | "drives" | "forget"
        ) {
            self.st.scans = self.st.scans.saturating_sub(1);
            self.st.scan = self.st.scans > 0;
        }
        let current = q["_dialog"]
            .as_u64()
            .is_none_or(|n| n == self.st.dialog_epoch);
        if !current
            && (matches!(op, "store" | "gallery" | "vpm_preview_repos")
                || matches!(op, "add" | "remove" | "replace" | "undo" | "vpm_plan")
                    && !Self::mutating(&q))
        {
            return;
        }
        let r = match result {
            Ok(r) => r,
            Err(e) => {
                if op == "versions" && q["modal"] == true {
                    if !current {
                        return;
                    }
                    self.st.dialog.backup_status.clear();
                }
                self.fail(e);
                return;
            }
        };
        let event = match op {
            "cached" => "Каталог загружен",
            "scan" => "Поиск завершён",
            "vpm_projects" => "Проекты загружены",
            "vpm_packages" => "Пакеты загружены",
            "backup" => "Бекап сохранён",
            "restore" => "Копия восстановлена",
            "add" | "remove" | "replace" | "undo" if q.get("token").is_none() => {
                "Проверен состав изменений"
            }
            "add" => "Ассет добавлен",
            "replace" => "Ассет переимпортирован",
            "remove" => "Ассет удалён",
            "undo" => "Изменения отменены",
            "vpm_plan" if q.get("confirm").is_none() => "Проверены зависимости",
            "vpm_change_unity" => "Версия Unity изменена",
            "vpm_plan" => "Пакеты изменены",
            "attach" | "pick" | "drop" | "drives" => "Каталог обновлён",
            "storage" => "Размеры пересчитаны",
            "vpm_sources" => "Источники загружены",
            _ => "",
        };
        if !event.is_empty() {
            let detail = match op {
                "scan" | "attach" | "pick" | "drop" | "drives" => format!(
                    "{} проектов · {} ассетов",
                    arr(&r, "projects").len(),
                    arr(&r, "items").len()
                ),
                "add" | "replace" | "remove" | "backup" | "restore" | "vpm_plan" => {
                    Path::new(s(&q, "project"))
                        .file_name()
                        .and_then(|v| v.to_str())
                        .unwrap_or_default()
                        .to_owned()
                }
                _ => String::new(),
            };
            self.log(if detail.is_empty() {
                event.into()
            } else {
                format!("{event} · {detail}")
            });
            if !arr(&r, "warnings").is_empty() {
                self.record(journal::Entry::new(
                    log::Level::Warn,
                    &format!(
                        "При проверке пропущено файлов · {}. См. Ассеты → Ошибки",
                        arr(&r, "warnings").len()
                    ),
                ));
            }
        }
        self.st.dirty = true;
        match op {
            "create" | "copy" => {
                if current {
                    self.close();
                }
                self.st.notice = format!("Проект создан · {}", s(&r, "path"));
                self.send(json!({"op":"vpm_add","paths":[r["path"]]}))
            }
            "vpm_change_unity" => {
                if current {
                    self.close();
                }
                self.st.notice = format!("Unity {} · {}", s(&r, "version"), s(&r, "path"));
                self.send(json!({"op":"vpm_projects"}));
                if self.st.page == 5 && self.st.project == s(&r, "path") {
                    self.st.selected.clear();
                    self.packages(false);
                }
            }
            "vpm_projects" => {
                self.st.beta = r["beta"] == true;
                self.data.db = r;
                self.merge()
            }
            "vpm_editor_add" | "vpm_editor_remove" => {
                if current {
                    self.close();
                }
                self.send(json!({"op":"vpm_editors"}))
            }
            "vpm_discover" => {
                if current {
                    let list = r
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|v| {
                            !self
                                .data
                                .editors
                                .iter()
                                .any(|e| norm(s(e, "path")) == norm(s(v, "path")))
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    self.popup("Редакторы из Unity Hub", json!(list))
                }
            }
            "vpm_launch_defaults" => {
                self.data.db["launch"] = r;
                if current {
                    self.close()
                }
                self.st.notice = "Параметры запуска сохранены".into();
            }
            "vpm_editors" => {
                self.data.editors = r.as_array().cloned().unwrap_or_default();
                self.template_request(json!({"op":"vpm_templates"}))
            }
            op if op.starts_with("vpm_template") => {
                self.data.templates = r;
                if current && matches!(op, "vpm_template_save" | "vpm_template_remove") {
                    self.close();
                }
                if op != "vpm_templates" && op != "vpm_template_star" {
                    self.st.notice = "Шаблоны обновлены".into();
                }
            }
            "vpm_sources" => self.data.repos = r,
            "vpm_preview_repos" => {
                if current {
                    self.popup("Импорт репозиториев", r);
                    self.st.dialog.request = q.clone();
                }
            }
            "vpm_export_repos" => {
                if current {
                    self.close();
                    self.st.notice = "Список сохранён".into()
                }
            }
            "vpm_builtin" | "vpm_import_repos" | "vpm_repo" | "vpm_local" | "vpm_reorder"
            | "vpm_remove_source" => {
                if current {
                    self.close();
                }
                self.send(json!({"op":"vpm_sources"}))
            }
            "vpm_packages" => {
                if q["project"] == self.st.project {
                    if q["refresh"] == true && !self.st.selected.is_empty() {
                        self.st.selected.clear();
                        self.st.notice = "Список обновлён. Выберите версии заново.".into();
                    }
                    self.data.packages = r.as_array().cloned().unwrap_or_default()
                }
            }
            "vpm_plan" => {
                if q["confirm"].is_null() {
                    self.popup("VPM", Value::Null);
                    self.st.dialog.plan = r;
                    self.st.dialog.request = q
                } else {
                    if current {
                        self.close();
                    }
                    if q["mode"] == "migrate" {
                        if let Some(dest) = r["dest"].as_str() {
                            self.st.notice = format!("Копия с VPM создана · {dest}");
                            self.send(json!({"op":"vpm_add","paths":[dest]}));
                        } else {
                            self.st.notice = "Проект переведён на VPM".into();
                            self.send(json!({"op":"vpm_projects"}));
                        }
                        return;
                    }
                    if q["project"] != self.st.project {
                        return;
                    }
                    self.st.selected.clear();
                    self.st.notice = "Изменения применены".into();
                    self.packages(false)
                }
            }
            "vpm_add"
            | "vpm_forget"
            | "vpm_project_settings"
            | "vpm_name"
            | "vpm_star"
            | "vpm_config"
            | "vpm_editor"
            | "vpm_args"
            | "vpm_opened" => {
                if current && op != "vpm_opened" {
                    self.close();
                }
                self.send(json!({"op":"vpm_projects"}))
            }
            "auto" | "check" | "install" | "download" => {
                if r["installing"] == true {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
                if op == "install" && r["installing"] != true {
                    self.st.error = r["failure"]
                        .as_str()
                        .unwrap_or("Эта версия уже недоступна. Проверьте обновления снова.")
                        .into();
                }
                let wait = if r["failure"].is_string() { 900 } else { 3600 };
                self.next_check = Instant::now() + Duration::from_secs(wait);
                self.data.updates = r
            }
            "cached" | "scan" | "attach" | "detach" | "pick" | "drop" | "hide" | "unhide"
            | "forget" | "drives" => {
                self.data.catalog = r;
                if op == "cached"
                    && self.data.prefs["watch"] == true
                    && Self::has_locations(&self.data.catalog)
                {
                    self.send(json!({"op":"scan"}));
                }
                self.merge();
                if op != "cached" || self.data.storage["sizes"].is_null() {
                    self.usage()
                }
                if matches!(op, "attach" | "drop" | "drives")
                    && self.data.prefs["syncProjects"] == true
                {
                    self.register_all()
                }
                if op == "cached"
                    && self.st.dialog.kind.is_empty()
                    && !Self::has_locations(&self.data.catalog)
                    && self.data.catalog["availableDrives"].is_array()
                    && self.data.prefs["setupSkipped"] != true
                {
                    self.start_setup();
                }
                if matches!(op, "attach" | "drives" | "drop") {
                    self.st.notice = format!(
                        "Поиск завершён · Проектов в библиотеке {} · Ассетов {}",
                        self.data.projects.len(),
                        arr(&self.data.catalog, "items").len()
                    );
                }
            }
            "preferences" => {
                self.st.grid = r["listView"] == false;
                self.st.project_grid = r["projectGrid"] == true;
                self.data.prefs = r
            }
            "storage_cached" | "storage" => self.data.storage = r,
            "stars" => {
                self.data.stars = r
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect()
            }
            "products" | "product" => {
                self.data.products = r;
                if op == "product" {
                    self.images.clear();
                    if current {
                        self.close()
                    }
                }
            }
            "store" if q["query"] == self.st.dialog.extra => {
                self.st.dialog.hits = r.as_array().cloned().unwrap_or_default();
                self.st.dialog.request = q;
            }
            "store" => {}
            "gallery" => {
                let image = backend::decode(s(&r, "image"))
                    .map(|v| ctx.load_texture("gallery", v, TextureOptions::LINEAR));
                self.images.insert("@shot".into(), image);
                if r["image"].is_null() {
                    self.fail("Снимков проекта нет".into())
                }
                self.st.dialog.shot = r
            }
            "set_art" | "pin" => {
                self.images.clear();
                self.st.dialog.shot = Value::Null;
                self.st.notice = "Обложка обновлена".into()
            }
            "versions" if q["modal"] == true => {
                if current
                    && self.st.dialog.kind == "Бекапы"
                    && self.st.dialog.item["path"] == q["project"]
                {
                    self.st.dialog.versions = r.as_array().cloned().unwrap_or_default();
                    self.st.dialog.backup_status.clear();
                }
            }
            "versions" | "history" => {
                if q["project"] == self.st.project {
                    let rows = r.as_array().cloned().unwrap_or_default();
                    if op == "versions" {
                        self.data.backups = rows
                    } else {
                        self.data.history = rows
                    }
                }
            }
            "backup" | "restore" => {
                let message = if op == "backup" {
                    format!(
                        "Бекап создан · {}",
                        bytes(r["bytes"].as_u64().unwrap_or_default())
                    )
                } else {
                    format!("Восстановлено · {}", s(&r, "path"))
                };
                if current
                    && self.st.dialog.kind == "Бекапы"
                    && self.st.dialog.item["path"] == q["project"]
                {
                    self.st.dialog.selected_backup = None;
                    if op == "backup" {
                        self.st.dialog.restored.clear();
                        self.st.dialog.extra = message;
                        self.reload_backups();
                    } else {
                        self.st.dialog.restored = s(&r, "path").into();
                        self.st.dialog.extra.clear();
                    }
                } else {
                    if current && self.st.dialog.kind == "Восстановить копию" {
                        self.close();
                    }
                    self.st.notice = message;
                }
                if q["project"] == self.st.project && self.st.page == 1 && self.st.tab == 8 {
                    self.load_tab()
                }
            }
            "add" | "replace" | "remove" | "undo" => {
                if q["token"].is_null() {
                    self.import_step("Изменения", Value::Null);
                    self.st.dialog.plan = r;
                    self.st.dialog.request = q
                } else {
                    if current {
                        self.close();
                    }
                    self.st.notice = format!("Изменено файлов · {}", r["count"]);
                    if current
                        && matches!(op, "add" | "replace")
                        && self.data.prefs["launchImport"] == true
                        && let Some(p) = self
                            .data
                            .projects
                            .iter()
                            .find(|p| p["path"] == q["project"])
                    {
                        self.popup("Запуск Unity", p.clone())
                    }
                    self.load_tab()
                }
            }
            _ => {}
        }
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(activity) = self
            .worker
            .as_ref()
            .and_then(|w| w.activity.try_iter().last())
        {
            self.st.activity = activity;
            self.sort_recent();
        }
        for _ in 0..64 {
            let Some(entry) = self.journal.as_ref().and_then(|j| j.events.try_recv().ok()) else {
                break;
            };
            self.record(entry);
        }
        if self.st.dialog.kind.is_empty()
            && self.st.writes == 0
            && let Some(input) = self
                .incoming
                .as_ref()
                .and_then(|inbox| inbox.try_recv().ok())
        {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            if let Some(q) = links::parse(&input) {
                self.go(2);
                if q["op"] == "vpm_template_save" {
                    self.st.resources = 2;
                    self.popup("Импорт шаблона", q);
                } else {
                    self.st.resources = 0;
                    self.popup("Проверка источника", Value::Null);
                    self.send(q);
                }
            } else if !input.is_empty() {
                self.fail("Не удалось распознать ссылку или файл".into());
            }
        }
        for _ in 0..16 {
            let Some((q, r)) = self.worker.as_ref().and_then(|w| w.events.try_recv().ok()) else {
                break;
            };
            self.response(ctx, q, r)
        }
        if let Some(w) = &self.worker {
            for _ in 0..12 {
                let Ok((key, image)) = w.images.try_recv() else {
                    break;
                };
                self.images.insert(
                    key.clone(),
                    image.map(|v| ctx.load_texture(key, v, TextureOptions::LINEAR)),
                );
            }
            if self.tick.elapsed() > Duration::from_millis(450) {
                self.tick = Instant::now();
                if self.st.scan {
                    self.st.progress = read(w.home.join("scanning.json"))
                }
            }
            if self.st.scan {
                ctx.request_repaint_after(Duration::from_millis(400))
            }
            if self.data.prefs["watch"] == true
                && Self::has_locations(&self.data.catalog)
                && self.last_scan.elapsed() > Duration::from_secs(300)
                && self.st.page == 1
                && self.st.busy == 0
                && self.st.dialog.kind.is_empty()
            {
                self.send(json!({"op":"scan"}))
            }
            ctx.request_repaint_after(Duration::from_secs(2))
        }
    }
    fn picture(&mut self, ui: &mut Ui, r: &Value, project: bool, size: Vec2) -> bool {
        let key = if project { s(r, "path") } else { s(r, "sha") };
        if !key.is_empty()
            && !self.images.contains_key(key)
            && let Some(w) = &self.worker
        {
            if self.images.len() > 280 {
                self.images.clear()
            }
            self.images.insert(key.to_owned(), None);
            w.image(
                key.into(),
                if project {
                    json!({"op":"art","project":key})
                } else {
                    json!({"op":"art","sha":key,"package":r["path"]})
                },
            )
        }
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        ui.painter().rect_filled(rect, 9., palette(ui).panel);
        if let Some(Some(t)) = self.images.get(key) {
            let source = t.size_vec2();
            let scale = (size.x / source.x).min(size.y / source.y);
            Image::new(t)
                .corner_radius(8)
                .paint_at(ui, Rect::from_center_size(rect.center(), source * scale));
        } else {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                if project { ic::STACK } else { ic::CUBE },
                FontId::proportional(26.),
                palette(ui).pur,
            );
        }
        let hit = ui
            .interact(rect, ui.auto_id_with(("thumbnail", key)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if hit.hovered() {
            ui.painter().rect_stroke(
                rect,
                9.,
                Stroke::new(1.5_f32, palette(ui).pur),
                StrokeKind::Inside,
            );
        }
        hit.clicked()
    }
    fn open(&mut self, p: &str) {
        if self.worker.is_some()
            && let Err(e) = open::that(p)
        {
            self.fail(e.to_string())
        }
    }
    fn folder(&mut self, file: &str) {
        if let Some(p) = Path::new(file).parent() {
            self.open(&p.to_string_lossy())
        }
    }
    fn preference(&mut self, key: &str, v: bool) {
        if key == "listView" {
            self.st.grid = !v;
        }
        if key == "projectGrid" {
            self.st.project_grid = v;
        }
        self.data.prefs[key] = json!(v);
        self.send(json!({"op":"preferences",(key):v}));
        self.st.dirty = true;
    }
}
impl Shelf {
    fn appearance_value(&self, k: &str) -> &Value {
        self.data
            .prefs
            .get(k)
            .unwrap_or(&self.data.db["appearance"][k])
    }
    fn compact(&self) -> bool {
        self.appearance_value("guiCompact") == true
    }
    fn home_page(&mut self, ctx: &Context) {
        self.poll(ctx);
        if self.st.busy == 0 && !self.st.scan && self.st.dialog.kind.is_empty() {
            if self.worker.is_some() && Instant::now() >= self.next_check {
                self.next_check = Instant::now() + Duration::from_secs(900);
                self.send(json!({"op":"auto"}));
            } else if cfg!(windows)
                && let Some(v) = self.data.updates["available"].as_str().map(str::to_owned)
                && v != self.st.prompted_version
                && self.data.updates["failure"].is_null()
                && self.data.updates["installing"] != true
            {
                self.st.prompted_version = v.clone();
                self.popup("Обновить Shelf", json!(v));
            }
        }
        let light = match self.appearance_value("theme").as_str() {
            Some("light") => true,
            Some("system") => ctx.system_theme() == Some(Theme::Light),
            _ => false,
        };
        let appearance = (
            light,
            self.compact(),
            self.appearance_value("guiAnimation") != false,
        );
        if self.st.appearance != Some(appearance) || ctx.style().visuals.dark_mode == light {
            apply_appearance(ctx, light, appearance.1, appearance.2);
            self.st.appearance = Some(appearance);
        }
        let colors = if light { LIGHT } else { DARK };
        let win = ctx.content_rect().size();
        let zoom = ctx.zoom_factor();
        let limit = (win.x * zoom / 860.).min(win.y * zoom / 560.).max(0.85);
        let wanted = self.data.prefs["zoom"]
            .as_u64()
            .filter(|n| matches!(n, 85 | 100 | 115 | 125 | 150))
            .map_or(zoom, |n| n as f32 / 100.);
        if (zoom - wanted.min(limit)).abs() > 0.01 {
            ctx.set_zoom_factor(wanted.min(limit));
        }
        let blocked = !self.st.dialog.kind.is_empty();
        if !blocked
            && !self.st.returns.is_empty()
            && ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft))
        {
            self.back()
        }
        if !blocked && ctx.input(|i| !i.raw.dropped_files.is_empty()) {
            let paths: Vec<_> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|r| r.path.clone())
                    .collect()
            });
            if !paths.is_empty() {
                self.tab(0);
                self.send(json!({"op":"drop","paths":paths}))
            }
        }
        let narrow = ctx.content_rect().width() < 980.;
        SidePanel::left("sidebar")
            .show_separator_line(false)
            .exact_width(if narrow { 86. } else { 217. })
            .resizable(false)
            .frame(Frame::new().fill(colors.bg).inner_margin(Margin {
                left: 12,
                right: 8,
                top: 12,
                bottom: 12,
            }))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(shade(ui, Color32::from_rgb(19, 20, 33), colors.card))
                    .inner_margin(12)
                    .corner_radius(13)
                    .stroke(Stroke::new(1_f32, colors.line))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        ui.add_space(8.);
                        ui.horizontal(|ui| {
                            ui.image((self.logo.id(), vec2(34., 34.)));
                            if !narrow {
                                ui.label(RichText::new("VRC Shelf").size(21.).strong());
                            }
                        });
                        ui.add_space(27.);
                        for (i, (symbol, name)) in NAV.iter().enumerate() {
                            let active = self.st.page == i || self.st.page == 5 && i == 0;
                            let rect = ui.allocate_exact_size(
                                vec2(ui.available_width() - 2., 39.),
                                Sense::click(),
                            );
                            let (rect, response) = rect;
                            if active || response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    9.,
                                    if response.is_pointer_button_down_on() {
                                        shade(
                                            ui,
                                            Color32::from_rgb(78, 56, 131),
                                            Color32::from_rgb(198, 180, 246),
                                        )
                                    } else if response.hovered() {
                                        shade(
                                            ui,
                                            Color32::from_rgb(62, 49, 98),
                                            Color32::from_rgb(218, 205, 253),
                                        )
                                    } else {
                                        colors.soft
                                    },
                                );
                            }
                            let color = if active { colors.pur } else { colors.fg };
                            ui.painter().text(
                                rect.left_center() + vec2(19., 0.),
                                Align2::CENTER_CENTER,
                                *symbol,
                                FontId::proportional(21.),
                                color,
                            );
                            if !narrow {
                                ui.painter().text(
                                    rect.left_center() + vec2(39., 0.),
                                    Align2::LEFT_CENTER,
                                    *name,
                                    FontId::proportional(15.),
                                    color,
                                );
                            }
                            if response
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(*name)
                                .clicked()
                            {
                                self.go(i);
                                if i == 1 {
                                    self.load_tab();
                                }
                                if i == 2 {
                                    self.send(json!({"op":"vpm_sources"}));
                                    self.template_request(json!({"op":"vpm_templates"}));
                                }
                            }
                        }
                        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                            if icon(
                                ui,
                                if narrow {
                                    ic::INFO
                                } else {
                                    concat!("VRC Shelf ", env!("CARGO_PKG_VERSION"))
                                },
                                "Скопировать версию",
                                0,
                            ) {
                                ctx.copy_text(
                                    concat!("VRC Shelf ", env!("CARGO_PKG_VERSION")).into(),
                                );
                                self.st.notice = "Версия скопирована".into();
                            }
                            if self.data.updates["available"].is_string()
                                && action(ui, ic::DOWNLOAD, 4)
                            {
                                self.go(3)
                            }
                        });
                    });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(colors.bg).inner_margin(12))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(colors.card)
                    .inner_margin(9)
                    .corner_radius(12)
                    .stroke(Stroke::new(1_f32, colors.line))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let title = if self.st.page == 5 {
                                "Пакеты"
                            } else {
                                NAV[self.st.page].1
                            };
                            ui.heading(RichText::new(title).strong().size(23.));
                            if self.st.page == 0
                                && icon(ui, ic::ARROWS_CLOCKWISE, "Обновить список", 0)
                            {
                                self.send(json!({"op":"vpm_projects"}));
                                self.usage();
                            }
                            if matches!(self.st.page, 0 | 1 | 2 | 4 | 5) {
                                let hint = match self.st.page {
                                    0 => "Название или путь проекта",
                                    1 if self.st.tab == 7 => "Пакет, операция или дата",
                                    1 => "Название, автор или путь",
                                    _ => "Поиск",
                                };
                                let search = ui.add(
                                    TextEdit::singleline(&mut self.st.query)
                                        .desired_width(
                                            (ui.available_width()
                                                - if self.st.page == 0 {
                                                    if narrow { 393. } else { 533. }
                                                } else if self.st.page == 1 {
                                                    if narrow { 312. } else { 507. }
                                                } else {
                                                    260.
                                                })
                                            .clamp(95., 560.),
                                        )
                                        .hint_text(format!("{}  {hint}", ic::MAGNIFYING_GLASS))
                                        .margin(Margin::symmetric(10, 8)),
                                );
                                if !blocked
                                    && ctx.input(|i| {
                                        i.modifiers.command
                                            && (i.key_pressed(Key::K) || i.key_pressed(Key::F))
                                    })
                                {
                                    search.request_focus()
                                }
                                if search.changed() {
                                    self.st.num = 0;
                                    self.st.dirty = true
                                }
                            }
                            right(ui, |ui| {
                                match self.st.page {
                                    0 => {
                                        let gap = ui.spacing().item_spacing.x;
                                        ui.spacing_mut().item_spacing.x = 10.;
                                        let more = btn(ui, ic::CARET_DOWN, 2)
                                            .on_hover_text("Добавить существующий проект");
                                        Popup::menu(&more).show(|ui| {
                                            if menu_item(
                                                ui,
                                                ic::FOLDER_OPEN,
                                                "Добавить существующий проект",
                                                false,
                                            ) {
                                                ui.close();
                                                if self.worker.is_some()
                                                    && let Some(p) =
                                                        rfd::FileDialog::new().pick_folder()
                                                {
                                                    self.send(json!({"op":"vpm_add","paths":[p]}));
                                                }
                                            }
                                        });
                                        if action(
                                            ui,
                                            if narrow {
                                                "Создать проект"
                                            } else {
                                                "Создать новый проект"
                                            },
                                            1,
                                        ) {
                                            self.new_project()
                                        }
                                        ui.add_space(6.);
                                        ui.spacing_mut().item_spacing.x = gap.max(12.);
                                        if action(ui, "Диски и папки", 0) {
                                            self.storage()
                                        }
                                        let grid = self.st.project_grid;
                                        let view = if grid {
                                            format!("{}  Плитки", ic::SQUARES_FOUR)
                                        } else {
                                            format!("{}  Список", ic::LIST)
                                        };
                                        if icon(
                                            ui,
                                            if narrow {
                                                if grid { ic::SQUARES_FOUR } else { ic::LIST }
                                            } else {
                                                &view
                                            },
                                            "Переключить вид",
                                            0,
                                        ) {
                                            self.st.project_grid = !grid;
                                            self.preference("projectGrid", !grid);
                                        }
                                    }
                                    1 => {
                                        if action(
                                            ui,
                                            if narrow {
                                                "+  Добавить"
                                            } else {
                                                "+  Добавить в библиотеку"
                                            },
                                            1,
                                        ) && self.worker.is_some()
                                        {
                                            self.pick()
                                        }
                                        if icon(
                                            ui,
                                            if narrow {
                                                ic::HARD_DRIVE
                                            } else {
                                                "Диски и папки"
                                            },
                                            "Диски и папки",
                                            0,
                                        ) {
                                            self.storage()
                                        }
                                        if icon(ui, ic::GEAR, "Настройки библиотеки", 0)
                                        {
                                            self.popup("Настройки библиотеки", Value::Null)
                                        }
                                        if icon(ui, ic::ARROWS_CLOCKWISE, "Обновить каталог", 0)
                                        {
                                            self.send(json!({"op":"scan"}))
                                        }
                                    }
                                    2 => {
                                        self.resource_actions(ui);
                                    }
                                    5 => {
                                        if icon(ui, ic::ARROW_LEFT, "Назад · Alt + ←", 2) {
                                            self.back()
                                        }
                                        if icon(ui, ic::ARROWS_CLOCKWISE, "Проверить обновления", 0)
                                        {
                                            self.packages(true)
                                        }
                                    }
                                    _ => {}
                                }
                                if self.st.busy > 0 {
                                    ui.spinner();
                                }
                            });
                        });
                    });
                ui.add_space(3.);
                if self.st.scan {
                    ui.horizontal(|ui| {
                        small(
                            ui,
                            format!(
                                "Поиск · {} файлов · {} проектов",
                                self.st.progress["files"].as_u64().unwrap_or_default(),
                                self.st.progress["projects"].as_u64().unwrap_or_default()
                            ),
                        );
                        if action(ui, "Остановить", 4)
                            && let Some(w) = &self.worker
                        {
                            w.cancel()
                        }
                    });
                }
                if !self.st.error.is_empty() && !blocked {
                    ui.horizontal_wrapped(|ui| {
                        if action(ui, ic::X, 3) {
                            self.st.error.clear()
                        }
                        ui.colored_label(colors.red, &self.st.error);
                    });
                }
                if !self.st.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if action(ui, ic::X, 4) {
                            self.st.notice.clear()
                        }
                        ui.colored_label(colors.green, &self.st.notice);
                    });
                }
                match self.st.page {
                    0 => self.projects(ui),
                    1 => self.library(ui),
                    2 => self.sources(ui),
                    3 => self.settings(ui),
                    4 => self.logs(ui),
                    _ => self.package_page(ui),
                }
            });
        if !self.st.dialog.kind.is_empty() {
            self.dialog(ctx)
        }
    }
    fn storage(&mut self) {
        self.popup("Диски и папки", Value::Null);
        self.usage()
    }
    fn select_project(&mut self, ui: &mut Ui) {
        let old = self.st.project.clone();
        let current = self
            .data
            .projects
            .iter()
            .find(|p| p["path"] == old)
            .map(|p| s(p, "name"))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| leaf(&old));
        ComboBox::from_id_salt("project")
            .width(275.)
            .truncate()
            .selected_text(if old.is_empty() {
                "Выберите проект"
            } else {
                current
            })
            .show_ui(ui, |ui| {
                ui.set_max_width(450.);
                for p in &self.data.projects {
                    let path = s(p, "path");
                    ui.selectable_value(&mut self.st.project, path.to_owned(), s(p, "name"))
                        .on_hover_text(path);
                }
            });
        if old != self.st.project {
            self.data.history.clear();
            self.data.backups.clear();
            self.load_tab()
        }
    }
    fn register_all(&mut self) {
        let paths: Vec<_> = self
            .data
            .projects
            .iter()
            .filter(|p| p["registered"] != true)
            .map(|p| s(p, "path"))
            .collect();
        if !paths.is_empty() {
            self.send(json!({"op":"vpm_add","paths":paths}))
        }
    }
    fn pager(&mut self, ui: &mut Ui, total: usize, per: usize) {
        let pages = total.div_ceil(per).max(1);
        self.st.num = self.st.num.min(pages - 1);
        ui.horizontal(|ui| {
            small(ui, format!("Всего · {total}"));
            right(ui, |ui| {
                let next = self.st.num + 1 < pages;
                let prev = self.st.num > 0;
                let arrow = |ui: &mut Ui, enabled: bool, glyph: &str, hint: &str| {
                    ui.add_enabled_ui(enabled, |ui| icon(ui, glyph, hint, 0))
                        .inner
                };
                if arrow(ui, next, ic::CARET_DOUBLE_RIGHT, "Последняя страница") {
                    self.st.num = pages - 1
                }
                if arrow(ui, next, ic::CARET_RIGHT, "Следующая страница") {
                    self.st.num = (self.st.num + 1).min(pages - 1)
                }
                ui.add_sized([64., 34.], Label::new(format!("из {pages}")));
                let id = ui.make_persistent_id("library-page");
                let focused = ui.memory(|m| m.has_focus(id));
                if !focused {
                    self.st.page_input = (self.st.num + 1).to_string();
                }
                let field = ui
                    .add_sized(
                        [60., 34.],
                        TextEdit::singleline(&mut self.st.page_input)
                            .id(id)
                            .horizontal_align(Align::Center)
                            .vertical_align(Align::Center)
                            .char_limit(7),
                    )
                    .on_hover_text("Введите номер и нажмите Enter");
                if field.gained_focus() {
                    if let Some(mut state) = TextEdit::load_state(ui.ctx(), id) {
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(self.st.page_input.chars().count()),
                            )));
                        state.store(ui.ctx(), id);
                    }
                }
                if field.lost_focus() {
                    if !ui.input(|i| i.key_pressed(Key::Escape))
                        && let Ok(n) = self.st.page_input.trim().parse::<usize>()
                    {
                        self.st.num = n.clamp(1, pages) - 1;
                    }
                    self.st.page_input = (self.st.num + 1).to_string();
                }
                if arrow(ui, prev, ic::CARET_LEFT, "Предыдущая страница") {
                    self.st.num = self.st.num.saturating_sub(1)
                }
                if arrow(ui, prev, ic::CARET_DOUBLE_LEFT, "Первая страница") {
                    self.st.num = 0
                }
            });
        });
    }
}
impl eframe::App for Shelf {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.st.writes > 0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.st.notice = "Идёт запись. Дождитесь завершения операции.".into();
        }
        self.home_page(ctx)
    }
}

#[cfg(test)]
mod tests;
