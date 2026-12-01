use crate::app::{App, AppMode, MenuPage};
use crate::editor::create_gizmo_objects;
use crate::io::{build_default_scene, capture_snapshot};
use crate::project::ProjectLayout;

#[derive(Clone, Copy)]
enum MenuAction {
    None,
    Page(MenuPage),
    EnterEditor,
    Exit,
}

impl App {
    pub(super) fn render_main_menu(&mut self) -> bool {
        let page = self.menu_page;
        let mut action = MenuAction::None;
        let mut background_image = if self.menu_background.is_none() {
            ProjectLayout::default_workspace()
                .ok()
                .and_then(|workspace| {
                    ["background.png", "background.jpg", "background.jpeg"]
                        .iter()
                        .find_map(|name| {
                            image::open(workspace.assets.join("UI").join("MainMenu").join(name))
                                .ok()
                        })
                })
                .map(|decoded| {
                    let rgba = decoded.to_rgba8();
                    egui::ColorImage::from_rgba_unmultiplied(
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                    )
                })
        } else {
            None
        };
        let mut loaded_texture = None;
        let existing_texture = self.menu_background.as_ref();
        let state = self
            .state
            .as_mut()
            .expect("renderer initialized before menu");
        let result = state.render_with_ui(|ctx| {
            crate::app::theme::apply(ctx);
            if let Some(image) = background_image.take() {
                loaded_texture = Some(ctx.load_texture(
                    "main_menu_background",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
            }

            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::background());
            if let Some(texture) = existing_texture.or(loaded_texture.as_ref()) {
                // Crop the longer image dimension so the background fills the
                // window without stretching the user's photograph.
                let image_size = texture.size_vec2();
                let image_aspect = image_size.x / image_size.y.max(1.0);
                let screen_size = screen.size();
                let screen_aspect = screen_size.x / screen_size.y.max(1.0);
                let uv = if image_aspect > screen_aspect {
                    let visible = screen_aspect / image_aspect;
                    egui::Rect::from_min_max(
                        egui::pos2((1.0 - visible) * 0.5, 0.0),
                        egui::pos2((1.0 + visible) * 0.5, 1.0),
                    )
                } else {
                    let visible = image_aspect / screen_aspect;
                    egui::Rect::from_min_max(
                        egui::pos2(0.0, (1.0 - visible) * 0.5),
                        egui::pos2(1.0, (1.0 + visible) * 0.5),
                    )
                };
                painter.image(texture.id(), screen, uv, egui::Color32::WHITE);
                painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(150));
            } else {
                // Fallback artwork remains available when no custom photo exists.
                painter.rect_filled(screen, 0.0, egui::Color32::from_rgb(15, 20, 28));
                let accent = egui::Color32::from_rgb(38, 53, 69);
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(screen.right() - 330.0, screen.top()),
                        egui::vec2(330.0, screen.height()),
                    ),
                    0.0,
                    egui::Color32::from_rgb(19, 27, 37),
                );
                for i in 0..7 {
                    let x = screen.right() - 310.0 + i as f32 * 48.0;
                    painter.line_segment(
                        [egui::pos2(x, screen.top()), egui::pos2(x, screen.bottom())],
                        egui::Stroke::new(1.0_f32, accent),
                    );
                }
            }

            // Industrial workspace navigation.
            egui::SidePanel::left("main_menu_navigation")
                .resizable(false)
                .exact_width(244.0)
                .frame(
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(13, 19, 27))
                        .stroke(egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgb(34, 47, 61),
                        ))
                        .inner_margin(egui::Margin::same(22)),
                )
                .show(ctx, |ui| {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let (mark, _) =
                            ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            mark,
                            egui::CornerRadius::same(7),
                            egui::Color32::from_rgb(35, 112, 157),
                        );
                        ui.painter().text(
                            mark.center(),
                            egui::Align2::CENTER_CENTER,
                            "C",
                            egui::FontId::proportional(22.0),
                            egui::Color32::WHITE,
                        );
                        ui.add_space(9.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("CNC SIMULATOR")
                                    .size(15.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(242, 246, 250)),
                            );
                            ui.label(
                                egui::RichText::new("INDUSTRIAL WORKSPACE")
                                    .size(8.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(112, 151, 180)),
                            );
                        });
                    });
                    ui.add_space(38.0);
                    ui.label(
                        egui::RichText::new("РАБОЧАЯ СРЕДА")
                            .size(10.0)
                            .strong()
                            .color(egui::Color32::from_rgb(105, 127, 147)),
                    );
                    ui.add_space(10.0);

                    let items = [
                        (MenuPage::Home, "Главная", "01"),
                        (MenuPage::Editor, "Редактор проектов", "02"),
                        (MenuPage::FreeRoom, "Free Room", "03"),
                        (MenuPage::Scenarios, "Сценарии", "04"),
                    ];
                    for (target, label, index) in items {
                        let selected = page == target;
                        let fill = if selected {
                            egui::Color32::from_rgb(29, 65, 88)
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        let text_color = if selected {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(176, 190, 203)
                        };
                        let response = ui.add_sized(
                            [ui.available_width(), 43.0],
                            egui::Button::new(
                                egui::RichText::new(format!("{}    {}", index, label))
                                    .size(13.0)
                                    .color(text_color),
                            )
                            .fill(fill)
                            .stroke(egui::Stroke::new(
                                1.0,
                                if selected {
                                    egui::Color32::from_rgb(54, 117, 153)
                                } else {
                                    egui::Color32::TRANSPARENT
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(6)),
                        );
                        if response.clicked() {
                            action = MenuAction::Page(target);
                        }
                        ui.add_space(4.0);
                    }

                    ui.add_space(22.0);
                    ui.label(
                        egui::RichText::new("ПРИЛОЖЕНИЕ")
                            .size(10.0)
                            .strong()
                            .color(egui::Color32::from_rgb(105, 127, 147)),
                    );
                    ui.add_space(10.0);
                    for (target, label) in [
                        (MenuPage::Settings, "Настройки"),
                        (MenuPage::About, "О программе"),
                    ] {
                        let selected = page == target;
                        if ui
                            .add_sized(
                                [ui.available_width(), 38.0],
                                egui::Button::new(
                                    egui::RichText::new(label)
                                        .size(13.0)
                                        .color(if selected {
                                            egui::Color32::WHITE
                                        } else {
                                            egui::Color32::from_rgb(176, 190, 203)
                                        }),
                                )
                                .fill(if selected {
                                    egui::Color32::from_rgb(29, 65, 88)
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            action = MenuAction::Page(target);
                        }
                    }

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        let exit = egui::Button::new(
                            egui::RichText::new("Завершить работу")
                                .size(12.0)
                                .color(egui::Color32::from_rgb(205, 215, 224)),
                        )
                        .fill(egui::Color32::from_rgb(27, 35, 45))
                        .stroke(egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgb(48, 61, 75),
                        ))
                        .corner_radius(egui::CornerRadius::same(6));
                        if ui
                            .add_sized([ui.available_width(), 38.0], exit)
                            .clicked()
                        {
                            action = MenuAction::Exit;
                        }
                        ui.add_space(18.0);
                        ui.separator();
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("BUILD · DEVELOPMENT")
                                .size(9.0)
                                .strong()
                                .color(egui::Color32::from_rgb(111, 145, 169)),
                        );
                        ui.label(
                            egui::RichText::new(format!("Версия {}", env!("CARGO_PKG_VERSION")))
                                .size(10.0)
                                .color(egui::Color32::from_rgb(133, 149, 164)),
                        );
                    });
                });

            // Main content area: quiet background, clear hierarchy, consistent page frame.
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(9, 15, 22, 185))
                        .inner_margin(egui::Margin {
                            left: 48,
                            right: 48,
                            top: 34,
                            bottom: 34,
                        }),
                )
                .show(ctx, |ui| {
                    let available = ui.available_size();
                    let content_width = available.x.min(940.0);
                    ui.set_max_width(content_width);

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("CNC SIMULATOR")
                                .size(10.0)
                                .strong()
                                .color(egui::Color32::from_rgb(110, 157, 190)),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("/")
                                .size(10.0)
                                .color(egui::Color32::from_rgb(75, 94, 111)),
                        );
                        ui.add_space(8.0);
                        let page_name = match page {
                            MenuPage::Home => "OVERVIEW",
                            MenuPage::Editor => "PROJECT EDITOR",
                            MenuPage::FreeRoom => "FREE ROOM",
                            MenuPage::Scenarios => "SCENARIOS",
                            MenuPage::Settings => "PREFERENCES",
                            MenuPage::About => "ABOUT",
                        };
                        ui.label(
                            egui::RichText::new(page_name)
                                .size(10.0)
                                .strong()
                                .color(egui::Color32::from_rgb(176, 190, 203)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new("●  SYSTEM READY")
                                    .size(9.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(113, 177, 151)),
                            );
                        });
                    });
                    ui.add_space(28.0);
                    ui.separator();
                    ui.add_space(28.0);

                    let section_card = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
                        egui::Frame::new()
                            .fill(egui::Color32::from_rgba_unmultiplied(18, 28, 39, 238))
                            .stroke(egui::Stroke::new(
                                1.0,
                                egui::Color32::from_rgb(47, 65, 82),
                            ))
                            .corner_radius(egui::CornerRadius::same(9))
                            .inner_margin(egui::Margin::same(22))
                            .show(ui, |ui| add(ui));
                    };

                    match page {
                        MenuPage::Home => {
                            ui.label(
                                egui::RichText::new("DIGITAL PRODUCTION ENVIRONMENT")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(13.0);
                            ui.label(
                                egui::RichText::new("Проектируйте.\nМоделируйте. Производите.")
                                    .size(34.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(245, 248, 251)),
                            );
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new("Единая среда для создания производственных пространств и подготовки CNC-сцен.")
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(177, 193, 207)),
                            );
                            ui.add_space(34.0);
                            section_card(ui, &mut |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("НАЧАЛО РАБОТЫ")
                                                .size(10.0)
                                                .strong()
                                                .color(egui::Color32::from_rgb(105, 164, 199)),
                                        );
                                        ui.add_space(7.0);
                                        ui.label(
                                            egui::RichText::new("Откройте рабочее пространство")
                                                .size(19.0)
                                                .strong()
                                                .color(egui::Color32::WHITE),
                                        );
                                        ui.label(
                                            egui::RichText::new("Создайте новый проект и перейдите в редактор.")
                                                .size(12.0)
                                                .color(egui::Color32::from_rgb(165, 182, 198)),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let button = egui::Button::new(
                                                egui::RichText::new("Перейти к редактору  →")
                                                    .size(13.0)
                                                    .strong()
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .fill(egui::Color32::from_rgb(35, 112, 157))
                                            .stroke(egui::Stroke::new(
                                                1.0,
                                                egui::Color32::from_rgb(73, 151, 193),
                                            ))
                                            .corner_radius(egui::CornerRadius::same(6));
                                            if ui.add_sized([210.0, 44.0], button).clicked() {
                                                action = MenuAction::Page(MenuPage::Editor);
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                for (number, title, description) in [
                                    ("01", "ПРОЕКТЫ", "Карты и рабочие сцены"),
                                    ("02", "РЕДАКТОР", "Геометрия и компоновка"),
                                    ("03", "СИМУЛЯЦИЯ", "Подготовка CNC-среды"),
                                ] {
                                    egui::Frame::new()
                                        .fill(egui::Color32::from_rgba_unmultiplied(15, 24, 34, 225))
                                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(39, 55, 70)))
                                        .corner_radius(egui::CornerRadius::same(7))
                                        .inner_margin(egui::Margin::same(15))
                                        .show(ui, |ui| {
                                            ui.set_min_width(150.0);
                                            ui.label(
                                                egui::RichText::new(number)
                                                    .size(10.0)
                                                    .strong()
                                                    .color(egui::Color32::from_rgb(91, 158, 194)),
                                            );
                                            ui.add_space(8.0);
                                            ui.label(
                                                egui::RichText::new(title)
                                                    .size(12.0)
                                                    .strong()
                                                    .color(egui::Color32::from_rgb(225, 234, 242)),
                                            );
                                            ui.label(
                                                egui::RichText::new(description)
                                                    .size(10.0)
                                                    .color(egui::Color32::from_rgb(145, 164, 181)),
                                            );
                                        });
                                    ui.add_space(8.0);
                                }
                            });
                        }
                        MenuPage::Editor => {
                            ui.label(
                                egui::RichText::new("PROJECT MANAGEMENT")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(10.0);
                            ui.heading(
                                egui::RichText::new("Редактор проектов")
                                    .size(30.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Создавайте производственные карты или продолжайте работу с существующими проектами.")
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(177, 193, 207)),
                            );
                            ui.add_space(28.0);
                            section_card(ui, &mut |ui| {
                                ui.label(
                                    egui::RichText::new("НОВЫЙ ПРОЕКТ")
                                        .size(10.0)
                                        .strong()
                                        .color(egui::Color32::from_rgb(105, 164, 199)),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new("Создать рабочую сцену")
                                        .size(19.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                );
                                ui.label(
                                    egui::RichText::new("Начните с чистого пространства и настройте его под свою задачу.")
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(165, 182, 198)),
                                );
                                ui.add_space(18.0);
                                let button = egui::Button::new(
                                    egui::RichText::new("Создать новый проект  →")
                                        .size(13.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                )
                                .fill(egui::Color32::from_rgb(35, 112, 157))
                                .corner_radius(egui::CornerRadius::same(6));
                                if ui.add_sized([245.0, 44.0], button).clicked() {
                                    action = MenuAction::EnterEditor;
                                }
                            });
                            ui.add_space(16.0);
                            ui.label(
                                egui::RichText::new("Чтобы открыть существующий проект, запустите редактор и выберите File → Open Project.")
                                    .size(11.0)
                                    .color(egui::Color32::from_rgb(145, 164, 181)),
                            );
                        }
                        MenuPage::FreeRoom => {
                            ui.label(
                                egui::RichText::new("SANDBOX")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(10.0);
                            ui.heading(
                                egui::RichText::new("Free Room")
                                    .size(30.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Свободное пространство для экспериментов с оборудованием и компоновкой производства.")
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(177, 193, 207)),
                            );
                            ui.add_space(28.0);
                            section_card(ui, &mut |ui| {
                                ui.label(
                                    egui::RichText::new("РЕЖИМ В РАЗРАБОТКЕ")
                                        .size(10.0)
                                        .strong()
                                        .color(egui::Color32::from_rgb(105, 164, 199)),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new("Свободная производственная площадка")
                                        .size(19.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                );
                                ui.add_space(5.0);
                                ui.label(
                                    egui::RichText::new("Здесь появится запуск пустой мастерской, выбор оборудования и сохранение состояния площадки. Runtime пока находится в разработке.")
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(165, 182, 198)),
                                );
                            });
                        }
                        MenuPage::Scenarios => {
                            ui.label(
                                egui::RichText::new("TRAINING & WORKFLOWS")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(10.0);
                            ui.heading(
                                egui::RichText::new("Сценарии")
                                    .size(30.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Практические задания для обучения, проверки процессов и отработки производственных операций.")
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(177, 193, 207)),
                            );
                            ui.add_space(28.0);
                            section_card(ui, &mut |ui| {
                                ui.label(
                                    egui::RichText::new("КАТАЛОГ СЦЕНАРИЕВ")
                                        .size(10.0)
                                        .strong()
                                        .color(egui::Color32::from_rgb(105, 164, 199)),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new("Библиотека производственных задач")
                                        .size(19.0)
                                        .strong()
                                        .color(egui::Color32::WHITE),
                                );
                                ui.add_space(5.0);
                                ui.label(
                                    egui::RichText::new("Каталог, загрузка сценариев и система прохождения заданий будут добавлены отдельным этапом.")
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(165, 182, 198)),
                                );
                            });
                        }
                        MenuPage::Settings => {
                            ui.label(
                                egui::RichText::new("APPLICATION")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(10.0);
                            ui.heading(
                                egui::RichText::new("Настройки")
                                    .size(30.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Параметры приложения и будущие настройки рабочей среды.")
                                    .size(14.0)
                                    .color(egui::Color32::from_rgb(177, 193, 207)),
                            );
                            ui.add_space(24.0);
                            for (name, subtitle, detail) in [
                                ("Графика", "ОТОБРАЖЕНИЕ", "Разрешение, вертикальная синхронизация и качество визуализации."),
                                ("Управление", "ВВОД", "Назначение клавиш, скорость перемещения и чувствительность камеры."),
                                ("Интерфейс", "ПЕРСОНАЛИЗАЦИЯ", "Язык приложения, масштаб и параметры оформления."),
                            ] {
                                section_card(ui, &mut |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(subtitle)
                                                    .size(9.0)
                                                    .strong()
                                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                                            );
                                            ui.label(
                                                egui::RichText::new(name)
                                                    .size(17.0)
                                                    .strong()
                                                    .color(egui::Color32::WHITE),
                                            );
                                            ui.label(
                                                egui::RichText::new(detail)
                                                    .size(11.0)
                                                    .color(egui::Color32::from_rgb(165, 182, 198)),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new("СКОРО")
                                                        .size(9.0)
                                                        .strong()
                                                        .color(egui::Color32::from_rgb(133, 157, 176)),
                                                );
                                            },
                                        );
                                    });
                                });
                                ui.add_space(10.0);
                            }
                        }
                        MenuPage::About => {
                            ui.label(
                                egui::RichText::new("PRODUCT INFORMATION")
                                    .size(10.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(105, 164, 199)),
                            );
                            ui.add_space(10.0);
                            ui.heading(
                                egui::RichText::new("О программе")
                                    .size(30.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.add_space(24.0);
                            section_card(ui, &mut |ui| {
                                ui.horizontal(|ui| {
                                    let (avatar_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(76.0, 76.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        avatar_rect,
                                        egui::CornerRadius::same(12),
                                        egui::Color32::from_rgb(35, 112, 157),
                                    );
                                    ui.painter().text(
                                        avatar_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "CNC",
                                        egui::FontId::proportional(20.0),
                                        egui::Color32::WHITE,
                                    );
                                    ui.add_space(15.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("CNC Simulator")
                                                .size(21.0)
                                                .strong()
                                                .color(egui::Color32::WHITE),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "Версия {} · Development build",
                                                env!("CARGO_PKG_VERSION")
                                            ))
                                            .size(11.0)
                                            .color(egui::Color32::from_rgb(165, 182, 198)),
                                        );
                                        ui.add_space(7.0);
                                        ui.label(
                                            egui::RichText::new("Автор проекта: FYURi4")
                                                .size(13.0)
                                                .color(egui::Color32::from_rgb(220, 230, 238)),
                                        );
                                        ui.hyperlink_to("GitHub · Профиль разработчика", "https://github.com/FYURi4");
                                    });
                                });
                                ui.add_space(18.0);
                                ui.separator();
                                ui.add_space(12.0);
                                ui.label(
                                    egui::RichText::new("Среда для проектирования производственных пространств, работы с объектами и развития инструментов CNC-симуляции.")
                                        .size(12.0)
                                        .color(egui::Color32::from_rgb(177, 193, 207)),
                                );
                                ui.add_space(8.0);
                                ui.hyperlink_to("Исходный код и развитие проекта →", "https://github.com/FYURi4/cnc-simulator");
                            });
                        }
                    }
                });
            None
        });
        if let Err(error) = result {
            eprintln!("Main menu render failed: {error:#}");
            return false;
        }
        if self.menu_background.is_none() {
            self.menu_background = loaded_texture;
        }

        match action {
            MenuAction::None => {}
            MenuAction::Page(page) => self.menu_page = page,
            MenuAction::Exit => self.should_exit = true,
            MenuAction::EnterEditor => self.enter_editor(),
        }
        if let Some(window) = &self.window {
            window.set_title("CNC Simulator");
        }
        true
    }

    fn enter_editor(&mut self) {
        if self.editor_initialized {
            self.mode = AppMode::Editor;
            if let Some(window) = &self.window {
                window.set_title("CNC Simulator — Editor");
                window.request_redraw();
            }
            return;
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        let (grid, cursor) = build_default_scene(state, &mut self.scene, &mut self.render_map);
        self.grid_entity = Some(grid);
        self.cursor_entity = Some(cursor);
        self.gizmo = Some(create_gizmo_objects(state));
        self.history.record(capture_snapshot(&mut self.scene));
        self.saved_signature = Some(self.project_signature());
        self.editor_initialized = true;
        self.mode = AppMode::Editor;
        if let Some(window) = &self.window {
            window.set_title("CNC Simulator — Editor");
            window.request_redraw();
        }
    }
}
