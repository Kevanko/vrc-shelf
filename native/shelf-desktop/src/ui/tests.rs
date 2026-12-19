// SPDX-License-Identifier: MPL-2.0
use super::*;
fn fixture(ctx: &Context) -> Shelf {
    let mut a = Shelf::init(ctx, false);
    a.data.projects=(0..12).map(|i|json!({"path":format!("D:/Test/Model {i}"),"registered":true,"date":1780000000000i64,"kind":"Avatar","name":format!("Аватар · Model {i}"),"version":"2022.3.22f1"})).collect();
    a.data.catalog = json!({"roots":["D:/Test"],"items":(0..80).map(|i|json!({"name":format!("Одежда и аксессуары {i}"),"path":format!("D:/Test/Pack/{i}.unitypackage"),"size":18400567,"sha":format!("{i:064x}"),"member":""})).collect::<Vec<_>>()});
    a.st.project = "D:/Test/Model 0".into();
    a.data.stars.insert(format!("{:064x}", 0));
    a.data.backups = vec![
        json!({"path":"D:/Test/Version.zip","time":1795000000000000000i64,"bytes":3456000000i64,"id":"1","version":1}),
    ];
    a.data.history =
        vec![json!({"id":"1","mode":"add","when":1795000000,"package":"Example","count":20})];
    a.data.packages=(0..13).map(|i|json!({"name":format!("com.example.{i}"),"title":format!("Modular Avatar {i}"),"locked":true,"installed":"1.0.0","versions":[{"version":if i<6{"1.1.0"}else{"1.0.0"},"repo":"Official","changes":"https://example.org/changes"}]})).collect();
    a.data.storage = json!({"disks":{"D:\\":{"total":1000000000000i64,"free":560000000000i64,"projects":12,"assets":80,"projectBytes":230000000000i64,"assetBytes":87000000000i64}}});
    a.data.repos = json!({"repos":[{"name":"Example","url":"https://example.com/vpm.json","path":"example.json","index":0}],"local":["D:/Packages"]});
    a.log("Готово".into());
    a
}
fn frames(ctx: &Context, app: &mut Shelf, width: f32) -> Vec<String> {
    let mut labels = vec![];
    for _ in 0..3 {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 720.))),
                ..Default::default()
            },
            |ctx| app.home_page(ctx),
        );
        labels.clear();
        for shape in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &shape.shape {
                let last = t.pos.x + t.galley.rect.right();
                let text = t.galley.text();
                if t.pos.y > 0.
                    && t.pos.y < 718.
                    && t.pos.x < width
                    && last > width + 5.
                    && text.chars().count() < 100
                {
                    panic!(
                        "Overflow {width} {last} {text} page {} tab {}",
                        app.st.page, app.st.tab
                    )
                }
                labels.push(text.into())
            }
        }
        assert!(!ctx.tessellate(out.shapes, out.pixels_per_point).is_empty());
    }
    labels
}
#[test]
fn all_routes_and_modals() {
    for width in [860., 1080., 1340.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        for (i, key) in [
            "Проекты",
            "Ассеты",
            "Ресурсы",
            "Настройки",
            "Логи",
            "Пакеты",
        ]
        .iter()
        .enumerate()
        {
            app.go(i);
            let labels = frames(&ctx, &mut app, width);
            assert!(labels.iter().any(|l| l == key));
        }
        for i in 0..9 {
            app.tab(i);
            frames(&ctx, &mut app, width);
        }
        app.tab(0);
        app.st.grid = true;
        frames(&ctx, &mut app, width);
        app.go(0);
        app.st.project_grid = true;
        frames(&ctx, &mut app, width);
        for k in [
            "Диски и папки",
            "Создать проект",
            "Проект",
            "Ассет",
            "Добавить в проект",
            "Восстановить копию",
            "Изменения",
            "VPM",
            "Добавить источник",
            "Настройки библиотеки",
            "Импорт шаблона",
            "Проверка источника",
            #[cfg(windows)]
            "Ссылки VCC",
            "Копировать проект",
            "Параметры запуска Unity",
            "Редакторы из Unity Hub",
            "Запуск Unity",
            "Удалить из проекта",
            "Сравнить и заменить",
            "Добавить редактор",
            "Лицензия",
            "Обновить Shelf",
            "Отключить источник",
            "Убрать редактор",
            "Убрать из VCC",
            "Скрыть из библиотеки",
            "Удалить шаблон",
            "Экспорт репозиториев",
            "Импорт репозиториев",
        ] {
            if k == "Ассет" {
                app.asset_details(&app.data.catalog["items"][0].clone())
            } else {
                app.popup(k, app.data.projects[0].clone());
            }
            let labels = frames(&ctx, &mut app, width);
            assert!(
                labels.iter().any(|l| l
                    == if k == "Проект" {
                        "Настройки проекта"
                    } else if k == "VPM" {
                        "Изменения пакетов"
                    } else if k == "Ассет" {
                        "Одежда и аксессуары 0"
                    } else {
                        k
                    }),
                "{k}"
            );
            app.close()
        }
    }
}
#[test]
fn search_and_paging() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.tab(3);
    frames(&ctx, &mut a, 1100.);
    assert_eq!(a.st.visible.len(), 1);
    a.tab(0);
    a.st.query = "одежда".into();
    a.st.num = 12;
    frames(&ctx, &mut a, 1100.);
    assert_eq!(a.st.num, 2);
    assert_eq!(a.st.visible.len(), 80);
    assert!(matches("Awa", "Фцф"));
    assert!(matches("ТЕСТ", "тест"))
}
#[cfg(windows)]
#[test]
fn render_fixture() {
    let Some(dir) = std::env::var_os("SHELF_FIXTURE_RENDER") else {
        return;
    };
    struct Render {
        app: Shelf,
        dir: PathBuf,
        step: usize,
        frames: usize,
    }
    impl eframe::App for Render {
        fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
            if let Some(img) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                let data: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                ::image::save_buffer(
                    self.dir.join(format!("ui-{}.png", self.step)),
                    &data,
                    img.width() as u32,
                    img.height() as u32,
                    ::image::ColorType::Rgba8,
                )
                .unwrap();
                self.step += 1;
                self.frames = 0;
            }
            if self.step >= 51 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if self.frames == 0 {
                match self.step {
                    0..=5 => self.app.go(self.step),
                    6 => self.app.tab(8),
                    7 => self.app.popup("Диски и папки", Value::Null),
                    8 => {
                        self.app.tab(0);
                        self.app.st.grid = true
                    }
                    10 => {
                        self.app.go(2);
                        self.app.st.resources = 2;
                        self.app.data.templates = json!([{"id":"test","name":"Example","kind":1,"versions":["2022.3.22f1"]}]);
                    }
                    11 => self.app.edit_template(&Value::Null),
                    12 => {
                        self.app.go(0);
                        self.app.st.project_grid = false;
                        self.app.new_project();
                    }
                    49 | 50 => {
                        self.app.popup("VPM", Value::Null);
                        self.app.st.dialog.request = json!({"project":"D:/Test/Example"});
                        let blocked = self.step == 50;
                        self.app.st.dialog.plan = json!({"blocked":blocked,"problems":if blocked{vec!["Example SDK — версия Unity проекта не поддерживается"]}else{vec![]},"rows":(0..10).map(|i|json!({"id":format!("org.example.{i}"),"title":format!("Example Package {i}"),"previous":"1.0.0","version":"2.1.3","repo":"Example VPM","url":"https://example.org/changes","deps":{"example.core":"^1.0.0"},"remove":i==2})).collect::<Vec<_>>()});
                    }
                    48 => {
                        self.app.storage();
                        self.app.st.dialog.cover = true;
                        self.app.data.catalog["files"] = json!(
                            (0..400)
                                .map(|i| format!("E:/Library/Example {i}.unitypackage"))
                                .collect::<Vec<_>>()
                        );
                        self.app.st.dialog.input = "Example 39".into();
                    }
                    45..=47 => {
                        self.app.go(0);
                        self.app.data.catalog["roots"] =
                            json!(["D:/Test", "E:/Avatars", "G:/Source", "H:/Example"]);
                        self.app.data.storage["disks"]["E:/"] = json!({"assets":0,"projects":0});
                        self.app.data.storage["folders"]["E:/Avatars"] = json!({"offline":true});
                        self.app.data.storage["folders"]["D:/Test"] =
                            json!({"projectBytes":230000000000i64,"assetBytes":87000000000i64});
                        if self.step == 47 {
                            self.app.data.catalog["availableDrives"] = json!(["C:/", "D:/", "E:/"]);
                            self.app.start_setup();
                        } else {
                            self.app.storage();
                            self.app.st.dialog.cover = self.step == 46;
                        }
                    }
                    43 | 44 => {
                        self.app.tab(7);
                        self.app.data.history = vec![
                            json!({"id":"2","mode":"replace","when":1795000000,"package":"D:/Example/Avatar.zip / Example/Star Lights.unitypackage","count":1}),
                            json!({"id":"1","mode":"add","when":1794999000,"package":"D:/Example/Avatar.zip / Example/Star Lights.unitypackage","count":13}),
                        ];
                        if self.step == 44 {
                            self.app.popup("Изменения", Value::Null);
                            self.app.st.dialog.request =
                                json!({"op":"undo","project":self.app.st.project,"id":"2"});
                            self.app.st.dialog.plan = json!({"package":self.app.data.history[0]["package"],"rows":[{"path":"Assets/Stars/Sparkles.prefab","status":"replace","line":26001,"beforeLine":"  m_Name: Star Lights","afterLine":"  m_Name: My lights"}]});
                        }
                    }
                    40..=42 => {
                        self.app.tab(0);
                        demo_asset(&mut self.app);
                        let item = self.app.st.dialog.item.clone();
                        self.app.st.pinned_project = false;
                        self.app.asset_target(&item, "add");
                        if self.step > 40 {
                            let mut rows = vec![
                                json!({"path":"Assets/Stars/Sparkles.mat","status":"changed"}),
                            ];
                            rows.extend((1..=35).map(|i|json!({"path":format!("Assets/Stars/Prefab {i}.prefab"),"status":"add"})));
                            if self.step == 42 {
                                for r in &mut rows {
                                    if r["status"] == "add" {
                                        r["status"] = json!("remove");
                                    }
                                }
                                rows.push(json!({"path":"Assets/Stars/File.prefab","status":"used","refs":[{"path":"Assets/Demo.unity","line":82}]}));
                            }
                            self.app.import_step("Изменения", Value::Null);
                            self.app.st.dialog.plan = json!({"rows":rows,"token":"preview","scripts":true,"blocked":self.step==42});
                            self.app.st.dialog.request = json!({"op":if self.step==42{"remove"}else{"add"},"path":item["path"],"member":item["member"],"project":self.app.st.project});
                        }
                    }
                    38 | 39 => {
                        self.app.tab(0);
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(814., 464.)));
                        demo_asset(&mut self.app);
                        self.app.st.dialog.cover = self.step == 39;
                    }
                    37 => {
                        self.app.go(3);
                        self.app.data.prefs = json!({"watch":true,"hideBroken":true});
                        self.app.st.grid = false;
                    }
                    36 => {
                        self.app.go(5);
                        self.app.data.editors = vec![
                            json!({"version":"6000.0.67f1","path":"D:/Editors/6000.0.67f1/Editor/Unity.exe"}),
                        ];
                        self.app.unity_picker(
                            &self.app.data.projects[0].clone(),
                            "D:/Editors/6000.0.67f1/Editor/Unity.exe",
                        );
                    }
                    35 => {
                        self.app.data = fixture(ctx).data;
                        self.app.go(0);
                        self.app.drill_down(1);
                        self.app.st.pinned_project = true;
                        self.app.st.tab = 0;
                        self.app.st.num = 1;
                    }
                    32..=34 => {
                        self.app.tab(0);
                        self.app.st.project = "D:/Test/Model 1".into();
                        if self.step == 32 {
                            self.app
                                .popup("Добавить в проект", json!({"name":"Star lights"}));
                        } else {
                            fixture_import_plan(&mut self.app, self.step == 33);
                        }
                    }
                    30 | 31 => {
                        self.app.go(0);
                        self.app.show_backups(&self.app.data.projects[1].clone());
                        self.app.st.dialog.backup_status.clear();
                        let rows = vec![
                            json!({"id":"1","version":3,"time":1795000000000000000i64,"path":"D:/Shelf/versions/version-1795000000000000000.zip","bytes":123456789}),
                            json!({"id":"2","external":true,"time":1794994210000000000i64,"path":"D:/VCC/Backups/Model 1-2026-11-18T16-30-10.zip","bytes":3456000000i64}),
                        ];
                        if self.step == 31 {
                            self.app.st.dialog.selected_backup = Some(rows[1].clone());
                        }
                        self.app.st.dialog.versions = rows;
                    }
                    29 => {
                        self.app.go(4);
                        self.app.log("Проекты загружены".into());
                        self.app.record(journal::Entry::new(
                            log::Level::Warn,
                            "Пропущен архив · Повреждён заголовок ZIP",
                        ));
                        self.app.record(journal::Entry::new(log::Level::Error,"Пакет недоступен. Проверьте подключение к источнику и повторите попытку."));
                    }
                    28 => {
                        self.app.go(5);
                        self.app.data.packages[0]["versions"][0]["repo"] = json!("Private");
                        self.app.data.packages[0]["versions"][0]["hidden"] = json!(true);
                        self.app
                            .st
                            .selected
                            .insert("com.example.1".into(), "1.1.0".into());
                        self.app.st.query = "com.example.2".into();
                    }
                    27 => {
                        self.app.go(0);
                        self.app.data.catalog = json!({"availableDrives":["C:/","D:/","E:/"]});
                        self.app.start_setup();
                    }
                    24..=26 => {
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(860., 560.)));
                        self.app.go(if self.step == 24 { 0 } else { 5 });
                        self.app.data.projects[0]["name"] =
                            json!("Test long project name ".repeat(9));
                        if self.step == 24 {
                            self.app.project_info(&self.app.data.projects[0].clone());
                        }
                        if self.step == 26 {
                            for p in &self.app.data.packages {
                                self.app.st.selected.insert(
                                    s(p, "name").to_owned(),
                                    s(&p["versions"][0], "version").to_owned(),
                                );
                            }
                        }
                    }
                    23 => {
                        self.app.go(5);
                        self.app.data.packages[1]["title"] = json!(
                            "Modular Avatar · Extended tool collection for avatars and accessories"
                        );
                        self.app.data.packages[1]["installed"] = json!("1.0.0-beta.20251111111");
                        self.app.data.packages[2]["locked"] = json!(false);
                    }
                    19..=22 => {
                        self.app.go(if self.step == 19 || self.step == 22 {
                            0
                        } else {
                            5
                        });
                        self.app.st.project_grid = false;
                        if self.step == 19 || self.step == 22 {
                            let mut p = self.app.data.projects[0].clone();
                            p["path"] = json!("D:/Projects/Avatars/Example/Avatar - Test");
                            self.app.project_info(&p);
                            self.app.st.dialog.cover = self.step == 22;
                        } else {
                            self.app.data.packages[0]["title"] = json!(
                                "Modular Avatar · Extended tool collection for avatars and accessories"
                            );
                            if self.step == 21 {
                                for p in &self.app.data.packages {
                                    self.app.st.selected.insert(
                                        s(p, "name").to_owned(),
                                        s(&p["versions"][0], "version").to_owned(),
                                    );
                                }
                            }
                        }
                    }
                    18 => {
                        self.app.go(0);
                        self.app.data.prefs = json!({});
                        self.app
                            .popup("Переход на VPM", self.app.data.projects[0].clone());
                        self.app.st.dialog.input = "Model 0 - VPM".into();
                        self.app.st.dialog.plan = json!(true);
                    }
                    15..=17 => {
                        self.app.data.prefs =
                            json!({"theme":"light","guiCompact":true,"guiAnimation":false});
                        self.app.st.project_grid = false;
                        self.app.st.grid = false;
                        self.app.go([0, 1, 3][self.step - 15]);
                    }
                    14 => {
                        self.app.go(3);
                        self.app.popup("Параметры запуска Unity", Value::Null);
                    }
                    13 => {
                        self.app.tab(0);
                        self.app.st.grid = false;
                        self.app.popup(
                            "Импорт репозиториев",
                            json!({"rows":[{"url":"https://example.org","headers":0}],"skipped":1}),
                        );
                    }
                    _ => {
                        self.app.go(0);
                        self.app.st.project_grid = true
                    }
                }
            }
            self.app.home_page(ctx);
            self.frames += 1;
            if self.frames == 4
                && matches!(self.step, 7 | 11..=14 | 18..=22|24..=27|30..=34|36..=50)
            {
                std::thread::sleep(Duration::from_millis(250));
            }
            if self.frames == 7 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()))
            }
            ctx.request_repaint()
        }
    }
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1280., 760.])
            .with_position([-3000., -3000.])
            .with_active(false),
        event_loop_builder: Some(Box::new(|b| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            b.with_any_thread(true);
        })),
        ..Default::default()
    };
    eframe::run_native(
        "VRC Shelf QA",
        opts,
        Box::new(move |cc| {
            Ok(Box::new(Render {
                app: fixture(&cc.egui_ctx),
                dir: dir.into(),
                step: 0,
                frames: 0,
            }))
        }),
    )
    .unwrap()
}

