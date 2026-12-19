// SPDX-License-Identifier: MPL-2.0
use super::*;
fn project_columns(width: f32) -> [(usize, &'static str, f32); 5] {
    let ty = if width >= 1000. { 99. } else { 0. };
    let version = if width >= 720. { 112. } else { 0. };
    let created = if width >= 1240. { 120. } else { 0. };
    let modified = if width >= 690. { 133. } else { 0. };
    let actions = if width < 805. { 208. } else { 340. };
    [
        (
            1,
            "Название",
            (width - 62. - ty - version - created - modified - actions).max(190.),
        ),
        (2, "Тип", ty),
        (3, "Unity", version),
        (4, "Создан", created),
        (5, "Открытие", modified),
    ]
}
fn package_check(ui: &mut Ui, checked: &mut bool, mixed: bool, enabled: bool) -> Response {
    let c = palette(ui);
    let (area, mut r) = ui.allocate_exact_size(
        vec2(32., 36.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled && r.clicked() {
        *checked = !*checked;
        r.mark_changed();
    }
    let rect = Rect::from_center_size(area.center(), vec2(18., 18.));
    let active = *checked || mixed;
    let hover = enabled && (r.hovered() || r.has_focus());
    let stroke = if !enabled {
        c.line
    } else if hover || active {
        c.pur
    } else {
        c.sub.gamma_multiply(0.65)
    };
    if hover {
        ui.painter().rect_filled(rect.expand(5.), 8., c.soft);
    }
    ui.painter().rect(
        rect,
        4.,
        if active { c.pur } else { c.bg },
        Stroke::new(1.3_f32, stroke),
        StrokeKind::Inside,
    );
    if active {
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            if mixed { ic::MINUS } else { ic::CHECK },
            FontId::proportional(16.),
            c.bg,
        );
    }
    if enabled {
        r.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        r
    }
}

impl Shelf {
    pub(super) fn new_project(&mut self) {
        let base = s(&self.data.db, "default").to_owned();
        let version = self
            .data
            .editors
            .first()
            .map(|r| s(r, "version"))
            .unwrap_or("")
            .to_owned();
        self.popup("Создать проект", json!({"version":version,"kind":0}));
        self.st.dialog.extra = base;
    }
    pub(super) fn projects(&mut self, ui: &mut Ui) {
        let mut list = self.data.projects.clone();
        list.retain(|p| {
            matches(
                &format!(
                    "{} {} {} {}",
                    s(p, "name"),
                    s(p, "path"),
                    s(p, "version"),
                    s(p, "kind")
                ),
                &self.st.query,
            )
        });
        let grid = self.st.project_grid;
        let width = ui.available_width();
        let columns = project_columns(width);
        Frame::new()
            .fill(palette(ui).panel)
            .corner_radius(9)
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.set_min_width(width - 16.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.add_space(38.);
                    for (idx, name, w) in columns {
                        if w <= 0. {
                            continue;
                        }
                        let active =
                            self.st.project_sort == idx || (idx == 5 && self.st.project_sort == 0);
                        let title = if active {
                            format!(
                                "{name} {}",
                                if self.st.project_reverse {
                                    ic::ARROW_UP
                                } else {
                                    ic::ARROW_DOWN
                                }
                            )
                        } else {
                            name.into()
                        };
                        ui.allocate_ui_with_layout(
                            vec2(w, 36.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_width(w);
                                if idx == 1 {
                                    ui.add_space(65.);
                                }
                                if action(ui, &title, if active { 2 } else { 0 }) {
                                    self.st.project_reverse = if active {
                                        !self.st.project_reverse
                                    } else {
                                        idx < 4
                                    };
                                    self.st.project_sort = idx;
                                }
                            },
                        );
                    }
                    right(ui, |ui| {
                        small(ui, format!("{} проектов", list.len()));
                        ui.add_space(10.);
                        if self.st.page == 1
                            && icon(
                                ui,
                                if grid { ic::LIST } else { ic::SQUARES_FOUR },
                                "Переключить вид",
                                0,
                            )
                        {
                            self.st.project_grid = !grid;
                            self.preference("projectGrid", !grid);
                        }
                        if action(
                            ui,
                            if self.st.project_sort == 6 {
                                if self.st.project_reverse {
                                    "Размер ↑"
                                } else {
                                    "Размер ↓"
                                }
                            } else {
                                "Размер"
                            },
                            if self.st.project_sort == 6 { 2 } else { 0 },
                        ) {
                            self.st.project_reverse =
                                self.st.project_sort == 6 && !self.st.project_reverse;
                            self.st.project_sort = 6;
                        }
                    });
                });
            });
        let size = |p: &Value| {
            self.data.storage["sizes"][norm(s(p, "path"))]["bytes"]
                .as_u64()
                .unwrap_or_default()
        };
        if self.st.project_sort > 0 {
            list.sort_by(|a, b| {
                let cmp = match self.st.project_sort {
                    1..=3 => {
                        let k = ["", "name", "kind", "version"][self.st.project_sort];
                        s(a, k).to_lowercase().cmp(&s(b, k).to_lowercase())
                    }
                    4 => a["created"].as_i64().cmp(&b["created"].as_i64()),
                    6 => size(a).cmp(&size(b)),
                    _ => self
                        .st
                        .activity
                        .opened
                        .get(&norm(s(a, "path")))
                        .cmp(&self.st.activity.opened.get(&norm(s(b, "path"))))
                        .then_with(|| a["date"].as_i64().cmp(&b["date"].as_i64())),
                };
                self.st
                    .activity
                    .active
                    .contains_key(&norm(s(b, "path")))
                    .cmp(&self.st.activity.active.contains_key(&norm(s(a, "path"))))
                    .then(if self.st.project_reverse {
                        cmp
                    } else {
                        cmp.reverse()
                    })
            })
        }
        if list.is_empty() {
            ui.add_space(35.);
            ui.vertical_centered(|ui| {
                ui.heading(if self.st.query.is_empty() {
                    "Подключите папку с проектами"
                } else {
                    "Ничего не найдено"
                });
                if action(ui, "Диски и папки", 1) {
                    self.storage()
                }
            });
            return;
        }
        let cols = if grid {
            (ui.available_width() / 335.).floor().max(1.) as usize
        } else {
            1
        };
        ui.spacing_mut().item_spacing.y = if self.compact() { 7. } else { 10. };
        ScrollArea::vertical()
            .id_salt((
                "projects",
                self.st.project_sort,
                self.st.project_reverse,
                &self.st.query,
                self.st.activity.active.iter().max_by_key(|(_, t)| *t),
                grid,
            ))
            .auto_shrink([false, false])
            .show_rows(
                ui,
                if grid {
                    267.
                } else if self.compact() {
                    66.
                } else {
                    82.
                },
                list.len().div_ceil(cols),
                |ui, range| {
                    for row in range {
                        ui.columns(cols, |cells| {
                            for (col, cell) in cells.iter_mut().enumerate() {
                                if let Some(p) = list.get(row * cols + col) {
                                    cell.push_id(s(p, "path"), |ui| self.project_row(ui, p, grid));
                                }
                            }
                        });
                    }
                },
            );
    }
    fn project_row(&mut self, ui: &mut Ui, p: &Value, grid: bool) {
        let path = s(p, "path");
        let key = norm(path);
        let size = &self.data.storage["sizes"][&key];
        let size = size["bytes"].as_u64().map(bytes).unwrap_or_default();
        let kind = if s(p, "kind").contains("World") {
            "Мир"
        } else if s(p, "kind").contains("Avatar") {
            "Аватар"
        } else {
            "Unity"
        };
        let active = self.st.activity.active.contains_key(&key);
        let date = self
            .st
            .activity
            .opened
            .get(&key)
            .copied()
            .map(date)
            .unwrap_or_else(|| "—".into());
        let shown = if let Some((day, time)) = date.split_once("  ") {
            format!("{}  {time}", day.get(..5).unwrap_or(day))
        } else {
            date.clone()
        };
        let width = ui.available_width();
        let cols = project_columns(width);
        let compact = width < 805.;
        let bounds = Rect::from_min_size(
            ui.next_widget_position(),
            vec2(
                width,
                if grid {
                    270.
                } else if self.compact() {
                    66.
                } else {
                    82.
                },
            ),
        );
        let fill = if ui.rect_contains_pointer(bounds) {
            shade(
                ui,
                Color32::from_rgb(46, 41, 72),
                Color32::from_rgb(237, 232, 253),
            )
        } else {
            palette(ui).card
        };
        Frame::new()
            .fill(fill)
            .corner_radius(if grid { 12 } else { 9 })
            .inner_margin(Margin::symmetric(
                8,
                if self.compact() && !grid { 4 } else { 8 },
            ))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if grid {
                    if self.picture(ui, p, true, vec2(ui.available_width(), 135.)) {
                        self.project_info(p)
                    }
                    label(ui, s(p, "name"));
                    if active {
                        ui.colored_label(
                            palette(ui).green,
                            format!("● В Unity  ·  {shown}   {size}"),
                        );
                    } else {
                        small(ui, format!("{kind}  ·  Unity {}   {size}", s(p, "version")));
                    }
                    small(ui, path);
                    ui.horizontal(|ui| {
                        self.project_star(ui, p);
                        right(ui, |ui| self.project_actions(ui, p, true))
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.set_min_height(if self.compact() { 58. } else { 66. });
                    self.project_star(ui, p);
                    ui.add_space(2.);
                    if self.picture(
                        ui,
                        p,
                        true,
                        vec2(65., if self.compact() { 54. } else { 62. }),
                    ) {
                        self.project_info(p)
                    }
                    ui.add_space(10.);
                    let text_width = cols[0].2 - 75.;
                    let info = ui.allocate_ui_with_layout(
                        vec2(text_width, 58.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.style_mut().interaction.selectable_labels = false;
                            ui.set_width(text_width);
                            ui.spacing_mut().item_spacing.y = 2.;
                            label(ui, s(p, "name"));
                            small(ui, path);
                            let mut line = size.clone();
                            if cols[2].2 == 0. {
                                line.push_str(&format!("  Unity {}", s(p, "version")));
                            }
                            if active {
                                ui.colored_label(palette(ui).green, format!("●  В Unity   {line}"));
                            } else {
                                small(ui, line);
                            }
                        },
                    );
                    if ui
                        .interact(
                            info.response.rect,
                            ui.id().with("project-description"),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(path)
                        .clicked()
                    {
                        self.project_info(p)
                    }
                    for (idx, _, w) in cols.into_iter().skip(1) {
                        if w <= 0. {
                            continue;
                        }
                        let value = match idx {
                            2 => kind.to_owned(),
                            3 => s(p, "version").to_owned(),
                            4 => p["created"].as_i64().map(super::date).unwrap_or_default(),
                            _ => date.clone(),
                        };
                        ui.allocate_ui_with_layout(
                            vec2(w, 36.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_width(w);
                                ui.add_space(10.);
                                ui.add(
                                    Label::new(
                                        RichText::new(if idx == 5 {
                                            shown.as_str()
                                        } else {
                                            value.split_whitespace().next().unwrap_or("—")
                                        })
                                        .size(14.),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&value);
                            },
                        );
                    }
                    right(ui, |ui| self.project_actions(ui, p, compact));
                });
            });
    }
    pub(super) fn project_info(&mut self, p: &Value) {
        self.popup("Проект", p.clone());
        self.st.dialog.editor = s(p, "editor").into();
        self.st.dialog.input = s(p, "name").into();
        self.st.dialog.extra = arr(p, "args")
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n");
    }
    fn project_star(&mut self, ui: &mut Ui, p: &Value) {
        let path = s(p, "path");
        let fav = p["favorite"] == true;
        if icon(
            ui,
            ic::STAR,
            if fav {
                "Из избранного"
            } else {
                "В избранное"
            },
            if fav { 4 } else { 0 },
        ) {
            if p["registered"] != true {
                self.popup("Проект", p.clone());
                self.st.error = "Сначала добавьте проект в VCC".into();
            } else {
                self.send(json!({"op":"vpm_star","project":path,"favorite":!fav}));
            }
        }
    }
    pub(super) fn project_editor(&self, p: &Value) -> Option<String> {
        let version = s(p, "version");
        if version.is_empty() {
            return None;
        }
        let preferred = norm(s(p, "editor"));
        let usable = |path: &str| {
            crate::vpm::is_editor(path)
                && Path::new(path).is_absolute()
                && Path::new(path).is_file()
        };
        let exact = self
            .data
            .editors
            .iter()
            .filter(|e| s(e, "version") == version && usable(s(e, "path")))
            .min_by_key(|e| norm(s(e, "path")) != preferred);
        if let Some(e) = exact {
            return Some(s(e, "path").to_owned());
        }
        #[cfg(windows)]
        if self.worker.is_some()
            && vrc_get_vpm::version::UnityVersion::parse(version).is_some()
            && let Some(base) = std::env::var_os("ProgramFiles")
        {
            let path = Path::new(&base)
                .join("Unity/Hub/Editor")
                .join(version)
                .join("Editor/Unity.exe");
            if path.is_file() {
                return path.to_str().map(str::to_owned);
            }
        }
        None
    }
    fn play_project(&mut self, p: &Value) {
        let path = s(p, "path");
        let key = norm(path);
        self.st.error.clear();
        if backend::editor_active(&Path::new(path).join("Temp/UnityLockfile")) {
            self.launching.remove(&key);
            self.st.notice = format!("{} уже открыт в Unity", s(p, "name"));
            return;
        }
        if self
            .launching
            .get(&key)
            .is_some_and(|t| t.elapsed() < Duration::from_secs(12))
        {
            self.st.notice = "Unity уже запускается".into();
            return;
        }
        if let Err(e) = crate::vpm::check_project_version(path, s(p, "version")) {
            self.fail(e);
            return;
        }
        if let Some(exe) = self.project_editor(p) {
            self.start_editor(p, &exe);
        } else {
            self.popup("Запуск Unity", p.clone());
        }
    }
    pub(super) fn start_editor(&mut self, p: &Value, exe: &str) {
        let path = s(p, "path");
        if !crate::vpm::is_editor(exe) || !Path::new(exe).is_absolute() || !Path::new(exe).is_file()
        {
            self.fail("Выберите установленный редактор Unity".into());
            return;
        }
        if let Err(e) = crate::vpm::check_project_version(path, s(p, "version")) {
            self.fail(e);
            return;
        }
        if backend::editor_active(&Path::new(path).join("Temp/UnityLockfile")) {
            self.close();
            self.st.notice = "Проект уже открыт в Unity".into();
            return;
        }
        let cmd = crate::vpm::launch_command(exe, p, &self.data.db["launch"]);
        #[cfg(test)]
        self.launch_requests.push(cmd);
        #[cfg(not(test))]
        {
            if self.worker.is_none() {
                return;
            }
            let mut cmd = cmd;
            if let Err(e) = cmd.spawn() {
                self.fail(format!("Не удалось запустить Unity · {e}"));
                return;
            }
        }
        self.launching.insert(norm(path), Instant::now());
        self.close();
        self.st.notice = format!("Открываем {} в Unity…", s(p, "name"));
        if p["registered"] == true {
            self.send(json!({"op":"vpm_opened","project":path}));
        }
    }
    fn project_actions(&mut self, ui: &mut Ui, p: &Value, compact: bool) {
        let path = s(p, "path");
        ui.spacing_mut().item_spacing.x = 6.;
        let trigger = btn(ui, ic::DOTS_THREE, 0).on_hover_text("Действия проекта");
        Popup::menu(&trigger).show(|ui| {
            for (idx, t) in [
                "Открыть папку",
                "Копировать проект",
                "Настройки проекта",
                "Убрать из VCC",
            ]
            .iter()
            .enumerate()
            {
                if idx >= 3 && p["registered"] != true {
                    continue;
                }
                if idx == 3 {
                    ui.separator();
                }
                if menu_item(
                    ui,
                    [ic::FOLDER_OPEN, ic::COPY, ic::GEAR, ic::X][idx],
                    t,
                    idx == 3,
                ) {
                    ui.close();
                    match idx {
                        0 => self.open(path),
                        1 => {
                            self.popup("Копировать проект", p.clone());
                            self.st.dialog.input = format!("{} — копия", s(p, "name"));
                            self.st.dialog.extra = Path::new(path)
                                .parent()
                                .unwrap_or(Path::new(""))
                                .to_string_lossy()
                                .into_owned()
                        }
                        3 => self.popup("Убрать из VCC", p.clone()),
                        _ => self.project_info(p),
                    }
                }
            }
        });
        if icon(ui, ic::CUBE, "Добавить ассет", 0) {
            self.drill_down(1);
            self.st.project = path.into();
            self.st.pinned_project = true;
            self.st.tab = 0;
        }
        if icon(
            ui,
            if compact { ic::ARCHIVE } else { "Бекапы" },
            "Бекапы и восстановление",
            4,
        ) {
            self.show_backups(p);
        }
        let kind = s(p, "kind");
        if matches!(kind, "LegacyWorlds" | "LegacyAvatars") {
            if icon(
                ui,
                if compact {
                    ic::ARROWS_LEFT_RIGHT
                } else {
                    "В VPM"
                },
                "Перевести старый SDK3 на VPM",
                2,
            ) {
                self.popup("Переход на VPM", p.clone());
                self.st.dialog.input = format!("{} - VPM", leaf(path));
                self.st.dialog.plan = json!(true);
            }
        } else if kind == "LegacySdk2" || kind.starts_with("Upm") {
            if icon(
                ui,
                if compact {
                    ic::INFO
                } else if kind == "LegacySdk2" {
                    "SDK2"
                } else {
                    "UPM"
                },
                "О формате проекта",
                0,
            ) {
                self.popup("Формат проекта", p.clone())
            }
        } else if icon(
            ui,
            if compact { ic::GEAR } else { "Пакеты" },
            "Управление пакетами",
            2,
        ) {
            self.drill_down(5);
            self.st.project = path.into();
            self.st.selected.clear();
            self.data.packages.clear();
            self.packages(false)
        }
        if icon(ui, ic::PLAY, "Открыть в Unity", 1) {
            self.play_project(p)
        }
    }
    pub(super) fn packages(&mut self, refresh: bool) {
        self.send(json!({"op":"vpm_packages","project":self.st.project,"refresh":refresh}))
    }
    pub(super) fn package_page(&mut self, ui: &mut Ui) {
        let colors = palette(ui);
        ui.spacing_mut().item_spacing = vec2(10., 8.);
        let project = self
            .data
            .projects
            .iter()
            .find(|p| s(p, "path") == self.st.project)
            .cloned();
        let title = project
            .as_ref()
            .map(|p| s(p, "name"))
            .unwrap_or_else(|| leaf(&self.st.project))
            .to_owned();
        let narrow = ui.available_width() < 900.;
        ui.spacing_mut().item_spacing.y = if self.compact() { 6. } else { 10. };
        ui.add_space(4.);
        ui.horizontal(|ui| {
            ui.add_space(4.);
            ui.colored_label(colors.pur, RichText::new(ic::CUBE).size(20.));
            let w = (ui.available_width() - if narrow { 214. } else { 350. }).max(135.);
            ui.allocate_ui_with_layout(vec2(w, 36.), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(w);
                ui.add(Label::new(RichText::new(title).size(17.).strong()).truncate())
                    .on_hover_text(&self.st.project);
            });
            right(ui, |ui| {
                if let Some(p) = &project
                    && icon(ui, ic::GEAR, "Настройки проекта", 0)
                {
                    self.project_info(p)
                }
                if action(ui, "Источники", 0) {
                    self.drill_down(2);
                    self.st.resources = 0;
                    self.send(json!({"op":"vpm_sources"}));
                    return;
                }
                let check_dependencies = if narrow {
                    icon(ui, ic::TREE_STRUCTURE, "Проверить зависимости", 2)
                } else {
                    action(ui, "Проверить зависимости", 2)
                };
                if check_dependencies {
                    self.send(json!({"op":"vpm_plan","project":self.st.project,"mode":"resolve"}))
                }
            });
        });
        ui.add_space(2.);
        if !self.st.deps.is_empty() {
            ui.horizontal_wrapped(|ui| {
                label(ui, "Зависимости ассета");
                for id in &self.st.deps {
                    if !self.data.packages.iter().any(|p| s(p, "name") == id) {
                        ui.colored_label(palette(ui).red, format!("Нет в источниках · {id}"));
                    }
                }
                if action(ui, "Все пакеты", 4) {
                    self.st.deps.clear();
                }
            });
        }
        let mut visibility = self.data.prefs["packageVisibility"].clone();
        let mut sources = BTreeMap::new();
        for v in self.data.packages.iter().flat_map(|p| arr(p, "versions")) {
            let id = repository_id(v);
            if !id.is_empty() {
                sources
                    .entry(id.to_owned())
                    .or_insert((s(v, "repo").to_owned(), v["hidden"] != true));
            }
        }
        let hidden_count = sources
            .iter()
            .filter(|(id, (_, enabled))| !visibility[*id].as_bool().unwrap_or(*enabled))
            .count();
        let mut changed = false;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 16.;
            ui.spacing_mut().interact_size.y = 36.;
            ui.spacing_mut().icon_width = 18.;
            ui.spacing_mut().icon_spacing = 8.;
            ui.visuals_mut().widgets.inactive.bg_stroke =
                Stroke::new(1.2_f32, colors.sub.gamma_multiply(0.65));
            ui.visuals_mut().widgets.inactive.corner_radius = 5.into();
            let old = self.st.repo_filter.clone();
            ComboBox::from_id_salt("package-source")
                .width(192.)
                .truncate()
                .selected_text(if old.is_empty() {
                    if hidden_count > 0 && !self.st.reveal_sources {
                        "Видимые источники"
                    } else {
                        "Все источники"
                    }
                } else {
                    sources
                        .get(&old)
                        .map(|p| p.0.as_str())
                        .unwrap_or("Все источники")
                })
                .show_ui(ui, |ui| {
                    ui.set_max_width(320.);
                    ui.selectable_value(&mut self.st.repo_filter, String::new(), "Все источники");
                    for (id, (src, default)) in &sources {
                        if !visibility[id].as_bool().unwrap_or(*default) && !self.st.reveal_sources
                        {
                            continue;
                        }
                        ui.selectable_value(&mut self.st.repo_filter, id.clone(), src.as_str());
                    }
                });
            if old != self.st.repo_filter {
                self.st.selected.clear()
            }
            if ui
                .checkbox(&mut self.st.beta, "Бета-версии")
                .on_hover_cursor(CursorIcon::PointingHand)
                .changed()
            {
                self.st.selected.clear()
            }
            let active = self.st.safe_updates || self.st.show_incompatible || hidden_count > 0;
            let filters = btn(
                ui,
                if active {
                    "Фильтры •"
                } else {
                    "Фильтры"
                },
                if active { 2 } else { 0 },
            );
            Popup::menu(&filters).show(|ui| {
                ui.set_min_width(265.);
                if ui
                    .checkbox(&mut self.st.safe_updates, "Без смены основной версии")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Для версий 0.x сохраняется и вторая цифра")
                    .changed()
                {
                    self.st.selected.clear()
                }
                if ui
                    .checkbox(&mut self.st.show_incompatible, "Показать несовместимые")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .changed()
                {
                    self.st.selected.clear()
                }
                ui.separator();
                label(ui, "Показывать пакеты из");
                ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                    for (id, (src, default)) in &sources {
                        let mut enabled = visibility[id].as_bool().unwrap_or(*default);
                        if ui
                            .push_id(id, |ui| {
                                ui.checkbox(&mut enabled, src.as_str())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                            })
                            .inner
                            .changed()
                        {
                            visibility[id] = json!(enabled);
                            changed = true;
                        }
                    }
                });
            });
            if hidden_count > 0
                && ui
                    .checkbox(
                        &mut self.st.reveal_sources,
                        format!("Скрытые · {hidden_count}"),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Временно включить скрытые источники")
                    .changed()
            {
                self.st.selected.clear();
                self.st.repo_filter.clear();
            }
        });
        if changed {
            self.st.selected.clear();
            self.st.repo_filter.clear();
            self.st.reveal_sources = false;
            self.data.prefs["packageVisibility"] = visibility.clone();
            self.send(json!({"op":"preferences","packageVisibility":visibility}));
        }
        ui.add_space(4.);
        let mut list = vec![];
        let mut counts = [0usize; 4];
        for p in &self.data.packages {
            if !self.st.deps.is_empty() && !self.st.deps.contains(s(p, "name")) {
                continue;
            }
            let installed = s(p, "installed");
            let versions: Vec<_> = arr(p, "versions")
                .iter()
                .filter(|v| {
                    self.st.repo_filter.is_empty() || repository_id(v) == self.st.repo_filter
                })
                .filter(|v| self.st.reveal_sources || source_visible(v, &visibility))
                .filter(|v| self.st.show_incompatible || v["compatible"] != false)
                .filter(|v| self.st.beta || v["beta"] != true)
                .filter(|v| {
                    !self.st.safe_updates
                        || installed.is_empty()
                        || same_release_line(installed, s(v, "version"))
                })
                .collect();
            if installed.is_empty()
                && !self.st.reveal_sources
                && arr(p, "versions")
                    .iter()
                    .all(|v| !source_visible(v, &visibility))
            {
                continue;
            }
            if !self.st.repo_filter.is_empty() && versions.is_empty() {
                continue;
            }
            let latest = versions
                .iter()
                .find(|v| v["compatible"] != false)
                .map(|v| s(v, "version"))
                .unwrap_or("");
            let update = !installed.is_empty()
                && semver::Version::parse(latest).ok() > semver::Version::parse(installed).ok();
            let found = package_matches(p, &self.st.query);
            let groups = [
                !installed.is_empty(),
                update,
                installed.is_empty() && !latest.is_empty(),
                true,
            ];
            for (count, hit) in counts.iter_mut().zip(groups) {
                *count += usize::from(hit && found);
            }
            let mut versions = versions;
            versions.dedup_by(|a, b| a["version"] == b["version"]);
            list.push((p, versions, update, groups, found))
        }
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Установлены", "Обновления", "Доступны", "Все"]
                .iter()
                .enumerate()
            {
                if action(
                    ui,
                    &format!("{t} · {}", counts[i]),
                    if self.st.filter == i { 2 } else { 0 },
                ) && self.st.filter != i
                {
                    self.st.filter = i;
                    self.st.selected.clear();
                }
            }
        });

        let mut complete: Vec<_> = list
            .into_iter()
            .filter(|row| row.3[self.st.filter])
            .map(|(p, v, u, _, found)| (p, v, u, found))
            .collect();
        complete.sort_by_key(|(p, _, u, _)| (!*u, s(p, "title").to_lowercase()));
        self.st
            .selected
            .retain(|name, _| complete.iter().any(|(p, _, _, _)| s(p, "name") == name));
        let list: Vec<_> = complete
            .iter()
            .filter(|row| row.3)
            .map(|(p, v, u, _)| (*p, v.as_slice(), *u))
            .collect();
        let selectable = list
            .iter()
            .filter(|(p, versions, _)| {
                !s(p, "installed").is_empty() || versions.iter().any(|v| v["compatible"] != false)
            })
            .count();
        let visible_selected = list
            .iter()
            .filter(|(p, _, _)| self.st.selected.contains_key(s(p, "name")))
            .count();
        let hidden_selected = self.st.selected.len() - visible_selected;
        let mut pending = None;
        let mut link = None;
        if !self.st.selected.contains_key(&self.st.package_anchor) {
            self.st.package_anchor.clear();
        }
        let roomy = ui.available_width() >= 780.;
        let reserve = if roomy { 408. } else { 304. };
        let version_width = if roomy { 132. } else { 112. };
        let action_width = 110.;
        if !self.st.selected.is_empty() {
            if hidden_selected > 0 {
                ui.horizontal(|ui| {
                    small(
                        ui,
                        format!("За пределами поиска выбрано пакетов · {hidden_selected}"),
                    );
                    if action(ui, "Показать все", 0) {
                        self.st.query.clear();
                    }
                });
            }
        }
        let mut all = false;
        Frame::new()
            .fill(colors.panel)
            .corner_radius(9)
            .inner_margin(Margin::symmetric(12, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.;
                    let mut selected = selectable > 0 && visible_selected == selectable;
                    let mixed = visible_selected > 0 && !selected;
                    let checkbox = package_check(ui, &mut selected, mixed, selectable > 0);
                    let checkbox = checkbox.on_hover_cursor(CursorIcon::PointingHand);
                    if checkbox.changed() {
                        if selected {
                            all = true
                        } else {
                            for (p, _, _) in &list {
                                self.st.selected.remove(s(p, "name"));
                            }
                        }
                    }
                    let bulk=!self.st.selected.is_empty();
                    let w = if bulk {214.} else {ui.available_width() - reserve - 12.};
                    ui.allocate_ui_with_layout(
                        vec2(w, 36.),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_width(w);
                            if self.st.selected.is_empty() {
                                all |= ui
                                    .add_enabled_ui(selectable > 0, |ui| {
                                        action(ui, "Выбрать все", 0)
                                    })
                                    .inner;
                                small(ui, format!("Пакетов · {selectable}"));
                            } else {
                                if action(ui, "Снять выбор", 0) {
                                    self.st.selected.clear()
                                }
                                small(ui, format!("Выбрано · {}", self.st.selected.len()));
                            }
                        },
                    );
                    right(ui, |ui| {
if bulk{
            let mut install = BTreeMap::new();
            let mut managed = vec![];
            for (p, _, _, _) in &complete {
                let name = s(p, "name");
                if let Some(target) = self.st.selected.get(name) {
                    if target != s(p, "installed") {
                        install.insert(name, target);
                    }
                    if p["locked"] == true {
                        managed.push(name);
                    }
                }
            }

if !managed.is_empty(){
    for (mode,title,style) in [("remove","Удалить",3),("reinstall","Переустановить",0)]{
        if action(ui,&format!("{title} · {}",managed.len()),style){pending=Some(json!({"op":"vpm_plan","project":self.st.project,"mode":mode,"names":managed}))}
    }
}
if !install.is_empty()&&action(ui,&format!("Применить · {}",install.len()),1){pending=Some(json!({"op":"vpm_plan","project":self.st.project,"mode":"install","packages":install,"beta":self.st.beta}))}
return;
}
                        ui.add_space(46.);
                        ui.add_sized(
                            vec2(action_width, 36.),
                            Label::new(RichText::new("Действие").color(colors.sub).size(13.)),
                        );
                        ui.add_sized(
                            vec2(version_width, 36.),
                            Label::new(RichText::new("Версия").color(colors.sub).size(13.)),
                        );
                        if roomy {
                            ui.add_sized(
                                vec2(90., 36.),
                                Label::new(
                                    RichText::new("Установлено").color(colors.sub).size(13.),
                                ),
                            );
                        }
                    });
                });
            });
        if all {
            for (p, versions, update) in &list {
                let installed = s(p, "installed");
                let target = if *update || installed.is_empty() {
                    versions
                        .iter()
                        .find(|v| v["compatible"] != false)
                        .map(|v| s(v, "version"))
                        .unwrap_or("")
                } else {
                    installed
                };
                if !target.is_empty() {
                    self.st
                        .selected
                        .entry(s(p, "name").to_owned())
                        .or_insert_with(|| target.to_owned());
                }
            }
        }
        if list.is_empty() && self.st.busy == 0 {
            small(ui, "Нет пакетов по выбранным условиям")
        }

        let h = if self.compact() { 64. } else { 78. };
        ui.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical().id_salt(("package-list",&self.st.project,self.st.filter,&self.st.query,&self.st.repo_filter)).show_rows(ui,h,list.len(),|ui,range|{
            for row in range{
                let (p,versions,update)=&list[row];
                let name=s(p,"name");
                let installed=s(p,"installed");
                let mut target=self.st.selected.get(name).cloned().unwrap_or_else(||if !installed.is_empty()&& !*update{installed.to_owned()}else{versions.iter().find(|v|v["compatible"]!=false).map(|v|s(v,"version").to_owned()).unwrap_or_default()});
                let meta=versions.iter().find(|v|s(v,"version")==target);
                let repo=meta.map(|r|s(r,"repo")).unwrap_or(if installed.is_empty(){"Нет совместимых версий"}else{"В проекте"});
                let url=meta.and_then(|v|v["changes"].as_str()).filter(|u|u.starts_with("https://"));
                let mut checked=self.st.selected.contains_key(name);
                let width=ui.available_width();
                let bounds=Rect::from_min_size(ui.next_widget_position(),vec2(width,h));
                if checked||ui.rect_contains_pointer(bounds){
                    ui.painter().rect_filled(bounds.shrink2(vec2(0.,2.)),8.,if checked{colors.pur.gamma_multiply(0.10)}else{colors.card});
                }
                ui.painter().hline(bounds.x_range(),bounds.bottom()-0.5,Stroke::new(1_f32,colors.line));
                ui.push_id(name,|ui|{
                    ui.spacing_mut().item_spacing.x=10.;
                    ui.allocate_ui_with_layout(vec2(width,h),Layout::left_to_right(Align::Center),|ui|{
                        ui.add_space(12.);
                        if package_check(ui,&mut checked,false,!target.is_empty()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Shift + щелчок — выбрать диапазон").changed(){
                            let anchor=if ui.input(|i|i.modifiers.shift){list.iter().position(|(p,_,_)|s(p,"name")==self.st.package_anchor)}else{None};
                            let start=anchor.unwrap_or(row);
                            for (p,versions,update) in &list[start.min(row)..=start.max(row)]{
                                let id=s(p,"name");
                                if !checked{self.st.selected.remove(id);continue;}
                                let installed=s(p,"installed");
                                let version=if *update||installed.is_empty(){versions.iter().find(|r|r["compatible"]!=false).map(|r|s(r,"version")).unwrap_or("")}else{installed};
                                if !version.is_empty(){self.st.selected.entry(id.to_owned()).or_insert_with(||version.into());}
                            }
                            if anchor.is_none(){self.st.package_anchor=name.into();}
                        }
                        let w=(ui.available_width()-reserve-12.).max(130.);
                        ui.allocate_ui_with_layout(vec2(w,44.),Layout::top_down(Align::Min),|ui|{
                            ui.set_width(w);
                            ui.spacing_mut().item_spacing.y=6.;
                            let title=s(p,"title");
                            let heading=if !roomy&&!installed.is_empty(){format!("{title}  ·  {installed}")}else{title.into()};
                            ui.add(Label::new(RichText::new(heading).size(15.).strong()).truncate()).on_hover_text(title);
                            let line=format!("{repo}   ·   {name}");
                            ui.add(Label::new(RichText::new(&line).size(12.).color(colors.sub)).truncate()).on_hover_text(line);
                        });
                        right(ui,|ui|{
                            ui.add_space(12.);
                            ui.spacing_mut().interact_size.y=36.;
                            if p["locked"]==true||url.is_some(){
                                let more=btn(ui,ic::DOTS_THREE,0).on_hover_text("Действия пакета");
                                Popup::menu(&more).show(|ui|{
                                    ui.spacing_mut().item_spacing.y=4.;
                                    if let Some(u)=url&&menu_item(ui,ic::ARROW_SQUARE_OUT,"История изменений",false){link=Some(u.to_owned());ui.close()}
                                    if p["locked"]==true{
                                        for (mode,title,glyph) in [("reinstall","Переустановить",ic::ARROWS_CLOCKWISE),("remove","Удалить пакет",ic::TRASH)]{
                                            if menu_item(ui,glyph,title,mode=="remove"){pending=Some(json!({"op":"vpm_plan","mode":mode,"project":self.st.project,"name":name}));ui.close()}
                                        }
                                    }
                                });
                            }else{ui.allocate_space(vec2(36.,36.));}
                            if target!=installed&&!target.is_empty(){
                                let caption=if installed.is_empty(){"Добавить"}else if semver::Version::parse(&target).ok()>semver::Version::parse(installed).ok(){"Обновить"}else{"Применить"};
                                if button_width(ui,caption,2,action_width).clicked(){pending=Some(json!({"op":"vpm_plan","project":self.st.project,"mode":"install","packages":{(name):target},"beta":self.st.beta}))}
                            }else{
                                ui.add_sized(vec2(action_width,36.),Label::new(RichText::new(if installed.is_empty(){"Недоступно"}else if versions.is_empty(){"Локальный"}else{"Установлен"}).size(13.).color(colors.sub)).truncate());
                            }
                            if !versions.is_empty(){
                                let prev=target.clone();
                                ComboBox::from_id_salt(name).selected_text(if target.is_empty(){"—"}else{&target}).width(version_width).truncate().show_ui(ui,|ui|{
                                    ui.spacing_mut().item_spacing.y=4.;
                                    for v in *versions{let id=s(v,"version");if v["compatible"]==false{ui.weak(format!("{id} · другая Unity"));}else{ui.selectable_value(&mut target,id.into(),id);}}
                                }).response.on_hover_text(&target);
                                if prev!=target{if target==installed{self.st.selected.remove(name);}else{self.st.selected.insert(name.into(),target);}}
                            }else{ui.add_sized(vec2(version_width,36.),Label::new("—"));}
                            if roomy{ui.add_sized(vec2(90.,36.),Label::new(RichText::new(if installed.is_empty(){"—"}else{installed}).color(colors.sub).size(13.)).truncate()).on_hover_text(installed);}
                        });
                    });
                });
            }
        });

        if let Some(mut q) = pending {
            if q["mode"] == "install" {
                let mut sources = BTreeMap::new();
                for (p, versions, _, _) in &complete {
                    let id = s(p, "name");
                    if let Some(target) = q["packages"].get(id)
                        && let Some(key) = versions
                            .iter()
                            .find(|r| r["version"] == *target)
                            .and_then(|r| r["source"].as_str())
                    {
                        sources.insert(id, key);
                    }
                }
                q["sources"] = json!(sources);
            }
            self.send(q)
        }
        if let Some(url) = link {
            self.open(&url)
        }
    }
}

