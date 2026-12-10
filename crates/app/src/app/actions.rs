use crate::app::App;
use crate::editor::*;
use crate::io::*;
use crate::project::ProjectLayout;
use crate::types::*;
use engine_core::{Parent, Transform};
use engine_render::mesh::MeshKind;
use glam::Vec3;
use std::process::Command;

fn set_object_pivot(
    scene: &mut engine_core::Scene,
    entity: bevy_ecs::prelude::Entity,
    pivot: Vec3,
) {
    if let Some(mut transform) = scene.world.get_mut::<Transform>(entity) {
        let delta = pivot - transform.pivot_offset;
        let rotation = transform.rotation;
        let scale = transform.scale;
        transform.translation += rotation * (scale * delta);
        transform.pivot_offset = pivot;
    }
}

fn selected_container(
    scene: &engine_core::Scene,
    selected: Option<bevy_ecs::prelude::Entity>,
    grid: Option<bevy_ecs::prelude::Entity>,
) -> Option<bevy_ecs::prelude::Entity> {
    if let Some(selected) = selected {
        if scene.world.get::<Folder>(selected).is_some() {
            return Some(selected);
        }
        if let Some(parent) = scene.world.get::<Parent>(selected).map(|p| p.0) {
            if scene.world.get::<Folder>(parent).is_some() {
                return Some(parent);
            }
        }
    }
    grid
}

impl App {
    pub(super) fn project_signature(&mut self) -> String {
        let snapshot = capture_snapshot(&mut self.scene);
        serde_json::to_string(&(snapshot, &self.grid_settings)).unwrap_or_default()
    }

    pub(super) fn project_is_dirty(&mut self) -> bool {
        if self.current_project_path.is_none() {
            return true;
        }
        let current = self.project_signature();
        self.saved_signature
            .as_ref()
            .map_or(true, |saved| *saved != current)
    }

    pub(super) fn request_operation(&mut self, operation: crate::app::PendingOperation) {
        if self.project_is_dirty() {
            self.pending_operation = Some(operation);
        } else {
            self.finish_operation(operation);
        }
    }

    fn save_current_project(&mut self) -> bool {
        if let Some(path) = self.current_project_path.clone() {
            match save_project(&mut self.scene, &path, &self.grid_settings) {
                Ok(()) => {
                    self.saved_signature = Some(self.project_signature());
                    true
                }
                Err(error) => {
                    eprintln!("Failed to save project: {error}");
                    false
                }
            }
        } else {
            self.save_project_as()
        }
    }

    fn save_project_as(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("CNC Simulator Project", &["cncproj"])
            .set_file_name("Untitled.cncproj");
        let current_map_directory = self
            .current_project_path
            .as_ref()
            .and_then(|path| std::path::Path::new(path).parent())
            .filter(|directory| directory.exists());
        if let Some(directory) = current_map_directory {
            dialog = dialog.set_directory(directory);
        } else if let Ok(workspace) = ProjectLayout::default_workspace() {
            if workspace.maps.exists() {
                dialog = dialog.set_directory(workspace.maps);
            }
        }
        let Some(path) = dialog.save_file() else {
            return false;
        };
        let path = if path.extension().and_then(|e| e.to_str()) == Some("cncproj") {
            path
        } else {
            path.with_extension("cncproj")
        };
        let layout = match ProjectLayout::for_new_map(&path) {
            Ok(layout) => layout,
            Err(error) => {
                eprintln!("Invalid map location: {error}");
                return false;
            }
        };
        if let Err(error) = layout.create_directories() {
            eprintln!("Failed to create workspace structure: {error}");
            return false;
        }
        let map_path = layout.map_file.to_string_lossy().to_string();
        match save_project(&mut self.scene, &map_path, &self.grid_settings) {
            Ok(()) => {
                self.current_project_path = Some(map_path);
                self.saved_signature = Some(self.project_signature());
                true
            }
            Err(error) => {
                eprintln!("Failed to save map: {error}");
                false
            }
        }
    }

