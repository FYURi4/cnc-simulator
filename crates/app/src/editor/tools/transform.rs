use crate::app::App;
use crate::editor::update_object_mesh;
use crate::geometry::*;
use crate::io::capture_snapshot;
use crate::types::*;
use engine_core::{Parent, Transform};
use glam::{Quat, Vec2, Vec3};

impl App {
    fn parent_world_rotation(&self, entity: bevy_ecs::prelude::Entity) -> Quat {
        self.scene
            .world
            .get::<Parent>(entity)
            .and_then(|parent| self.scene.global_matrix(parent.0))
            .map(|matrix| matrix.to_scale_rotation_translation().1)
            .unwrap_or(Quat::IDENTITY)
    }

    pub(crate) fn transform_axis_world(
        &self,
        entity: bevy_ecs::prelude::Entity,
        axis_index: usize,
    ) -> Vec3 {
        let local_axis = match axis_index {
            0 => Vec3::X,
            1 => Vec3::Y,
            _ => Vec3::Z,
        };
        if self.transform_space == TransformSpace::Global {
            return local_axis;
        }
        self.scene
            .global_matrix(entity)
            .map(|matrix| matrix.to_scale_rotation_translation().1 * local_axis)
            .unwrap_or(local_axis)
            .normalize_or_zero()
    }

    pub(crate) fn world_rotation_delta_local(
        &self,
        entity: bevy_ecs::prelude::Entity,
        start_rotation: Quat,
        world_axis: Vec3,
        angle: f32,
    ) -> Quat {
        let parent_rotation = self.parent_world_rotation(entity);
        parent_rotation.inverse()
            * Quat::from_axis_angle(world_axis.normalize_or_zero(), angle)
            * parent_rotation
            * start_rotation
    }

    fn refresh_edit_transform_mesh(&mut self, entity: bevy_ecs::prelude::Entity) {
        if let (Some(state), Some(_)) = (
            self.state.as_mut(),
            self.scene.world.get::<CustomMesh>(entity),
        ) {
            update_object_mesh(
                state,
                &self.scene,
                &self.render_map,
                entity,
                &self.selected_elements,
            );
        }
    }

