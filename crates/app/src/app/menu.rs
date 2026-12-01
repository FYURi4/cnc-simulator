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

            egui::SidePanel::left("main_menu_navigation")
                .resizable(false)
                .exact_width(250.0)
                .frame(egui::Frame::new().fill(egui::Color32::from_rgb(13, 20, 29)).inner_margin(egui::Margin::same(24)))
                .show(ctx, |ui| {
                    ui.add_space(24.0);
                    ui.label(egui::RichText::new("CNC").size(30.0).strong().color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new("SIMULATOR").size(17.0).strong().color(egui::Color32::from_rgb(143, 169, 193)));
                    ui.add_space(48.0);
                    let items = [
                        (MenuPage::Home, "Главная"),
                        (MenuPage::Editor, "Редактор"),
                        (MenuPage::FreeRoom, "Free Room"),
                        (MenuPage::Scenarios, "Сценарии"),
                        (MenuPage::Settings, "Настройки"),
                        (MenuPage::About, "О программе"),
                    ];
                    for (target, label) in items {
                        let selected = page == target;
                        let button = egui::Button::new(
                            egui::RichText::new(label).size(16.0).color(if selected { egui::Color32::WHITE } else { egui::Color32::from_rgb(207, 218, 229) })
                        )
                        .fill(if selected { egui::Color32::from_rgb(37, 91, 128) } else { egui::Color32::TRANSPARENT })
                        .corner_radius(egui::CornerRadius::same(8))
                        .min_size(egui::vec2(198.0, 48.0));
                        if ui.add(button).clicked() {
                            action = MenuAction::Page(target);
                        }
                        ui.add_space(6.0);
                    }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        if ui.add(egui::Button::new("Выход").min_size(egui::vec2(198.0, 42.0))).clicked() {
                            action = MenuAction::Exit;
                        }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Industrial Simulation Platform").size(10.0).color(egui::Color32::from_rgb(174, 190, 205)));
                        ui.label(egui::RichText::new("CNC Simulator · Development").size(10.0).color(egui::Color32::from_rgb(190, 204, 218)));
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).inner_margin(egui::Margin::same(42)))
                .show(ctx, |ui| {
                    ui.add_space(36.0);
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(5, 10, 16, 218))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgba_unmultiplied(132, 170, 202, 105),
                        ))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::same(28))
                        .show(ui, |ui| {
                    ui.set_max_width(760.0);
                    match page {
                        MenuPage::Home => {
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgba_unmultiplied(5, 9, 14, 225))
                                .inner_margin(egui::Margin::symmetric(12, 7))
                                .corner_radius(egui::CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("INDUSTRIAL WORKSPACE")
                                            .size(12.0)
                                            .strong()
                                            .color(egui::Color32::from_rgb(225, 237, 247)),
                                    );
                                });
                            ui.add_space(12.0);
                            ui.label(egui::RichText::new("Добро пожаловать").size(36.0).strong().color(egui::Color32::WHITE));
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Создавайте производственные пространства, управляйте станками и проверяйте управляющие программы.").size(16.0).color(egui::Color32::from_rgb(218, 226, 235)));
                            ui.add_space(34.0);
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 35, 205))
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    egui::Color32::from_rgba_unmultiplied(132, 170, 202, 105),
                                ))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_min_width(420.0);
                                    ui.set_min_height(118.0);
                                    ui.label(
                                        egui::RichText::new("Начать работу")
                                            .size(20.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    );
                                    ui.add_space(12.0);
                                    let open_button = egui::Button::new(
                                        egui::RichText::new("Открыть редактор")
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(egui::Color32::from_rgb(35, 105, 153))
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        egui::Color32::from_rgb(76, 145, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6));
                                    let button_width = ui.available_width();
                                    if ui.add_sized([button_width, 46.0], open_button).clicked() {
                                        action = MenuAction::Page(MenuPage::Editor);
                                    }
                                });
                            ui.add_space(16.0);
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgba_unmultiplied(7, 15, 24, 218))
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_rgba_unmultiplied(110, 145, 174, 90),
                                ))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(12, 9))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("Последняя сессия")
                                            .size(14.0)
                                            .strong()
                                            .color(egui::Color32::from_rgb(235, 242, 248)),
                                    );
                                    ui.add_space(3.0);
                                    ui.label(
                                        egui::RichText::new("Пока нет сохранённых сессий")
                                            .size(13.0)
                                            .color(egui::Color32::from_rgb(185, 202, 217)),
                                    );
                                });
                        }
                        MenuPage::Editor => {
                            ui.label(egui::RichText::new("EDITOR").size(12.0).strong().color(egui::Color32::from_rgb(126, 164, 196)));
                            ui.add_space(12.0);
                            ui.heading("Редактор проектов");
                            ui.label("Создавайте новые проекты или открывайте существующие проекты и карты.");
                            ui.add_space(24.0);
                            if ui.add_sized([260.0, 48.0], egui::Button::new("Создать новый проект")).clicked() {
                                action = MenuAction::EnterEditor;
                            }
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Открытие существующих проектов доступно через File → Open Project после запуска редактора.").size(12.0).color(egui::Color32::from_rgb(190, 204, 218)));
                        }
                        MenuPage::FreeRoom => {
                            ui.heading("Free Room");
                            ui.label("Выбор мастерской, производственного сохранения и продолжение самостоятельной работы.");
                            ui.add_space(20.0);
                            ui.label(egui::RichText::new("Производственный Runtime будет подключён следующим этапом.").color(egui::Color32::from_rgb(190, 204, 218)));
                        }
                        MenuPage::Scenarios => {
                            ui.heading("Сценарии");
                            ui.label("Каталог учебных и производственных заданий.");
                            ui.add_space(20.0);
                            ui.label(egui::RichText::new("Система сценариев будет подключена отдельным этапом.").color(egui::Color32::from_rgb(190, 204, 218)));
                        }
                        MenuPage::Settings => {
                            ui.heading("Настройки");
                            ui.label("Глобальные настройки приложения.");
                            ui.add_space(20.0);
                            ui.label("Графика");
                            ui.label("Разрешение и вертикальная синхронизация — следующий этап настройки.");
                            ui.add_space(12.0);
                            ui.label("Управление");
                            ui.label("Назначение клавиш и чувствительность камеры.");
                            ui.add_space(12.0);
                            ui.label("Интерфейс");
                            ui.label("Язык и масштаб интерфейса.");
                        }
                        MenuPage::About => {
                            ui.heading("О программе");
                            ui.add_space(18.0);
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgb(25, 34, 45))
                                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(58, 76, 96)))
                                .corner_radius(egui::CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(24))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (avatar_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(88.0, 88.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            avatar_rect.center(),
                                            44.0,
                                            egui::Color32::from_rgb(42, 105, 148),
                                        );
                                        ui.painter().text(
                                            avatar_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            "F",
                                            egui::FontId::proportional(42.0),
                                            egui::Color32::WHITE,
                                        );
                                        ui.add_space(18.0);
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new("CNC Simulator").size(23.0).strong());
                                            ui.label(egui::RichText::new(format!("Версия {}", env!("CARGO_PKG_VERSION"))).color(egui::Color32::from_rgb(180, 198, 215)));
                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("Создатель").color(egui::Color32::from_rgb(165, 185, 204)));
                                            ui.label(egui::RichText::new("FYURi4").size(19.0).strong());
                                            ui.hyperlink_to("Профиль GitHub", "https://github.com/FYURi4");
                                        });
                                    });
                                    ui.add_space(20.0);
                                    ui.separator();
                                    ui.label("Разрабатываемая платформа для проектирования производственных пространств и симуляции ЧПУ.");
                                    ui.add_space(8.0);
                                    ui.hyperlink_to("Исходный код проекта", "https://github.com/FYURi4/cnc-simulator");
                                    ui.label(egui::RichText::new("Аватар профиля: GitHub-профиль создателя").size(11.0).color(egui::Color32::from_rgb(155, 174, 193)));
                                });
                        }
                    }
                        });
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