#[test]
fn asset_buttons() {
    for grid in [false, true] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.tab(0);
        app.st.grid = grid;
        for button in [ic::STAR, "В проект"] {
            frames(&ctx, &mut app, 1340.);
            let mut pos = None;
            for down in [None, Some(true), Some(false)] {
                let mut input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 720.))),
                    ..Default::default()
                };
                if let Some(pressed) = down {
                    let pt = pos.unwrap();
                    input.events = vec![
                        Event::PointerMoved(pt),
                        Event::PointerButton {
                            pos: pt,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ];
                }
                let out = ctx.run(input, |ctx| app.home_page(ctx));
                if pos.is_none() {
                    pos = out.shapes.iter().find_map(|s| {
                        if let egui::epaint::Shape::Text(t) = &s.shape
                            && t.galley.text() == button
                        {
                            Some(t.pos + t.galley.rect.center().to_vec2())
                        } else {
                            None
                        }
                    });
                }
            }
            if button == ic::STAR {
                assert!(
                    app.data.stars.is_empty(),
                    "{grid} {:?} {:?} {}",
                    pos,
                    app.data.stars,
                    app.st.dialog.kind
                );
                assert!(app.st.dialog.kind.is_empty());
            } else {
                assert_eq!(app.st.dialog.kind, "Добавить в проект");
            }
        }
    }
}

