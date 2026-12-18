// SPDX-License-Identifier: MPL-2.0
use super::*;
fn setting_switch(ui: &mut Ui, title: &str, mut value: bool) -> Option<bool> {
    let c = palette(ui);
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    if response.clicked() {
        value = !value;
        response.mark_changed();
    }
    response
        .widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), value, title));
    let hover = response.hovered() || response.has_focus();
    if hover {
        ui.painter().rect_filled(rect, 7., c.panel);
    }
    let track = Rect::from_center_size(pos2(rect.right() - 26., rect.center().y), vec2(38., 22.));
    let t = ui.ctx().animate_bool(response.id, value);
    ui.painter().rect(
        track,
        11.,
        if value { c.pur } else { c.bg },
        Stroke::new(1_f32, if value || hover { c.pur } else { c.sub }),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        pos2(track.left() + 11. + 16. * t, track.center().y),
        7.,
        if value { c.bg } else { c.sub },
    );
    let text = ui
        .painter()
        .layout_no_wrap(title.into(), FontId::proportional(14.), c.fg);
    let limit = rect.width() - 68.;
    let long = text.size().x > limit;
    ui.painter()
        .with_clip_rect(
            rect.intersect(ui.clip_rect())
                .shrink2(vec2(0., 1.))
                .intersect(Rect::from_min_size(rect.min, vec2(limit + 8., 36.))),
        )
        .galley(
            pos2(rect.left() + 8., rect.center().y - text.size().y / 2.),
            text,
            c.fg,
        );
    let changed = response.changed();
    let r = response.on_hover_cursor(CursorIcon::PointingHand);
    if long {
        r.on_hover_text(title);
    }
    changed.then_some(value)
}
fn setting_title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(18.).strong());
}
fn setting_caption(ui: &mut Ui, width: f32, text: &str) {
    ui.allocate_ui_with_layout(
        vec2(width, 36.),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.add_space(8.);
            label(ui, text);
        },
    );
}
fn setting_path(ui: &mut Ui, name: &str, path: &str) -> bool {
    ui.horizontal(|ui| {
        setting_caption(ui, 136., name);
        let width = (ui.available_width() - 98.).max(60.);
        let msg = if path.is_empty() {
            "Не задано"
        } else {
            path
        };
        ui.allocate_ui_with_layout(
            vec2(width, 36.),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(width);
                ui.add(Label::new(RichText::new(msg).color(palette(ui).sub).size(13.)).truncate())
                    .on_hover_text(msg);
            },
        );
        let mut pick = false;
        right(ui, |ui| {
            pick = icon(
                ui,
                ic::FOLDER_OPEN,
                if name == "Unity Hub" {
                    "Выбрать Unity Hub"
                } else {
                    "Выбрать папку"
                },
                2,
            );
            if !path.is_empty() && icon(ui, ic::COPY, "Копировать путь", 0) {
                ui.ctx().copy_text(path.into())
            }
        });
        pick
    })
    .inner
}
impl Shelf {
    pub(super) fn library_settings(&mut self, ui: &mut Ui) {
        for (key, t) in [
            ("listView", "Отображать ассеты списком"),
            ("launchImport", "Предлагать запуск Unity после импорта"),
            (
                "syncProjects",
                "Добавлять найденные проекты в VCC при подключении папок",
            ),
            (
                "collapseCopies",
                "Показывать одинаковые пакеты один раз в разделе «Все»",
            ),
            (
                "hideBroken",
                "Показывать повреждённые пакеты только в разделе «Ошибки»",
            ),
            (
                "watch",
                "Проверять изменения каждые 5 минут при открытой библиотеке",
            ),
        ] {
            let current = if key == "listView" {
                !self.st.grid
            } else {
                self.data.prefs[key] == true
            };
            if let Some(value) = setting_switch(ui, t, current) {
                self.preference(key, value)
            }
        }
        for path in arr(&self.data.catalog, "hidden").to_vec() {
            ui.horizontal(|ui| {
                if action(ui, "Вернуть", 4) {
                    self.send(json!({"op":"unhide","path":path}))
                }
                small(ui, path.as_str().unwrap_or(""))
            });
        }
    }
    pub(super) fn sources(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if !self.st.returns.is_empty() && icon(ui, ic::ARROW_LEFT, "К пакетам · Alt + ←", 2)
            {
                self.back();
                return;
            }
            for (i, t) in ["Репозитории", "Локальные пакеты", "Шаблоны"]
                .iter()
                .enumerate()
            {
                if action(ui, t, if self.st.resources == i { 2 } else { 0 }) {
                    self.st.resources = i;
                    self.st.query.clear();
                }
            }
        });
        ScrollArea::vertical()
            .id_salt(("resources", self.st.resources))
            .show(ui, |ui| {
                if self.st.resources == 2 {
                    self.template_rows(ui);
                    return;
                }
                if self.st.resources == 0 {
                    ui.heading("Источники пакетов");
                    for (name, key) in [
                        ("VRChat Official", "official"),
                        ("VRChat Curated", "curated"),
                    ] {
                        if !matches(name, &self.st.query) {
                            continue;
                        }
                        wrap(ui, |ui| {
                            ui.horizontal(|ui| {
                                label(ui, name);
                                right(ui, |ui| {
                                    let enabled = self.data.repos[key] != false;
                                    ui.allocate_ui_with_layout(vec2(172.,36.),Layout::top_down(Align::Min),|ui|{
                                        ui.set_width(172.);
                                        if let Some(v)=setting_switch(ui,if enabled{"Подключён"}else{"Отключён"},enabled){
                                            self.send(json!({"op":"vpm_builtin",(key):v}));
                                        }
                                    });
                                });
                            });
                        });
                    }
                    for item in arr(&self.data.repos, "repos").to_vec() {
                        if !matches(
                            &format!("{} {}", s(&item, "name"), s(&item, "url")),
                            &self.st.query,
                        ) {
                            continue;
                        }
                        wrap(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(ui.available_width() - 185., 48.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        label(ui, s(&item, "name"));
                                        small(ui, s(&item, "url").split('?').next().unwrap_or(""))
                                    },
                                );
                                right(ui, |ui| {
                                    if icon(ui, ic::TRASH, "Отключить", 3) {
                                        self.popup("Отключить источник", item.clone())
                                    }
                                    let i=item["index"].as_u64().unwrap_or_default() as usize;
                                    let rows=arr(&self.data.repos,"repos");
                                    for (target,glyph,title) in [(i+1,ic::ARROW_DOWN,"Переместить ниже"),(i.wrapping_sub(1),ic::ARROW_UP,"Переместить выше")]{
                                        if let Some(other)=rows.get(target)&& icon(ui,glyph,title,0){
                                            self.send(json!({"op":"vpm_reorder","path":item["path"],"index":i,"target":target,"other":other["path"]}));return
                                        }
                                    }
                                    if icon(ui, ic::COPY, "Скопировать адрес", 0) {
                                        ui.ctx().copy_text(s(&item, "url").into())
                                    }
                                })
                            });
                        });
                    }
                    return;
                }
                if arr(&self.data.repos, "local").is_empty() {
                    small(ui, "Выберите папку пакета с файлом package.json");
                }
                for file in arr(&self.data.repos, "local").to_vec() {
                    let path = file.as_str().unwrap_or_default();
                    if !matches(path, &self.st.query) {
                        continue;
                    }
                    ui.horizontal(|ui| {
                        if icon(ui, ic::FOLDER, "Открыть папку", 0) {
                            self.open(path)
                        }
                        if icon(ui, ic::TRASH, "Отключить", 3) {
                            self.popup("Отключить источник", json!({"path":path}))
                        }
                        small(ui, path);
                    });
                }
            });
    }
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        ScrollArea::vertical().id_salt("settings").show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(10., if self.compact() { 5. } else { 9. });
            wrap(ui, |ui| {
                ui.horizontal(|ui| {
                    setting_title(ui, concat!("VRC Shelf  ", env!("CARGO_PKG_VERSION")));
                    right(ui, |ui| {
                        if action(ui, "Проверить обновления", 2) {
                            self.send(json!({"op":"check"}))
                        }
                    });
                });
                let update = &self.data.updates;
                if let Some(v) = update["available"].as_str().map(str::to_owned) {
                    ui.horizontal(|ui| {
                        ui.label(format!("Доступна версия {v}"));
                        if action(ui, "Обновить", 1) {
                            self.popup("Обновить Shelf", json!(v))
                        }
                        if action(ui, "Только скачать", 0) {
                            self.send(json!({"op":"download","expected":v}))
                        }
                    });
                } else if update["failure"].is_string() {
                    ui.colored_label(palette(ui).red, s(update, "failure"));
                } else if let Some(t) = update["success"].as_i64() {
                    small(ui, format!("Проверено · {}", date(t * 1000)))
                }
            });
            wrap(ui, |ui| {
                ui.horizontal(|ui| {
                    setting_title(ui, "Библиотека");
                    right(ui, |ui| {
                        if action(ui, "Диски и папки", 2) {
                            self.storage()
                        }
                    });
                });
                self.library_settings(ui);
            });
            wrap(ui, |ui| {
                setting_title(ui, "Оформление");
                ui.horizontal_wrapped(|ui| {
                    setting_caption(ui, 94., "Тема");
                    for (id, name) in [
                        ("dark", "Тёмная"),
                        ("light", "Светлая"),
                        ("system", "Системная"),
                    ] {
                        let active =
                            self.appearance_value("theme").as_str().unwrap_or("dark") == id;
                        if action(ui, name, if active { 2 } else { 0 }) && !active {
                            self.data.prefs["theme"] = json!(id);
                            self.send(json!({"op":"preferences","theme":id}));
                            ui.ctx().request_repaint();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    setting_caption(ui, 94., "Масштаб");
                    let selected = self.data.prefs["zoom"].as_u64().unwrap_or(100);
                    for n in [85, 100, 115, 125, 150] {
                        if action(ui, &format!("{n}%"), if selected == n { 2 } else { 0 }) {
                            self.data.prefs["zoom"] = json!(n);
                            self.send(json!({"op":"preferences","zoom":n}))
                        }
                    }
                });
                if ui.ctx().zoom_factor() + 0.01
                    < self.data.prefs["zoom"].as_u64().unwrap_or(100) as f32 / 100.
                {
                    small(
                        ui,
                        format!(
                            "В этом окне помещается {} %. Увеличьте окно для выбранного масштаба.",
                            (ui.ctx().zoom_factor() * 100.).round()
                        ),
                    );
                }
                if let Some(v) = setting_switch(ui, "Компактные списки", self.compact())
                {
                    self.preference("guiCompact", v)
                }
                if let Some(v) = setting_switch(
                    ui,
                    "Анимации",
                    self.appearance_value("guiAnimation") != false,
                ) {
                    self.preference("guiAnimation", v)
                }
            });
            wrap(ui, |ui| {
                setting_title(ui, "Проекты и пакеты");
                for (k, name) in [
                    ("hub", "Unity Hub"),
                    ("default", "Новые проекты"),
                    ("backup", "Бекапы VCC"),
                ] {
                    if setting_path(ui, name, s(&self.data.db, k)) && self.worker.is_some() {
                        let dialog = rfd::FileDialog::new();
                        if let Some(path) = if k == "hub" {
                            dialog.pick_file()
                        } else {
                            dialog.pick_folder()
                        } {
                            self.send(json!({"op":"vpm_config",(k):path}))
                        }
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    label(ui, "Сжатие бекапов");
                    let current = self.data.prefs["compression"].as_u64().unwrap_or(1);
                    for (n, title) in [
                        (0, "Без сжатия"),
                        (1, "Быстро"),
                        (6, "Обычно"),
                        (9, "Максимум"),
                    ] {
                        if action(ui, title, if current == n { 2 } else { 0 }) {
                            self.data.prefs["compression"] = json!(n);
                            self.send(json!({"op":"preferences","compression":n}));
                        }
                    }
                });
                small(ui, "Бекапы Shelf хранятся в профиле приложения.");
                if action(ui, "Папка бекапов Shelf", 4)
                    && let Some(w) = &self.worker
                {
                    let p = w.home.join("versions");
                    if p.is_dir() {
                        self.open(&p.to_string_lossy())
                    } else {
                        self.st.notice = "Пока нет бекапов Shelf".into()
                    }
                }
                if let Some(v) = setting_switch(ui, "Показывать бета-версии пакетов", self.st.beta)
                {
                    self.st.beta = v;
                    self.send(json!({"op":"vpm_config","beta":self.st.beta}))
                }
            });
            wrap(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    setting_title(ui, "Редакторы Unity");
                    if action(ui, "Найти", 2) {
                        self.send(json!({"op":"vpm_discover"}))
                    }
                    if action(ui, "Запуск", 0) {
                        self.popup("Параметры запуска Unity", Value::Null);
                        let config = &self.data.db["launch"];
                        self.st.dialog.input = arr(config, "args")
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.st.dialog.extra = config["env"]
                            .as_object()
                            .into_iter()
                            .flatten()
                            .filter_map(|(k, v)| v.as_str().map(|x| format!("{k}={x}")))
                            .collect::<Vec<_>>()
                            .join("\n");
                    }
                    if action(ui, "Добавить редактор", 2)
                        && let Some(p) = rfd::FileDialog::new().pick_file()
                    {
                        self.popup("Добавить редактор", json!({"path":p}));
                        self.st.dialog.input = p
                            .ancestors()
                            .nth(2)
                            .and_then(|x| x.file_name())
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string()
                    }
                });
                for editor in self.data.editors.clone() {
                    ui.horizontal(|ui| {
                        if icon(ui, ic::TRASH, "Убрать из списка", 3) {
                            self.popup("Убрать редактор", editor.clone())
                        }
                        label(ui, s(&editor, "version"));
                        small(ui, s(&editor, "path"))
                    });
                }
            });
            wrap(ui, |ui| {
                let info = format!(
                    "VRC Shelf {} · {} {} · Rust / egui / OpenGL · {} %",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    (ui.ctx().pixels_per_point() * 100.).round()
                );
                ui.horizontal(|ui| {
                    label(ui, "Сведения о системе");
                    right(ui, |ui| {
                        if icon(ui, ic::COPY, "Скопировать сведения", 0) {
                            ui.ctx().copy_text(info.clone());
                            self.st.notice = "Сведения скопированы".into();
                        }
                    });
                });
                small(ui, info);
            });
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                if action(ui, "Ссылки VCC", 2) {
                    self.popup("Ссылки VCC", Value::Null)
                }
                if action(ui, "Профиль Shelf", 4)
                    && let Some(w) = &self.worker
                {
                    self.open(&w.home.to_string_lossy().to_string())
                }
                if action(ui, "Папка VCC", 4)
                    && let Some(dir) = self.data.db["configDir"].as_str()
                {
                    self.open(&dir.to_owned())
                }
                if action(ui, "Сообщить об ошибке", 4) {
                    self.open("https://github.com/Kevanko/vrc-shelf/issues/new")
                }
                if action(ui, "Лицензия", 0) {
                    self.popup("Лицензия", Value::Null)
                }
            });
        });
    }
    pub(super) fn logs(&mut self, ui: &mut Ui) {
        let colors = palette(ui);
        let mut levels = journal::LEVELS.map(|level| {
            self.appearance_value("logsLevel")
                .as_array()
                .is_none_or(|ls| {
                    ls.iter().any(|l| {
                        l.as_str()
                            .is_some_and(|s| s.eq_ignore_ascii_case(level.as_str()))
                    })
                })
        });
        let mut copy = false;
        ui.horizontal_wrapped(|ui| {
            let filter = btn(ui, "Уровни", if levels.iter().all(|v| *v) { 0 } else { 2 });
            Popup::menu(&filter).show(|ui| {
                let mut changed = false;
                for (i, l) in journal::LEVELS.iter().enumerate() {
                    changed |= ui
                        .checkbox(&mut levels[i], journal::title(*l))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .changed();
                }
                if changed {
                    let selected: Vec<_> = journal::LEVELS
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| levels[*i])
                        .map(|(_, l)| format!("{l:?}"))
                        .collect();
                    self.data.prefs["logsLevel"] = json!(selected);
                    self.send(json!({"op":"preferences","logsLevel":selected}));
                }
            });
            if icon(
                ui,
                ic::ARROW_DOWN,
                "Следовать за новыми записями",
                if self.st.log_paused { 0 } else { 2 },
            ) {
                self.st.log_paused = !self.st.log_paused;
            }
            if action(ui, "Папка журналов", 0)
                && let Some(j) = &self.journal
            {
                self.open(&j.dir.to_string_lossy().to_string())
            }
            copy = action(ui, "Копировать", 0);
            if action(ui, "Очистить", 0) {
                self.data.log.clear()
            }
        });
        let visible: Vec<_> = self
            .data
            .log
            .iter()
            .filter(|e| {
                journal::LEVELS
                    .iter()
                    .enumerate()
                    .any(|(i, l)| levels[i] && *l == e.level)
                    && matches(&e.line(), &self.st.query)
            })
            .collect();
        if copy && !visible.is_empty() {
            ui.ctx().copy_text(
                visible
                    .iter()
                    .map(|e| e.line())
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            self.st.notice = format!("Скопировано записей · {}", visible.len());
        }
        ui.add_space(6.);
        Frame::new()
            .fill(colors.panel)
            .corner_radius(8)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add_sized([82., 20.], Label::new("Время"));
                    ui.add_sized([98., 20.], Label::new("Уровень"));
                    label(ui, "Сообщение");
                    right(ui, |ui| {
                        small(ui, format!("{} из {}", visible.len(), self.data.log.len()))
                    });
                });
            });
        if visible.is_empty() {
            small(
                ui,
                if self.data.log.is_empty() {
                    "Журнал пуст"
                } else {
                    "Нет записей по выбранным условиям"
                },
            );
        }
        ScrollArea::vertical()
            .id_salt("journal")
            .stick_to_bottom(!self.st.log_paused)
            .show(ui, |ui| {
                for e in visible {
                    ui.horizontal_top(|ui| {
                        ui.add_space(10.);
                        ui.add_sized(
                            [82., 20.],
                            Label::new(RichText::new(&e.time).monospace().color(colors.sub)),
                        );
                        let tint = match e.level {
                            log::Level::Error => colors.red,
                            log::Level::Warn => shade(
                                ui,
                                Color32::from_rgb(248, 192, 109),
                                Color32::from_rgb(142, 81, 0),
                            ),
                            log::Level::Info => colors.green,
                            _ => colors.sub,
                        };
                        ui.add_sized(
                            [98., 20.],
                            Label::new(RichText::new(journal::title(e.level)).color(tint)),
                        );
                        ui.add(Label::new(&e.message).wrap().selectable(true));
                    });
                    ui.separator();
                }
            });
    }
    pub(super) fn storage_ui(&mut self, ui: &mut Ui) {
        let auto = self.data.catalog["drives"] == true;
        let sources =
            arr(&self.data.catalog, "roots").len() + arr(&self.data.catalog, "files").len();
        let disks = self.data.storage["disks"]
            .as_object()
            .map_or(0, |m| m.len());
        let count = self
            .data
            .projects
            .iter()
            .filter(|r| r["registered"] != true)
            .count();
        let height = (ui.ctx().content_rect().height()
            - 268.
            - if self.st.error.is_empty() { 0. } else { 66. })
        .clamp(90., 380.);
        ui.horizontal(|ui| {
            if action(
                ui,
                &format!("Диски · {disks}"),
                if self.st.dialog.cover { 0 } else { 2 },
            ) {
                self.st.dialog.cover = false;
            }
            if action(
                ui,
                &format!("Папки и файлы · {sources}"),
                if self.st.dialog.cover { 2 } else { 0 },
            ) {
                self.st.dialog.cover = true;
            }
            right(ui, |ui| {
                if self.st.scan {
                    if action(ui, "Остановить поиск", 3)
                        && let Some(w) = &self.worker
                    {
                        w.cancel()
                    }
                } else if icon(ui, ic::ARROWS_CLOCKWISE, "Пересчитать размеры", 0)
                {
                    self.usage()
                }
            });
        });
        if auto {
            small(
                ui,
                "Автопоиск включён на всех локальных дисках. Папки внутри них остаются в поиске.",
            );
        } else {
            small(
                ui,
                "Отключение источника не удаляет файлы. Проекты VCC останутся в списке.",
            );
        }
        if self.st.dialog.cover {
            if sources == 0 {
                small(
                    ui,
                    if auto {
                        "Включён поиск на всех дисках. Отдельных папок и файлов нет."
                    } else {
                        "Пока нет подключённых папок или файлов."
                    },
                );
            } else {
                let search = sources > 6;
                let changed = search
                    && ui
                        .add(
                            TextEdit::singleline(&mut self.st.dialog.input)
                                .margin(Margin::symmetric(10, 7))
                                .desired_width(f32::INFINITY)
                                .hint_text("Найти диск, папку или файл"),
                        )
                        .changed();
                if !search {
                    self.st.dialog.input.clear();
                }
                let query = &self.st.dialog.input;
                let paths: Vec<_> = [("roots", "detach"), ("files", "forget")]
                    .into_iter()
                    .flat_map(|(key, op)| {
                        arr(&self.data.catalog, key)
                            .iter()
                            .filter_map(Value::as_str)
                            .filter(|p| matches(p, query))
                            .map(move |p| (op, p.to_owned()))
                    })
                    .collect();
                if paths.is_empty() {
                    small(ui, "Нет совпадений");
                }
                let line = 54.;
                let stride = line + ui.spacing().item_spacing.y;
                let available = height - if search { 42. } else { 0. };
                let visible = ((available + ui.spacing().item_spacing.y) / stride)
                    .floor()
                    .max(1.);
                let mut area = ScrollArea::vertical()
                    .id_salt("source-paths")
                    .max_height(visible * stride - ui.spacing().item_spacing.y)
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    );
                if changed {
                    area = area.vertical_scroll_offset(0.);
                }
                area.show_rows(ui, line, paths.len(), |ui, range| {
                    for (op, p) in &paths[range] {
                        ui.push_id((op, p), |ui| {
                            let width = ui.available_width();
                            let row = &self.data.storage["folders"][p];
                            let detail = if row["offline"] == true {
                                "Недоступно".to_owned()
                            } else if row.is_object() {
                                format!(
                                    "Проекты · {}     Ассеты · {}",
                                    bytes(row["projectBytes"].as_u64().unwrap_or_default()),
                                    bytes(row["assetBytes"].as_u64().unwrap_or_default())
                                )
                            } else if *op == "forget" {
                                "Отдельный файл".to_owned()
                            } else {
                                "Подключённая папка".to_owned()
                            };
                            ui.allocate_ui_with_layout(
                                vec2(width, line),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.colored_label(
                                        palette(ui).sub,
                                        RichText::new(if *op == "forget" {
                                            ic::CUBE
                                        } else {
                                            ic::FOLDER
                                        })
                                        .size(19.),
                                    );
                                    let w = ui.available_width() - 104.;
                                    ui.allocate_ui_with_layout(
                                        vec2(w, 42.),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(w);
                                            ui.spacing_mut().item_spacing.y = 4.;
                                            ui.add(
                                                Label::new(RichText::new(p).size(15.).strong())
                                                    .truncate(),
                                            )
                                            .on_hover_text(p);
                                            small(ui, detail);
                                        },
                                    );
                                    right(ui, |ui| {
                                        if ui
                                            .add_enabled_ui(!self.st.scan, |ui| {
                                                icon(ui, ic::X, "Отключить без удаления", 3)
                                            })
                                            .inner
                                        {
                                            self.send(json!({"op":op,"path":p}));
                                        }
                                        if icon(ui, ic::FOLDER_OPEN, "Открыть папку", 0)
                                        {
                                            if *op == "forget" {
                                                self.folder(p)
                                            } else {
                                                self.open(p)
                                            }
                                        }
                                    });
                                },
                            );
                        });
                    }
                });
            }
        } else {
            ScrollArea::vertical()
                .id_salt("storage-disks")
                .max_height(height)
                .show(ui, |ui| {
                    if disks == 0 {
                        small(
                            ui,
                            if self.st.busy > 0 {
                                "Считаем размер проектов…"
                            } else {
                                "Подключите папку или диск для подсчёта места."
                            },
                        );
                    }
                    for (name, row) in self.data.storage["disks"].as_object().into_iter().flatten()
                    {
                        let total = row["total"].as_u64().unwrap_or_default();
                        let free = row["free"].as_u64().unwrap_or_default();
                        let a = row["projectBytes"].as_u64().unwrap_or_default();
                        let b = row["assetBytes"].as_u64().unwrap_or_default();
                        ui.horizontal(|ui| {
                            label(ui, name);
                            right(ui, |ui| {
                                if total == 0 {
                                    small(ui, "Объём диска недоступен")
                                } else {
                                    small(
                                        ui,
                                        format!("Свободно {} из {}", bytes(free), bytes(total)),
                                    )
                                }
                            })
                        });
                        if total > 0 {
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 8.),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(rect, 4., palette(ui).line);
                            let mut start = rect.min;
                            for (n, color) in [
                                (a, palette(ui).pur),
                                (b, palette(ui).green),
                                (
                                    total
                                        .saturating_sub(free)
                                        .saturating_sub(a)
                                        .saturating_sub(b),
                                    Color32::from_rgb(69, 69, 93),
                                ),
                            ] {
                                let width = (rect.width() * n as f32 / total.max(1) as f32)
                                    .min(rect.right() - start.x);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(start, vec2(width, 8.)),
                                    1.,
                                    color,
                                );
                                start.x += width;
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                palette(ui).pur,
                                format!("Проекты · {} · {}", row["projects"], bytes(a)),
                            );
                            ui.colored_label(
                                palette(ui).green,
                                format!("Ассеты · {} · {}", row["assets"], bytes(b)),
                            );
                        });
                        ui.add_space(12.);
                    }
                });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.st.scan, |ui| {
                if action(ui, "Подключить папки", 1)
                    && self.worker.is_some()
                    && let Some(paths) = rfd::FileDialog::new().pick_folders()
                {
                    self.send(json!({"op":"attach","paths":paths}));
                }
                if action(
                    ui,
                    if auto {
                        "Отключить автопоиск"
                    } else {
                        "Найти на всех дисках"
                    },
                    0,
                ) {
                    self.send(json!({"op":"drives","enabled":!auto}));
                }
                if count > 0 && action(ui, &format!("Добавить в VCC · {count}"), 4) {
                    self.register_all()
                }
            });
        });
    }
}

