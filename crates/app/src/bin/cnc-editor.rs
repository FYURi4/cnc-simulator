#[path = "../app.rs"]
mod app;
#[path = "../editor.rs"]
mod editor;
#[path = "../geometry.rs"]
mod geometry;
#[path = "../io.rs"]
mod io;
#[allow(dead_code)]
#[path = "../project.rs"]
mod project;
#[path = "../types.rs"]
mod types;
#[path = "../ui.rs"]
mod ui;

use anyhow::Result;
use app::App;
use winit::event_loop::EventLoop;

fn main() -> Result<()> {
    env_logger::init();
    let event_loop = EventLoop::new()?;
    let mut app = App::new_editor();
    event_loop.run_app(&mut app)?;
    Ok(())
}
