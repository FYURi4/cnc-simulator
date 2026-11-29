use crate::app::App;
use crate::types::UiAction;
use crate::ui::{show_node, TreeDrop};
use bevy_ecs::prelude::*;
use engine_core::{Parent, Scene};

impl App {
    pub(super) fn draw_outliner(
        ui: &mut egui::Ui,
        scene: &mut Scene,
        selected: Option<Entity>,
        editing: &mut Option<Entity>,
        editing_name: &mut String,
        new_selection: &mut Option<Entity>,
        new_drop: &mut Option<TreeDrop>,
        ui_action: &mut UiAction,
        show_outliner: &mut bool,
        show_properties: bool,
    ) {
        let default_height = if show_properties {
            ui.available_height() * 0.5
        } else {
            ui.available_height()
        };
        egui::TopBottomPanel::top("outliner")
            .resizable(show_properties)
            .default_height(default_height)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("Outliner");
                    if ui.small_button("＋ Collection").clicked() {
                        *ui_action = UiAction::CreateFolder;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Close Outliner").clicked() {
                            *show_outliner = false;
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let root = {
                        let mut query = scene.world
                            .query_filtered::<Entity, bevy_ecs::query::Without<Parent>>();
                        query.iter(&scene.world)
                            .find(|entity| scene.get_name(*entity) == Some("Grid"))
                    };
                    if let Some(root) = root {
                        show_node(ui, scene, root, root, selected, editing, editing_name,
                            new_selection, new_drop, ui_action);
                    }
                });
            });
    }
}