impl Shelf {
    pub(super) fn template_request(&mut self, mut q: Value) {
        q["versions"] = json!(
            self.data
                .editors
                .iter()
                .map(|e| s(e, "version"))
                .collect::<Vec<_>>()
        );
        self.send(q)
    }
    pub(super) fn resource_actions(&mut self, ui: &mut Ui) {
        match self.st.resources {
            2 => {
                if action(ui, "Новый шаблон", 1) {
                    self.edit_template(&Value::Null);
                }
                if icon(ui, ic::UPLOAD_SIMPLE, "Импорт шаблона", 0)
                    && self.worker.is_some()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Шаблон", &["alcomtemplate"])
                        .pick_file()
                {
                    self.template_request(json!({"op":"vpm_template_save","source":path}))
                }
                if icon(ui, ic::ARROWS_CLOCKWISE, "Обновить шаблоны", 0) {
                    self.template_request(json!({"op":"vpm_templates"}))
                }
            }
            1 => {
                if action(ui, "Добавить папку", 1)
                    && self.worker.is_some()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    self.send(json!({"op":"vpm_local","path":p}));
                }
            }
            _ => {
                if action(ui, "Добавить источник", 1) {
                    self.popup("Добавить источник", Value::Null)
                }
                if icon(ui, ic::UPLOAD_SIMPLE, "Импорт репозиториев", 0)
                    && self.worker.is_some()
                    && let Some(file) = rfd::FileDialog::new()
                        .add_filter(
                            "Список источников",
                            &["txt", "alcomrepositories", "alcomrepos"],
                        )
                        .pick_file()
                {
                    self.send(json!({"op":"vpm_preview_repos","path":file}));
                }
                if icon(ui, ic::DOWNLOAD_SIMPLE, "Экспорт репозиториев", 0) {
                    self.popup("Экспорт репозиториев", Value::Null);
                }
            }
        }
    }
    pub(super) fn edit_template(&mut self, t: &Value) {
        self.popup("Шаблон проекта", t.clone());
        let d = &t["definition"];
        self.st.dialog.input = s(t, "name").to_owned();
        self.st.dialog.extra = s(d, "id").into();
        self.st.dialog.plan = if d.is_object() {
            d.clone()
        } else {
            json!({"$type":"com.anatawa12.vrc-get.custom-template","formatVersion":"1.0","base":templates::BASES[0],"vpmDependencies":{},"unityPackages":[]})
        };
        self.st.dialog.request = json!({"unity":s(d,"unityVersion"),"deps":d["vpmDependencies"].as_object().into_iter().flatten().map(|(k,v)|format!("{k} = {}",v.as_str().unwrap_or("*"))).collect::<Vec<_>>().join("\n")});
    }
    fn template_rows(&mut self, ui: &mut Ui) {
        for t in self.data.templates.as_array().cloned().unwrap_or_default() {
            if !matches(
                &format!("{} {}", s(&t, "name"), s(&t, "id")),
                &self.st.query,
            ) {
                continue;
            }
            wrap(ui, |ui| {
                ui.horizontal(|ui|{
                    if !s(&t,"id").is_empty() && icon(ui,ic::STAR,"Избранное",if t["favorite"]==true{4}else{0}){
                        self.template_request(json!({"op":"vpm_template_star","id":t["id"],"favorite":t["favorite"]!=true}));
                    }
                    ui.allocate_ui_with_layout(vec2((ui.available_width()-315.).max(130.),46.),Layout::top_down(Align::Min),|ui|{
                        label(ui,s(&t,"name"));
                        if let Some(e)=t["error"].as_str(){ui.colored_label(palette(ui).red,e);}else{small(ui,arr(&t,"versions").iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "));}
                    });
                    right(ui,|ui|{
                        if t["definition"].is_object(){
                            if icon(ui,ic::TRASH,"Удалить шаблон",3){self.popup("Удалить шаблон",t.clone());}
                            if icon(ui,ic::DOWNLOAD_SIMPLE,"Экспорт шаблона",0)&&self.worker.is_some()&&let Some(dest)=rfd::FileDialog::new().set_file_name("project.alcomtemplate").save_file(){self.template_request(json!({"op":"vpm_template_export","id":t["id"],"hash":t["hash"],"dest":dest}));}
                            if icon(ui,ic::PENCIL_SIMPLE,"Изменить шаблон",0){self.edit_template(&t);}
                        }else if icon(ui,ic::FOLDER,"Показать в папке",0){self.folder(s(&t,"path"));}
                        if t["error"].is_null()&&action(ui,"Создать проект",2){self.new_project();self.st.dialog.item["template"]=t.clone();self.st.dialog.item["kind"]=t["kind"].clone();}
                    })
                });
            });
        }
        if self.data.templates.as_array().is_none_or(Vec::is_empty) {
            small(
                ui,
                "Здесь появятся ваши шаблоны и папки из VCC. Встроенные доступны при создании проекта.",
            );
        }
    }
    pub(super) fn template_editor(&mut self, ui: &mut Ui, t: &Value) {
        let mut save = false;
        let mut bad = None;
        let d = &mut self.st.dialog;
        ui.label("Название");
        ui.text_edit_singleline(&mut d.input);
        ui.label("ID для наследования");
        ui.add_enabled(
            s(t, "id").is_empty(),
            TextEdit::singleline(&mut d.extra).hint_text("Необязательно"),
        );
        let mut base = s(&d.plan, "base").to_owned();
        let options = templates::BASES
            .iter()
            .zip(["Аватар", "Мир", "Пустой"])
            .map(|(k, v)| (k.to_string(), v.to_owned()))
            .chain(
                self.data
                    .templates
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| !s(&r["definition"], "id").is_empty() && r["id"] != t["id"])
                    .map(|r| (s(r, "id").into(), s(r, "name").into())),
            )
            .collect::<Vec<_>>();
        let current = options
            .iter()
            .find(|r| r.0 == base)
            .map(|r| r.1.clone())
            .unwrap_or_else(|| base.clone());
        ComboBox::from_label("Основа")
            .selected_text(current)
            .show_ui(ui, |ui| {
                for (k, v) in options {
                    ui.selectable_value(&mut base, k, v);
                }
            });
        d.plan["base"] = json!(base);
        let mut unity = s(&d.request, "unity").to_string();
        let mut deps = s(&d.request, "deps").to_string();
        ui.label("Версия Unity");
        ui.add(TextEdit::singleline(&mut unity).hint_text("Например 2022.x.x"));
        ui.label("Зависимости VPM");
        ui.add(
            TextEdit::multiline(&mut deps)
                .hint_text("com.example.package = 1.0.0")
                .desired_width(f32::INFINITY)
                .desired_rows(3),
        );
        d.request = json!({"unity":unity,"deps":deps});
        if action(ui, "Добавить UnityPackage", 2)
            && self.worker.is_some()
            && let Some(files) = rfd::FileDialog::new()
                .add_filter("Пакет", &["unitypackage"])
                .pick_files()
        {
            for p in files {
                if let Some(list) = d.plan["unityPackages"].as_array_mut() {
                    list.push(json!(p));
                }
            }
        }
        let mut remove = None;
        for (i, p) in arr(&d.plan, "unityPackages").iter().enumerate() {
            ui.horizontal(|ui| {
                if icon(ui, ic::X, "Убрать из шаблона", 3) {
                    remove = Some(i)
                }
                small(ui, p.as_str().unwrap_or_default());
            });
        }
        if let Some(i) = remove {
            d.plan["unityPackages"].as_array_mut().unwrap().remove(i);
        }
        if action(ui, "Сохранить шаблон", 1) {
            let mut pkgs = json!({});
            for line in deps.lines().map(str::trim).filter(|v| !v.is_empty()) {
                if let Some((k, v)) = line.split_once('=') {
                    pkgs[k.trim()] = json!(v.trim());
                } else {
                    bad = Some("Укажите пакет и версию через =");
                }
            }
            d.plan["displayName"] = json!(d.input.trim());
            d.plan["vpmDependencies"] = pkgs;
            d.plan["updateDate"] = json!(jiff::Timestamp::now());
            d.plan["id"] = json!((!d.extra.trim().is_empty()).then_some(d.extra.trim()));
            d.plan["unityVersion"] = json!((!unity.trim().is_empty()).then_some(unity.trim()));
            save = true;
        }
        if let Some(msg) = bad {
            self.fail(msg.into())
        } else if save {
            let definition = d.plan.clone();
            self.template_request(json!({"op":"vpm_template_save","id":t["id"],"hash":t["hash"],"definition":definition}));
        }
    }
}