#[test]
#[ignore = "Read-only verification against the installed Shelf cache"]
fn profile_readonly() {
    let home = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("com.kevanko.vrc-shelf/shelf");
    let ctx = Context::default();
    let mut app = Shelf::init(&ctx, false);
    for op in [
        "preferences",
        "stars",
        "products",
        "storage_cached",
        "cached",
    ] {
        let q = json!({"op":op});
        let r = commands::local(&home, &q).unwrap();
        app.response(&ctx, q, Ok(r));
    }
    let mut count = [0usize; 2];
    for (i, items) in [
        app.data.projects.as_slice(),
        arr(&app.data.catalog, "items"),
    ]
    .into_iter()
    .enumerate()
    {
        for item in items.iter() {
            let q = if i == 0 {
                json!({"op":"art","project":item["path"]})
            } else {
                json!({"op":"art","package":item["path"],"sha":item["sha"]})
            };
            if let Ok(v) = commands::local(&home, &q)
                && let Some(img) = backend::decode(s(&v, "image"))
            {
                count[i] += 1;
                let key = if i == 0 { "path" } else { "sha" };
                app.images.insert(
                    s(item, key).into(),
                    Some(ctx.load_texture("art", img, Default::default())),
                );
            }
        }
    }
    for tab in [6, 0, 3] {
        app.tab(tab);
        frames(&ctx, &mut app, 1340.);
    }
    println!(
        "projects {} assets {} stars {} visible {} previews {:?}",
        app.data.projects.len(),
        arr(&app.data.catalog, "items").len(),
        app.data.stars.len(),
        app.st.visible.len(),
        count
    );
    assert!(count.iter().all(|n| *n > 0));
    assert!(!app.st.visible.is_empty());
}

#[test]
fn edit_keeps_store_thumbnail() {
    let d = tempfile::tempdir().unwrap();
    let sha = "a".repeat(64);
    let url = "https://example.gumroad.com/l/demo";
    std::fs::create_dir(d.path().join("covers")).unwrap();
    let cover = d.path().join("covers").join(format!("{sha}.json"));
    std::fs::write(&cover, b"{}").unwrap();
    std::fs::write(
        d.path().join("products.json"),
        json!({(sha.clone()):{"title":"Test","url":url,"author":"Example","cover":true}})
            .to_string(),
    )
    .unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let r = rt
        .block_on(commands::network(
            d.path(),
            &json!({"op":"product","sha":sha,"product":{"url":url,"title":"Changed"}}),
        ))
        .unwrap();
    assert_eq!(r[&sha]["author"], "Example");
    assert!(cover.is_file());
    assert_eq!(r[&sha]["cover"], true);
}

