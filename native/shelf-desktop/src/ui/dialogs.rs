// SPDX-License-Identifier: MPL-2.0
use super::*;
impl Shelf {
    pub(super) fn dialog(&mut self, ctx: &Context) {
        let k = self.st.dialog.kind.clone();
        let item = self.st.dialog.item.clone();
        let path = s(&item, "path");
        let colors = if ctx.style().visuals.dark_mode {
            DARK
        } else {
            LIGHT
        };
        let reply=Modal::new(Id::new(("shelf-modal",&k))).frame(Frame::new().fill(colors.card).inner_margin(21).corner_radius(16).stroke(Stroke::new(1_f32,colors.line))).show(ctx,|ui|{
 if matches!(k.as_str(),"Проект"|"Смена версии Unity"|"Диски и папки"|"Где искать проекты и ассеты?"){ui.set_max_height((ctx.content_rect().height()-76.).clamp(380.,610.));}
 ui.set_width((ctx.content_rect().width()-90.).clamp(340.,706.));
 if k=="Ассет"{self.asset_card(ui,&item);return;}
 let picker=matches!(k.as_str(),"Добавить в проект"|"Удалить из проекта"|"Сравнить и заменить");
 ui.horizontal(|ui|{
 if self.st.dialog.previous.is_some() && self.st.writes==0 && icon(ui,ic::ARROW_LEFT,"Назад",0){self.import_back();return}
 ui.heading(if k=="Проект"{"Настройки проекта"}else if k=="VPM"{"Изменения пакетов"}else{&k});if self.st.busy>0{ui.spinner();}right(ui,|ui|if icon(ui,ic::X,"Закрыть",0){self.close()})});
 if self.st.dialog.kind!=k{return;}
 if !self.st.error.is_empty(){ScrollArea::vertical().id_salt("modal-error").max_height(54.).show(ui,|ui|{ui.colored_label(palette(ui).red,&self.st.error);});}
 ui.separator();
 if k=="VPM"{self.package_plan(ui);return;}
 if k=="Диски и папки"{self.storage_ui(ui);return;}
 if k=="Где искать проекты и ассеты?"{self.setup_ui(ui);return;}
 if k=="Изменения"{self.import_plan(ui);return;}
 if picker{self.import_projects(ui,&item,&k);return;}
 if k=="Проект"{
    let h=(ctx.content_rect().height()-203.-if self.st.error.is_empty(){0.}else{64.}).clamp(190.,474.);

    ScrollArea::vertical().id_salt(("settings",self.st.dialog.cover)).max_height(h).auto_shrink([false,false]).show(ui,|ui|self.project_settings(ui,&item));
    self.project_footer(ui,&item);
    return;
 }
 let reserve=if k=="Смена версии Unity" && self.st.error.is_empty(){132.}else{190.};
 ScrollArea::vertical().id_salt(&k).max_height((ctx.content_rect().height()-reserve).max(265.)).show(ui,|ui|{
 match k.as_str(){
 "Проверка источника"=>{ui.label("Проверяем адрес и ищем повторы в списке репозиториев.");},
 "Импорт шаблона"=>{ui.label(s(&item,"source"));ui.label("Шаблон будет сохранён в списке. Создание проекта и установка пакетов выполняются отдельно.");if action(ui,"Добавить шаблон",1){self.template_request(item.clone())}},
 #[cfg(windows)]
 "Ссылки VCC"=>{ui.label("Добавьте Shelf в список приложений Windows для ссылок vcc://, alcom:// и файлов шаблонов и репозиториев. Затем выберите нужные привязки в настройках Windows.");small(ui,"Текущие приложения по умолчанию сохранятся до вашего выбора.");if action(ui,"Добавить и открыть настройки Windows",1)&&self.worker.is_some(){match links::register(){Ok(())=>{self.close();self.open("ms-settings:defaultapps")},Err(e)=>self.fail(e.to_string())}}},
 "Шаблон проекта"=>self.template_editor(ui,&item),
 "Удалить шаблон"=>{label(ui,s(&item,"name"));small(ui,"Созданные проекты останутся на диске.");if action(ui,"Удалить шаблон",3){self.template_request(json!({"op":"vpm_template_remove","id":item["id"],"hash":item["hash"]}));}},
 "Экспорт репозиториев"=>{ui.label("Список может содержать приватные ссылки и ключи доступа. Храните файл в безопасном месте.");if action(ui,"Сохранить список",1)&&self.worker.is_some()&&let Some(path)=rfd::FileDialog::new().set_file_name("repositories.txt").save_file(){self.send(json!({"op":"vpm_export_repos","dest":path}))}},
 "Импорт репозиториев"=>{for r in arr(&item,"rows"){label(ui,s(r,"url"));if r["headers"]!=0{small(ui,"Будут отправлены заголовки авторизации из списка.")}}
 small(ui,format!("Пропущено повторов и неподходящих адресов · {}",item["skipped"]));
 if !arr(&item,"rows").is_empty()&&action(ui,"Подключить",1){let mut q=self.st.dialog.request.clone();q["op"]=json!("vpm_import_repos");q["confirm"]=item["hash"].clone();self.send(q)}},


 "Настройки библиотеки"=>{self.library_settings(ui);ui.separator();ui.horizontal(|ui|{if action(ui,"Все настройки",0){self.go(3)}right(ui,|ui|if action(ui,"Готово",1){self.close()});});},
 "Создать проект"|"Копировать проект"=>{
 ui.label("Название");ui.text_edit_singleline(&mut self.st.dialog.input);
 ui.horizontal(|ui|{if action(ui,"Папка",2)&&let Some(p)=rfd::FileDialog::new().pick_folder(){self.st.dialog.extra=p.to_string_lossy().into_owned()}ui.add(TextEdit::singleline(&mut self.st.dialog.extra).desired_width(f32::INFINITY));});
 if k=="Создать проект"{
 ui.horizontal(|ui|{for (i,t) in ["Аватар","Мир","Пустой"].iter().enumerate(){if action(ui,t,if item["kind"]==i&&!item["template"].is_object(){2}else{0}){self.st.dialog.item["kind"]=json!(i);self.st.dialog.item["template"]=Value::Null}}});
 if let Some(rows)=self.data.templates.as_array().filter(|v|!v.is_empty()){
 ComboBox::from_id_salt("custom_template").selected_text(item["template"]["name"].as_str().unwrap_or("Выбрать свой шаблон")).show_ui(ui,|ui|{
 for t in rows.iter().filter(|t|t["error"].is_null()){if ui.selectable_label(t["id"]==item["template"]["id"],s(t,"name")).clicked(){self.st.dialog.item["template"]=t.clone();self.st.dialog.item["kind"]=t["kind"].clone();}}});}
 let template=&self.st.dialog.item["template"];
 let mut versions:Vec<String>=["2022.3.22f1","6000.0.67f1","2022.3.6f1","2019.4.31f1"].iter().map(|x|x.to_string()).collect();
 if template.is_object(){
 versions=arr(template,"versions").iter().filter_map(|v|v.as_str().map(str::to_owned)).collect();
 if versions.is_empty(){ui.colored_label(palette(ui).red,"Нет совместимых версий Unity");return}
 if let Some(deps)=template["deps"].as_object(){for (name,v) in deps{small(ui,format!("{name} · {}",v.as_str().unwrap_or("*")))}}
 if template["folder"].is_string(){small(ui,s(template,"folder"))}
 for file in arr(template,"files"){small(ui,file.as_str().unwrap_or_default())}
 small(ui,"Используйте доверенные шаблоны. При открытии проекта Unity может выполнить код пакетов.");
 }else if self.st.dialog.item["kind"]==2{for e in &self.data.editors{if !versions.contains(&s(e,"version").to_owned()){versions.push(s(e,"version").to_string())}}}
 let mut v=s(&item,"version").to_owned();if !versions.contains(&v){v=versions[0].clone()}
 ComboBox::from_label("Unity").selected_text(&v).show_ui(ui,|ui|{for x in &versions{ui.selectable_value(&mut v,x.clone(),x);}});self.st.dialog.item["version"]=json!(v);
 small(ui,"Для загрузки SDK откройте «Пакеты» и проверьте зависимости.")
 }else{small(ui,"Копируются Assets, Packages и ProjectSettings без кеша Unity.")}
 if action(ui,"Создать",1){self.send(json!({"op":if k=="Создать проект"{"create"}else{"copy"},"project":path,"base":self.st.dialog.extra,"name":self.st.dialog.input,"kind":self.st.dialog.item["kind"],"template":self.st.dialog.item["template"],"version":self.st.dialog.item["version"]}))}
 },

 "Параметры запуска Unity"=>{
 ui.label("Общие параметры · один аргумент в строке");
 small(ui,"Индивидуальные параметры проекта заменяют общие.");
 ui.add(TextEdit::multiline(&mut self.st.dialog.input).desired_width(f32::INFINITY).desired_rows(3));
 ui.label("Переменные окружения · ИМЯ=значение");
 small(ui,"Хранятся в профиле Shelf открытым текстом. Не вводите пароли.");
 ui.add(TextEdit::multiline(&mut self.st.dialog.extra).desired_width(f32::INFINITY).desired_rows(3));
 if action(ui,"Сохранить параметры",1){self.send(json!({"op":"vpm_launch_defaults","args":self.st.dialog.input,"env":self.st.dialog.extra}))}
 },
 "Редакторы из Unity Hub"=>{
 if item.as_array().is_none_or(Vec::is_empty){ui.label("Новых редакторов не найдено. Можно добавить редактор вручную.");}
 for e in item.as_array().into_iter().flatten(){ui.horizontal(|ui|{
 if action(ui,"Добавить",2){self.send(json!({"op":"vpm_editor_add","path":e["path"],"version":e["version"]}))}
 label(ui,s(e,"version"));small(ui,s(e,"path"));
 });}
 },
 "Смена версии Unity"=>self.change_unity(ui,&item),
 "Запуск Unity"=>{
 label(ui,s(&item,"name"));small(ui,path);
 let version=s(&item,"version");
 let exe=item["editor"].as_str().filter(|v|!v.is_empty()).or_else(||self.data.editors.iter().find(|e|s(e,"version")==version&&Path::new(s(e,"path")).is_file()).map(|e|s(e,"path"))).unwrap_or("").to_string();
 ui.add_space(8.);
 if exe.is_empty() {
    ui.label(format!("Для проекта нужен редактор Unity {version}."));
    if action(ui,"Выбрать версию Unity",2){self.unity_picker(&item,"")}
 }else if self.other_editor(&item,&exe){
    ui.label(format!("Версия выбранного редактора отличается от Unity {version}."));
    if action(ui,"Проверить переход",2){self.unity_picker(&item,&exe)}
    if action(ui,"Настройки проекта",0){self.project_info(&item)}
 }else{
    small(ui,&exe);
    let known=self.data.editors.iter().any(|e|s(e,"path")==exe && !version.is_empty() && s(e,"version")==version);
    if !known {ui.colored_label(colors.red,format!("Версия редактора не подтверждена. Проект создан в Unity {version}. Открытие может изменить файлы."));}
    if action(ui,if known{"Открыть в Unity"}else{"Всё равно открыть в Unity"},1)&&self.worker.is_some(){
    if !crate::vpm::is_editor(&exe)||!Path::new(&exe).is_file()||Path::new(path).join("Temp/UnityLockfile").exists(){self.fail("Проверьте редактор или уже открытый проект".into())}
    else if let Err(e)=crate::vpm::check_project_version(path,version){self.fail(e)}
    else{match crate::vpm::launch_command(&exe,&item,&self.data.db["launch"]).spawn(){
    Ok(_)=>{self.close();self.send(json!({"op":"vpm_opened","project":path}))},Err(e)=>self.fail(e.to_string())}}
    }
 }
 },

 "Формат проекта"=>{label(ui,s(&item,"name"));ui.label(if item["kind"]=="LegacySdk2"{"Этот проект использует SDK2. Автоматический переход на VPM доступен для SDK3."}else{"Пакетами этого проекта управляет Unity Package Manager. Shelf не изменяет их через VPM."});},
 "Переход на VPM"=>{
 label(ui,s(&item,"name"));small(ui,path);
 ui.label("Shelf подберёт SDK3 для версии Unity проекта и заменит старые файлы SDK. Настройки ввода будут обновлены при необходимости.");
 let mut copy=self.st.dialog.plan!=false;
 ui.checkbox(&mut copy,"Работать в отдельной копии").on_hover_cursor(CursorIcon::PointingHand);
 self.st.dialog.plan=json!(copy);
 if copy{ui.label("Название папки рядом с проектом");ui.text_edit_singleline(&mut self.st.dialog.input);small(ui,"В копию войдут Assets, Packages и ProjectSettings. Оригинал сохранится.");}
 else{ui.label("Изменения затронут исходный проект. Перед применением будет создан бекап.");}
 if action(ui,"Посмотреть изменения",1){self.send(json!({"op":"vpm_plan","mode":"migrate","project":path,"copy":if copy{Some(self.st.dialog.input.trim())}else{None},"beta":self.st.beta}))}
 },
 "Добавить источник"=>{ui.add(TextEdit::singleline(&mut self.st.dialog.input).hint_text("https://…/index.json или vcc://…").desired_width(f32::INFINITY));if action(ui,"Продолжить",1){self.send(json!({"op":"vpm_preview_repos","link":self.st.dialog.input}))}},
 "Добавить редактор"=>{small(ui,path);ui.label("Версия Unity");ui.text_edit_singleline(&mut self.st.dialog.input);if action(ui,"Добавить",1){self.send(json!({"op":"vpm_editor_add","path":path,"version":self.st.dialog.input}))}},
 "Лицензия"=>{ui.label(include_str!("../../../vrc-get-gui/LICENSE"));},
 "Бекапы"=>self.backup_dialog(ui,&item),
 "Восстановить копию"=>{let project=self.st.project.clone();self.confirm_backup(ui,&project,&item,false);},
 "Обновить Shelf"=>{ui.label(format!("Установить версию {} и перезапустить приложение?",item.as_str().unwrap_or("")));
 if self.st.updating{ui.label("Скачиваем и проверяем установщик…");}
 else{ui.horizontal(|ui|{
 if ui.add_enabled_ui(self.st.busy==0 && !self.st.scan,|ui|action(ui,"Обновить",1)).inner{self.send(json!({"op":"install","expected":item}))}
 if action(ui,"Позже",0){self.close();}
 });}},
 "Отключить источник"|"Убрать редактор"|"Убрать из VCC"|"Скрыть из библиотеки"=>{
 ui.label(path);ui.label("Файлы на диске останутся на месте.");
 if action(ui,"Подтвердить",3){let op=match k.as_str(){"Отключить источник"=>"vpm_remove_source","Убрать редактор"=>"vpm_editor_remove","Убрать из VCC"=>"vpm_forget",_=>"hide"};
 self.close();self.send(json!({"op":op,"path":path,"project":path,"index":item["index"]}))}
 },_=>{}
 }
 });
 });
        if reply.should_close() && !self.st.updating {
            self.close()
        }
    }

