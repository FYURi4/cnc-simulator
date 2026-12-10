use crate::app::workspace::{
    add_editor, default_workspace, has_editor, remove_editor, EditorKind, EditorTab,
};
use crate::app::{App, ViewDirection};
use crate::types::{
    GridSettings, GridType, GridUnit, NumericInputMode, SnapSettings, SnapTarget, TransformSpace,
    UiAction,
};

impl App {
    #[expect(
        clippy::too_many_arguments,
        reason = "The top bar edits independent settings and actions owned by the app."
    )]
    pub(super) fn draw_top_bar(
        ctx: &egui::Context,
        ui_action: &mut UiAction,
        grid_extent_ui: &mut f32,
        ui_view: &mut ViewDirection,
        snap: &mut SnapSettings,
        grid_settings: &mut GridSettings,
        show_color_picker: &mut bool,
        color_picker_hex: &mut String,
        selected: Option<bevy_ecs::prelude::Entity>,
        numeric_input_mode: &mut NumericInputMode,
        transform_space: &mut TransformSpace,
        has_project: bool,
        workspace: &mut egui_dock::DockState<EditorTab>,
        next_editor_tab_id: &mut u64,
        editor_language: &mut String,
    ) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(editor_text(editor_language, "Файл", "File"), |ui| {
                    if ui.button(editor_text(editor_language, "Новый проект", "New Project")).clicked() {
                        *ui_action = UiAction::NewProject;
                        ui.close();
                    }
                    if ui
                        .add_enabled(has_project, egui::Button::new(editor_text(editor_language, "💾 Сохранить", "💾 Save")))
                        .clicked()
                    {
                        *ui_action = UiAction::Save;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "💾 Сохранить как...", "💾 Save As...")).clicked() {
                        *ui_action = UiAction::SaveAs;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "📂 Открыть проект...", "📂 Open Project...")).clicked() {
                        *ui_action = UiAction::OpenProject;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "⚙ Загрузить G-code...", "⚙ Load G-code...")).clicked() {
                        *ui_action = UiAction::LoadGcode;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(editor_text(editor_language, "Вернуться в лаунчер", "Return to Launcher")).clicked() {
                        *ui_action = UiAction::ReturnToMenu;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Закрыть проект", "Close Project")).clicked() {
                        *ui_action = UiAction::CloseProject;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Закрыть", "Close")).clicked() {
                        *ui_action = UiAction::Exit;
                        ui.close();
                    }
                });
                ui.menu_button(editor_text(editor_language, "Добавить", "Add"), |ui| {
                    if ui.button(editor_text(editor_language, "Куб", "Cube")).clicked() {
                        *ui_action = UiAction::AddCube;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Плоскость", "Plane")).clicked() {
                        *ui_action = UiAction::AddPlane;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Цилиндр", "Cylinder")).clicked() {
                        *ui_action = UiAction::AddCylinder;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Сфера", "Sphere")).clicked() {
                        *ui_action = UiAction::AddSphere;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Пирамида", "Pyramid")).clicked() {
                        *ui_action = UiAction::AddPyramid;
                        ui.close();
                    }
                });
                ui.menu_button(editor_text(editor_language, "Правка", "Edit"), |ui| {
                    if ui.button(editor_text(editor_language, "Отменить (Ctrl+Z)", "Undo (Ctrl+Z)")).clicked() {
                        *ui_action = UiAction::Undo;
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Повторить (Ctrl+Y)", "Redo (Ctrl+Y)")).clicked() {
                        *ui_action = UiAction::Redo;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Copy (Ctrl+C)").clicked() {
                        *ui_action = UiAction::CopySelected;
                        ui.close();
                    }
                    if ui.button("Paste (Ctrl+V)").clicked() {
                        *ui_action = UiAction::PasteSelected;
                        ui.close();
                    }
                    if selected.is_some() && ui.button("Selection to 3D Cursor").clicked() {
                        *ui_action = UiAction::SelectionToCursor;
                        ui.close();
                    }
                });
                ui.menu_button(editor_text(editor_language, "Трансформация", "Transform"), |ui| {
                    ui.label(editor_text(editor_language, "Система координат", "Coordinate space"));
                    ui.selectable_value(transform_space, TransformSpace::Global, editor_text(editor_language, "Глобальная", "Global"));
                    ui.selectable_value(transform_space, TransformSpace::Local, editor_text(editor_language, "Локальная", "Local"));
                });
                ui.menu_button(editor_text(editor_language, "Настройки", "Settings"), |ui| {
                    ui.heading(editor_text(editor_language, "Язык интерфейса редактора", "Editor interface language"));
                    egui::ComboBox::from_id_salt("editor_language")
                        .selected_text(if editor_language == "en" { "English" } else { "Русский" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(editor_language, "ru".to_owned(), "Русский");
                            ui.selectable_value(editor_language, "en".to_owned(), "English");
                        });
                    ui.separator();
                    ui.heading(editor_text(editor_language, "Числовой ввод трансформации", "Numeric Transform Input"));
                    ui.separator();
                    ui.radio_value(numeric_input_mode, NumericInputMode::Absolute, editor_text(editor_language, "Абсолютный", "Absolute"));
                    ui.radio_value(numeric_input_mode, NumericInputMode::Relative, editor_text(editor_language, "Относительный", "Relative"));
                    ui.separator();
                    match numeric_input_mode {
                        NumericInputMode::Absolute => {
                            ui.label("Entered values set the final transform.")
                        }
                        NumericInputMode::Relative => {
                            ui.label("Entered values are applied relative to the start.")
                        }
                    };
                });
                ui.menu_button(editor_text(editor_language, "Сетка", "Grid"), |ui| {
                    ui.heading(editor_text(editor_language, "Настройки сетки", "Grid Settings"));
                    ui.separator();
                    ui.checkbox(&mut grid_settings.visible, editor_text(editor_language, "Видимая", "Visible"));
                    ui.add(
                        egui::Slider::new(grid_extent_ui, 10.0..=500.0)
                            .logarithmic(true)
                            .text("Size"),
                    );
                    let grid_mm = (*grid_extent_ui * 1000.0).round() as i32;
                    let grid_m = *grid_extent_ui / 1000.0;
                    ui.horizontal(|ui| {
                        ui.label(editor_text(editor_language, "Единицы:", "Unit:"));
                        ui.selectable_value(&mut grid_settings.unit, GridUnit::Mm, "mm");
                        ui.selectable_value(&mut grid_settings.unit, GridUnit::M, "m");
                    });
                    match grid_settings.unit {
                        GridUnit::Mm => {
                            ui.label(format!("{} mm", grid_mm));
                        }
                        GridUnit::M => {
                            ui.label(format!("{:.3} m", grid_m));
                        }
                    }
                    ui.separator();
                    ui.label("Grid Step (mm):");
                    ui.horizontal(|ui| {
                        ui.label("X:");
                        let _r = ui.add(
                            egui::DragValue::new(&mut grid_settings.step_x)
                                .speed(0.5)
                                .range(0.1..=100000.0)
                                .suffix(" mm"),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label("Y:");
                        ui.add(
                            egui::DragValue::new(&mut grid_settings.step_y)
                                .speed(0.5)
                                .range(0.1..=100000.0)
                                .suffix(" mm"),
                        );
                    });
                    ui.separator();
                    ui.label(editor_text(editor_language, "Цвет:", "Color:"));
                    let c = &mut grid_settings.color;
                    if ui.button("🎨").clicked() {
                        *show_color_picker = !*show_color_picker;
                        if *show_color_picker {
                            *color_picker_hex = format!(
                                "{:02X}{:02X}{:02X}",
                                (c[0] * 255.0) as u8,
                                (c[1] * 255.0) as u8,
                                (c[2] * 255.0) as u8
                            );
                        }
                    }
                    ui.label(format!(
                        "{:02X} {:02X} {:02X}",
                        (c[0] * 255.0) as u8,
                        (c[1] * 255.0) as u8,
                        (c[2] * 255.0) as u8
                    ));
                    ui.label(editor_text(editor_language, "Тип:", "Type:"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut grid_settings.grid_type, GridType::Grid, "Grid");
                        ui.selectable_value(&mut grid_settings.grid_type, GridType::Dots, "Dots");
                        ui.selectable_value(
                            &mut grid_settings.grid_type,
                            GridType::DotsMajor,
                            "Dots Major",
                        );
                        ui.selectable_value(
                            &mut grid_settings.grid_type,
                            GridType::DotsOnly,
                            "Dots Only",
                        );
                    });
                });
                ui.menu_button(editor_text(editor_language, "Вид", "View"), |ui| {
                    egui::ComboBox::from_id_salt("view_direction")
                        .selected_text(ui_view.label())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(ui_view, ViewDirection::Top, "Top (Y+)");
                            ui.selectable_value(ui_view, ViewDirection::Bottom, "Bottom (Y-)");
                            ui.selectable_value(ui_view, ViewDirection::Front, "Front (Z+)");
                            ui.selectable_value(ui_view, ViewDirection::Back, "Back (Z-)");
                            ui.selectable_value(ui_view, ViewDirection::Left, "Left (X-)");
                            ui.selectable_value(ui_view, ViewDirection::Right, "Right (X+)");
                            ui.selectable_value(ui_view, ViewDirection::Iso, "Iso");
                        });
                    if selected.is_some() && ui.button("📍 Set Origin").clicked() {
                        *ui_action = UiAction::SetOriginToCursorConfirmed;
                        ui.close();
                    }
                });
                ui.menu_button(editor_text(editor_language, "Окно", "Window"), |ui| {
                    ui.heading(editor_text(editor_language, "Панели редактора", "Editors"));
                    ui.separator();
                    for kind in [
                        EditorKind::Viewport,
                        EditorKind::Outliner,
                        EditorKind::Properties,
                    ] {
                        let mut open = has_editor(workspace, kind);
                        if ui.checkbox(&mut open, kind.title()).changed() {
                            if open {
                                add_editor(workspace, next_editor_tab_id, kind);
                            } else {
                                remove_editor(workspace, kind);
                            }
                        }
                    }
                    ui.separator();
                    if ui.button(editor_text(editor_language, "Показать все панели", "Show All Editors")).clicked() {
                        for kind in [
                            EditorKind::Viewport,
                            EditorKind::Outliner,
                            EditorKind::Properties,
                        ] {
                            add_editor(workspace, next_editor_tab_id, kind);
                        }
                        ui.close();
                    }
                    if ui.button(editor_text(editor_language, "Скрыть все панели", "Hide All Editors")).clicked() {
                        for kind in [
                            EditorKind::Viewport,
                            EditorKind::Outliner,
                            EditorKind::Properties,
                        ] {
                            remove_editor(workspace, kind);
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(editor_text(editor_language, "Сбросить расположение", "Reset Workspace")).clicked() {
                        *workspace = default_workspace();
                        *next_editor_tab_id = 4;
                        ui.close();
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(&mut snap.enabled, "🧲 Snap");
                    egui::ComboBox::from_id_salt("snap_target")
                        .selected_text(format!("{:?}", snap.target))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut snap.target,
                                SnapTarget::Increment,
                                "Increment",
                            );
                            ui.selectable_value(&mut snap.target, SnapTarget::Grid, "Grid");
                            ui.selectable_value(&mut snap.target, SnapTarget::Origin, "Origin");
                            ui.selectable_value(&mut snap.target, SnapTarget::Vertex, "Vertex");
                            ui.selectable_value(&mut snap.target, SnapTarget::Edge, "Edge");
                            ui.selectable_value(&mut snap.target, SnapTarget::Cursor, "3D Cursor");
                        });
                });
            });
        });
    }
}

fn editor_text<'a>(language: &str, russian: &'a str, english: &'a str) -> &'a str {
    if language == "en" { english } else { russian }
}