    fn open_project_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CNC Simulator Project", &["cncproj"])
            .pick_file()
        else {
            return;
        };
        let path_string = path.to_string_lossy().to_string();
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match load_project(
            &mut self.scene,
            &mut self.render_map,
            state,
            &path_string,
            &mut self.grid_settings,
        ) {
            Ok((grid, cursor)) => {
                self.current_project_path = Some(path_string);
                self.grid_entity = Some(grid);
                self.cursor_entity = Some(cursor);
                self.selected = None;
                self.drag = None;
                self.editing_entity = None;
                self.edit_mode = EditMode::Object;
                self.selected_elements.clear();
                // Retire the previous edit-mode GPU handles before dropping their indices.
                update_edit_handles(
                    state,
                    &mut self.scene,
                    self.edit_mode,
                    self.select_mode,
                    self.selected,
                    &mut self.edit_handles,
                );
                self.transform_operation = None;
                self.history = History::new();
                self.history.record(capture_snapshot(&mut self.scene));
                self.saved_signature = Some(self.project_signature());
            }
            Err(error) => eprintln!("Failed to open project: {error}"),
        }
    }

    fn load_gcode_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("G-code", &["nc", "gcode", "tap", "ngc", "txt"])
            .pick_file()
        else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(source) => {
                let program = engine_core::gcode::GCodeProgram::parse(&source);
                println!(
                    "G-code loaded: {} segments, {} errors",
                    program.segments.len(),
                    program.errors.len()
                );
                for error in program.errors.iter().take(5) {
                    println!("  {}", error);
                }
                self.gcode = program;
            }
            Err(error) => eprintln!("Failed to read {}: {}", path.display(), error),
        }
    }

    fn reset_to_new_project(&mut self) {
        // Closing a project must leave Edit Mode before the old scene is removed.
        // Edit handles are standalone GPU objects (not part of render_map), so
        // clearing their indices alone leaves their last transforms visible.
        self.edit_mode = EditMode::Object;
        self.selected = None;
        self.selected_elements.clear();
        self.edit_mode_history_start = None;
        self.transform_operation = None;
        self.drag = None;
        self.editing_entity = None;

        if let Some(state) = self.state.as_mut() {
            update_edit_handles(
                state,
                &mut self.scene,
                self.edit_mode,
                self.select_mode,
                self.selected,
                &mut self.edit_handles,
            );

            // The transform gizmo is stored outside the scene and must be
            // hidden explicitly when a project is closed.
            update_gizmo_positions(
                state,
                self.gizmo.as_ref(),
                None,
                &[],
                EditMode::Object,
                self.transform_mode,
                &self.scene,
                self.viewport_size,
                self.transform_space,
            );

            for (_, index) in &self.render_map {
                state.set_object_transform(*index, glam::Mat4::from_scale(glam::Vec3::ZERO));
            }
            self.render_map.clear();
            despawn_all(&mut self.scene);
            let (grid, cursor) = build_default_scene(state, &mut self.scene, &mut self.render_map);
            self.grid_entity = Some(grid);
            self.cursor_entity = Some(cursor);
        } else {
            self.edit_handles.clear();
        }
        self.current_project_path = None;
        self.history = History::new();
        self.history.record(capture_snapshot(&mut self.scene));
        self.saved_signature = Some(self.project_signature());

        // UI actions are applied after the current frame was rendered.
        // Queue another frame so the hidden handles and the new scene reach the GPU.
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn finish_operation(&mut self, operation: crate::app::PendingOperation) {
        match operation {
            crate::app::PendingOperation::NewProject
            | crate::app::PendingOperation::CloseProject => self.reset_to_new_project(),
            crate::app::PendingOperation::OpenProject => self.open_project_dialog(),
            crate::app::PendingOperation::ReturnToMenu => {
                if let Ok(executable) = std::env::current_exe() {
                    if let Some(directory) = executable.parent() {
                        let mut launcher = directory.join("CNCLauncher");
                        if cfg!(target_os = "windows") {
                            launcher.set_extension("exe");
                        }
                        if let Err(error) = Command::new(launcher).spawn() {
                            eprintln!("Failed to return to launcher: {error}");
                        }
                    }
                }
                self.should_exit = true;
            }
            crate::app::PendingOperation::Exit => self.should_exit = true,
        }
    }

    pub(super) fn apply_ui_action(&mut self, action: UiAction) {
        match action {
            UiAction::ReturnToMenu => {
                self.request_operation(crate::app::PendingOperation::ReturnToMenu);
                return;
            }
            UiAction::Save => {
                self.save_current_project();
                return;
            }
            UiAction::SaveAs => {
                self.save_project_as();
                return;
            }
            UiAction::Load | UiAction::OpenProject => {
                self.request_operation(crate::app::PendingOperation::OpenProject);
                return;
            }
            UiAction::LoadGcode => {
                self.load_gcode_dialog();
                return;
            }
            UiAction::NewProject => {
                self.request_operation(crate::app::PendingOperation::NewProject);
                return;
            }
            UiAction::CloseProject => {
                self.request_operation(crate::app::PendingOperation::CloseProject);
                return;
            }
            UiAction::Exit => {
                self.request_operation(crate::app::PendingOperation::Exit);
                return;
            }
            UiAction::ConfirmSavePending => {
                if self.save_current_project() {
                    if let Some(operation) = self.pending_operation.take() {
                        self.finish_operation(operation);
                    }
                }
                return;
            }
            UiAction::ConfirmDiscardPending => {
                if let Some(operation) = self.pending_operation.take() {
                    self.finish_operation(operation);
                }
                return;
            }
            UiAction::CancelPending => {
                self.pending_operation = None;
                return;
            }
            _ => {}
        }
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match action {
            UiAction::None => {}
            UiAction::NewProject
            | UiAction::OpenProject
            | UiAction::CloseProject
            | UiAction::Exit
            | UiAction::ReturnToMenu
            | UiAction::ConfirmSavePending
            | UiAction::ConfirmDiscardPending
            | UiAction::CancelPending => {}
            UiAction::Save => {
                let path = self
                    .current_project_path
                    .as_deref()
                    .unwrap_or(&self.save_as_path)
                    .to_owned();
                match save_project(&mut self.scene, &path, &self.grid_settings) {
                    Ok(()) => self.current_project_path = Some(path),
                    Err(error) => eprintln!("Failed to save project: {error}"),
                }
            }
            UiAction::SaveAs => {
                if !self.save_as_path.trim().is_empty() {
                    match save_project(&mut self.scene, &self.save_as_path, &self.grid_settings) {
                        Ok(()) => self.current_project_path = Some(self.save_as_path.clone()),
                        Err(error) => eprintln!("Failed to save project: {error}"),
                    }
                }
            }
            UiAction::Undo => self.do_undo(),
            UiAction::Redo => self.do_redo(),
            UiAction::SetMode(m) => self.transform_mode = m,
            UiAction::CreateFolder => {
                let folder = self.scene.spawn(Transform::default());
                self.scene.set_name(folder, "Collection");
                self.scene.world.entity_mut(folder).insert(Folder);
                let selected = self.selected;
                let selected_parent = selected.and_then(|entity| {
                    self.scene
                        .world
                        .get::<Parent>(entity)
                        .map(|parent| parent.0)
                });
                let folder_parent = selected
                    .filter(|entity| self.scene.world.get::<Folder>(*entity).is_some())
                    .or(selected_parent)
                    .or(self.grid_entity);
                if let Some(parent) = folder_parent {
                    self.scene.set_parent(folder, parent);
                }
                if let Some(child) = selected {
                    let protected =
                        Some(child) == self.grid_entity || Some(child) == self.cursor_entity;
                    let is_object_or_folder = self.scene.world.get::<Transform>(child).is_some()
                        && (self.scene.world.get::<MeshKindComp>(child).is_some()
                            || self.scene.world.get::<Folder>(child).is_some());
                    if !protected && is_object_or_folder && Some(child) != folder_parent {
                        self.scene.reparent_preserve_world(child, folder);
                    }
                }
                self.selected = Some(folder);
                self.selected_elements.clear();
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::ConfirmDelete => {
                if let Some(e) = self.selected {
                    if self.scene.world.get::<Locked>(e).is_none() {
                        self.selected = None;
                        self.selected_elements.clear();
                        if self.edit_mode == EditMode::Edit {
                            self.edit_mode = EditMode::Object;
                            self.edit_mode_history_start = None;
                            update_edit_handles(
                                state,
                                &mut self.scene,
                                self.edit_mode,
                                self.select_mode,
                                self.selected,
                                &mut self.edit_handles,
                            );
                        } else {
                            self.edit_handles.clear();
                        }
                        delete_entity(&mut self.scene, &mut self.render_map, state, e);
                        self.history.record(capture_snapshot(&mut self.scene));
                    }
                }
            }
            UiAction::SelectionToCursor => {
                if let (Some(selected), Some(cursor)) = (self.selected, self.cursor_entity) {
                    if let Some(cursor_matrix) = self.scene.global_matrix(cursor) {
                        let cursor_world = cursor_matrix.w_axis.truncate();
                        let local_position = self
                            .scene
                            .world
                            .get::<Parent>(selected)
                            .and_then(|parent| self.scene.global_matrix(parent.0))
                            .map(|parent_matrix| {
                                parent_matrix.inverse().transform_point3(cursor_world)
                            })
                            .unwrap_or(cursor_world);
                        if let Some(mut transform) = self.scene.world.get_mut::<Transform>(selected)
                        {
                            transform.translation = local_position;
                        }
                        self.history.record(capture_snapshot(&mut self.scene));
                    }
                }
            }
            UiAction::CopySelected => {
                if let Some(sel) = self.selected {
                    let snap = capture_selected(&mut self.scene, sel);
                    self.clipboard = Some(snap);
                }
            }
            UiAction::PasteSelected => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                if let Some(snap) = &self.clipboard {
                    let state = self.state.as_mut().unwrap();
                    let offset = Vec3::new(2.0, 2.0, 0.0);
                    for root in &snap.roots {
                        paste_node(
                            &mut self.scene,
                            &mut self.render_map,
                            state,
                            root,
                            parent,
                            offset,
                        );
                    }
                    self.selected = None;
                    self.selected_elements.clear();
                    update_edit_handles(
                        state,
                        &mut self.scene,
                        self.edit_mode,
                        self.select_mode,
                        self.selected,
                        &mut self.edit_handles,
                    );
                }
            }
            UiAction::SetOriginToCursorConfirmed => {
                if let (Some(sel), Some(cursor_e)) = (self.selected, self.cursor_entity) {
                    if let (Some(cursor_matrix), Some(object_matrix)) = (
                        self.scene.global_matrix(cursor_e),
                        self.scene.global_matrix(sel),
                    ) {
                        let cursor_world = cursor_matrix.w_axis.truncate();
                        let pivot_local = object_matrix.inverse().transform_point3(cursor_world);
                        set_object_pivot(&mut self.scene, sel, pivot_local);
                        self.history.record(capture_snapshot(&mut self.scene));
                    }
                }
            }
            UiAction::LoadGcode => {
                const GCODE_PATH: &str = "C:/project/cnc-simulator/test.nc";
                match std::fs::read_to_string(GCODE_PATH) {
                    Ok(source) => {
                        let prog = engine_core::gcode::GCodeProgram::parse(&source);
                        println!(
                            "G-code loaded: {} segments, {} errors",
                            prog.segments.len(),
                            prog.errors.len()
                        );
                        for e in prog.errors.iter().take(5) {
                            println!("  {}", e);
                        }
                        if let (Some(first), Some(last)) =
                            (prog.segments.first(), prog.segments.last())
                        {
                            println!("  from {:?} to {:?}", first.from, last.to);
                        }
                        self.gcode = prog;
                    }
                    Err(e) => eprintln!("Failed to read {}: {}", GCODE_PATH, e),
                }
            }
            UiAction::Load => {
                let path = self.save_as_path.clone();
                if std::path::PathBuf::from(&path).exists() {
                    match load_project(
                        &mut self.scene,
                        &mut self.render_map,
                        state,
                        &path,
                        &mut self.grid_settings,
                    ) {
                        Ok((grid, cursor)) => {
                            self.current_project_path = Some(path.clone());
                            self.grid_entity = Some(grid);
                            self.cursor_entity = Some(cursor);
                            self.selected = None;
                            self.drag = None;
                            self.editing_entity = None;
                            self.edit_mode = EditMode::Object;
                            self.selected_elements.clear();
                            update_edit_handles(
                                state,
                                &mut self.scene,
                                self.edit_mode,
                                self.select_mode,
                                self.selected,
                                &mut self.edit_handles,
                            );
                            let snap = capture_snapshot(&mut self.scene);
                            self.history = History::new();
                            self.history.record(snap);
                        }
                        Err(error) => eprintln!("Failed to open project: {error}"),
                    }
                } else {
                    eprintln!("Project file not found: {path}");
                }
            }
            UiAction::AddCube => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                let e = add_mesh_node(
                    &mut self.scene,
                    &mut self.render_map,
                    state,
                    MeshKind::Cube,
                    parent,
                );
                self.selected = Some(e);
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::AddPlane => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                let e = add_mesh_node(
                    &mut self.scene,
                    &mut self.render_map,
                    state,
                    MeshKind::Plane,
                    parent,
                );
                self.selected = Some(e);
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::AddCylinder => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                let e = add_mesh_node(
                    &mut self.scene,
                    &mut self.render_map,
                    state,
                    MeshKind::Cylinder,
                    parent,
                );
                self.selected = Some(e);
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::AddSphere => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                let e = add_mesh_node(
                    &mut self.scene,
                    &mut self.render_map,
                    state,
                    MeshKind::Sphere,
                    parent,
                );
                self.selected = Some(e);
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::AddPyramid => {
                let parent = selected_container(&self.scene, self.selected, self.grid_entity);
                let e = add_mesh_node(
                    &mut self.scene,
                    &mut self.render_map,
                    state,
                    MeshKind::Pyramid,
                    parent,
                );
                self.selected = Some(e);
                self.history.record(capture_snapshot(&mut self.scene));
            }
            UiAction::SetOriginToCursor => {
                if let (Some(sel), Some(cursor_e)) = (self.selected, self.cursor_entity) {
                    if let (Some(cursor_matrix), Some(object_matrix)) = (
                        self.scene.global_matrix(cursor_e),
                        self.scene.global_matrix(sel),
                    ) {
                        let cursor_world = cursor_matrix.w_axis.truncate();
                        let pivot_local = object_matrix.inverse().transform_point3(cursor_world);
                        set_object_pivot(&mut self.scene, sel, pivot_local);
                        self.history.record(capture_snapshot(&mut self.scene));
                    }
                }
            }
            UiAction::SetOriginToGeometry => {
                if let Some(sel) = self.selected {
                    let pivot = self
                        .scene
                        .world
                        .get::<CustomMesh>(sel)
                        .map(|mesh| {
                            if mesh.vertices.is_empty() {
                                Vec3::ZERO
                            } else {
                                mesh.vertices.iter().copied().sum::<Vec3>()
                                    / mesh.vertices.len() as f32
                            }
                        })
                        .unwrap_or(Vec3::ZERO);
                    set_object_pivot(&mut self.scene, sel, pivot);
                    self.history.record(capture_snapshot(&mut self.scene));
                }
            }
            UiAction::SetOriginToSelection => {
                if let Some(sel) = self.selected {
                    let pivot = self.selected_elements.last().and_then(|selection| {
                        let mesh = self.scene.world.get::<CustomMesh>(sel)?;
                        match selection {
                            Selection::Vertex(index) => mesh.vertices.get(*index).copied(),
                            Selection::Edge(a, b) => {
                                Some((*mesh.vertices.get(*a)? + *mesh.vertices.get(*b)?) * 0.5)
                            }
                            Selection::Face(indices) => {
                                let mut center = Vec3::ZERO;
                                let mut count = 0usize;
                                for index in indices {
                                    if let Some(vertex) = mesh.vertices.get(*index) {
                                        center += *vertex;
                                        count += 1;
                                    }
                                }
                                (count > 0).then_some(center / count as f32)
                            }
                        }
                    });
                    if let Some(pivot) = pivot {
                        set_object_pivot(&mut self.scene, sel, pivot);
                        self.history.record(capture_snapshot(&mut self.scene));
                    }
                }
            }
        }
    }
}
