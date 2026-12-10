use crate::app::workspace::{default_workspace, EditorKind};
use crate::app::App;
use bevy_ecs::prelude::*;
use engine_core::{Parent, Scene};
use engine_render::mesh::Vertex;
use glam::{Vec2, Vec3};
#[path = "render/dialogs.rs"]
mod dialogs;
#[path = "render/dock.rs"]
mod dock;
#[path = "render/numeric_overlay.rs"]
mod numeric_overlay;
#[path = "render/outliner.rs"]
mod outliner;
#[path = "render/properties.rs"]
mod properties;
#[path = "render/scene.rs"]
mod scene;
#[path = "render/tools_panel.rs"]
mod tools_panel;
#[path = "render/top_bar.rs"]
mod top_bar;
use crate::editor::*;
use crate::io::capture_snapshot;
use crate::types::*;
use crate::ui::TreeDrop;
use dock::WorkspaceTabViewer;
use egui_dock::DockArea;

fn apply_tree_drop(scene: &mut Scene, drop: TreeDrop, grid: Option<Entity>) -> bool {
    match drop {
        TreeDrop::Into { child, parent } => {
            if Some(child) == grid
                || scene.get_name(child) == Some("3D Cursor")
                || (Some(parent) != grid && scene.world.get::<Folder>(parent).is_none())
            {
                return false;
            }
            scene.reparent_preserve_world(child, parent)
        }
        TreeDrop::Before { child, target } | TreeDrop::After { child, target } => {
            if Some(child) == grid || child == target || scene.get_name(child) == Some("3D Cursor")
            {
                return false;
            }
            let Some(parent) = scene.world.get::<Parent>(target).map(|p| p.0) else {
                return false;
            };
            let current_parent = scene.world.get::<Parent>(child).map(|p| p.0);
            if current_parent != Some(parent) && !scene.reparent_preserve_world(child, parent) {
                return false;
            }
            let Some(mut siblings) = scene.world.get_mut::<engine_core::Children>(parent) else {
                return false;
            };
            siblings.0.retain(|entity| *entity != child);
            let Some(target_index) = siblings.0.iter().position(|entity| *entity == target) else {
                return false;
            };
            let insert_index = match drop {
                TreeDrop::Before { .. } => target_index,
                TreeDrop::After { .. } => target_index + 1,
                TreeDrop::Into { .. } => unreachable!(),
            };
            siblings.0.insert(insert_index, child);
            true
        }
    }
}

