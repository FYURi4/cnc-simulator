#[path = "io/persistence.rs"]
mod persistence;
#[path = "io/scene.rs"]
mod scene;

pub use persistence::{load_project, save_project, spawn_saved_node};
pub use scene::{
    add_mesh_node, build_default_scene, capture_selected, capture_snapshot, despawn_all, paste_node,
};
