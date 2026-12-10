use crate::app::{App, AppMode, MenuPage};
use crate::editor::create_gizmo_objects;
use crate::io::{build_default_scene, capture_snapshot};
use crate::project::ProjectLayout;
use std::process::Command;

// Keep user-provided menu backgrounds within egui/wgpu's portable texture limit.
const MAX_MENU_TEXTURE_SIDE: u32 = 2048;

#[derive(Clone, Copy)]
enum MenuAction {
    None,
    Page(MenuPage),
    LaunchEditor,
    LaunchRuntime(&'static str),
    Exit,
}

impl App {
    pub(super) fn render_main_menu(&mut self) -> bool {
        let page = self.menu_page;
        let mut application_settings = self.application_settings.clone();
        let mut launcher_settings = self.launcher_settings.clone();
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
                    // Large photographs can exceed the device's maximum texture
                    // dimension and make egui panic during texture upload.
                    // Downscale only when necessary; preserve the aspect ratio.
                    let decoded = if decoded.width() > MAX_MENU_TEXTURE_SIDE
                        || decoded.height() > MAX_MENU_TEXTURE_SIDE
                    {
                        decoded.thumbnail(MAX_MENU_TEXTURE_SIDE, MAX_MENU_TEXTURE_SIDE)
                    } else {
                        decoded
                    };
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
                painter.rect_filled(
                    screen,
                    0.0,
                    egui::Color32::from_black_alpha(
                        (application_settings.menu_background_dim.clamp(0.0, 0.85) * 255.0) as u8,
                    ),
                );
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

            egui::Area::new(egui::Id::new("launcher_language_selector"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-24.0, 20.0))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 35, 225))
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_gray(75)))
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            egui::ComboBox::from_id_salt("launcher_language")
                                .selected_text(if launcher_settings.language == "en" { "English" } else { "Русский" })
                                .width(112.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut launcher_settings.language, "ru".to_owned(), "Русский");
                                    ui.selectable_value(&mut launcher_settings.language, "en".to_owned(), "English");
                                });
                        });
                });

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
                        (MenuPage::Home, localized(&launcher_settings.language, "Главная", "Home")),
                        (MenuPage::Editor, localized(&launcher_settings.language, "Редактор", "Editor")),
                        (MenuPage::FreeRoom, "Free Room"),
                        (MenuPage::Scenarios, localized(&launcher_settings.language, "Сценарии", "Scenarios")),
                        (MenuPage::Settings, localized(&launcher_settings.language, "Настройки", "Settings")),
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
                        if ui.add(egui::Button::new(localized(&launcher_settings.language, "Выход", "Exit")).min_size(egui::vec2(198.0, 42.0))).clicked() {
                            action = MenuAction::Exit;
                        }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Industrial Simulation Platform").size(10.0).color(egui::Color32::from_rgb(174, 190, 205)));
                        ui.label(egui::RichText::new("CNC Simulator · Development").size(10.0).color(egui::Color32::GRAY));
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(egui::Color32::TRANSPARENT).inner_margin(egui::Margin::same(42)))
                .show(ctx, |ui| {
                    ui.add_space(36.0);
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
                            ui.label(egui::RichText::new(localized(&launcher_settings.language, "Добро пожаловать", "Welcome")).size(36.0).strong().color(egui::Color32::WHITE));
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(localized(&launcher_settings.language, "Создавайте производственные пространства, управляйте станками и проверяйте управляющие программы.", "Create production spaces, operate machines, and validate CNC programs.")).size(16.0).color(egui::Color32::from_rgb(218, 226, 235)));
                            ui.add_space(34.0);
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 35, 205))
                                .stroke(egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_rgba_unmultiplied(132, 170, 202, 105),
                                ))
                                .corner_radius(egui::CornerRadius::same(10))
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_min_width(420.0);
                                    ui.set_min_height(118.0);
                                    ui.label(
                                        egui::RichText::new(localized(&launcher_settings.language, "Начать работу", "Get started"))
                                            .size(20.0)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    );
                                    ui.add_space(12.0);
                                    let open_button = egui::Button::new(
                                        egui::RichText::new(localized(&launcher_settings.language, "Открыть редактор", "Open Editor"))
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(egui::Color32::from_rgb(35, 105, 153))
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        egui::Color32::from_rgb(76, 145, 190),
                                    ))
                                    .corner_radius(egui::CornerRadius::same(6));
                                    let button_width = ui.available_width();
                                    if ui.add_sized([button_width, 46.0], open_button).clicked() {
                                        action = MenuAction::LaunchEditor;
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
                            ui.heading(localized(&launcher_settings.language, "Редактор проектов", "Project Editor"));
                            ui.label(localized(&launcher_settings.language, "Создавайте новые проекты или открывайте существующие проекты и карты.", "Create new projects or open existing projects and maps."));
                            ui.add_space(24.0);
                            if ui.add_sized([260.0, 48.0], egui::Button::new(localized(&launcher_settings.language, "Запустить редактор", "Launch Editor"))).clicked() {
                                action = MenuAction::LaunchEditor;
                            }
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(localized(&launcher_settings.language, "Открытие проектов доступно внутри редактора.", "Open existing projects from inside the editor.")).size(12.0).color(egui::Color32::GRAY));
                        }
                        MenuPage::FreeRoom => {
                            ui.heading(localized(&launcher_settings.language, "Свободная мастерская", "Free Room"));
                            ui.label(localized(&launcher_settings.language, "Выберите мастерскую и продолжите самостоятельную работу.", "Choose a workshop and continue working independently."));
                            ui.add_space(20.0);
                            ui.label(egui::RichText::new(localized(&launcher_settings.language, "Открыть отдельное приложение Runtime.", "Open the standalone Runtime application.")).color(egui::Color32::GRAY));
                            if ui.add_sized([260.0, 46.0], egui::Button::new(localized(&launcher_settings.language, "Запустить Free Room", "Launch Free Room"))).clicked() { action = MenuAction::LaunchRuntime("free-room"); }
                        }
                        MenuPage::Scenarios => {
                            ui.heading(localized(&launcher_settings.language, "Сценарии", "Scenarios"));
                            ui.label(localized(&launcher_settings.language, "Каталог учебных и производственных заданий.", "Training and production scenario catalog."));
                            ui.add_space(20.0);
                            ui.label(egui::RichText::new(localized(&launcher_settings.language, "Открыть отдельное приложение Runtime.", "Open the standalone Runtime application.")).color(egui::Color32::GRAY));
                            if ui.add_sized([260.0, 46.0], egui::Button::new(localized(&launcher_settings.language, "Запустить сценарии", "Launch Scenarios"))).clicked() { action = MenuAction::LaunchRuntime("scenario"); }
                        }
                        MenuPage::Settings => {
                            ui.label(
                                egui::RichText::new("APPLICATION")
                                    .size(12.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(126, 164, 196)),
                            );
                            ui.add_space(8.0);
                            ui.heading(localized(&launcher_settings.language, "Настройки приложения", "Launcher Settings"));
                            ui.label(localized(&launcher_settings.language, "Эти параметры относятся только к лаунчеру.", "These preferences affect the launcher only."));
                            ui.add_space(22.0);

                            egui::Frame::group(ui.style())
                                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 35, 215))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.set_max_width(620.0);
                                    ui.label(egui::RichText::new(localized(&launcher_settings.language, "Внешний вид главного меню", "Launcher appearance")).size(17.0).strong().color(egui::Color32::WHITE));
                                    ui.add_space(12.0);
                                    ui.label(localized(&launcher_settings.language, "Затемнение фоновой фотографии", "Background image dimming"));
                                    let slider = egui::Slider::new(
                                        &mut application_settings.menu_background_dim,
                                        0.0..=0.85,
                                    )
                                    .show_value(true)
                                    .custom_formatter(|value, _| format!("{:.0}%", value * 100.0));
                                    ui.add(slider);
                                    ui.label(
                                        egui::RichText::new(localized(&launcher_settings.language, "Помогает сохранить читаемость текста поверх фотографии.", "Keeps text readable over the background image."))
                                            .size(12.0)
                                            .color(egui::Color32::from_rgb(180, 196, 211)),
                                    );
                                });

                            ui.add_space(16.0);
                            egui::Frame::group(ui.style())
                                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 35, 215))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(18))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new(localized(&launcher_settings.language, "Настройки редактора", "Editor settings")).size(17.0).strong().color(egui::Color32::WHITE));
                                    ui.add_space(6.0);
                                    ui.label(localized(&launcher_settings.language, "Язык, камера, управление, сетка, инструменты и панели настраиваются отдельно внутри редактора.", "Language, camera, controls, grid, tools, and panels are configured separately inside the editor."));
                                    ui.add_space(6.0);
                                    ui.label(egui::RichText::new(localized(&launcher_settings.language, "Настройки лаунчера не изменяют параметры редактора.", "Launcher settings do not modify editor preferences.")).size(12.0).color(egui::Color32::from_rgb(126, 190, 225)));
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
        if application_settings != self.application_settings {
            self.application_settings = application_settings;
            self.application_settings.save();
        }
        if launcher_settings != self.launcher_settings {
            self.launcher_settings = launcher_settings.clone();
            self.launcher_settings.save();
        }

        match action {
            MenuAction::None => {}
            MenuAction::Page(page) => self.menu_page = page,
            MenuAction::Exit => self.should_exit = true,
            MenuAction::LaunchEditor => launch_sibling("CNCEditor", &[]),
            MenuAction::LaunchRuntime(mode) => launch_sibling(\n                "CNCRuntime",\n                &["--mode", mode, "--language", &launcher_settings.language],\n            ),
        }
        if let Some(window) = &self.window {
            window.set_title("CNC Simulator");
        }
        true
    }

    pub(super) fn enter_editor(&mut self) {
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

fn localized<'a>(language: &str, russian: &'a str, english: &'a str) -> &'a str {
    if language == "en" {\n        english\n    } else {\n        russian\n    }
}

fn launch_sibling(binary_name: &str, args: &[&str]) {
    let executable = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("Cannot locate launcher executable: {error}");
            return;
        }
    };
    let Some(directory) = executable.parent() else {
        eprintln!("Launcher executable has no parent directory");
        return;
    };
    let mut target = directory.join(binary_name);
    if cfg!(target_os = "windows") {
        target.set_extension("exe");
    }
    if let Err(error) = Command::new(&target).args(args).spawn() {
        eprintln!("Failed to start {}: {error}", target.display());
    }
}
