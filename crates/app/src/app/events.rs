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
            self.window_focused = true;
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

        if let WindowEvent::Focused(focused) = &event {
            self.window_focused = *focused;
            if !*focused {
                // Never leave navigation or transform controls stuck after Alt+Tab.
                self.input.keys.clear();
                self.input.lmb_down = false;
                self.input.mmb_down = false;
                self.input.rmb_down = false;
                self.drag = None;
                self.drag_moved = false;
                self.drag_start = None;
                self.drag_end = None;
            }
            return;
        }

        // Ignore all input while another application owns OS window focus.
        if !self.window_focused {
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

        // Let egui-winit process the native event first. Its pointer position
        // is already expressed in the same logical-point coordinate space as
        // the DockArea rectangles, including DPI and egui zoom adjustments.
        let resp = self.state.as_mut().unwrap().handle_egui_event(&event);
        // Use the native cursor event for movement. egui's pointer state can
        // be captured by dock widgets and is not a reliable source for camera
        // navigation while a mouse button is held.
        let cursor_local_position = match &event {
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.window.as_ref().unwrap().scale_factor();
                let logical = position.to_logical::<f64>(scale);
                Some(Vec2::new(logical.x as f32, logical.y as f32) - self.viewport_origin)
            }
            _ => self
                .state
                .as_ref()
                .and_then(|state| state.egui_ctx.input(|input| input.pointer.latest_pos()))
                .map(|pos| Vec2::new(pos.x, pos.y) - self.viewport_origin),
        };
        let pointer_in_viewport = cursor_local_position.is_some_and(|local| {
            local.x >= 0.0
                && local.y >= 0.0
                && local.x < self.viewport_size.x
                && local.y < self.viewport_size.y
        });
        let pointer_capture = self.input.lmb_down || self.input.mmb_down || self.input.rmb_down;
        // Camera navigation is an application-level input mode. Do not let
        // egui_dock consume the initial navigation button/wheel event before
        // the corresponding state is set.
        let is_camera_navigation_event = matches!(
            &event,
            WindowEvent::MouseWheel { .. }
                | WindowEvent::MouseInput {
                    button: winit::event::MouseButton::Middle
                        | winit::event::MouseButton::Right,
                    ..
                }
        );

        // Keep the last cursor position fresh outside the viewport too, so a
        // later wheel event cannot reuse a stale in-viewport coordinate.
        if matches!(event, WindowEvent::CursorMoved { .. })
            && !pointer_in_viewport
            && !pointer_capture
        {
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
        if resp.consumed
            && !matches!(event, WindowEvent::RedrawRequested)
            && !is_tab
            && !is_save_shortcut
            && !is_editor_shortcut
            && !is_viewport_pointer_event
            && !pointer_capture
            && !is_camera_navigation_event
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
            WindowEvent::CursorMoved { .. } => {
                if let Some(local) = cursor_local_position {
                    self.handle_cursor_moved(local);
                }
            },
            WindowEvent::KeyboardInput { ref event, .. } => self.handle_keyboard_input(event),
            WindowEvent::MouseInput {
                state: btn_state,
                button,
                ..
            } => {
                if pointer_in_viewport
                    || pointer_capture
                    || matches!(button, winit::event::MouseButton::Middle | winit::event::MouseButton::Right)
                {
                    self.handle_mouse_input(btn_state, button);
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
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
