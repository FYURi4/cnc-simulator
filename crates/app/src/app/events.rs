use crate::app::App;
use crate::project::ProjectLayout;
use engine_render::state::State;
use glam::Vec2;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::{MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[path = "events/keyboard.rs"]
mod keyboard;
#[path = "events/pointer.rs"]
mod pointer;

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // The editor is idle most of the time; wait for OS/input events instead
        // of continuously polling and rendering unchanged frames.
        event_loop.set_control_flow(ControlFlow::Wait);

        if self.window.is_none() {
            if let Err(error) = ProjectLayout::default_workspace()
                .and_then(|workspace| workspace.create_directories())
            {
                eprintln!("Failed to initialize the default workspace: {error}");
            }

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

            // The renderer and egui are initialized once, but no map scene,
            // grid, gizmos, or simulation systems are created until a mode is chosen.
            let state = pollster::block_on(State::new(window)).expect("init wgpu state");
            self.state = Some(state);
            if self.start_in_editor {
                self.enter_editor();
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if self.window.is_none() || self.state.is_none() {
            return;
        }

        // Every non-render event may change the scene or egui state. Queue one
        // frame for it; RedrawRequested itself must not schedule another frame.
        if !matches!(&event, WindowEvent::RedrawRequested) {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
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
        let is_mouse_input = matches!(&event, WindowEvent::MouseInput { .. });
        let is_mouse_wheel = matches!(&event, WindowEvent::MouseWheel { .. });
        let resp = self.state.as_mut().unwrap().handle_egui_event(&event);

        // The title menu only processes window and egui events. Editor input
        // routing is intentionally inactive until the user enters the editor.
        if self.mode == crate::app::AppMode::MainMenu {
            match event {
                WindowEvent::CloseRequested => self.should_exit = true,
                WindowEvent::Resized(size) => {
                    self.viewport_size = Vec2::new(size.width as f32, size.height as f32);
                    if let Some(state) = self.state.as_mut() {
                        state.resize(size);
                    }
                }
                WindowEvent::RedrawRequested if !self.render_frame() => event_loop.exit(),
                _ => {}
            }
            return;
        }
        if resp.consumed
            && !matches!(event, WindowEvent::RedrawRequested)
            && !is_tab
            && !is_save_shortcut
            && !is_editor_shortcut
            && !is_mouse_input
            && !is_mouse_wheel
            && !(self.input.lmb_down || self.input.mmb_down || self.input.rmb_down)
        {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                self.request_operation(crate::app::PendingOperation::Exit)
            }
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
                if self.viewport_size.x <= 0.0 || self.viewport_size.y <= 0.0 {
                    return;
                }

                // Проверяем, что курсор находится внутри области 3D Viewport.
                // Навигация (зум / панорамирование) доступна только когда viewport в фокусе.
                let state = self.state.as_ref().unwrap();
                let in_viewport = state.egui_ctx.input(|i| {
                    let Some(pos) = i.pointer.hover_pos() else {
                        return false;
                    };
                    let px = pos.x;
                    let py = pos.y;
                    px >= self.viewport_origin.x
                        && px < self.viewport_origin.x + self.viewport_size.x
                        && py >= self.viewport_origin.y
                        && py < self.viewport_origin.y + self.viewport_size.y
                });

                if !in_viewport {
                    return;
                }

                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 100.0,
                };

                let state = self.state.as_mut().unwrap();
                let shift_pressed = state.egui_ctx.input(|i| i.modifiers.shift);

                if shift_pressed {
                    // Shift + колёсико = панорамирование по вертикали
                    let pan_delta = glam::Vec2::new(0.0, -scroll * 10.0);
                    state.camera.pan(pan_delta, self.viewport_size.y);
                } else {
                    // Колёсико = зум
                    state.camera.zoom(scroll);
                }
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
    }
}
