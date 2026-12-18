// SPDX-License-Identifier: MPL-2.0
use super::*;
impl Shelf {
    pub(super) fn pick(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "Файлы ассетов",
                &[
                    "unitypackage",
                    "zip",
                    "fbx",
                    "spp",
                    "blend",
                    "psd",
                    "prefab",
                    "spsm",
                    "7z",
                    "rar",
                    "obj",
                    "gltf",
                    "glb",
                ],
            )
            .pick_files()
        {
            self.send(json!({"op":"pick","paths":paths}))
        }
    }
    pub(super) fn dependency_packages(&mut self, a: &Value) {
        if self.st.project.is_empty() {
            self.fail("Сначала выберите проект".into());
            return;
        }
        self.drill_down(5);
        self.st.filter = 3;
        self.st.deps = arr(a, "dependencies")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        self.st.selected.clear();
        self.data.packages.clear();
        self.packages(false);
    }
    pub(super) fn request_asset(&mut self, a: &Value, op: &str) {
        if self.st.project.is_empty() {
            self.fail("Сначала выберите проект".into());
            return;
        }
        self.send(json!({"op":op,"path":a["path"],"member":a["member"],"project":self.st.project}))
    }
    fn filter_items(&mut self) {
        let st = &mut self.st;
        st.dirty = false;
        let items = arr(&self.data.catalog, "items");
        let mut counts = HashMap::<&str, usize>::new();
        for a in items {
            *counts.entry(s(a, "sha")).or_default() += 1
        }
        let mut seen = HashSet::new();
        st.visible = items
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                let id = s(a, "sha");
                let product = &self.data.products[id];
                let bad = a["error"].is_string();
                let show = match st.tab {
                    0 => !bad || self.data.prefs["hideBroken"] != true,
                    1 => !bad && a["source"] != true,
                    2 => a["source"] == true,
                    3 => self.data.stars.contains(id),
                    4 => !id.is_empty() && counts[id] > 1,
                    5 => bad,
                    _ => false,
                };
                if !show {
                    return false;
                }
                if !st.query.is_empty()
                    && !matches(
                        &format!(
                            "{} {} {} {} {}",
                            s(a, "name"),
                            s(a, "path"),
                            s(a, "member"),
                            s(product, "title"),
                            s(product, "author")
                        ),
                        &st.query,
                    )
                {
                    return false;
                }
                (st.tab != 3 && (st.tab != 0 || self.data.prefs["collapseCopies"] != true))
                    || id.is_empty()
                    || seen.insert(id)
            })
            .map(|(i, _)| i)
            .collect();
        st.visible.sort_by_cached_key(|&i| {
            let a = &items[i];
            let title = if st.tab == 4 {
                s(a, "sha")
            } else {
                s(&self.data.products[s(a, "sha")], "title")
            };
            (
                if st.sort == 5 {
                    u64::MAX - a["modifiedMs"].as_u64().unwrap_or_default()
                } else if st.sort == 6 {
                    u64::MAX - a["size"].as_u64().unwrap_or_default()
                } else {
                    0
                },
                if title.is_empty() {
                    s(a, "name")
                } else {
                    title
                }
                .to_lowercase(),
            )
        });
        if st.reverse {
            st.visible.reverse()
        }
    }
    pub(super) fn library(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let tight=ui.available_width()<790.;
            if tight{ui.spacing_mut().item_spacing.x=5.;}
            for (i, name) in TABS.iter().enumerate() {
                let label = if i == 3 {
                    format!("{name} · {}", self.data.stars.len())
                } else {
                    name.to_string()
                };
                if padded_button(ui,&label,if self.st.tab==i{2}else{0},0.,if tight{6.}else{10.}).clicked(){
                    self.tab(i)
                }
            }
        });
        if self.st.tab == 6 {
            self.projects(ui);
            return;
        }
        if self.st.tab >= 7 {
            self.history(ui);
            return;
        }
        if self.st.dirty {
            self.filter_items()
        }
        ui.horizontal_wrapped(|ui| {
            if !self.st.returns.is_empty() && icon(ui, ic::ARROW_LEFT, "Назад · Alt + ←", 2)
            {
                self.back();
                return;
            }
            if self.st.pinned_project {
                let selected = leaf(&self.st.project).chars().take(22).collect::<String>();
                if icon(
                    ui,
                    &format!("{}  {}", selected, ic::X),
                    "Снять выбор проекта",
                    2,
                ) {
                    self.st.pinned_project = false;
                }
            }
            for (key, t) in [(1, "Название"), (6, "Размер"), (5, "Дата")] {
                let active = self.st.sort == key || key == 1 && self.st.sort == 0;
                if action(
                    ui,
                    &format!(
                        "{} {}",
                        t,
                        if !active {
                            ""
                        } else if self.st.reverse == (key == 1) {
                            ic::ARROW_DOWN
                        } else {
                            ic::ARROW_UP
                        }
                    ),
                    if active { 2 } else { 0 },
                ) {
                    self.st.reverse = active && !self.st.reverse;
                    self.st.sort = key;
                    self.st.dirty = true;
                    self.st.num = 0
                }
            }
            if icon(ui, ic::LIST, "Список", if self.st.grid { 0 } else { 2 }) {
                self.st.grid = false;
                self.preference("listView", true)
            }
            if icon(
                ui,
                ic::SQUARES_FOUR,
                "Плитки",
                if self.st.grid { 2 } else { 0 },
            ) {
                self.st.grid = true;
                self.preference("listView", false)
            }
            if self.st.tab == 4 && action(ui, "Убрать дубли из каталога", 2) {
                self.preference("collapseCopies", true);
                self.tab(0)
            }
        });
        if self.st.page != 1 || self.st.tab >= 6 {
            return;
        }
        let per = 36;
        let count = self.st.visible.len();
        self.pager(ui, count, per);
        let grid = self.st.grid;
        let cols = if grid {
            (ui.available_width() / 228.).floor().max(1.) as usize
        } else {
            1
        };
        let rows: Vec<_> = self
            .st
            .visible
            .iter()
            .skip(self.st.num * per)
            .take(per)
            .map(|i| self.data.catalog["items"][*i].clone())
            .collect();
        if self.st.tab == 5 {
            for w in arr(&self.data.catalog, "warnings").iter().take(6) {
                small(ui, w.as_str().unwrap_or(""))
            }
        }
        if count == 0 {
            ui.add_space(28.);
            ui.vertical_centered(|ui| {
                ui.heading("Ничего не найдено");
                if self.st.tab == 0 && action(ui, "Подключить диск или папку", 1)
                {
                    self.storage()
                }
            });
            return;
        }
        ScrollArea::vertical()
            .id_salt((
                "library",
                self.st.tab,
                self.st.num,
                self.st.sort,
                self.st.reverse,
                grid,
                self.st.query.clone(),
            ))
            .show_rows(
                ui,
                if grid {
                    246.
                } else if self.compact() {
                    70.
                } else {
                    90.
                },
                rows.len().div_ceil(cols),
                |ui, range| {
                    for n in range {
                        ui.columns(cols, |cells| {
                            for (j, cell) in cells.iter_mut().enumerate() {
                                if let Some(a) = rows.get(n * cols + j) {
                                    cell.push_id(n * cols + j, |ui| self.asset_row(ui, a, grid));
                                }
                            }
                        })
                    }
                },
            );
    }
    fn asset_row(&mut self, ui: &mut Ui, a: &Value, grid: bool) {
        let k = s(a, "sha");
        let product = &self.data.products[k];
        let title = if s(product, "title").is_empty() {
            s(a, "name")
        } else {
            s(product, "title")
        }
        .to_owned();
        let path = s(a, "path");
        let file = if s(a, "member").is_empty() {
            path
        } else {
            s(a, "member")
        };
        let info = format!(
            "{}  ·  {}  {}  {}",
            Path::new(file)
                .extension()
                .unwrap_or_default()
                .to_string_lossy(),
            bytes(a["size"].as_u64().unwrap_or_default()),
            a["modifiedMs"]
                .as_i64()
                .filter(|v| *v > 0)
                .map(date)
                .unwrap_or_default(),
            s(product, "author")
        );
        let mut details = false;
        let bounds = Rect::from_min_size(
            ui.next_widget_position(),
            vec2(
                ui.available_width(),
                if grid {
                    246.
                } else if self.compact() {
                    70.
                } else {
                    85.
                },
            ),
        );
        Frame::new()
            .fill(if ui.rect_contains_pointer(bounds) {
                shade(
                    ui,
                    Color32::from_rgb(32, 35, 55),
                    Color32::from_rgb(237, 232, 253),
                )
            } else {
                palette(ui).card
            })
            .inner_margin(Margin::symmetric(
                10,
                if self.compact() && !grid { 5 } else { 10 },
            ))
            .corner_radius(10)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if grid {
                    details |= self.picture(ui, a, false, vec2(ui.available_width(), 118.));
                }
                ui.horizontal(|ui| {
                    if !grid {
                        details |= self.picture(
                            ui,
                            a,
                            false,
                            vec2(80., if self.compact() { 60. } else { 65. }),
                        );
                    }
                    let width = (ui.available_width() - if grid { 0. } else { 244. }).max(100.);
                    let text = ui.allocate_ui_with_layout(
                        vec2(width, 60.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.style_mut().interaction.selectable_labels = false;
                            ui.set_width(width);
                            ui.spacing_mut().item_spacing.y = 3.;
                            label(ui, &title);
                            small(ui, &info);
                            if a["error"].is_string() {
                                ui.add(
                                    Label::new(RichText::new(s(a, "error")).color(palette(ui).red))
                                        .truncate(),
                                );
                            } else {
                                small(ui, path)
                            }
                        },
                    );
                    details |= ui
                        .interact(
                            text.response.rect,
                            ui.id().with("asset-description"),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(path)
                        .clicked();
                    if !grid {
                        right(ui, |ui| self.asset_actions(ui, a))
                    }
                });
                if grid {
                    ui.horizontal(|ui| right(ui, |ui| self.asset_actions(ui, a)));
                }
            });
        if details {
            self.asset_details(a)
        }
    }
    pub(super) fn asset_details(&mut self, a: &Value) {
        self.popup("Ассет", a.clone());
        let item = &self.data.products[s(a, "sha")];
        self.st.dialog.input = s(item, "url").into();
        self.st.dialog.extra = if s(item, "title").is_empty() {
            s(a, "name")
        } else {
            s(item, "title")
        }
        .into()
    }
    pub(super) fn asset_actions(&mut self, ui: &mut Ui, a: &Value) {
        let k = s(a, "sha");
        let favorite = self.data.stars.contains(k);
        let deps = !arr(a, "dependencies").is_empty();
        let package = a["source"] != true && !deps && !k.is_empty() && a["error"].is_null();
        ui.spacing_mut().item_spacing.x = 7.;
        if package {
            let more = btn(ui, ic::DOTS_THREE, 0).on_hover_text("Другие действия");
            Popup::menu(&more).show(|ui| {
                for (n, title) in [
                    "Открыть папку",
                    "Скрыть из библиотеки",
                    "Сравнить и заменить",
                    "Удалить из проекта",
                ]
                .iter()
                .enumerate()
                {
                    if n == 3 {
                        ui.separator();
                    }
                    if menu_item(
                        ui,
                        [
                            ic::FOLDER_OPEN,
                            ic::EYE_SLASH,
                            ic::ARROWS_LEFT_RIGHT,
                            ic::TRASH,
                        ][n],
                        title,
                        n == 3,
                    ) {
                        ui.close();
                        match n {
                            0 => self.folder(s(a, "path")),
                            1 => self.popup("Скрыть из библиотеки", a.clone()),
                            2 => self.asset_target(a, "replace"),
                            _ => self.asset_target(a, "remove"),
                        }
                    }
                }
            });
            if action(ui, "В проект", 1) {
                self.asset_target(a, "add")
            }
        } else {
            if icon(ui, ic::FOLDER, "Открыть папку", 0) {
                self.folder(s(a, "path"))
            }
            if icon(ui, ic::X, "Скрыть из библиотеки", 3) {
                self.popup("Скрыть из библиотеки", a.clone())
            }
            if deps && icon(ui, ic::TREE_STRUCTURE, "Зависимости проекта", 2) {
                self.asset_target(a, "add")
            }
        }
        if !k.is_empty()
            && icon(
                ui,
                ic::STAR,
                if favorite {
                    "Убрать из избранного"
                } else {
                    "В избранное"
                },
                if favorite { 4 } else { 0 },
            )
        {
            self.toggle_star(k)
        }
        if package && icon(ui, ic::MAGNIFYING_GLASS, "Найти в магазине", 0) {
            self.asset_details(a);
        }
    }
    pub(super) fn toggle_star(&mut self,key:&str){
        if key.is_empty(){return}
        let enabled=!self.data.stars.remove(key);
        if enabled{self.data.stars.insert(key.to_owned());}
        self.st.dirty=true;
        self.send(json!({"op":"stars","favorite":key,"enabled":enabled}))
    }
    pub(super) fn asset_target(&mut self, a: &Value, op: &str) {
        if self.st.pinned_project && !self.st.project.is_empty() {
            if !arr(a, "dependencies").is_empty() {
                self.dependency_packages(a)
            } else {
                self.request_asset(a, op)
            }
        } else {
            self.import_step(
                match op {
                    "remove" => "Удалить из проекта",
                    "replace" => "Сравнить и заменить",
                    _ => "Добавить в проект",
                },
                a.clone(),
            );
        }
    }
    fn history(&mut self, ui: &mut Ui) {
        let backups = self.st.tab == 8;
        ui.horizontal_wrapped(|ui| {
            self.select_project(ui);
            if backups {
                let ready = !self.st.project.is_empty() && self.st.writes == 0;
                ui.add_enabled_ui(ready, |ui| {
                    if action(ui, &format!("{}  Создать бекап", ic::PLUS), 1) {
                        self.send(json!({"op":"backup","project":self.st.project}));
                    }
                });
                if !ready {
                    small(
                        ui,
                        if self.st.project.is_empty() {
                            "Выберите проект"
                        } else {
                            "Идёт запись…"
                        },
                    )
                }
            }
            if icon(ui, ic::ARROWS_CLOCKWISE, "Обновить список", 0) {
                self.load_tab()
            }
        });
        if backups {
            if self.st.project.is_empty() {
                return;
            }
            ui.add_space(6.);
            label(ui, backup_summary(&self.data.backups));
            small(
                ui,
                "Восстановление создаёт отдельную папку рядом с проектом.",
            );
            ScrollArea::vertical()
                .id_salt(("backups", &self.st.project))
                .show(ui, |ui| {
                    for row in self.data.backups.clone() {
                        if !matches(
                            &format!("{} {}", backup_title(&row), s(&row, "path")),
                            &self.st.query,
                        ) {
                            continue;
                        }
                        ui.separator();
                        ui.push_id(s(&row, "id"), |ui| {
                            if self.backup_row(ui, &row, self.st.writes == 0) {
                                self.popup("Восстановить копию", row.clone());
                            }
                        });
                    }
                });
            return;
        }
        let mode_name=|r:&Value|match s(r,"mode"){
            "add"=>"Импорт","replace"=>"Замена","remove"=>"Удаление","undo"=>"Откат",_=>"Изменение",
        };
        let rows:Vec<_>=self.data.history.iter().filter(|r|{
            matches(&format!("{} {} {}",s(r,"package"),mode_name(r),date(r["when"].as_i64().unwrap_or(0).saturating_mul(1000))),&self.st.query)
        }).cloned().collect();
        if rows.is_empty() && self.st.busy == 0 {
            small(ui,if self.st.query.is_empty(){"Нет изменений из Shelf"}else{"В истории нет совпадений"})
        }
        ScrollArea::vertical().show(ui, |ui| {
            for r in rows {
                let path = s(&r, "package");
                ui.push_id(s(&r, "id"), |ui| {
                    wrap(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(
                                vec2((ui.available_width() - 252.).max(125.), 48.),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    let stamp=r["when"].as_i64().unwrap_or_default().saturating_mul(1000);
                                    let name=leaf(path);
                                    ui.add(Label::new(RichText::new(if name.is_empty(){"Пакет Unity"}else{name}).strong().size(15.)).truncate()).on_hover_text(path);
                                    small(ui,format!("{}    ·    {}    ·    Файлов {}",mode_name(&r),date(stamp),r["count"]));
                                },
                            );
                            right(ui, |ui| {
                                if r["undone"] == true {
                                    small(ui, "Отменено")
                                } else if btn(ui, "Откатить", 2).on_hover_text("Сначала посмотреть изменения").clicked() && self.st.writes==0 {
                                    self.send(
                                        json!({"op":"undo","project":self.st.project,"id":r["id"]}),
                                    )
                                }
                            });
                        });
                    })
                });
            }
        });
    }
}