    fn package_plan(&mut self, ui: &mut Ui) {
        let plan = self.st.dialog.plan.clone();
        let mut q = self.st.dialog.request.clone();
        let c = palette(ui);
        let problems = arr(&plan, "problems");
        let rows = arr(&plan, "rows");
        let legacy = arr(&plan, "legacy");
        let h = (ui.ctx().content_rect().height()
            - 224.
            - if self.st.error.is_empty() { 0. } else { 66. })
        .clamp(110., 480.);
        let project = leaf(s(&q, "project"));
        ui.add(Label::new(format!("{project}   ·   Пакетов {}", rows.len())).truncate())
            .on_hover_text(s(&q, "project"));
        ScrollArea::vertical()
            .id_salt(("vpm_review", self.st.dialog.request["project"].as_str()))
            .max_height(h)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for msg in problems {
                    ui.colored_label(c.red, msg.as_str().unwrap_or_default());
                }
                for row in rows {
                    let id = s(row, "id");
                    let title = row["title"].as_str().unwrap_or(id);
                    let old = s(row, "previous");
                    let new = s(row, "version");
                    let removing = row["remove"] == true;
                    let desc = if removing {
                        format!("Удалить  {old}")
                    } else if new.is_empty() {
                        format!("Требуется  {}", s(row, "require"))
                    } else if old == new {
                        format!("Переустановить  {new}")
                    } else if old.is_empty() {
                        format!("Установить  {new}")
                    } else {
                        format!("{old}  →  {new}")
                    };
                    ui.horizontal(|ui| {
                        let url = s(row, "url");
                        if url.starts_with("https://")
                            && icon(ui, ic::ARROW_SQUARE_OUT, "Что изменилось в версии", 0)
                        {
                            self.open(url);
                        }
                        let deps = row["deps"].as_object().filter(|d| !d.is_empty());
                        let expanded = ui.make_persistent_id(("package_requires", id));
                        let mut show =
                            ui.data(|d| d.get_temp::<bool>(expanded).unwrap_or_default());
                        if deps.is_some()
                            && icon(
                                ui,
                                if show {
                                    ic::CARET_DOWN
                                } else {
                                    ic::CARET_RIGHT
                                },
                                "Показать зависимости",
                                0,
                            )
                        {
                            show = !show;
                            ui.data_mut(|d| d.insert_temp(expanded, show));
                        }
                        let width = ui.available_width();
                        ui.allocate_ui_with_layout(
                            vec2(width * 0.55, 32.),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 2.;
                                ui.add(Label::new(RichText::new(title).strong()).truncate())
                                    .on_hover_text(id);
                                let repo = s(row, "repo");
                                if !repo.is_empty() {
                                    ui.add(
                                        Label::new(RichText::new(repo).small().color(c.sub))
                                            .truncate(),
                                    )
                                    .on_hover_text(repo);
                                }
                                if show && let Some(deps) = deps {
                                    for (name, range) in deps {
                                        small(
                                            ui,
                                            format!(
                                                "{name}  {}",
                                                range.as_str().unwrap_or_default()
                                            ),
                                        );
                                    }
                                }
                            },
                        );
                        right(ui, |ui| {
                            ui.add(
                                Label::new(RichText::new(&desc).color(if removing {
                                    c.red
                                } else {
                                    ui.visuals().text_color()
                                }))
                                .truncate(),
                            )
                            .on_hover_text(&desc);
                        });
                    });
                    ui.separator();
                }
                if !legacy.is_empty() {
                    ui.collapsing(
                        format!("Удаление устаревших файлов и папок · {}", legacy.len()),
                        |ui| {
                            for file in legacy {
                                small(ui, file.as_str().unwrap_or_default());
                            }
                        },
                    );
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            let blocked = plan["blocked"] == true;
            let info = if !problems.is_empty() {
                "Сначала устраните конфликты".to_owned()
            } else if blocked {
                "Изменений нет".to_owned()
            } else if let Some(dest) = plan["dest"].as_str() {
                format!("Новая копия · {dest}")
            } else {
                "Перед изменениями создадим бекап".to_owned()
            };
            ui.add_sized(
                [ui.available_width() - 225., 32.],
                Label::new(info.clone()).truncate(),
            )
            .on_hover_text(info);
            right(ui, |ui| {
                if !blocked
                    && ui
                        .add_enabled_ui(self.st.writes == 0, |ui| action(ui, "Применить", 1))
                        .inner
                {
                    q["confirm"] = plan.clone();
                    self.send(q);
                }
                if action(
                    ui,
                    if blocked {
                        "Закрыть"
                    } else {
                        "Отмена"
                    },
                    0,
                ) {
                    self.close();
                }
            });
        });
    }
    fn asset_card(&mut self, ui: &mut Ui, a: &Value) {
        let key = s(a, "sha");
        let product = self.data.products[key].clone();
        let title = if s(&product, "title").is_empty() {
            s(a, "name")
        } else {
            s(&product, "title")
        };
        let path = s(a, "path");
        let member = s(a, "member");
        let editable = !key.is_empty() && a["source"] != true;
        let editing = editable && self.st.dialog.cover;
        let c = palette(ui);
        ui.spacing_mut().item_spacing = vec2(10., 10.);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 148.).max(100.);
            ui.allocate_ui_with_layout(vec2(w, 36.), Layout::left_to_right(Align::Center), |ui| {
                ui.set_width(w);
                let caption = if editing {
                    "Карточка ассета"
                } else {
                    title
                };
                ui.add(Label::new(RichText::new(caption).strong().size(19.)).truncate())
                    .on_hover_text(caption);
            });
            right(ui, |ui| {
                if icon(ui, ic::X, "Закрыть", 0) {
                    self.close();
                    return;
                }
                if !editing {
                    if editable && icon(ui, ic::PENCIL, "Изменить название и ссылку", 0)
                    {
                        self.st.dialog.cover = true;
                    }
                    if !key.is_empty() {
                        let on = self.data.stars.contains(key);
                        if icon(
                            ui,
                            ic::STAR,
                            if on {
                                "Убрать из избранного"
                            } else {
                                "В избранное"
                            },
                            if on { 2 } else { 0 },
                        ) {
                            self.toggle_star(key)
                        }
                    }
                }
            });
        });
        if self.st.dialog.kind != "Ассет" {
            return;
        }
        if !self.st.error.is_empty() {
            ui.add(Label::new(RichText::new(&self.st.error).color(c.red)).truncate())
                .on_hover_text(&self.st.error);
        }
        if editing {
            ui.label("Название");
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.st.dialog.extra)
                        .margin(Margin::symmetric(10, 8))
                        .desired_width((ui.available_width() - 192.).max(80.)),
                );
                if action(ui, "Искать на Gumroad", 2) {
                    self.st.dialog.hits.clear();
                    self.st.dialog.request = Value::Null;
                    self.send(json!({"op":"store","query":self.st.dialog.extra}));
                }
            });
            ui.label("Ссылка на товар");
            ui.add(
                TextEdit::singleline(&mut self.st.dialog.input)
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(f32::INFINITY)
                    .hint_text("Gumroad, Jinxxy или BOOTH"),
            );
            if self.st.dialog.request["query"] == self.st.dialog.extra {
                if self.st.dialog.hits.is_empty() {
                    small(ui, "Совпадений нет. Измените запрос или вставьте ссылку.");
                } else {
                    ScrollArea::vertical()
                        .id_salt("asset-hits")
                        .max_height((ui.ctx().content_rect().height() - 372.).clamp(50., 186.))
                        .show(ui, |ui| {
                            for hit in self.st.dialog.hits.clone() {
                                ui.horizontal(|ui| {
                                    if action(ui, "Выбрать", 2) {
                                        self.st.dialog.extra = s(&hit, "title").into();
                                        self.st.dialog.input = s(&hit, "url").into();
                                        self.st.dialog.request = Value::Null;
                                    }
                                    let text =
                                        format!("{}  ·  {}", s(&hit, "title"), s(&hit, "author"));
                                    ui.add(Label::new(&text).truncate()).on_hover_text(text);
                                });
                            }
                        });
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if !s(&product, "url").is_empty() && action(ui, "Отвязать", 3) {
                    self.send(json!({"op":"product","sha":key}));
                }
                right(ui, |ui| {
                    if action(ui, "Сохранить", 1) && self.st.writes == 0 {
                        let mut data = self
                            .st
                            .dialog
                            .hits
                            .iter()
                            .find(|h| h["url"] == self.st.dialog.input)
                            .cloned()
                            .unwrap_or_else(|| json!({}));
                        data["title"] = json!(self.st.dialog.extra);
                        data["url"] = json!(self.st.dialog.input);
                        self.send(json!({"op":"product","sha":key,"product":data}));
                    }
                    if action(ui, "Отмена", 0) {
                        self.asset_details(a);
                    }
                });
            });
            return;
        }
        let deps = arr(a, "dependencies");
        let short = ui.ctx().content_rect().height() < 540.;
        let height = if short { 144. } else { 180. };
        let thumb = (ui.available_width() * 0.32).min(height * 1.25);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            if self.picture(ui, a, false, vec2(thumb, height))
                && !key.is_empty()
                && self.worker.is_some()
            {
                self.art(a, false, false)
            }
            let width = ui.available_width();
            ui.allocate_ui_with_layout(vec2(width, height), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = if short { 6. } else { 10. };
                let file = if member.is_empty() { path } else { member };
                let mut facts = vec![bytes(a["size"].as_u64().unwrap_or_default())];
                if let Some(n) = a["files"].as_u64() {
                    facts.push(format!("Файлов · {n}"));
                }
                if let Some(t) = a["modifiedMs"].as_i64().filter(|v| *v > 0) {
                    facts.push(date(t));
                }
                ui.add(Label::new(RichText::new(leaf(file)).size(15.).strong()).truncate())
                    .on_hover_text(file);
                small(ui, facts.join("    ·    "));
                if !deps.is_empty() {
                    let names = deps
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.add(Label::new(format!("Зависимости · {names}")).truncate())
                        .on_hover_text(names);
                }
                for field in ["notice", "error"] {
                    if let Some(msg) = a[field].as_str().filter(|v| !v.is_empty()) {
                        ui.add(Label::new(RichText::new(msg).color(c.red)).truncate())
                            .on_hover_text(msg);
                    }
                }
                if editable {
                    let url = s(&product, "url");
                    if url.starts_with("https://") {
                        let site = if url.contains("jinxxy.com/") {
                            "Jinxxy"
                        } else if url.contains("booth.pm/") {
                            "BOOTH"
                        } else {
                            "Gumroad"
                        };
                        ui.horizontal(|ui| {
                            if btn(ui, &format!("{}  {site}", ic::ARROW_SQUARE_OUT), 2)
                                .on_hover_text(url)
                                .clicked()
                            {
                                self.open(url);
                            }
                            let author = s(&product, "author");
                            ui.add(Label::new(RichText::new(author).color(c.sub)).truncate())
                                .on_hover_text(author);
                        });
                    } else if action(ui, "Связать со страницей товара", 4) {
                        self.st.dialog.cover = true;
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            if icon(ui, ic::COPY, "Копировать путь", 0) {
                ui.ctx().copy_text(path.to_owned())
            }
            ui.add(Label::new(RichText::new(path).size(13.).color(c.sub)).truncate())
                .on_hover_text(path);
        });
        ui.separator();
        ui.horizontal(|ui| {
            if icon(ui, ic::FOLDER_OPEN, "Открыть папку", 2) {
                self.folder(path)
            }
            if !key.is_empty() {
                let art = btn(ui, "Обложка", 0);
                Popup::menu(&art).show(|ui| {
                    if menu_item(ui, ic::PENCIL, "Выбрать изображение", false) {
                        ui.close();
                        if self.worker.is_some() {
                            self.art(a, false, false)
                        }
                    }
                    if menu_item(ui, ic::ARROWS_CLOCKWISE, "Вернуть исходную", false)
                    {
                        ui.close();
                        self.art(a, false, true);
                    }
                });
            }
            let can_import = editable && a["error"].is_null();
            let more = btn(ui, ic::DOTS_THREE, 0).on_hover_text("Другие действия");
            Popup::menu(&more).show(|ui| {
                if can_import && deps.is_empty() {
                    if menu_item(ui, ic::ARROWS_LEFT_RIGHT, "Сравнить и заменить", false)
                    {
                        ui.close();
                        self.asset_target(a, "replace");
                    }
                    if menu_item(ui, ic::TRASH, "Удалить из проекта", true) {
                        ui.close();
                        self.asset_target(a, "remove");
                    }
                    ui.separator();
                }
                if menu_item(ui, ic::EYE_SLASH, "Скрыть из библиотеки", false) {
                    ui.close();
                    self.popup("Скрыть из библиотеки", a.clone())
                }
            });
            if can_import {
                right(ui, |ui| {
                    if action(
                        ui,
                        if deps.is_empty() {
                            "Добавить в проект"
                        } else {
                            "Зависимости проекта"
                        },
                        1,
                    ) {
                        self.asset_target(a, "add")
                    }
                });
            }
        });
    }
    fn other_editor(&self, item: &Value, exe: &str) -> bool {
        !exe.is_empty()
            && self.data.editors.iter().any(|e| {
                s(e, "path") == exe
                    && !s(e, "version").is_empty()
                    && e["version"] != item["version"]
            })
    }
    pub(super) fn unity_picker(&mut self, item: &Value, exe: &str) {
        self.popup("Смена версии Unity", item.clone());
        self.st.dialog.editor = exe.to_owned();
        self.st.dialog.plan = json!("copy");
    }
    fn change_unity(&mut self, ui: &mut Ui, item: &Value) {
        use vrc_get_vpm::version::UnityVersion;
        let path = s(item, "path");
        let from = s(item, "version");
        let c = palette(ui);
        ui.spacing_mut().item_spacing = vec2(
            12.,
            if ui.ctx().content_rect().height() < 650. {
                6.
            } else {
                10.
            },
        );
        ui.spacing_mut().interact_size.y = 36.;
        label(ui, s(item, "name"));
        small(ui, format!("Текущая версия · Unity {from}"));
        if self.st.writes > 0 {
            ui.label("Идёт подготовка или запуск Unity. Дождитесь окончания операции.");
            return;
        }
        let mut exe = self.st.dialog.editor.clone();
        let options: Vec<_> = self
            .data
            .editors
            .iter()
            .filter(|e| {
                self.other_editor(item, s(e, "path"))
                    && UnityVersion::parse(s(e, "version")).is_some()
            })
            .collect();
        if options.is_empty() {
            ui.label("Других версий нет. Добавьте редактор в настройках Shelf.");
            if action(ui, "Открыть настройки", 2) {
                self.close();
                self.drill_down(3);
            }
            return;
        }
        let version = |exe: &str| {
            options
                .iter()
                .find(|e| s(e, "path") == exe)
                .map(|e| s(e, "version"))
                .unwrap_or("")
        };
        ComboBox::from_id_salt("migration-editor")
            .width(ui.available_width())
            .truncate()
            .selected_text(if version(&exe).is_empty() {
                "Выберите установленный редактор".into()
            } else {
                format!("Unity {}   ·   {}", version(&exe), exe)
            })
            .show_ui(ui, |ui| {
                ui.set_max_width(640.);
                for e in &options {
                    ui.selectable_value(
                        &mut exe,
                        s(e, "path").to_owned(),
                        format!("Unity {}   ·   {}", s(e, "version"), s(e, "path")),
                    );
                }
            });
        let target = version(&exe).to_owned();
        if exe != self.st.dialog.editor {
            self.st.dialog.editor = exe.clone();
            self.st.dialog.input.clear();
            self.st.dialog.plan = json!("copy");
        }
        let Some(next) = UnityVersion::parse(&target) else {
            return;
        };
        let Some(old) = UnityVersion::parse(from) else {
            ui.label("Не удалось определить версию проекта.");
            return;
        };
        let downgrade = next < old;
        ui.horizontal(|ui| {
            if action(
                ui,
                "Создать копию",
                if self.st.dialog.plan == "copy" { 2 } else { 0 },
            ) {
                self.st.dialog.plan = json!("copy");
            }
            if !downgrade
                && action(
                    ui,
                    "Изменить оригинал",
                    if self.st.dialog.plan == "backup" {
                        2
                    } else {
                        0
                    },
                )
            {
                self.st.dialog.plan = json!("backup");
            }
        });
        let copy = self.st.dialog.plan == "copy";
        if copy {
            let proposed = format!("{} - Unity {target}", leaf(path));
            label(ui, "Имя копии");
            ui.add(
                TextEdit::singleline(&mut self.st.dialog.input)
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(12, 9))
                    .hint_text(&proposed),
            );
            small(ui, "Копия будет рядом с проектом. Оригинал сохранится.");
            if downgrade {
                ui.colored_label(
                    c.red,
                    "В старой версии Unity часть данных может стать недоступной.",
                );
            }
        } else {
            ui.colored_label(
                c.red,
                "Shelf создаст бекап, затем изменит файлы исходного проекта.",
            );
        }
        ui.separator();
        ui.label("Unity запустится в фоновом режиме. Возможны изменения пакетов и несовместимость с VRChat.");
        ui.horizontal(|ui|{
            if action(ui,"Назад",0){self.project_info(item);return;}
            right(ui,|ui|{
                if action(ui,&format!("Запустить переход на Unity {target}"),1){
                    let name=self.st.dialog.input.trim();
                    let name=if name.is_empty(){format!("{} - Unity {target}",leaf(path))}else{name.to_owned()};
                    self.send(json!({"op":"vpm_change_unity","project":path,"editor":exe,"from":from,"target":target,"name":name,"mode":self.st.dialog.plan,"confirm":true}));
                }
            });
        });
    }
    fn project_settings(&mut self, ui: &mut Ui, item: &Value) {
        let path = s(item, "path");
        let registered = item["registered"] == true;
        let c = palette(ui);
        let low = ui.ctx().content_rect().height() < 690.;
        ui.spacing_mut().item_spacing = vec2(14., if low { 7. } else { 9. });
        ui.add_space(6.);
        ui.horizontal(|ui| {
            if self.picture(
                ui,
                item,
                true,
                if low { vec2(84., 63.) } else { vec2(104., 78.) },
            ) {
                self.st.dialog.cover = true;
            }
            ui.allocate_ui_with_layout(
                vec2(
                    (ui.available_width() - 100.).max(150.),
                    if low { 62. } else { 72. },
                ),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.;
                    ui.add(
                        Label::new(RichText::new(s(item, "name")).size(19.).strong()).truncate(),
                    )
                    .on_hover_text(s(item, "name"));
                    small(ui, format!("Unity  {}", s(item, "version")));
                    ui.add(Label::new(RichText::new(path).color(c.sub).size(13.)).truncate())
                        .on_hover_text(path);
                },
            );
            right(ui, |ui| {
                if icon(ui, ic::FOLDER_OPEN, "Открыть папку", 2) {
                    self.open(path)
                }
                if icon(ui, ic::COPY, "Копировать путь", 0) {
                    ui.ctx().copy_text(path.to_owned())
                }
            });
        });
        ui.add_space(3.);
        ui.horizontal(|ui| {
            for (cover, t) in [(false, "Основное"), (true, "Обложка")] {
                if action(ui, t, if self.st.dialog.cover == cover { 2 } else { 0 }) {
                    self.st.dialog.cover = cover;
                }
            }
            if !registered && action(ui, "Версия Unity", 0) {
                self.unity_picker(item, "");
            }
        });
        ui.separator();
        if self.st.dialog.cover {
            ui.horizontal(|ui| {
                if action(ui, "Выбрать изображение", 2) {
                    self.art(item, true, false)
                }
                if action(ui, "Снимки проекта", 0) {
                    self.send(json!({"op":"gallery","project":path,"index":0}))
                }
                right(ui, |ui| {
                    if action(ui, "Сбросить обложку", 3) {
                        self.art(item, true, true)
                    }
                });
            });
            let shot = self.st.dialog.shot.clone();
            let idx = shot["index"].as_i64().unwrap_or_default();
            if shot["image"].is_string() {
                if let Some(Some(t)) = self.images.get("@shot") {
                    ui.vertical_centered(|ui| {
                        ui.add(
                            egui::Image::new((t.id(), t.size_vec2()))
                                .max_size(vec2(ui.available_width(), 210.)),
                        );
                    });
                }
                ui.horizontal(|ui|{
                    for (glyph,delta) in [(ic::ARROW_LEFT,-1),(ic::ARROW_RIGHT,1)]{
                        if action(ui,glyph,0){self.send(json!({"op":"gallery","project":path,"index":idx+delta}))}
                    }
                    small(ui,format!("{} / {}",idx+1,shot["total"]));
                    right(ui,|ui|if action(ui,"Сделать обложкой",1){self.send(json!({"op":"pin","project":path,"index":idx,"source":shot["source"]}))});
                });
            } else {
                ui.add_space(10.);
                ui.vertical_centered(|ui| {
                    if self.picture(ui, item, true, vec2(280., 164.)) {
                        self.art(item, true, false)
                    }
                    small(ui, "PNG, JPG или WebP · Нажмите на обложку для замены");
                });
            }
            return;
        }
        if registered {
            let name_field = |ui: &mut Ui, input: &mut String| {
                label(ui, "Название проекта");
                ui.add(
                    TextEdit::singleline(input)
                        .desired_width(f32::INFINITY)
                        .margin(Margin::symmetric(12, 9))
                        .hint_text(leaf(path)),
                );
            };
            let mut editor_field = |ui: &mut Ui| {
                ui.spacing_mut().interact_size.y = 36.;
                label(ui, "Редактор Unity");
                let editor = self.st.dialog.editor.clone();
                ui.horizontal(|ui| {
                    let width = ui.available_width() - 54.;
                    let auto = format!("Автоматически  ·  {}", s(item, "version"));
                    let mut selected = editor.clone();
                    let current = self
                        .data
                        .editors
                        .iter()
                        .find(|e| s(e, "path") == editor)
                        .map(|e| format!("Unity  {}", s(e, "version")))
                        .unwrap_or_else(|| editor.clone());
                    ComboBox::from_id_salt("project-editor")
                        .width(width)
                        .truncate()
                        .selected_text(if editor.is_empty() { &auto } else { &current })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut selected, String::new(), auto.clone());
                            for e in &self.data.editors {
                                ui.selectable_value(
                                    &mut selected,
                                    s(e, "path").to_owned(),
                                    format!("{}   {}", s(e, "version"), s(e, "path")),
                                );
                            }
                        })
                        .response
                        .on_hover_text(if editor.is_empty() { auto } else { editor });
                    self.st.dialog.editor = selected;
                    if icon(ui, ic::FOLDER_OPEN, "Выбрать файл редактора", 0)
                        && self.worker.is_some()
                        && let Some(p) = rfd::FileDialog::new()
                            .set_file_name(if cfg!(windows) { "Unity.exe" } else { "Unity" })
                            .pick_file()
                    {
                        self.st.dialog.editor = p.to_string_lossy().into_owned()
                    }
                });
            };
            if low {
                ui.columns(2, |cols| {
                    name_field(&mut cols[0], &mut self.st.dialog.input);
                    editor_field(&mut cols[1]);
                });
            } else {
                name_field(ui, &mut self.st.dialog.input);
                ui.add_space(9.);
                editor_field(ui);
            }
            ui.add_space(if low { 6. } else { 9. });
            label(ui, "Параметры запуска");
            ui.add(
                TextEdit::multiline(&mut self.st.dialog.extra)
                    .margin(Margin::symmetric(12, 9))
                    .desired_width(f32::INFINITY)
                    .desired_rows(if low { 2 } else { 3 })
                    .hint_text("Использовать общие настройки"),
            );
            small(
                ui,
                "Каждый аргумент с новой строки. Оставьте поле пустым для общих настроек.",
            );
        } else {
            ui.label("Чтобы менять название и параметры запуска, добавьте проект в VCC.");
        }
    }
    fn project_footer(&mut self, ui: &mut Ui, item: &Value) {
        let path = s(item, "path");
        let registered = item["registered"] == true;
        ui.add_space(5.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            if icon(ui, ic::COPY, "Создать копию проекта", 0) {
                self.popup("Копировать проект", item.clone());
                self.st.dialog.input = format!("{} — копия", s(item, "name"));
                self.st.dialog.extra = Path::new(path)
                    .parent()
                    .unwrap_or(Path::new(""))
                    .to_string_lossy()
                    .into_owned();
            }
            if registered && action(ui, "Убрать из VCC", 3) {
                self.popup("Убрать из VCC", item.clone())
            }
            right(ui, |ui| {
                if registered {
                    let transition = self.other_editor(item, &self.st.dialog.editor);
                    let edited = self.st.dialog.input != s(item, "name")
                        || self.st.dialog.extra
                            != arr(item, "args")
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("\n");
                    if transition && !edited {
                        if action(ui, "Проверить переход", 1) && self.st.writes == 0
                        {
                            let exe = self.st.dialog.editor.clone();
                            self.unity_picker(item, &exe);
                        }
                    } else if action(
                        ui,
                        if transition {
                            "Сохранить без смены Unity"
                        } else {
                            "Сохранить"
                        },
                        1,
                    ) && self.st.writes == 0
                    {
                        let d = &self.st.dialog;
                        let mut q = json!({"op":"vpm_project_settings","project":path});
                        if d.input != s(item, "name") {
                            q["name"] = json!(d.input.trim());
                        }
                        if !transition && d.editor != s(item, "editor") {
                            q["editor"] = json!(d.editor);
                        }
                        if d.extra
                            != arr(item, "args")
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("\n")
                        {
                            q["args"] = json!(d.extra);
                        }
                        if q.as_object().unwrap().len() > 2 {
                            self.send(q)
                        } else {
                            self.close()
                        }
                    }
                } else if action(ui, "Добавить проект в VCC", 1) {
                    self.send(json!({"op":"vpm_add","paths":[path]}))
                }
                if action(ui, "Отмена", 0) {
                    self.close()
                }
            });
        });
    }
    fn art(&mut self, item: &Value, project: bool, reset: bool) {
        let path = if reset {
            None
        } else {
            let Some(p) = rfd::FileDialog::new()
                .add_filter("Обложка", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            else {
                return;
            };
            Some(p)
        };
        self.send(if project {
            json!({"op":"set_art","project":item["path"],"path":path})
        } else {
            json!({"op":"set_art","sha":item["sha"],"package":item["path"],"path":path})
        })
    }
}

