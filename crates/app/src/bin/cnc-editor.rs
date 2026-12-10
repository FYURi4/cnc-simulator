use anyhow::Result;
use app::app::App;
use winit::event_loop::EventLoop;

fn main() -> Result<()> {
    env_logger::init();
    let event_loop = EventLoop::new()?;
    let mut app = App::new_editor();
    event_loop.run_app(&mut app)?;
    Ok(())
}