// Exercise actual hit testing across frames, not just label presence.
fn pointer_frame(ctx: &Context, app: &mut Shelf, width: f32, events: Vec<Event>) -> FullOutput {
    ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 720.))),
            events,
            ..Default::default()
        },
        |ctx| app.home_page(ctx),
    )
}
fn press(ctx: &Context, app: &mut Shelf, width: f32, name: &str, index: usize) {
    for _ in 0..3 {
        pointer_frame(ctx, app, width, vec![]);
    }
    let out = pointer_frame(ctx, app, width, vec![]);
    let pt = out
        .shapes
        .iter()
        .filter_map(|s| {
            if let egui::epaint::Shape::Text(t) = &s.shape
                && t.galley.text() == name
            {
                Some(t.pos + t.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .nth(index)
        .unwrap_or_else(|| panic!("Missing {name} {index} at {width}"));
    assert!(pt.x < width && pt.y < 720., "Outside {name} {pt:?}");
    let over = pointer_frame(ctx, app, width, vec![Event::PointerMoved(pt)]);
    assert_eq!(
        over.platform_output.cursor_icon,
        CursorIcon::PointingHand,
        "no hover {name} {pt:?} at {width}"
    );
    for pressed in [true, false] {
        pointer_frame(
            ctx,
            app,
            width,
            vec![Event::PointerButton {
                pos: pt,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }],
        );
    }
}
#[test]
fn navigation_clicks() {
    for width in [860., 1000., 1090., 1280., 1480.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        let narrow = width < 980.;
        for i in [1, 2, 3, 4, 0] {
            press(
                &ctx,
                &mut app,
                width,
                if narrow { NAV[i].0 } else { NAV[i].1 },
                0,
            );
            assert_eq!(app.st.page, i);
        }
        press(
            &ctx,
            &mut app,
            width,
            if narrow {
                "Создать проект"
            } else {
                "Создать новый проект"
            },
            0,
        );
        assert_eq!(app.st.dialog.kind, "Создать проект");
        press(&ctx, &mut app, width, ic::X, 0);
        assert!(app.st.dialog.kind.is_empty());
        press(&ctx, &mut app, width, "Диски и папки", 0);
        assert_eq!(app.st.dialog.kind, "Диски и папки");
        app.close();
        press(&ctx, &mut app, width, ic::CARET_DOWN, 0);
        assert!(
            frames(&ctx, &mut app, width)
                .iter()
                .any(|v| v == "Добавить существующий проект"),
            "dropdown {width}"
        );
    }
}
#[test]
fn project_click_targets() {
    for width in [860., 1000., 1090., 1280., 1480.] {
        for grid in [false, true] {
            for event in 0..if grid { 5 } else { 6 } {
                let ctx = Context::default();
                let mut app = fixture(&ctx);
                app.st.project_grid = grid;
                let labels = frames(&ctx, &mut app, width);
                let key = match event {
                    0 => ic::PLAY,
                    1 => {
                        if labels.iter().any(|l| l == "Пакеты") {
                            "Пакеты"
                        } else {
                            ic::GEAR
                        }
                    }
                    2 => {
                        if labels.iter().any(|l| l == "Бекапы") {
                            "Бекапы"
                        } else {
                            ic::ARCHIVE
                        }
                    }
                    3 => ic::DOTS_THREE,
                    5 => "Аватар · Model 1",
                    _ => ic::CUBE,
                };
                let offset = usize::from(key == ic::CUBE || key == ic::GEAR);
                press(
                    &ctx,
                    &mut app,
                    width,
                    key,
                    if event == 5 { 0 } else { offset + 1 },
                );
                match event {
                    0 => {
                        assert!(app.st.dialog.kind.is_empty());
                        assert!(app.st.error.contains("версию проекта"));
                    }
                    1 => {
                        assert_eq!(app.st.page, 5);
                        assert_eq!(app.st.project, "D:/Test/Model 1", "{width} {grid} {event}");
                    }
                    2 => {
                        assert_eq!(app.st.dialog.kind, "Бекапы");
                        assert_eq!(app.st.dialog.item["path"], "D:/Test/Model 1");
                        assert_eq!(app.st.page, 0);
                    }
                    5 => {
                        assert_eq!(app.st.dialog.kind, "Проект");
                        assert_eq!(app.st.dialog.item["path"], "D:/Test/Model 1");
                    }
                    3 => {
                        press(&ctx, &mut app, width, "Настройки проекта", 0);
                        assert_eq!(app.st.dialog.item["path"], "D:/Test/Model 1");
                    }
                    _ => {
                        assert_eq!(app.st.page, 1);
                        assert_eq!(app.st.project, "D:/Test/Model 1", "{width} {grid} {event}");
                    }
                }
            }
        }
    }
}

#[test]
fn hover_and_pressed_fill() {
    for mode in 0..=4 {
        let ctx = Context::default();
        let step = |events: Vec<Event>| {
            let out = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(350., 100.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        btn(ui, "Кнопка", mode);
                    });
                },
            );
            out.shapes
                .iter()
                .filter_map(|s| {
                    if let egui::epaint::Shape::Rect(r) = &s.shape
                        && r.rect.height() == 36.
                    {
                        Some(r.fill)
                    } else {
                        None
                    }
                })
                .next()
                .unwrap_or(Color32::TRANSPARENT)
        };
        let pt = pos2(21., 20.);
        step(vec![]);
        let idle = step(vec![]);
        let hover = step(vec![Event::PointerMoved(pt)]);
        let down = step(vec![Event::PointerButton {
            pos: pt,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }]);
        assert_ne!(idle, hover, "hover {mode}");
        assert_ne!(hover, down, "down {mode}");
    }
}
#[test]
fn library_clicks() {
    for width in [860., 1000., 1280.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.tab(0);
        press(&ctx, &mut app, width, ic::GEAR, 1);
        assert_eq!(app.st.dialog.kind, "Настройки библиотеки");
        press(&ctx, &mut app, width, "Готово", 0);
        assert!(app.st.dialog.kind.is_empty());
        for i in [3, 0, 1, 2, 4, 5, 6, 7, 8] {
            let label = if i == 3 {
                "Избранное · 1"
            } else {
                TABS[i]
            };
            press(
                &ctx,
                &mut app,
                width,
                label,
                usize::from(i == 6 && width >= 980.),
            );
            assert_eq!(app.st.tab, i);
        }
        app.tab(0);
        press(&ctx, &mut app, width, "Одежда и аксессуары 0", 0);
        assert_eq!(app.st.dialog.kind, "Ассет");
        press(&ctx, &mut app, width, "Добавить в проект", 0);
        assert_eq!(app.st.dialog.kind, "Добавить в проект");
    }
}

#[test]
fn late_reply_preserves_navigation() {
    let ctx = Context::default();
    let mut app = fixture(&ctx);
    app.popup("Добавить в проект", Value::Null);
    let epoch = app.st.dialog_epoch;
    app.close();
    app.popup("Диски и папки", Value::Null);
    for op in ["backup", "add", "vpm_star", "vpm_plan", "store", "gallery"] {
        app.response(&ctx, json!({"op":op,"_dialog":epoch}), Ok(json!({})));
        assert_eq!(app.st.dialog.kind, "Диски и папки");
    }
}

#[test]
fn asset_menu_routes() {
    for option in [
        "Сравнить и заменить",
        "Удалить из проекта",
        "Скрыть из библиотеки",
    ] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.tab(0);
        press(&ctx, &mut app, 1280., ic::DOTS_THREE, 1);
        press(&ctx, &mut app, 1280., option, 0);
        assert_eq!(app.st.dialog.kind, option);
        assert_eq!(app.st.dialog.item["path"], "D:/Test/Pack/1.unitypackage");
    }
}

#[test]
fn template_clicks() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.go(2);
        app.data.templates =
            json!([{"id":"test","name":"Example","kind":1,"versions":["2022.3.22f1"]}]);
        press(&ctx, &mut app, width, "Шаблоны", 0);
        press(&ctx, &mut app, width, "Новый шаблон", 0);
        assert_eq!(app.st.dialog.kind, "Шаблон проекта");
        press(&ctx, &mut app, width, ic::X, 0);
        press(&ctx, &mut app, width, "Создать проект", 0);
        assert_eq!(app.st.dialog.item["template"]["id"], "test");
        press(&ctx, &mut app, width, "Аватар", 0);
        assert!(app.st.dialog.item["template"].is_null());
    }
}

#[test]
fn appearance_changes() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.go(3);
        press(&ctx, &mut app, width, "Светлая", 0);
        frames(&ctx, &mut app, width);
        assert!(!ctx.style().visuals.dark_mode);
        app.data.prefs["guiCompact"] = json!(true);
        app.data.prefs["guiAnimation"] = json!(false);
        for page in 0..6 {
            app.go(page);
            frames(&ctx, &mut app, width);
        }
        assert_eq!(ctx.style().animation_time, 0.);
        app.go(3);
        press(&ctx, &mut app, width, "Тёмная", 0);
        frames(&ctx, &mut app, width);
        assert!(ctx.style().visuals.dark_mode);
    }
}