impl Shelf {
    pub(super) fn show_backups(&mut self, project: &Value) {
        self.popup("Бекапы", project.clone());
        self.reload_backups();
    }
    pub(super) fn reload_backups(&mut self) {
        self.st.dialog.backup_status = "Поиск бекапов…".into();
        self.send(json!({"op":"versions","project":self.st.dialog.item["path"],"vcc":self.data.db["backup"],"modal":true}));
    }
    fn backup_dialog(&mut self, ui: &mut Ui, p: &Value) {
        let project = s(p, "path");
        ui.add_space(6.);
        label(ui, s(p, "name"));
        ui.add(Label::new(RichText::new(project).size(12.).color(palette(ui).sub)).truncate())
            .on_hover_text(project);
        ui.add_space(10.);
        if let Some(selected) = self.st.dialog.selected_backup.clone() {
            self.confirm_backup(ui, project, &selected, true);
            return;
        }
        let busy = self.st.writes > 0 || !self.st.dialog.backup_status.is_empty();
        let summary = backup_summary(&self.st.dialog.versions);
        ui.horizontal(|ui| {
            if !self.st.dialog.backup_status.is_empty() {
                small(ui, &self.st.dialog.backup_status)
            } else if self.st.writes > 0 {
                small(ui, "Идёт запись…")
            } else {
                label(ui, summary)
            }
            right(ui, |ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if action(ui, "Создать бекап", 1) {
                        self.send(json!({"op":"backup","project":project}));
                    }
                    if icon(ui, ic::ARROWS_CLOCKWISE, "Обновить список", 0) {
                        self.reload_backups();
                    }
                });
            });
        });
        if !self.st.dialog.extra.is_empty() {
            ui.colored_label(palette(ui).green, &self.st.dialog.extra);
        }
        if !self.st.dialog.restored.is_empty() {
            let dest = self.st.dialog.restored.clone();
            ui.horizontal(|ui| {
                ui.colored_label(palette(ui).green, "Копия восстановлена");
                if btn(ui, "Открыть папку", 2).on_hover_text(&dest).clicked() {
                    self.open(&dest)
                }
            });
        }
        small(
            ui,
            "В бекапе сохраняются Assets, Packages и ProjectSettings.",
        );
        ui.add_space(6.);
        for row in self.st.dialog.versions.clone() {
            ui.separator();
            ui.push_id(s(&row, "id"), |ui| {
                if self.backup_row(ui, &row, !busy) {
                    self.st.dialog.selected_backup = Some(row.clone());
                }
            });
        }
    }
    pub(super) fn backup_row(&mut self, ui: &mut Ui, row: &Value, enabled: bool) -> bool {
        let mut selected = false;
        let path = s(row, "path");
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2((ui.available_width() - 206.).max(120.), 48.),
                Layout::top_down(Align::Min),
                |ui| {
                    label(ui, backup_title(row));
                    ui.add(
                        Label::new(RichText::new(path).size(12.).color(palette(ui).sub)).truncate(),
                    )
                    .on_hover_text(path);
                },
            );
            right(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| selected = action(ui, "Восстановить", 2));
                if icon(ui, ic::FOLDER, "Папка бекапа", 0) {
                    self.folder(path)
                }
            });
        });
        selected
    }
    fn confirm_backup(&mut self, ui: &mut Ui, project: &str, row: &Value, modal: bool) {
        label(ui, backup_title(row));
        ui.label(s(row, "path"));
        ui.add_space(10.);
        ui.label("Копия появится в новой папке рядом с проектом. Текущий проект останется без изменений.");
        if row["external"] == true {
            ui.colored_label(
                palette(ui).pur,
                "Архив VCC подобран по имени папки. Проверьте путь и дату.",
            );
        }
        ui.add_space(10.);
        if self.st.writes > 0 {
            ui.spinner();
            small(ui, "Идёт запись…");
            return;
        }
        ui.horizontal(|ui|{
            if action(ui,"Отмена",0){
                if modal{self.st.dialog.selected_backup=None;self.st.error.clear();}else{self.close();}
            }
            right(ui,|ui|if action(ui,"Восстановить копию",1){
                self.send(json!({"op":"restore","project":project,"id":row["id"],"vcc":self.data.db["backup"],"expectedModified":row["modified"],"expectedTime":row["time"],"expectedBytes":row["bytes"]}))
            });
        });
    }
}
pub(super) fn backup_summary(rows: &[Value]) -> String {
    if rows.is_empty() {
        return "Нет сохранённых версий".into();
    }
    let total = rows.iter().fold(0u64, |sum, r| {
        sum.saturating_add(r["bytes"].as_u64().unwrap_or_default())
    });
    format!("Версий · {}   {}", rows.len(), bytes(total))
}
pub(super) fn backup_title(row: &Value) -> String {
    let stamp = jiff::Timestamp::from_nanosecond(row["time"].as_u64().unwrap_or_default() as i128)
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system())
                .strftime("%d.%m.%Y  %H:%M:%S")
                .to_string()
        })
        .unwrap_or_default();
    let origin = if row["external"] == true {
        "VCC".into()
    } else if let Some(v) = row["version"].as_u64() {
        format!("Версия {v}")
    } else {
        "Shelf".into()
    };
    format!(
        "{origin}  ·  {stamp}  ·  {}",
        bytes(row["bytes"].as_u64().unwrap_or_default())
    )
}

