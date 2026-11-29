use crate::app::App;
use crate::editor::create_gizmo_objects;
use crate::io::{build_default_scene, capture_snapshot};
use engine_render::state::State;
use glam::Vec2;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

mod keyboard;
mod pointer;

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            let window = Arc::new(
                event_loop
                    .create_window(
                        Window::default_attributes()
                            .with_title("CNC Simulator")
                            .with_resizable(true)
                            .with_min_inner_size(winit::dpi::LogicalSize::new(900.0, 600.0))
                            .with_maximized(true),
                    )
                    .expect("create window"),
            );
            self.window = Some(window.clone());
            let size = window.inner_size();
            self.viewport_size = Vec2::new(size.width as f32, size.height as f32);

            let mut state = pollster::block_on(State::new(window)).expect("init wgpu state");
            let (grid, cursor) =
                build_default_scene(&mut state, &mut self.scene, &mut self.render_map);
            self.grid_entity = Some(grid);
            self.cursor_entity = Some(cursor);
            self.gizmo = Some(create_gizmo_objects(&mut state));
            self.state = Some(state);

            let snap = capture_snapshot(&mut self.scene);
            self.history.record(snap);
            self.saved_signature = Some(self.project_signature());
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if self.window.is_none() || self.state.is_none() {
            return;
        }

        let is_tab = matches!(&event, WindowEvent::KeyboardInput { event, .. } if event.physical_key == PhysicalKey::Code(KeyCode::Tab));
        let is_save_shortcut = matches!(
            &event,
            WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(KeyCode::KeyS)
                    && (self.input.keys.contains(&KeyCode::ControlLeft)
                        || self.input.keys.contains(&KeyCode::ControlRight))
        );
        let is_editor_shortcut = matches!(
            &event,
            WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && (self.input.keys.contains(&KeyCode::ControlLeft)
                        || self.input.keys.contains(&KeyCode::ControlRight))
                    && matches!(
                        event.physical_key,
                        PhysicalKey::Code(KeyCode::KeyC)
                            | PhysicalKey::Code(KeyCode::KeyV)
                            | PhysicalKey::Code(KeyCode::KeyD)
                            | PhysicalKey::Code(KeyCode::KeyZ)
                            | PhysicalKey::Code(KeyCode::KeyY)
                    )
                    && !self.state.as_ref().is_some_and(|state| state.egui_ctx.wants_keyboard_input())
        );

        // egui stores dock rectangles in logical points, while winit reports
        // cursor positions in physical pixels. Normalize once at the event boundary.
        let pixels_per_point = self
            .window
            .as_ref()
            .map(|window| window.scale_factor() as f32)
            .unwrap_or(1.0)
            .max(1.0);
        let cursor_local_position = match &event {
            WindowEvent::CursorMoved { position, .. } => {
                let cursor_points = Vec2::new(
                    position.x as f32 / pixels_per_point,
                    position.y as f32 / pixels_per_point,
                );
                Some(cursor_points - self.viewport_origin)
            }
            _ => None,
        };
        let pointer_in_viewport = if let Some(local) = cursor_local_position {
            local.x >= 0.0
                && local.y >= 0.0
                && local.x < self.viewport_size.x
                && local.y < self.viewport_size.y
        } else {
            matches!(
                &event,
                WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }
            ) && self.input.cursor_pos.x >= 0.0
                && self.input.cursor_pos.y >= 0.0
                && self.input.cursor_pos.x < self.viewport_size.x
                && self.input.cursor_pos.y < self.viewport_size.y
        };
        // Keep the last pointer location current even when egui consumes movement
        // over another editor. Otherwise wheel events outside the viewport can use
        // a stale in-viewport position.
        if !pointer_in_viewport {
            if let Some(local) = cursor_local_position {
                self.input.cursor_pos = local;
            }
        }

        let is_viewport_pointer_event = pointer_in_viewport
            && matches!(
                &event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
            );

        let resp = self.state.as_mut().unwrap().handle_egui_event(&event);
        if resp.consumed
            && !matches!(event, WindowEvent::RedrawRequested)
            && !is_tab
            && !is_save_shortcut
            && !is_editor_shortcut
            && !is_viewport_pointer_event
            && !(self.input.lmb_down || self.input.mmb_down || self.input.rmb_down)
        {
            return;
        }

        match event {
            WindowEvent::CloseRequested => self.request_operation(crate::app::PendingOperation::Exit),
            WindowEvent::Resized(size) => {
                self.viewport_size = Vec2::new(size.width as f32, size.height as f32);
                let state = self.state.as_mut().unwrap();
                state.resize(size);
                state.update_camera();
            }
            WindowEvent::CursorMoved { position, .. } => self.handle_cursor_moved(position),
            WindowEvent::KeyboardInput { ref event, .. } => self.handle_keyboard_input(event),
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => self.handle_mouse_input(btn_state, button),
            WindowEvent::MouseWheel { delta, .. } => {
                if !pointer_in_viewport {
                    return;
                }
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 100.0,
                };
                let state = self.state.as_mut().unwrap();
                state.camera.zoom(scroll);
                state.update_camera();
            }

            WindowEvent::RedrawRequested if !self.render_frame() => event_loop.exit(),
            WindowEvent::RedrawRequested => {}
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.should_exit {
            event_loop.exit();
            return;
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