impl Shelf {
    pub(super) fn has_locations(c: &Value) -> bool {
        c["drives"] == true || !arr(c, "roots").is_empty() || !arr(c, "files").is_empty()
    }
    pub(super) fn start_setup(&mut self) {
        let drives = arr(&self.data.catalog, "availableDrives").to_vec();
        self.popup("Где искать проекты и ассеты?", json!({"drives":drives}));
        self.st.dialog.locations = drives
            .iter()
            .filter_map(|d| d.as_str().map(str::to_owned))
            .collect();
    }
    pub(super) fn setup_ui(&mut self, ui: &mut Ui) {
        let height = (ui.ctx().content_rect().height()
            - 224.
            - if self.st.error.is_empty() { 0. } else { 65. })
        .clamp(116., 380.);
        ScrollArea::vertical().id_salt("setup-locations").max_height(height).show(ui,|ui|{
        ui.add_space(6.);
        ui.label(
            "Shelf найдёт проекты Unity, пакеты и архивы. Все файлы останутся на своих местах.",
        );
        if !self.data.projects.is_empty() {
            small(
                ui,
                format!(
                    "Уже подключено через VCC · {}. Выбирать эти проекты повторно не нужно.",
                    self.data.projects.len()
                ),
            );
        }
        ui.add_space(12.);
        let d = &mut self.st.dialog;
        let disks = arr(&d.item, "drives");
        if !disks.is_empty() {
            label(ui, "Диски");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 14.;
                for drive in disks.iter().filter_map(Value::as_str) {
                    let mut enabled = d.locations.iter().any(|v| v == drive);
                    if ui
                        .add_sized([92., 36.], Checkbox::new(&mut enabled, drive))
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .changed()
                    {
                        if enabled {
                            d.locations.push(drive.into())
                        } else {
                            d.locations.retain(|v| v != drive)
                        }
                    }
                }
            });
            ui.add_space(6.);
        }
        ui.horizontal(|ui| {
            if action(ui, "Выбрать папки", 2)
                && self.worker.is_some()
                && let Some(paths) = rfd::FileDialog::new().pick_folders()
            {
                let folders: Vec<_> = paths
                    .into_iter()
                    .filter_map(|p| p.into_os_string().into_string().ok())
                    .collect();
                if !folders.is_empty() {
                    d.locations.retain(|v| !disks.iter().any(|disk| disk == v));
                    for folder in folders {
                        if !d.locations.contains(&folder) {
                            d.locations.push(folder)
                        }
                    }
                }
            }
            small(ui, "Для поиска только в выбранных папках");
        });
        let mut remove = None;
        for (i, p) in d
            .locations
            .iter()
            .enumerate()
            .filter(|(_, p)| !disks.iter().any(|disk| disk == *p))
        {
            ui.horizontal(|ui| {
                if icon(ui, ic::X, "Убрать из поиска", 0) {
                    remove = Some(i)
                }
                ui.add(Label::new(p).truncate()).on_hover_text(p);
            });
        }
        if let Some(i) = remove {
            d.locations.remove(i);
        }
        });
        let paths = self.st.dialog.locations.clone();
        ui.add_space(6.);
        ui.separator();
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if action(ui, "Пропустить", 0) {
                self.preference("setupSkipped", true);
                self.close();
            }
            right(ui, |ui| {
                ui.add_enabled_ui(!paths.is_empty() && !self.st.scan, |ui| {
                    if action(ui, "Начать поиск", 1) {
                        self.close();
                        self.send(json!({"op":"attach","paths":paths}));
                    }
                });
            });
        });
        small(ui, "Изменить выбор можно в разделе «Диски и папки».");
    }
}