impl Shelf {
    fn import_projects(&mut self, ui: &mut Ui, item: &Value, k: &str) {
        let title = s(&self.data.products[s(item, "sha")], "title");
        let name = if title.is_empty() {
            s(item, "name")
        } else {
            title
        };
        ui.add(Label::new(RichText::new(name).strong().size(15.)).truncate())
            .on_hover_text(name);
        if self.data.projects.is_empty() {
            ui.label("Подключите папку проекта Unity или диск с проектами.");
            if action(ui, "Диски и папки", 1) {
                self.storage()
            }
            return;
        }
        let search = ui.add(
            TextEdit::singleline(&mut self.st.dialog.input)
                .margin(Margin::symmetric(10, 8))
                .hint_text("Найти проект по названию или пути")
                .desired_width(f32::INFINITY),
        );
        let projects: Vec<_> = self
            .data
            .projects
            .iter()
            .filter(|p| {
                matches(
                    &format!("{} {}", s(p, "name"), s(p, "path")),
                    &self.st.dialog.input,
                )
            })
            .cloned()
            .collect();
        let selected = projects.iter().any(|p| p["path"] == self.st.project);

        let mut area = ScrollArea::vertical()
            .id_salt(("import-projects", s(item, "path"), s(item, "member")))
            .auto_shrink([false, false])
            .max_height(
                (ui.ctx().content_rect().height()
                    - 264.
                    - if self.st.error.is_empty() { 0. } else { 65. })
                .clamp(60., 342.),
            );
        if search.changed() {
            self.st.dialog_epoch += 1;
            area = area.vertical_scroll_offset(0.);
        }
        let mut chosen = None;
        area.show_rows(ui, 52., projects.len().max(1), |ui, range| {
            if projects.is_empty() {
                small(ui, "Проектов по этому запросу нет");
                return;
            }
            for p in &projects[range] {
                let path = s(&p, "path");
                let (bounds, r) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 52.), Sense::click());
                let active = path == self.st.project;
                let c = palette(ui);
                if active || r.hovered() {
                    ui.painter()
                        .rect_filled(bounds, 8., if active { c.soft } else { c.panel });
                }
                let mut row = ui.new_child(
                    UiBuilder::new()
                        .max_rect(bounds.shrink2(vec2(8., 4.)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                let hit = self.picture(&mut row, &p, true, vec2(54., 42.));
                row.allocate_ui_with_layout(
                    vec2((row.available_width() - 45.).max(80.), 40.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.add(
                            Label::new(RichText::new(s(p, "name")).strong().size(15.))
                                .selectable(false)
                                .truncate(),
                        );
                        ui.add(
                            Label::new(RichText::new(path).size(12.).color(c.sub))
                                .selectable(false)
                                .truncate(),
                        );
                    },
                );
                if active {
                    right(&mut row, |ui| {
                        ui.colored_label(c.pur, RichText::new(ic::CHECK).size(20.));
                    });
                }
                if hit
                    || r.on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(path)
                        .clicked()
                {
                    chosen = Some(path.to_owned());
                }
            }
        });
        let ready = selected || chosen.is_some();
        if let Some(path) = chosen
            && path != self.st.project
        {
            self.st.dialog_epoch += 1;
            self.st.project = path;
            self.data.history.clear();
            self.data.backups.clear();
        }
        ui.separator();
        let deps = !arr(item, "dependencies").is_empty();
        let op = match k {
            "Удалить из проекта" => "remove",
            "Сравнить и заменить" => "replace",
            _ => "add",
        };
        ui.horizontal(|ui| {
            if !ready {
                small(ui, "Выберите проект")
            } else {
                let name = self
                    .data
                    .projects
                    .iter()
                    .find(|p| p["path"] == self.st.project)
                    .map(|p| s(p, "name"))
                    .unwrap_or_else(|| leaf(&self.st.project));
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width() - 232., 36.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.colored_label(palette(ui).pur, RichText::new(ic::CHECK).size(18.));
                        ui.add(Label::new(name).truncate())
                            .on_hover_text(&self.st.project);
                    },
                );
            }
            right(ui, |ui| {
                ui.add_enabled_ui(ready && self.st.writes == 0, |ui| {
                    if action(
                        ui,
                        if deps {
                            "Открыть зависимости"
                        } else {
                            k
                        },
                        if op == "remove" { 3 } else { 1 },
                    ) {
                        if deps {
                            self.dependency_packages(item)
                        } else {
                            self.request_asset(item, op)
                        }
                    }
                });
            });
        });
    }

    fn import_plan(&mut self, ui: &mut Ui) {
        let plan = std::mem::take(&mut self.st.dialog.plan);
        let mut q = self.st.dialog.request.clone();
        let op = s(&q, "op").to_owned();
        let rows = arr(&plan, "rows");
        let installed = rows
            .iter()
            .any(|r| matches!(s(r, "status"), "same" | "changed" | "replace"));
        let edits = rows.iter().any(|r| r["status"] == "changed");
        let count = rows
            .iter()
            .filter(|r| matches!(s(r, "status"), "add" | "replace" | "remove"))
            .count();
        let blocked = plan["blocked"] == true;
        let c = palette(ui);
        let project = s(&q, "project");
        let source = if op == "undo" {
            s(&plan, "package")
        } else {
            s(&q, "path")
        };
        let member = s(&q, "member");
        let project_name = self
            .data
            .projects
            .iter()
            .find(|p| p["path"] == project)
            .map(|p| s(p, "name"))
            .unwrap_or_else(|| leaf(project));
        let file = if member.is_empty() { source } else { member };
        ui.horizontal(|ui| {
            let w = (ui.available_width() * 0.43).max(130.);
            ui.allocate_ui_with_layout(vec2(w, 30.), Layout::left_to_right(Align::Center), |ui| {
                ui.colored_label(c.pur, RichText::new(ic::CUBE).size(18.));
                ui.add(Label::new(RichText::new(project_name).strong().size(15.)).truncate())
                    .on_hover_text(project);
            });
            if !file.is_empty() {
                ui.add_space(5.);
                ui.separator();
                ui.add_space(5.);
                ui.add(Label::new(RichText::new(leaf(file)).color(c.sub)).truncate())
                    .on_hover_text(format!("{source}\n{member}"));
            }
        });
        if plan["scripts"] == true {
            ui.colored_label(
                c.pur,
                match op.as_str() {
                    "remove" => "В пакете есть скрипты. Проверьте, где они используются.",
                    "undo" => "Откат затрагивает скрипты проекта.",
                    _ => "В пакете есть код. Проверьте источник перед импортом.",
                },
            );
        }
        if op == "add" && installed {
            ui.horizontal_wrapped(|ui| {
                label(
                    ui,
                    if count > 0 || blocked {
                        "Часть пакета уже в проекте"
                    } else {
                        "Пакет уже в проекте"
                    },
                );
                ui.add_enabled_ui(self.st.writes == 0, |ui| {
                    if edits && action(ui, "Сравнить и заменить", 2) {
                        let mut next = q.clone();
                        next["op"] = json!("replace");
                        self.send(next);
                    }
                    if action(ui, "Удалить из проекта", 3) {
                        let mut next = q.clone();
                        next["op"] = json!("remove");
                        self.send(next);
                    }
                });
            });
        }
        if edits {
            small(ui, "Локально изменённые файлы останутся в проекте.");
        }
        let reserve = if self.st.error.is_empty() { 0. } else { 62. };
        let height = (ui.ctx().content_rect().height()
            - 218.
            - reserve
            - if plan["scripts"] == true { 28. } else { 0. }
            - if op == "add" && installed { 48. } else { 0. }
            - if edits { 28. } else { 0. }
            - if blocked { 30. } else { 0. })
        .clamp(48., 340.);
        ScrollArea::vertical()
            .id_salt(("import-plan", self.st.dialog_epoch))
            .max_height(height)
            .show(ui, |ui| {
                for row in rows
                    .iter()
                    .filter(|r| matches!(s(r, "status"), "used" | "conflict"))
                    .chain(
                        rows.iter()
                            .filter(|r| !matches!(s(r, "status"), "used" | "conflict")),
                    )
                {
                    let (title, color) = match s(row, "status") {
                        "add" => ("Добавить", c.green),
                        "remove" => ("Удалить", c.red),
                        "replace" => ("Заменить", c.pur),
                        "changed" => ("Оставить", c.sub),
                        "conflict" => ("Конфликт", c.red),
                        "used" => ("Используется", c.red),
                        _ => continue,
                    };
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(118., 22.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_width(118.);
                                ui.colored_label(color, title);
                            },
                        );
                        let path = s(row, "path");
                        ui.add(Label::new(path).truncate()).on_hover_text(path);
                    });
                    for r in arr(row, "refs") {
                        ui.label(format!("{} · строка {}", s(r, "path"), r["line"]));
                    }
                    if row["beforeLine"].is_string() {
                        ui.indent(("change", s(row, "path")), |ui| {
                            small(ui, format!("Первое отличие · строка {}", row["line"]));
                            for (title, key, color) in [
                                ("Сейчас", "beforeLine", c.red),
                                ("После", "afterLine", c.green),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        vec2(72., 20.),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.set_width(72.);
                                            ui.colored_label(color, title);
                                        },
                                    );
                                    let value = s(row, key);
                                    let text = if value.is_empty() { "—" } else { value };
                                    ui.add(Label::new(RichText::new(text).monospace()).truncate())
                                        .on_hover_text(text);
                                });
                            }
                        });
                    }
                }
            });
        if blocked {
            let used = rows.iter().filter(|r| r["status"] == "used").count();
            let conflicts = rows.iter().filter(|r| r["status"] == "conflict").count();
            let message = match (used, conflicts) {
                (0, 0) => "Изменения заблокированы. Проверьте список выше.".into(),
                (0, n) => format!("Конфликтов · {n}. Изменения заблокированы."),
                (n, 0) => format!("Используется в других файлах · {n}. Удаление заблокировано."),
                (n, m) => {
                    format!("Используется · {n}   Конфликтов · {m}. Изменения заблокированы.")
                }
            };
            ui.colored_label(c.red, message);
        } else if count == 0 && !edits {
            small(
                ui,
                if op == "remove" {
                    "Файлов пакета в проекте нет."
                } else if installed {
                    "Все файлы совпадают."
                } else {
                    "Нет изменений для применения."
                },
            );
        }
        let can_apply = !blocked && count > 0;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if can_apply && matches!(op.as_str(), "add" | "replace") {
                let mut launch = self.data.prefs["launchImport"] == true;
                if ui
                    .checkbox(&mut launch, "Предложить запуск Unity")
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .changed()
                {
                    self.preference("launchImport", launch);
                }
            }
            right(ui, |ui| {
                if can_apply {
                    let verb = match op.as_str() {
                        "remove" => "Удалить",
                        "replace" => "Применить",
                        "undo" => "Откатить",
                        _ if installed => "Добавить недостающее",
                        _ => "Добавить в проект",
                    };
                    ui.add_enabled_ui(self.st.writes == 0, |ui| {
                        if action(
                            ui,
                            &format!("{verb} · {count}"),
                            if op == "remove" { 3 } else { 1 },
                        ) {
                            q["token"] = plan["token"].clone();
                            self.send(q);
                        }
                    });
                }
                if action(
                    ui,
                    if can_apply {
                        "Отмена"
                    } else {
                        "Закрыть"
                    },
                    0,
                ) {
                    self.close();
                }
            });
        });
        if self.st.dialog.kind == "Изменения" {
            self.st.dialog.plan = plan;
        }
    }
}