fn repository_id(v: &Value) -> &str {
    v["repoId"].as_str().unwrap_or_else(|| s(v, "repo"))
}
fn source_visible(v: &Value, visibility: &Value) -> bool {
    visibility[repository_id(v)]
        .as_bool()
        .unwrap_or(v["hidden"] != true)
}
fn package_matches(p: &Value, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let mut text = format!("{} {} {}", s(p, "title"), s(p, "name"), s(p, "installed"));
    for r in std::iter::once(p).chain(arr(p, "versions")) {
        for alias in arr(r, "aliases").iter().filter_map(Value::as_str) {
            text.push(' ');
            text.push_str(alias);
        }
    }
    matches(&text, query)
}

#[test]
fn package_search_aliases() {
    let p = json!({"name":"com.test.package","versions":[{"aliases":["Tool Kit"]}],"installed":"2.1.0"});
    assert!(package_matches(&p, "tool kit"));
    assert!(package_matches(&p, "2.1.0"));
    assert!(!package_matches(&p, "other"));
}
fn same_release_line(current: &str, candidate: &str) -> bool {
    let (Ok(a), Ok(b)) = (
        semver::Version::parse(current),
        semver::Version::parse(candidate),
    ) else {
        return false;
    };
    a.major == b.major
        && (a.major != 0 || a.minor == b.minor)
        && (a.major != 0 || a.minor != 0 || a.patch == b.patch)
}
#[test]
fn release_line() {
    assert!(same_release_line("1.2.3", "1.8.0"));
    assert!(!same_release_line("1.2.3", "2.0.0"));
    assert!(!same_release_line("0.1.3", "0.2.0"));
}
