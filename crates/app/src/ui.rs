use bevy_ecs::prelude::*;
use engine_core::Scene;

#[derive(Clone, Copy, Debug)]
pub enum TreeDrop {
    Into { child: Entity, parent: Entity },
    Before { child: Entity, target: Entity },
    After { child: Entity, target: Entity },
}

fn drop_for_row(
    ui: &egui::Ui,
    response: &egui::Response,
    dragged: Entity,
    target: Entity,
    is_folder: bool,
    is_grid: bool,
) -> Option<TreeDrop> {
    if dragged == target || response.rect.height() <= 0.0 {
        return None;
    }
    if is_grid {
        return Some(TreeDrop::Into {
            child: dragged,
            parent: target,
        });
    }

    let pointer_y = ui
        .input(|input| input.pointer.hover_pos())
        .unwrap_or(response.rect.center())
        .y;
    let fraction = ((pointer_y - response.rect.top()) / response.rect.height()).clamp(0.0, 1.0);

    if is_folder && (0.25..=0.75).contains(&fraction) {
        Some(TreeDrop::Into {
            child: dragged,
            parent: target,
        })
    } else if fraction < 0.5 {
        Some(TreeDrop::Before {
            child: dragged,
            target,
        })
    } else {
        Some(TreeDrop::After {
            child: dragged,
            target,
        })
    }
}

pub fn show_node(
    ui: &mut egui::Ui,
    scene: &mut Scene,
    entity: Entity,
    grid: Entity,
    selected: Option<Entity>,
    editing: &mut Option<Entity>,
    editing_name: &mut String,
    new_selection: &mut Option<Entity>,
    new_drop: &mut Option<TreeDrop>,
    ui_action: &mut crate::types::UiAction,
) {
    if scene.get_name(entity) == Some("3D Cursor") {
        return;
    }

    let children: Vec<Entity> = scene
        .world
        .get::<engine_core::Children>(entity)
        .map(|c| c.0.clone())
        .unwrap_or_default();
    let raw_name = scene
        .get_name(entity)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{:?}", entity));
    let is_selected = selected == Some(entity);
    let is_folder = scene.world.get::<crate::types::Folder>(entity).is_some();
    let is_grid = entity == grid;
    let id = ui.make_persistent_id(entity);
    let mut collapsing =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let header_response = ui.horizontal(|ui| {
        collapsing.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);

        let row_response = if *editing == Some(entity) {
            let response = ui.add(egui::TextEdit::singleline(editing_name).desired_width(140.0));
            if !response.has_focus() {
                response.request_focus();
            }
            if response.lost_focus() || ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                let name = editing_name.trim();
                if !name.is_empty() {
                    scene.set_name(entity, name.to_owned());
                }
                *editing = None;
            } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                *editing = None;
            }
            response
        } else {
            let icon = if is_grid {
                "▦"
            } else if is_folder {
                "📁"
            } else {
                "◈"
            };
            let label = format!("{icon}  {raw_name}");
            let label = if is_selected {
                egui::RichText::new(label)
                    .strong()
                    .color(egui::Color32::YELLOW)
            } else {
                egui::RichText::new(label)
            };
            ui.add_sized(
                [ui.available_width(), 22.0],
                egui::Button::selectable(is_selected, label).sense(egui::Sense::click_and_drag()),
            )
        };
        row_response
    });

    let row_response = &header_response.inner;
    if row_response.double_clicked() {
        *editing_name = raw_name.clone();
        *editing = Some(entity);
    } else if row_response.clicked() && *editing != Some(entity) {
        *new_selection = Some(entity);
        collapsing.toggle(ui);
    }

    collapsing.show_body_indented(&header_response.response, ui, |ui| {
        for child in children {
            show_node(
                ui,
                scene,
                child,
                grid,
                selected,
                editing,
                editing_name,
                new_selection,
                new_drop,
                ui_action,
            );
        }
    });

    row_response.context_menu(|ui| {
        if ui.button("Rename").clicked() {
            *editing_name = raw_name.clone();
            *editing = Some(entity);
            ui.close();
        }
        if !is_grid && ui.button("Move to Scene Root").clicked() {
            *new_drop = Some(TreeDrop::Into {
                child: entity,
                parent: grid,
            });
            ui.close();
        }
        if !is_grid && ui.button("Delete").clicked() {
            *new_selection = Some(entity);
            *ui_action = crate::types::UiAction::ConfirmDelete;
            ui.close();
        }
    });

    row_response.dnd_set_drag_payload(entity);
    if let Some(dragged) = row_response.dnd_hover_payload::<Entity>() {
        let dragged = *dragged;
        if dragged != entity
            && scene.get_name(dragged) != Some("Grid")
            && scene.get_name(dragged) != Some("3D Cursor")
        {
            if let Some(drop) = drop_for_row(ui, row_response, dragged, entity, is_folder, is_grid)
            {
                match drop {
                    TreeDrop::Into { .. } => {
                        ui.painter().rect_filled(
                            row_response.rect,
                            2.0,
                            egui::Color32::from_rgba_unmultiplied(80, 145, 235, 38),
                        );
                    }
                    TreeDrop::Before { .. } => {
                        let y = row_response.rect.top();
                        ui.painter().line_segment(
                            [
                                egui::pos2(row_response.rect.left(), y),
                                egui::pos2(row_response.rect.right(), y),
                            ],
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(80, 145, 235)),
                        );
                    }
                    TreeDrop::After { .. } => {
                        let y = row_response.rect.bottom();
                        ui.painter().line_segment(
                            [
                                egui::pos2(row_response.rect.left(), y),
                                egui::pos2(row_response.rect.right(), y),
                            ],
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(80, 145, 235)),
                        );
                    }
                }
            }
        }
    }

    if let Some(dragged) = row_response.dnd_release_payload::<Entity>() {
        let dragged = *dragged;
        if dragged != entity
            && scene.get_name(dragged) != Some("Grid")
            && scene.get_name(dragged) != Some("3D Cursor")
        {
            *new_drop = drop_for_row(ui, row_response, dragged, entity, is_folder, is_grid);
        }
    }
}