#[test]
fn restores_zoom_when_window_grows() {
    let ctx = Context::default();
    let mut app = fixture(&ctx);
    app.data.prefs["zoom"] = json!(115);
    for (width, scale) in [(860., 1.), (1280., 1.15), (860., 1.), (1280., 1.15)] {
        for _ in 0..4 {
            pointer_frame(&ctx, &mut app, width / ctx.zoom_factor(), vec![]);
        }
        assert!(
            (ctx.zoom_factor() - scale).abs() < 0.015,
            "{}",
            ctx.zoom_factor()
        );
    }
}

#[test]
fn packages_select_all_and_filter() {
    for width in [860., 1080., 1340.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        app.go(5);
        press(&ctx, &mut app, width, "Выбрать все", 0);
        assert_eq!(app.st.selected.len(), 13);
        let labels = frames(&ctx, &mut app, width);
        for t in ["Применить · 6", "Удалить · 13", "Переустановить · 13"]
        {
            assert!(labels.iter().any(|l| l == t), "{t}")
        }
        press(&ctx, &mut app, width, "Снять выбор", 0);
        assert!(app.st.selected.is_empty());
        press(&ctx, &mut app, width, "Обновления · 6", 0);
        press(&ctx, &mut app, width, "Выбрать все", 0);
        assert_eq!(app.st.selected.len(), 6);
    }
}

#[test]
fn queued_activation_respects_current_dialog() {
    let ctx = Context::default();
    let mut app = fixture(&ctx);
    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    app.incoming = Some(rx);
    app.popup("Создать проект", json!({}));
    tx.send(
        std::env::temp_dir()
            .join("Sample.alcomtemplate")
            .display()
            .to_string(),
    )
    .unwrap();
    frames(&ctx, &mut app, 1080.);
    assert_eq!(app.st.dialog.kind, "Создать проект");
    app.close();
    frames(&ctx, &mut app, 1080.);
    assert_eq!(app.st.dialog.kind, "Импорт шаблона");
    assert_eq!(app.st.resources, 2);
    app.close();
    tx.send("vcc://vpm/addRepo?url=https://example.org/repo".into())
        .unwrap();
    frames(&ctx, &mut app, 1080.);
    assert_eq!(app.st.dialog.kind, "Проверка источника");
    let epoch = app.st.dialog_epoch;
    app.close();
    app.response(
        &ctx,
        json!({"op":"vpm_preview_repos","_dialog":epoch}),
        Ok(json!({})),
    );
    assert!(app.st.dialog.kind.is_empty());
}

#[test]
fn legacy_project_actions() {
    for (kind, button, dialog) in [
        ("LegacyAvatars", "В VPM", "Переход на VPM"),
        ("LegacyWorlds", "В VPM", "Переход на VPM"),
        ("LegacySdk2", "SDK2", "Формат проекта"),
        ("UpmWorlds", "UPM", "Формат проекта"),
    ] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        for p in &mut app.data.projects {
            p["kind"] = json!(kind);
        }
        press(&ctx, &mut app, 1280., button, 0);
        assert_eq!(app.st.dialog.kind, dialog);
        if button == "В VPM" {
            assert_eq!(app.st.dialog.plan, true);
            assert!(
                frames(&ctx, &mut app, 1280.)
                    .iter()
                    .any(|x| x == "Посмотреть изменения")
            )
        }
    }
}

#[test]
fn settings_and_package_actions() {
    for width in [860., 1080., 1280.] {
        let ctx = Context::default();
        let mut app = fixture(&ctx);
        let mut p = app.data.projects[0].clone();
        p["name"] = json!("Very long project title ".repeat(20));
        p["args"] = json!((0..32).map(|i| format!("-argument{i}")).collect::<Vec<_>>());
        app.project_info(&p);
        press(&ctx, &mut app, width, "Обложка", 0);
        assert!(app.st.dialog.cover);
        press(&ctx, &mut app, width, "Основное", 0);
        press(&ctx, &mut app, width, "Сохранить", 0);
        assert!(app.st.dialog.kind.is_empty());
        app.go(5);
        press(&ctx, &mut app, width, ic::GEAR, 1);
        assert_eq!(app.st.dialog.kind, "Проект");
        press(&ctx, &mut app, width, "Отмена", 0);
        press(&ctx, &mut app, width, ic::DOTS_THREE, 0);
        let labels = frames(&ctx, &mut app, width);
        assert!(labels.iter().any(|t| t == "Переустановить"));
        assert!(labels.iter().any(|t| t == "Удалить пакет"));
    }
}

#[test]
fn first_run_with_vcc_and_standalone_sources() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.data.db = json!({"projects":[{"name":"Local","path":"D:/Test"}]});
    let fresh = json!({"availableDrives":["C:/","E:/"]});
    a.response(&ctx, json!({"op":"cached"}), Ok(fresh.clone()));
    assert_eq!(a.data.projects.len(), 1);
    assert_eq!(a.st.dialog.locations, ["C:/", "E:/"]);
    press(&ctx, &mut a, 860., "E:/", 0);
    assert_eq!(a.st.dialog.locations, ["C:/"]);
    press(&ctx, &mut a, 860., "Пропустить", 0);
    assert_eq!(a.data.prefs["setupSkipped"], true);
    a.response(&ctx, json!({"op":"cached"}), Ok(fresh.clone()));
    assert!(a.st.dialog.kind.is_empty());
    a.data.prefs = json!({});
    for mut c in [
        json!({"drives":true}),
        json!({"files":["D:/x.zip"]}),
        json!({"roots":["E:/"]}),
    ] {
        assert!(Shelf::has_locations(&c));
        c["availableDrives"] = json!([]);
        a.response(&ctx, json!({"op":"cached"}), Ok(c));
        assert!(a.st.dialog.kind.is_empty());
    }
    a.response(&ctx, json!({"op":"cached"}), Ok(fresh));
    press(&ctx, &mut a, 860., "Начать поиск", 0);
    assert!(a.st.dialog.kind.is_empty());
}

#[test]
fn unavailable_packages_are_excluded_from_bulk_selection() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.go(5);
    a.data.packages.push(json!({"name":"unavailable","title":"Unavailable","versions":[{"version":"2.0.0","compatible":false}]}));
    let count = a.data.packages.len();
    press(&ctx, &mut a, 860., &format!("Все · {count}"), 0);
    press(&ctx, &mut a, 860., "Выбрать все", 0);
    assert!(!a.st.selected.contains_key("unavailable"));
    assert!(a.st.selected.len() >= 13);
    press(&ctx, &mut a, 860., "Снять выбор", 0);
    assert!(a.st.selected.is_empty());
}

#[test]
fn packages_hidden_and_search_selection() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.go(5);
    a.data.packages[0]["versions"][0]["repo"] = json!("Private");
    a.data.packages[0]["versions"][0]["hidden"] = json!(true);
    let labels = frames(&ctx, &mut a, 860.);
    assert!(labels.iter().any(|s| s == "Обновления · 5"));
    press(&ctx, &mut a, 860., "Скрытые · 1", 0);
    assert!(
        frames(&ctx, &mut a, 860.)
            .iter()
            .any(|s| s == "Обновления · 6")
    );
    press(&ctx, &mut a, 860., "Выбрать все", 0);
    a.st.query = "com.example.2".into();
    let labels = frames(&ctx, &mut a, 860.);
    assert_eq!(a.st.selected.len(), 13);
    assert!(
        labels
            .iter()
            .any(|s| s == "За пределами поиска выбрано пакетов · 12")
    );
    press(&ctx, &mut a, 860., "Показать все", 0);
    assert_eq!(a.st.query, "");
}