    pub(crate) fn apply_numeric_transform(&mut self) {
        let Some(op) = self.transform_operation.clone() else {
            return;
        };

        let Some(value) = op.numeric_value else {
            if let Some(vertices) = &op.edit_start_vertices {
                if let Some(mut mesh) = self.scene.world.get_mut::<CustomMesh>(op.entity) {
                    mesh.vertices.clone_from(vertices);
                }
                self.refresh_edit_transform_mesh(op.entity);
            } else if let Some(mut t) = self.scene.world.get_mut::<Transform>(op.entity) {
                t.translation = op.start_translation;
                t.rotation = op.start_rotation;
                t.scale = op.start_scale;
            }
            return;
        };

        if !value.is_finite() {
            return;
        }

        let absolute = self.numeric_input_mode == NumericInputMode::Absolute;

        match op.mode {
            TransformMode::Transform => return,
            TransformMode::Translate => {
                let axis = op.axis.unwrap_or(Vec3::X).normalize();
                let world_delta = if absolute {
                    axis * (value - op.pivot_world.dot(axis))
                } else {
                    axis * value
                };

                if let Some(vertices) = &op.edit_start_vertices {
                    if let Some(matrix) = self.scene.global_matrix(op.entity) {
                        let inverse = matrix.inverse();
                        if let Some(mut mesh) = self.scene.world.get_mut::<CustomMesh>(op.entity) {
                            mesh.vertices.clone_from(vertices);
                            for index in &op.selected_indices {
                                if let Some(vertex) = mesh.vertices.get_mut(*index) {
                                    let world = matrix.transform_point3(vertices[*index]);
                                    *vertex = inverse.transform_point3(world + world_delta);
                                }
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(op.entity);
                    return;
                }

                let local_delta = if let Some(parent) = self.scene.world.get::<Parent>(op.entity) {
                    if let Some(parent_matrix) = self.scene.global_matrix(parent.0) {
                        parent_matrix.inverse().transform_vector3(world_delta)
                    } else {
                        world_delta
                    }
                } else {
                    world_delta
                };

                if let Some(mut t) = self.scene.world.get_mut::<Transform>(op.entity) {
                    t.translation = op.start_translation + local_delta;
                }
            }

            TransformMode::Rotate => {
                let axis = op
                    .axis
                    .unwrap_or_else(|| {
                        self.state
                            .as_ref()
                            .map(|s| s.camera.forward())
                            .unwrap_or(Vec3::Z)
                    })
                    .normalize();

                let angle_rad = value.to_radians();
                if let Some(vertices) = &op.edit_start_vertices {
                    let delta_rotation = Quat::from_axis_angle(axis, angle_rad);
                    if let Some(matrix) = self.scene.global_matrix(op.entity) {
                        let inverse = matrix.inverse();
                        if let Some(mut mesh) = self.scene.world.get_mut::<CustomMesh>(op.entity) {
                            mesh.vertices.clone_from(vertices);
                            for index in &op.selected_indices {
                                if let Some(vertex) = mesh.vertices.get_mut(*index) {
                                    let world = matrix.transform_point3(vertices[*index]);
                                    let rotated =
                                        op.pivot_world + delta_rotation * (world - op.pivot_world);
                                    *vertex = inverse.transform_point3(rotated);
                                }
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(op.entity);
                    return;
                }

                let parent_rotation = self.parent_world_rotation(op.entity);
                let axis_in_parent = parent_rotation.inverse() * axis;
                let rotation = if absolute {
                    let start = op.start_rotation.normalize();
                    let start_vector = Vec3::new(start.x, start.y, start.z);
                    let projected = start_vector.dot(axis_in_parent);
                    let twist = Quat::from_xyzw(
                        axis_in_parent.x * projected,
                        axis_in_parent.y * projected,
                        axis_in_parent.z * projected,
                        start.w,
                    )
                    .normalize();
                    let current_angle = 2.0
                        * (Vec3::new(twist.x, twist.y, twist.z).dot(axis_in_parent)).atan2(twist.w);
                    self.world_rotation_delta_local(
                        op.entity,
                        op.start_rotation,
                        axis,
                        angle_rad - current_angle,
                    )
                } else {
                    self.world_rotation_delta_local(op.entity, op.start_rotation, axis, angle_rad)
                };

                if let Some(mut t) = self.scene.world.get_mut::<Transform>(op.entity) {
                    t.rotation = rotation;
                }
            }

            TransformMode::Scale => {
                if !absolute && value <= 0.0 {
                    return;
                }

                if let Some(vertices) = &op.edit_start_vertices {
                    let factor = value;
                    let axis = op.axis.unwrap_or(Vec3::ZERO).normalize_or_zero();
                    if factor.is_finite() && factor > 0.0 {
                        if let Some(matrix) = self.scene.global_matrix(op.entity) {
                            let inverse = matrix.inverse();
                            if let Some(mut mesh) =
                                self.scene.world.get_mut::<CustomMesh>(op.entity)
                            {
                                mesh.vertices.clone_from(vertices);
                                for index in &op.selected_indices {
                                    if let Some(vertex) = mesh.vertices.get_mut(*index) {
                                        let world = matrix.transform_point3(vertices[*index]);
                                        let offset = world - op.pivot_world;
                                        let scaled = if axis == Vec3::ZERO {
                                            offset * factor
                                        } else {
                                            offset + axis * (offset.dot(axis) * (factor - 1.0))
                                        };
                                        *vertex = inverse.transform_point3(op.pivot_world + scaled);
                                    }
                                }
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(op.entity);
                    return;
                }

                let scale = if absolute {
                    match op.axis_index {
                        Some(0) => Vec3::new(value, op.start_scale.y, op.start_scale.z),
                        Some(1) => Vec3::new(op.start_scale.x, value, op.start_scale.z),
                        Some(2) => Vec3::new(op.start_scale.x, op.start_scale.y, value),
                        _ => Vec3::splat(value),
                    }
                } else {
                    match op.axis_index {
                        Some(0) => {
                            Vec3::new(op.start_scale.x * value, op.start_scale.y, op.start_scale.z)
                        }
                        Some(1) => {
                            Vec3::new(op.start_scale.x, op.start_scale.y * value, op.start_scale.z)
                        }
                        Some(2) => {
                            Vec3::new(op.start_scale.x, op.start_scale.y, op.start_scale.z * value)
                        }
                        _ => op.start_scale * value,
                    }
                };

                if scale.is_finite() {
                    if let Some(mut t) = self.scene.world.get_mut::<Transform>(op.entity) {
                        t.scale = scale;
                    }
                }
            }
        }
    }

    pub(crate) fn begin_transform(&mut self, mode: TransformMode) {
        let is_edit_mode = self.edit_mode == EditMode::Edit;
        let Some(entity) = self.selected else {
            return;
        };

        let (start_translation, start_rotation, start_scale) =
            if let Some(active) = self.transform_operation.clone() {
                if active.mode == mode && active.entity == entity {
                    // Повторная клавиша сбрасывает текущий ввод.
                    if let Some(mut t) = self.scene.world.get_mut::<Transform>(entity) {
                        t.translation = active.start_translation;
                        t.rotation = active.start_rotation;
                        t.scale = active.start_scale;
                    }

                    (
                        active.start_translation,
                        active.start_rotation,
                        active.start_scale,
                    )
                } else {
                    // A transform is only committed explicitly with Enter.
                    // Switching tools discards the unconfirmed preview.
                    self.cancel_transform();

                    let Some(t) = self.scene.world.get::<Transform>(entity) else {
                        return;
                    };

                    (t.translation, t.rotation, t.scale)
                }
            } else {
                let Some(t) = self.scene.world.get::<Transform>(entity) else {
                    return;
                };

                (t.translation, t.rotation, t.scale)
            };

        let mut selected_indices: Vec<usize> = Vec::new();
        let edit_start_vertices = if is_edit_mode {
            let Some(mesh) = self.scene.world.get::<CustomMesh>(entity) else {
                return;
            };
            for selection in &self.selected_elements {
                match selection {
                    Selection::Vertex(i) => selected_indices.push(*i),
                    Selection::Edge(a, b) => {
                        selected_indices.push(*a);
                        selected_indices.push(*b);
                    }
                    Selection::Face(indices) => selected_indices.extend(indices.iter().copied()),
                }
            }
            selected_indices.sort_unstable();
            selected_indices.dedup();
            selected_indices.retain(|i| *i < mesh.vertices.len());
            if selected_indices.is_empty() {
                return;
            }
            Some(mesh.vertices.clone())
        } else {
            None
        };

        let Some(state) = self.state.as_ref() else {
            return;
        };
        let Some(global_matrix) = self.scene.global_matrix(entity) else {
            return;
        };
        let pivot_world = if let Some(vertices) = &edit_start_vertices {
            let mut center = Vec3::ZERO;
            for index in &selected_indices {
                center += global_matrix.transform_point3(vertices[*index]);
            }
            center / selected_indices.len() as f32
        } else {
            let pivot_offset = self
                .scene
                .world
                .get::<Transform>(entity)
                .map(|transform| transform.pivot_offset)
                .unwrap_or(Vec3::ZERO);
            global_matrix.transform_point3(pivot_offset)
        };
        let pivot_screen = world_to_screen(&state.camera, self.viewport_size, pivot_world);

        self.transform_operation = Some(TransformOperation {
            entity,
            mode,
            axis: None,
            axis_index: None,

            start_translation,
            start_rotation,
            start_scale,

            start_mouse_screen: self.input.cursor_pos,
            pivot_screen,
            pivot_world,

            edit_start_vertices,
            selected_indices,
            numeric_input: String::new(),
            numeric_value: None,
        });

        println!("Transform started: {:?}", mode);
    }

    pub(crate) fn confirm_transform_if_changed(&mut self, label: &str) -> bool {
        let Some(op) = self.transform_operation.take() else {
            return false;
        };
        let changed = if let Some(vertices) = &op.edit_start_vertices {
            self.scene
                .world
                .get::<CustomMesh>(op.entity)
                .is_some_and(|mesh| mesh.vertices != *vertices)
        } else if let Some(t) = self.scene.world.get::<Transform>(op.entity) {
            t.translation != op.start_translation
                || t.rotation != op.start_rotation
                || t.scale != op.start_scale
        } else {
            false
        };
        if changed {
            self.history.record(capture_snapshot(&mut self.scene));
            println!("Transform confirmed ({})", label);
        }
        true
    }

    pub(crate) fn cancel_transform(&mut self) -> bool {
        let Some(op) = self.transform_operation.take() else {
            return false;
        };
        if let Some(vertices) = &op.edit_start_vertices {
            if let Some(mut mesh) = self.scene.world.get_mut::<CustomMesh>(op.entity) {
                mesh.vertices.clone_from(vertices);
            }
            self.refresh_edit_transform_mesh(op.entity);
        } else if let Some(mut t) = self.scene.world.get_mut::<Transform>(op.entity) {
            t.translation = op.start_translation;
            t.rotation = op.start_rotation;
            t.scale = op.start_scale;
        }
        println!("Transform cancelled");
        true
    }
    pub(crate) fn update_transform_operation(&mut self, mouse_pos: Vec2) {
        let Some(operation) = self.transform_operation.clone() else {
            return;
        };
        let Some(state) = self.state.as_ref() else {
            return;
        };
        let precision = if self
            .input
            .keys
            .contains(&winit::keyboard::KeyCode::ShiftLeft)
            || self
                .input
                .keys
                .contains(&winit::keyboard::KeyCode::ShiftRight)
        {
            0.1
        } else {
            1.0
        };
        let delta = (mouse_pos - operation.start_mouse_screen) * precision;
        if !operation.numeric_input.is_empty() {
            return;
        }

        match operation.mode {
            TransformMode::Transform => return,
            TransformMode::Translate => {
                let units_per_pixel = 2.0 * state.camera.distance * (state.camera.fovy * 0.5).tan()
                    / self.viewport_size.y.max(1.0);
                let world_delta = if let Some(axis) = operation.axis {
                    let probe_length =
                        (state.camera.position.distance(operation.pivot_world) * 0.1).max(1e-5);
                    let axis_screen = world_to_screen(
                        &state.camera,
                        self.viewport_size,
                        operation.pivot_world + axis * probe_length,
                    ) - operation.pivot_screen;
                    let axis_screen_len_sq = axis_screen.length_squared();
                    if axis_screen_len_sq > 1e-6 {
                        axis * (delta.dot(axis_screen) / axis_screen_len_sq * probe_length)
                    } else {
                        Vec3::ZERO
                    }
                } else {
                    state.camera.right() * delta.x * units_per_pixel
                        - state.camera.up() * delta.y * units_per_pixel
                };
                if let Some(vertices) = &operation.edit_start_vertices {
                    if let Some(matrix) = self.scene.global_matrix(operation.entity) {
                        let inverse = matrix.inverse();
                        if let Some(mut mesh) =
                            self.scene.world.get_mut::<CustomMesh>(operation.entity)
                        {
                            mesh.vertices.clone_from(vertices);
                            for index in &operation.selected_indices {
                                let Some(vertex) = mesh.vertices.get_mut(*index) else {
                                    continue;
                                };
                                let world = matrix.transform_point3(vertices[*index]);
                                *vertex = inverse.transform_point3(world + world_delta);
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(operation.entity);
                    return;
                }
                let local_delta =
                    if let Some(parent) = self.scene.world.get::<Parent>(operation.entity) {
                        if let Some(parent_matrix) = self.scene.global_matrix(parent.0) {
                            parent_matrix.inverse().transform_vector3(world_delta)
                        } else {
                            world_delta
                        }
                    } else {
                        world_delta
                    };
                if let Some(mut transform) = self.scene.world.get_mut::<Transform>(operation.entity)
                {
                    transform.translation = operation.start_translation + local_delta;
                }
            }
            TransformMode::Rotate => {
                let mut angle = if operation.axis.is_some() {
                    delta.x * 0.01
                } else {
                    let start_vec = operation.start_mouse_screen - operation.pivot_screen;
                    let cur_vec = mouse_pos - operation.pivot_screen;
                    let mut a = cur_vec.y.atan2(cur_vec.x) - start_vec.y.atan2(start_vec.x);
                    if a > PI {
                        a -= 2.0 * PI;
                    }
                    if a < -PI {
                        a += 2.0 * PI;
                    }
                    a
                };
                if self.snap.enabled {
                    let step = 15.0_f32.to_radians();
                    angle = (angle / step).round() * step;
                }
                let axis = operation
                    .axis
                    .unwrap_or_else(|| state.camera.forward())
                    .normalize();
                if let Some(vertices) = &operation.edit_start_vertices {
                    if let Some(matrix) = self.scene.global_matrix(operation.entity) {
                        let inverse = matrix.inverse();
                        let rotation = Quat::from_axis_angle(axis, angle);
                        if let Some(mut mesh) =
                            self.scene.world.get_mut::<CustomMesh>(operation.entity)
                        {
                            mesh.vertices.clone_from(vertices);
                            for index in &operation.selected_indices {
                                let Some(vertex) = mesh.vertices.get_mut(*index) else {
                                    continue;
                                };
                                let world = matrix.transform_point3(vertices[*index]);
                                *vertex = inverse.transform_point3(
                                    operation.pivot_world
                                        + rotation * (world - operation.pivot_world),
                                );
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(operation.entity);
                    return;
                }
                let new_rot = self.world_rotation_delta_local(
                    operation.entity,
                    operation.start_rotation,
                    axis,
                    angle,
                );
                if let Some(mut transform) = self.scene.world.get_mut::<Transform>(operation.entity)
                {
                    transform.rotation = new_rot;
                }
            }
            TransformMode::Scale => {
                let scale_delta = if let Some(axis) = operation.axis {
                    let probe_length =
                        (state.camera.position.distance(operation.pivot_world) * 0.1).max(1e-5);
                    let axis_screen = world_to_screen(
                        &state.camera,
                        self.viewport_size,
                        operation.pivot_world + axis * probe_length,
                    ) - operation.pivot_screen;
                    let axis_screen_len_sq = axis_screen.length_squared();
                    if axis_screen_len_sq > 1e-6 {
                        delta.dot(axis_screen) / axis_screen_len_sq * probe_length
                    } else {
                        0.0
                    }
                } else {
                    delta.x * 0.01
                };
                let factor = (1.0 + scale_delta).max(0.01);
                if let Some(vertices) = &operation.edit_start_vertices {
                    let axis = operation.axis.unwrap_or(Vec3::ZERO).normalize_or_zero();
                    if let Some(matrix) = self.scene.global_matrix(operation.entity) {
                        let inverse = matrix.inverse();
                        if let Some(mut mesh) =
                            self.scene.world.get_mut::<CustomMesh>(operation.entity)
                        {
                            mesh.vertices.clone_from(vertices);
                            for index in &operation.selected_indices {
                                let Some(vertex) = mesh.vertices.get_mut(*index) else {
                                    continue;
                                };
                                let world = matrix.transform_point3(vertices[*index]);
                                let offset = world - operation.pivot_world;
                                let scaled = if axis == Vec3::ZERO {
                                    offset * factor
                                } else {
                                    offset + axis * (offset.dot(axis) * (factor - 1.0))
                                };
                                *vertex = inverse.transform_point3(operation.pivot_world + scaled);
                            }
                        }
                    }
                    self.refresh_edit_transform_mesh(operation.entity);
                    return;
                }
                let new_scale = match operation.axis_index {
                    Some(0) => Vec3::new(
                        operation.start_scale.x * factor,
                        operation.start_scale.y,
                        operation.start_scale.z,
                    ),
                    Some(1) => Vec3::new(
                        operation.start_scale.x,
                        operation.start_scale.y * factor,
                        operation.start_scale.z,
                    ),
                    Some(2) => Vec3::new(
                        operation.start_scale.x,
                        operation.start_scale.y,
                        operation.start_scale.z * factor,
                    ),
                    _ => operation.start_scale * factor,
                };
                if let Some(mut transform) = self.scene.world.get_mut::<Transform>(operation.entity)
                {
                    transform.scale = new_scale;
                }
            }
        }
    }
}