impl App {
    pub(super) fn render_frame(&mut self) -> bool {
        if self.mode == crate::app::AppMode::MainMenu {
            return self.render_main_menu();
        }
        self.update_scene_render_state();

        let mut ui_action = UiAction::None;
        let mut scene = std::mem::replace(&mut self.scene, Scene::new());
        let selected = self.selected;
        let mut editing = self.editing_entity;
        let mut editing_name = self.editing_name.clone();
        let mut new_selection = None;
        let mut new_drop: Option<TreeDrop> = None;
        let mode = self.transform_mode;
        let edit_m = self.edit_mode;
        let sel_m = self.select_mode;
        let sel_tool = self.select_tool;
        let cursor_e = self.cursor_entity;
        let snap = &mut self.snap;
        let mut ui_sel_m = self.select_mode;
        let mut ui_sel_tool = self.select_tool;
        let mut ui_view = self.current_view;
        let drag_start = self.drag_start;
        let drag_end = self.drag_end;
        let selection_path = self.selection_path.clone();
        let selection_viewport_origin = self.viewport_origin;
        let selection_pixels_per_point = self
            .window
            .as_ref()
            .map(|window| window.scale_factor() as f32)
            .unwrap_or(1.0);
        let selected_elements = self.selected_elements.clone();
        let render_map_clone = self.render_map.clone();
        let grid_settings = &mut self.grid_settings;
        let show_save_as = &mut self.show_save_as;
        let show_open = &mut self.show_open;
        let mut workspace = std::mem::replace(&mut self.workspace, default_workspace());
        let mut next_editor_tab_id = self.next_editor_tab_id;
        let viewport_count = workspace
            .iter_all_tabs()
            .filter(|(_, tab)| tab.kind == EditorKind::Viewport)
            .count();
        let show_color_picker = &mut self.show_color_picker;
        let color_picker_hex = &mut self.color_picker_hex;
        let save_as_path = &mut self.save_as_path;
        let delete_confirm = &mut self.delete_confirm;
        let delete_confirm_pos = self.delete_confirm_pos;
        let mut numeric_input_mode = self.numeric_input_mode;
        let mut transform_space = self.transform_space;
        let numeric_overlay = self.transform_operation.as_ref().map(|op| {
            let axis = match op.axis {
                Some(a) if a == Vec3::X => "X",
                Some(a) if a == Vec3::Y => "Y",
                Some(a) if a == Vec3::Z => "Z",
                _ => "Free",
            };
            (
                format!("{:?}", op.mode),
                axis.to_string(),
                op.numeric_input.clone(),
            )
        });
        let mut editor_language = self.editor_settings.language.clone();
        let state = self.state.as_mut().unwrap();
        let mut pending_vertex_update: Option<(Entity, Vec<Vertex>)> = None;
        let mut grid_extent_ui = state.grid_extent;

        // FIX: флаг "было ли изменение через numeric input".
        // Ставится внутри closure, применяется после.
        let mut pending_history_record = false;
        let mut viewport_rect = None;
        let grid_unit = grid_settings.unit;

        let result = state.render_with_ui(|ctx| {
            let unit = grid_unit;
            let format_val = |v: f32| -> String {
                match unit {
                    GridUnit::Mm => format!("{} mm", (v * 1000.0) as i32),
                    GridUnit::M => format!("{:.3} m", v),
                }
            };
            let drag_speed = match unit {
                GridUnit::Mm => 0.02,
                GridUnit::M => 0.00002,
            };

            Self::draw_top_bar(
                ctx,
                &mut ui_action,
                &mut grid_extent_ui,
                &mut ui_view,
                snap,
                grid_settings,
                show_color_picker,
                color_picker_hex,
                selected,
                &mut numeric_input_mode,
                &mut transform_space,
                self.current_project_path.is_some(),
                &mut workspace,
                &mut next_editor_tab_id,
                &mut editor_language,
            );

            Self::draw_tools_panel(
                ctx,
                edit_m,
                mode,
                sel_m,
                sel_tool,
                &mut ui_action,
                &mut ui_sel_m,
                &mut ui_sel_tool,
            );

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let mut viewer = WorkspaceTabViewer {
                        scene: &mut scene,
                        selected,
                        editing: &mut editing,
                        editing_name: &mut editing_name,
                        new_selection: &mut new_selection,
                        new_drop: &mut new_drop,
                        ui_action: &mut ui_action,
                        edit_mode: edit_m,
                        selected_elements: &selected_elements,
                        drag_speed,
                        format_val: &format_val,
                        pending_history_record: &mut pending_history_record,
                        render_map_clone: &render_map_clone,
                        pending_vertex_update: &mut pending_vertex_update,
                        cursor_entity: cursor_e,
                        numeric_overlay: numeric_overlay.as_ref(),
                        viewport_rect: None,
                        viewport_count,
                    };
                    DockArea::new(&mut workspace)
                        .style(egui_dock::Style::from_egui(ui.style().as_ref()))
                        .show_inside(ui, &mut viewer);
                    viewport_rect = viewer.viewport_rect;
                });

            Self::draw_dialogs(
                ctx,
                drag_start,
                drag_end,
                &mut ui_action,
                delete_confirm,
                delete_confirm_pos,
                show_save_as,
                show_open,
                save_as_path,
                show_color_picker,
                color_picker_hex,
                &mut grid_settings.color,
                self.pending_operation.is_some(),
                sel_tool,
                &selection_path,
                selection_viewport_origin,
                selection_pixels_per_point,
            );
            viewport_rect
        });

        if editor_language != self.editor_settings.language {
            self.editor_settings.language = editor_language;
            self.editor_settings.save();
        }
        if numeric_input_mode != self.numeric_input_mode {
            self.numeric_input_mode = numeric_input_mode;
            self.numeric_input_mode.save();
        }
        self.transform_space = transform_space;
        self.workspace = workspace;
        self.next_editor_tab_id = next_editor_tab_id;
        if let Some(rect) = viewport_rect {
            let pixels_per_point = self
                .window
                .as_ref()
                .map(|window| window.scale_factor() as f32)
                .unwrap_or(1.0);
            self.viewport_origin = Vec2::new(rect.min.x, rect.min.y) * pixels_per_point;
            self.viewport_size = Vec2::new(rect.width(), rect.height()) * pixels_per_point;
        } else {
            self.viewport_origin = Vec2::ZERO;
            self.viewport_size = Vec2::ZERO;
        }

        let gs = &mut self.grid_settings;
        let grid_type_val = match gs.grid_type {
            GridType::Grid => 0.0,
            GridType::Dots => 1.0,
            GridType::DotsMajor => 2.0,
            GridType::DotsOnly => 3.0,
        };
        let needs_update = state.grid_color != gs.color[..3]
            || state.grid_type != grid_type_val
            || state.grid_visible != gs.visible
            || state.grid_step_x != gs.step_x / 1000.0
            || state.grid_step_y != gs.step_y / 1000.0;
        if needs_update {
            state.grid_color = [gs.color[0], gs.color[1], gs.color[2]];
            state.grid_type = grid_type_val;
            state.grid_visible = gs.visible;
            state.grid_step_x = gs.step_x / 1000.0;
            state.grid_step_y = gs.step_y / 1000.0;
            state.update_camera();
        }
        if state.grid_extent != grid_extent_ui {
            state.grid_extent = grid_extent_ui;
            state.update_camera();
        }

        if ui_view != self.current_view {
            self.current_view = ui_view;
            state.camera.set_view_direction(ui_view.dir());
            state.update_camera();
        }

        self.scene = scene;
        self.editing_entity = editing;
        self.editing_name = editing_name;

        if let Some(drop) = new_drop {
            if apply_tree_drop(&mut self.scene, drop, self.grid_entity) {
                self.history.record(capture_snapshot(&mut self.scene));
            }
        }

        // FIX: запись в историю после numeric input
        if pending_history_record {
            self.history.record(capture_snapshot(&mut self.scene));
        }

        if let Some((sel, verts)) = pending_vertex_update {
            if let Some((_, r_idx)) = self.render_map.iter().find(|(e, _)| *e == sel) {
                self.state
                    .as_mut()
                    .unwrap()
                    .update_object_vertices(*r_idx, &verts);
            }
        }

        if self.select_mode != ui_sel_m {
            self.select_mode = ui_sel_m;
            self.selected_elements.clear();
            update_edit_handles(
                self.state.as_mut().unwrap(),
                &mut self.scene,
                self.edit_mode,
                self.select_mode,
                self.selected,
                &mut self.edit_handles,
            );
        }
        self.select_tool = ui_sel_tool;

        if let Err(e) = result {
            eprintln!("render error: {e:?}");
            return false;
        }

        if let Some(new_sel) = new_selection {
            let old = self.selected;
            if old != Some(new_sel) {
                self.selected = Some(new_sel);
                set_selection(
                    self.state.as_mut().unwrap(),
                    &self.render_map,
                    old,
                    self.selected,
                );
                self.edit_mode = EditMode::Object;
                self.selected_elements.clear();
                update_edit_handles(
                    self.state.as_mut().unwrap(),
                    &mut self.scene,
                    self.edit_mode,
                    self.select_mode,
                    self.selected,
                    &mut self.edit_handles,
                );
            }
        }

        let dirty = self.project_is_dirty();
        let title = if let Some(path) = &self.current_project_path {
            let name = std::path::Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Untitled");
            format!(
                "CNC SIMULATOR — [{}]{}",
                name,
                if dirty { " *" } else { "" }
            )
        } else {
            "CNC SIMULATOR — [PROJECT NOT SAVED]".to_owned()
        };
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
        self.apply_ui_action(ui_action);

        if self.pending_undo {
            self.pending_undo = false;
            self.do_undo();
        }
        if self.pending_redo {
            self.pending_redo = false;
            self.do_redo();
        }

        true
    }
}