#[test]
fn shift_selection_from_visible_rows() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.go(5);
    for (idx, shift) in [(0, false), (2, true)] {
        let mut mods = Modifiers::default();
        mods.shift = shift;
        for _ in 0..4 {
            pointer_frame(&ctx, &mut a, 860., vec![]);
        }
        let out = pointer_frame(&ctx, &mut a, 860., vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::epaint::Shape::Text(t) = &s.shape
                    && t.galley
                        .text()
                        .starts_with(&format!("Modular Avatar {idx}  ·"))
                {
                    return Some(t.pos + vec2(-26., 18.));
                }
                None
            })
            .unwrap();
        for pressed in [true, false] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 720.))),
                    modifiers: mods,
                    events: vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: mods,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| a.home_page(ctx),
            );
        }
        assert_eq!(a.st.selected.len(), idx + 1);
    }
}

#[test]
fn log_filter_search_clear() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.go(4);
    a.fail("Import failed".into());
    a.st.error.clear();
    a.data.prefs = json!({"logsLevel":["Error"]});
    let labels = frames(&ctx, &mut a, 860.);
    assert!(labels.iter().any(|l| l == "Import failed"));
    assert!(!labels.iter().any(|l| l == "Готово"));
    a.st.query = "unrelated".into();
    assert!(
        frames(&ctx, &mut a, 860.)
            .iter()
            .any(|l| l == "Нет записей по выбранным условиям")
    );
    press(&ctx, &mut a, 860., "Очистить", 0);
    assert!(a.data.log.is_empty());
}

#[test]
fn project_backups_cancel_and_stale_reply() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    let original = a.st.project.clone();
    let p = a.data.projects[1].clone();
    a.show_backups(&p);
    let q = json!({"op":"versions","project":p["path"],"modal":true,"_dialog":a.st.dialog_epoch});
    a.response(&ctx, q.clone(), Ok(json!(a.data.backups)));
    assert_eq!(a.st.dialog.versions.len(), 1);
    press(&ctx, &mut a, 860., "Восстановить", 0);
    assert!(a.st.dialog.selected_backup.is_some());
    press(&ctx, &mut a, 860., "Отмена", 0);
    assert!(a.st.dialog.selected_backup.is_none());
    assert_eq!(a.st.project, original);
    a.show_backups(&a.data.projects[2].clone());
    a.response(&ctx, q, Ok(json!(a.data.backups)));
    assert!(a.st.dialog.versions.is_empty());
}

fn fixture_import_plan(a: &mut Shelf, partial: bool) {
    a.popup("Изменения", Value::Null);
    let mut rows = vec![json!({"path":"Assets/Same.prefab","status":"same"})];
    if partial {
        rows.push(json!({"path":"Assets/Stars/Sparkles.mat","status":"changed"}));
        rows.extend(
            (1..=35)
                .map(|i| json!({"path":format!("Assets/Stars/Prefab {i}.prefab"),"status":"add"})),
        );
    }
    a.st.dialog.plan = json!({"rows":rows,"token":"preview","scripts":partial});
    a.st.dialog.request = json!({"op":"add","path":"D:/Assets/Stars.zip","member":"Lights/Star lights.unitypackage","project":a.st.project});
}
#[test]
fn import_target_and_change_actions() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.tab(0);
        a.popup("Добавить в проект", json!({"name":"Star lights"}));
        press(&ctx, &mut a, width, "Аватар · Model 1", 0);
        assert_eq!(a.st.project, "D:/Test/Model 1");
        a.st.dialog.input = "Model 2".into();
        let visible = frames(&ctx, &mut a, width);
        assert!(visible.iter().any(|l| l == "Выберите проект"));
        fixture_import_plan(&mut a, true);
        let labels = frames(&ctx, &mut a, width);
        for expected in [
            "Часть пакета уже в проекте",
            "Сравнить и заменить",
            "Удалить из проекта",
            "Добавить недостающее · 35",
        ] {
            assert!(labels.iter().any(|l| l == expected), "{expected} missing");
        }
        assert!(!labels.iter().any(|l| l.contains("Same.prefab")));
        press(&ctx, &mut a, width, "Отмена", 0);
        assert!(a.st.dialog.kind.is_empty());
        fixture_import_plan(&mut a, false);
        let labels = frames(&ctx, &mut a, width);
        assert!(labels.iter().any(|l| l == "Все файлы совпадают."));
        assert!(!labels.iter().any(|l| l == "Сравнить и заменить"));
        assert!(labels.iter().any(|l| l == "Удалить из проекта"));
    }
}

#[test]
fn return_from_package_sources_and_paging() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.go(0);
        a.st.query = "Model 1".into();
        a.drill_down(1);
        a.st.pinned_project = true;
        a.st.tab = 0;
        a.st.query = "одежда".into();
        press(&ctx, &mut a, width, ic::CARET_DOUBLE_RIGHT, 0);
        assert_eq!(a.st.num, 2);
        press(&ctx, &mut a, width, ic::CARET_LEFT, 0);
        assert_eq!(a.st.num, 1);
        a.dependency_packages(&json!({"dependencies":["com.example.1"]}));
        a.st.query = "modular".into();
        a.st.resources = 2;
        press(&ctx, &mut a, width, "Источники", 0);
        assert_eq!((a.st.page, a.st.resources), (2, 0));
        press(&ctx, &mut a, width, ic::ARROW_LEFT, 0);
        assert_eq!(a.st.page, 5);
        assert_eq!(a.st.query, "modular");
        assert!(a.st.deps.contains("com.example.1"));
        press(&ctx, &mut a, width, ic::ARROW_LEFT, 0);
        assert_eq!((a.st.page, a.st.tab, a.st.num), (1, 0, 1));
        assert!(a.st.pinned_project);
        assert_eq!(a.st.query, "одежда");
        press(&ctx, &mut a, width, ic::ARROW_LEFT, 0);
        assert_eq!(a.st.page, 0);
        assert_eq!(a.st.query, "Model 1");
        assert!(a.st.returns.is_empty());
    }
}

#[test]
fn keyboard_page_and_return() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.drill_down(1);
    a.st.tab = 0;
    for _ in 0..3 {
        pointer_frame(&ctx, &mut a, 860., vec![]);
    }
    let out = pointer_frame(&ctx, &mut a, 860., vec![]);
    let pos = out
        .shapes
        .iter()
        .find_map(|s| {
            if let egui::epaint::Shape::Text(t) = &s.shape
                && t.galley.text() == "1"
            {
                Some(t.pos + t.galley.rect.center().to_vec2())
            } else {
                None
            }
        })
        .unwrap();
    for pressed in [true, false] {
        pointer_frame(
            &ctx,
            &mut a,
            860.,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    pointer_frame(
        &ctx,
        &mut a,
        860.,
        vec![Event::Text("2".into()), key(Key::Enter, Modifiers::NONE)],
    );
    assert_eq!(a.st.num, 1);
    pointer_frame(
        &ctx,
        &mut a,
        860.,
        vec![key(Key::ArrowLeft, Modifiers::ALT)],
    );
    assert_eq!(a.st.page, 0);
}

#[test]
fn package_rows_stay_put_on_selection() {
    for width in [860., 1080., 1340.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.go(5);
        let row = |app: &mut Shelf| {
            frames(&ctx, app, width);
            pointer_frame(&ctx, app, width, vec![])
                .shapes
                .iter()
                .find_map(|s| {
                    if let egui::epaint::Shape::Text(t) = &s.shape
                        && t.galley.text().starts_with("Modular Avatar 0")
                    {
                        Some(t.pos)
                    } else {
                        None
                    }
                })
                .unwrap()
        };
        let before = row(&mut a);
        press(&ctx, &mut a, width, "Выбрать все", 0);
        assert_eq!(before, row(&mut a));
        press(&ctx, &mut a, width, "Снять выбор", 0);
        assert_eq!(before, row(&mut a));
    }
}

#[test]
fn editor_transition_requires_explicit_action() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        let mut p = a.data.projects[0].clone();
        let exe = "D:/test/Unity.exe";
        p["editor"] = json!(exe);
        a.data.editors = vec![json!({"version":"6000.0.67f1","path":exe})];
        a.popup("Запуск Unity", p.clone());
        assert!(
            !frames(&ctx, &mut a, width)
                .iter()
                .any(|t| t == "Открыть в Unity")
        );
        press(&ctx, &mut a, width, "Проверить переход", 0);
        assert_eq!(a.st.dialog.plan, "copy");
        press(&ctx, &mut a, width, "Изменить оригинал", 0);
        assert_eq!(a.st.dialog.plan, "backup");
        press(&ctx, &mut a, width, "Назад", 0);
        assert_eq!(a.st.dialog.kind, "Проект");
        a.st.dialog.input = "Changed".into();
        assert!(
            frames(&ctx, &mut a, width)
                .iter()
                .any(|t| t == "Сохранить без смены Unity")
        );
        a.data.editors[0]["version"] = json!("2019.4.31f1");
        a.unity_picker(&p, exe);
        let labels = frames(&ctx, &mut a, width);
        assert!(!labels.iter().any(|t| t == "Изменить оригинал"));
        assert!(
            labels
                .iter()
                .any(|t| t == "Запустить переход на Unity 2019.4.31f1")
        );
        assert_eq!(a.st.writes, 0);
    }
}

