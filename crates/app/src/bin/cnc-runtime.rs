use anyhow::Result;
use app::project::ProjectLayout;
use engine_render::state::State;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum RuntimeMode {
    FreeRoom,
    Scenarios,
}

struct RuntimeApp {
    state: Option<State>,
    window: Option<Arc<Window>>,
    language: String,
    mode: RuntimeMode,
}

fn argument_value<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == key)
        .map(|pair| pair[1].as_str())
}

impl RuntimeApp {
    fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let language = if argument_value(&args, "--language") == Some("en") {
            "en"
        } else {
            "ru"
        };
        let mode = if argument_value(&args, "--mode") == Some("scenario") {
            RuntimeMode::Scenarios
        } else {
            RuntimeMode::FreeRoom
        };

        Self {
            state: None,
            window: None,
            language: language.to_owned(),
            mode,
        }
    }

    fn render(&mut self) -> bool {
        let language = self.language.as_str();
        let mode = self.mode;
        let Some(state) = self.state.as_mut() else {
            return false;
        };

        state
            .render_with_ui(|ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(70.0);
                        ui.heading("CNC SIMULATOR");
                        ui.add_space(18.0);
                        match (mode, language) {
                            (RuntimeMode::FreeRoom, "en") => {
                                ui.heading("Free Room");
                                ui.label(
                                    "Choose a workshop and continue working in your production space.",
                                );
                                ui.label(
                                    "Runtime scene loading and machine interaction are being prepared.",
                                );
                            }
                            (RuntimeMode::Scenarios, "en") => {
                                ui.heading("Scenarios");
                                ui.label("Training and production scenarios.");
                                ui.label(
                                    "The scenario catalog and execution flow are being prepared.",
                                );
                            }
                            (RuntimeMode::FreeRoom, _) => {
                                ui.heading("Свободная мастерская");
                                ui.label(
                                    "Выберите мастерскую и продолжите работу в производственном пространстве.",
                                );
                                ui.label(
                                    "Загрузка Runtime-сцен и взаимодействие со станками готовятся.",
                                );
                            }
                            (RuntimeMode::Scenarios, _) => {
                                ui.heading("Сценарии");
                                ui.label("Учебные и производственные сценарии.");
                                ui.label(
                                    "Каталог сценариев и система их выполнения готовятся.",
                                );
                            }
                        }
                    });
                });
                None
            })
            .is_ok()
    }
}

impl ApplicationHandler for RuntimeApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        if self.window.is_none() {
            if let Ok(workspace) = ProjectLayout::default_workspace() {
                if let Err(error) = workspace.create_directories() {
                    eprintln!("Failed to initialize the workspace: {error}");
                }
            }

            let title = match (self.mode, self.language.as_str()) {
                (RuntimeMode::FreeRoom, "en") => "CNC Simulator — Free Room",
                (RuntimeMode::Scenarios, "en") => "CNC Simulator — Scenarios",
                (RuntimeMode::FreeRoom, _) => "CNC Simulator — Свободная мастерская",
                (RuntimeMode::Scenarios, _) => "CNC Simulator — Сценарии",
            };
            let window = Arc::new(
                event_loop
                    .create_window(
                        Window::default_attributes()
                            .with_title(title)
                            .with_maximized(true),
                    )
                    .expect("create runtime window"),
            );
            self.state = Some(
                pollster::block_on(State::new(window.clone()))
                    .expect("initialize runtime renderer"),
            );
            self.window = Some(window.clone());
            window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let response = self
            .state
            .as_mut()
            .map(|state| state.handle_egui_event(&event));

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(state) = self.state.as_mut() {
                    state.resize(size);
                }
            }
            WindowEvent::RedrawRequested => {
                if !self.render() {
                    event_loop.exit();
                }
            }
            _ => {
                if response.is_some_and(|response| !response.consumed) {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
        }
    }
}

fn main() -> Result<()> {
    env_logger::init();
    EventLoop::new()?.run_app(&mut RuntimeApp::new())?;
    Ok(())
}
