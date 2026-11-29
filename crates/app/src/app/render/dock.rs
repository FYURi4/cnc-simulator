use crate::app::workspace::{EditorKind, EditorTab};
use crate::app::App;
use crate::types::{EditMode, Selection, UiAction};
use crate::ui::TreeDrop;
use bevy_ecs::prelude::Entity;
use egui::{Id, Rect, Ui, WidgetText};
use egui_dock::TabViewer;
use engine_core::Scene;
use engine_render::mesh::Vertex;

pub(super) struct WorkspaceTabViewer<'a> {
    pub scene: &'a mut Scene,
    pub selected: Option<Entity>,
    pub editing: &'a mut Option<Entity>,
    pub editing_name: &'a mut String,
    pub new_selection: &'a mut Option<Entity>,
    pub new_drop: &'a mut Option<TreeDrop>,
    pub ui_action: &'a mut UiAction,
    pub edit_mode: EditMode,
    pub selected_elements: &'a [Selection],
    pub drag_speed: f32,
    pub format_val: &'a dyn Fn(f32) -> String,
    pub pending_history_record: &'a mut bool,
    pub render_map_clone: &'a [(Entity, usize)],
    pub pending_vertex_update: &'a mut Option<(Entity, Vec<Vertex>)>,
    pub cursor_entity: Option<Entity>,
    pub numeric_overlay: Option<&'a (String, String, String)>,
    pub viewport_rect: Option<Rect>,
    pub viewport_count: usize,
}

impl TabViewer for WorkspaceTabViewer<'_> {
    type Tab = EditorTab;

    fn id(&mut self, tab: &mut Self::Tab) -> Id {
        Id::new(tab.id)
    }

    fn title(&mut self, tab: &mut Self::Tab) -> WidgetText {
        tab.kind.title().into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Self::Tab) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("editor_type", tab.id))
                .selected_text(tab.kind.title())
                .show_ui(ui, |ui| {
                    ui.add_enabled_ui(
                        self.viewport_count == 0 || tab.kind == EditorKind::Viewport,
                        |ui| {
                            ui.selectable_value(&mut tab.kind, EditorKind::Viewport, "3D Viewport")
                        },
                    );
                    ui.selectable_value(&mut tab.kind, EditorKind::Outliner, "Outliner");
                    ui.selectable_value(&mut tab.kind, EditorKind::Properties, "Properties");
                });
        });
        ui.separator();

        match tab.kind {
            EditorKind::Viewport => {
                let rect = ui.available_rect_before_wrap();
                self.viewport_rect = Some(rect);
                App::draw_numeric_overlay(ui.ctx(), rect, self.numeric_overlay);
            }
            EditorKind::Outliner => {
                App::draw_outliner(
                    ui,
                    self.scene,
                    self.selected,
                    self.editing,
                    self.editing_name,
                    self.new_selection,
                    self.new_drop,
                    self.ui_action,
                );
            }
            EditorKind::Properties => {
                App::draw_properties_panel(
                    ui,
                    self.scene,
                    self.selected,
                    self.edit_mode,
                    self.selected_elements,
                    self.drag_speed,
                    self.format_val,
                    self.pending_history_record,
                    self.ui_action,
                    self.render_map_clone,
                    self.pending_vertex_update,
                    self.cursor_entity,
                );
            }
        }
    }

    fn clear_background(&self, tab: &Self::Tab) -> bool {
        tab.kind != EditorKind::Viewport
    }

    fn scroll_bars(&self, _tab: &Self::Tab) -> [bool; 2] {
        [false, false]
    }
}