#[test]
fn settings_switches_and_queued_replies() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.go(3);
        a.response(&ctx, json!({"op":"preferences"}), Ok(json!({})));
        assert!(!a.st.grid);
        press(&ctx, &mut a, width, "Отображать ассеты списком", 0);
        assert!(a.st.grid);
        assert_eq!(a.data.prefs["listView"], false);
        press(&ctx, &mut a, width, "Отображать ассеты списком", 0);
        assert!(!a.st.grid);
        a.st.prefs_pending = 2;
        a.response(
            &ctx,
            json!({"op":"preferences","listView":false}),
            Ok(json!({"listView":false})),
        );
        assert!(!a.st.grid);
        a.response(
            &ctx,
            json!({"op":"preferences","listView":true}),
            Ok(json!({"listView":true})),
        );
        assert_eq!(a.st.prefs_pending, 0);
        assert_eq!(a.data.prefs["listView"], true);
        press(&ctx, &mut a, width, "Компактные списки", 0);
        assert!(a.compact());
    }
}

fn demo_asset(a: &mut Shelf) {
    let name = "Customizable Eyelashes For Novabeast 1.2";
    a.data.products = json!({"demo":{"title":format!("(VRCFURY) {name}"),"url":"https://jinxxy.com/example/example","author":"Example"}});
    a.asset_details(&json!({"name":name,"sha":"demo","size":116600,"files":13,"path":format!("D:/Example/Imported/Novabeast/11 - Other/{name}.zip"),"member":format!("{name}/{name}.unitypackage")}));
}
#[test]
fn compact_card_actions_fit_without_scrolling() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.tab(0);
    demo_asset(&mut a);
    for edit in [false, true] {
        a.st.dialog.cover = edit;
        let mut frame = |events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(814., 464.))),
                    events,
                    ..Default::default()
                },
                |ctx| a.home_page(ctx),
            )
        };
        for _ in 0..6 {
            frame(vec![]);
        }
        let out = frame(vec![]);
        let caption = if edit {
            "Отмена"
        } else {
            "Добавить в проект"
        };
        let pos = out
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::epaint::Shape::Text(t) = &s.shape
                    && t.galley.text() == caption
                {
                    let r = Rect::from_min_size(t.pos, t.galley.size());
                    assert!(
                        s.clip_rect.contains_rect(r) && r.bottom() < 464.,
                        "{r:?} {:?}",
                        s.clip_rect
                    );
                    return Some(r.center());
                }
                None
            })
            .unwrap();
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
        assert_eq!(
            a.st.dialog.kind,
            if edit {
                "Ассет"
            } else {
                "Добавить в проект"
            }
        );
        demo_asset(&mut a);
    }
}
#[test]
fn stars_survive_rapid_changes_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let call = |q: Value| crate::commands::local(dir.path(), &q).unwrap();
    call(json!({"op":"stars","stars":["existing"]}));
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.st.stars_pending = 3;
    a.data.stars.clear();
    a.toggle_star("second");
    for (key, on) in [("first", true), ("second", true), ("first", false)] {
        let q = json!({"op":"stars","favorite":key,"enabled":on});
        a.response(&ctx, q.clone(), Ok(call(q)));
        assert!(a.data.stars.contains("second"));
    }
    let mut fresh = fixture(&ctx);
    fresh.response(&ctx, json!({"op":"stars"}), Ok(call(json!({"op":"stars"}))));
    assert_eq!(fresh.data.stars, a.data.stars);
    assert_eq!(a.data.stars.len(), 2);
    assert!(a.data.stars.contains("existing"));
}

#[test]
fn import_navigation_restores_search_and_card() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.tab(0);
    demo_asset(&mut a);
    press(&ctx, &mut a, 860., "Добавить в проект", 0);
    a.st.dialog.input = "Model 2".into();
    press(&ctx, &mut a, 860., "Аватар · Model 2", 0);
    let picker_epoch = a.st.dialog_epoch;
    let q = json!({"op":"add","project":a.st.project,"path":"test.unitypackage","_dialog":picker_epoch});
    a.response(
        &ctx,
        q.clone(),
        Ok(json!({"rows":[{"path":"Test","status":"add"}]})),
    );
    assert_eq!(a.st.dialog.kind, "Изменения");
    press(&ctx, &mut a, 860., ic::ARROW_LEFT, 0);
    assert_eq!(a.st.dialog.input, "Model 2");
    assert_eq!(a.st.project, "D:/Test/Model 2");
    a.response(&ctx, q, Ok(json!({})));
    assert_eq!(a.st.dialog.kind, "Добавить в проект");
    press(&ctx, &mut a, 860., ic::ARROW_LEFT, 0);
    assert_eq!(a.st.dialog.kind, "Ассет");
    assert_eq!(a.st.dialog.input, "https://jinxxy.com/example/example");
}

#[test]
fn removal_warning_and_dependency_links() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.tab(0);
    a.popup("Изменения", Value::Null);
    a.st.dialog.request = json!({"op":"remove","project":a.st.project,"path":"test.unitypackage"});
    a.st.dialog.plan = json!({"blocked":true,"scripts":true,"rows":[{"path":"Test.prefab","status":"used","refs":[{"path":"Demo.unity","line":82}]},{"status":"remove","path":"Other.prefab"}]});
    let labels = frames(&ctx, &mut a, 860.);
    assert!(labels.iter().any(|t| t.contains("Demo.unity")));
    assert!(labels.iter().any(|t| t.contains("Удаление заблокировано")));
    assert!(
        !labels
            .iter()
            .any(|t| t.contains("перед импортом") || t.starts_with("Удалить ·"))
    );
}

#[test]
fn history_search_and_undo_details() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.tab(7);
    a.data.history = vec![
        json!({"id":"2","mode":"replace","when":1795000000,"package":"D:/Example/Avatar.zip / Example/Star Lights.unitypackage","count":1}),
    ];
    for query in ["Замена", "2026", "Avatar.zip"] {
        a.st.query = query.into();
        let labels = frames(&ctx, &mut a, 860.);
        assert!(labels.iter().any(|t| t == "Star Lights.unitypackage"));
        assert!(labels.iter().any(|t| t == "Аватар · Model 0"));
    }
    a.st.query = "несуществующий".into();
    assert!(
        frames(&ctx, &mut a, 860.)
            .iter()
            .any(|t| t == "В истории нет совпадений")
    );
    a.response(&ctx,json!({"op":"undo","project":a.st.project}),Ok(json!({"package":"D:/Example/Asset.unitypackage","rows":[{"path":"Assets/A.prefab","status":"replace","line":3,"beforeLine":"  name: current","afterLine":"  name: previous"}]})));
    let labels = frames(&ctx, &mut a, 860.);
    for expected in [
        "Asset.unitypackage",
        "Первое отличие · строка 3",
        "Сейчас",
        "После",
        "Откатить · 1",
    ] {
        assert!(labels.iter().any(|t| t == expected), "{expected}");
    }
}

#[test]
fn storage_tabs_and_missing_capacity() {
    for width in [860., 1280.] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.data.storage["disks"]["E:/"] = json!({"assets":0,"projects":0});
        a.storage();
        assert!(
            frames(&ctx, &mut a, width)
                .iter()
                .any(|t| t == "Объём диска недоступен")
        );
        press(&ctx, &mut a, width, "Папки и файлы · 1", 0);
        let labels = frames(&ctx, &mut a, width);
        assert!(labels.iter().any(|t| t == "D:/Test"));
        assert!(labels.iter().any(|t| t == "Подключить папки"));
        press(&ctx, &mut a, width, "Диски · 2", 0);
        assert!(!a.st.dialog.cover);
    }
}

#[test]
fn package_review_blocks_conflicts() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.popup("VPM", Value::Null);
    a.st.dialog.request = json!({"project":"Test"});
    for blocked in [true, false] {
        a.st.dialog.plan = json!({"blocked":blocked,"problems":if blocked{vec!["Конфликт версий"]}else{vec![]},"rows":(0..50).map(|i|json!({"id":format!("org.test.{i}"),"version":"1.0.0","previous":"0.9.0"})).collect::<Vec<_>>()});
        let labels = frames(&ctx, &mut a, 860.);
        assert_eq!(labels.iter().any(|t| t == "Применить"), !blocked);
        assert_eq!(labels.iter().any(|t| t == "Конфликт версий"), blocked);
        assert!(labels.iter().any(|t| t.contains("0.9.0  →  1.0.0")));
    }
}

#[cfg(windows)]
#[test]
fn update_prompt_waits_for_setup_and_respects_later() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    a.response(
        &ctx,
        json!({"op":"cached"}),
        Ok(json!({"availableDrives":["C:/","D:/"]})),
    );
    a.response(&ctx, json!({"op":"auto"}), Ok(json!({"available":"1.0.0"})));
    frames(&ctx, &mut a, 860.);
    assert_eq!(a.st.dialog.kind, "Где искать проекты и ассеты?");
    a.close();
    a.st.scan = true;
    frames(&ctx, &mut a, 860.);
    assert!(a.st.dialog.kind.is_empty());
    a.st.scan = false;
    frames(&ctx, &mut a, 860.);
    assert_eq!(a.st.dialog.kind, "Обновить Shelf");
    press(&ctx, &mut a, 860., "Позже", 0);
    frames(&ctx, &mut a, 860.);
    assert!(a.st.dialog.kind.is_empty());
    a.response(&ctx, json!({"op":"auto"}), Ok(json!({"available":"1.0.1"})));
    frames(&ctx, &mut a, 860.);
    assert_eq!(a.st.dialog.item, "1.0.1");
    assert!(Shelf::mutating(&json!({"op":"install"})));
}

#[test]
fn play_click_skips_hub_and_prevents_duplicates() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Модель [Test]");
    std::fs::create_dir_all(dir.join("ProjectSettings")).unwrap();
    std::fs::write(
        dir.join("ProjectSettings/ProjectVersion.txt"),
        "m_EditorVersion: 2022.3.22f1",
    )
    .unwrap();
    let exe = tmp
        .path()
        .join(if cfg!(windows) { "Unity.exe" } else { "Unity" });
    let hub = tmp.path().join("Unity Hub.exe");
    for file in [&exe, &hub] {
        std::fs::write(file, b"test").unwrap();
    }
    for grid in [false, true] {
        let ctx = Context::default();
        let mut a = fixture(&ctx);
        a.st.project_grid = grid;
        a.data.projects.truncate(1);
        a.data.projects[0]["path"] = json!(dir);
        a.data.projects[0]["editor"] = json!(hub);
        a.data.editors = vec![
            json!({"path":hub,"version":"2022.3.22f1"}),
            json!({"path":exe,"version":"2022.3.22f1"}),
        ];
        frames(&ctx, &mut a, 1100.);
        press(&ctx, &mut a, 1100., ic::PLAY, 0);
        assert!(a.st.dialog.kind.is_empty());
        assert_eq!(a.launch_requests.len(), 1);
        assert_eq!(a.launch_requests[0].get_program(), exe.as_os_str());
        assert_eq!(
            a.launch_requests[0].get_args().nth(1),
            Some(dir.as_os_str())
        );
        press(&ctx, &mut a, 1100., ic::PLAY, 0);
        assert_eq!(a.launch_requests.len(), 1);
        std::fs::create_dir_all(dir.join("Temp")).unwrap();
        let lock = dir.join("Temp/UnityLockfile");
        let guard = hold_editor(&lock);
        press(&ctx, &mut a, 1100., ic::PLAY, 0);
        assert!(a.st.notice.contains("уже открыт"));
        assert_eq!(a.launch_requests.len(), 1);
        drop(guard);
        std::fs::remove_file(lock).unwrap();
    }
}

fn hold_editor(path: &Path) -> std::fs::File {
    let mut opts = std::fs::OpenOptions::new();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0);
    }
    opts.create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .unwrap()
}
#[test]
fn live_open_order_and_restart() {
    let ctx = Context::default();
    let mut a = fixture(&ctx);
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("opened.json");
    let paths = (0..3)
        .map(|i| {
            temp.path()
                .join(format!("Test{i}"))
                .to_string_lossy()
                .to_string()
        })
        .collect::<Vec<_>>();
    a.data.projects.truncate(3);
    for (p, path) in a.data.projects.iter_mut().zip(&paths) {
        p["path"] = json!(path);
    }
    a.data.projects[0]["favorite"] = json!(true);
    let lock = |i: usize| Path::new(&paths[i]).join("Temp/UnityLockfile");
    let mut guards = vec![];
    for i in [1, 2] {
        std::fs::create_dir_all(lock(i).parent().unwrap()).unwrap();
        guards.push(hold_editor(&lock(i)));
        assert!(a.st.activity.refresh(&paths, &file));
        a.sort_recent();
        assert_eq!(a.data.projects[0]["path"], paths[i]);
        std::thread::sleep(Duration::from_millis(32));
    }
    for grid in [false, true] {
        a.st.project_grid = grid;
        let labels = frames(&ctx, &mut a, 1340.);
        assert_eq!(
            labels
                .iter()
                .find(|t| t.contains("Аватар · Model"))
                .unwrap(),
            "Аватар · Model 2"
        );
        assert!(labels.iter().any(|t| t.contains("В Unity")));
    }
    drop(guards.pop());
    #[cfg(not(windows))]
    std::fs::remove_file(lock(2)).unwrap();
    assert!(a.st.activity.refresh(&paths, &file));
    a.sort_recent();
    assert_eq!(a.data.projects[0]["path"], paths[1]);
    drop(guards.pop());
    std::fs::remove_file(lock(1)).unwrap();
    a.st.activity = backend::ProjectActivity::load(&file);
    a.sort_recent();
    assert_eq!(a.data.projects[0]["path"], paths[2]);
    assert!(a.st.activity.active.is_empty());
}
