use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationSettings {
    /// Opacity of the dark overlay over the main-menu background image.
    pub menu_background_dim: f32,
}

impl Default for ApplicationSettings {
    fn default() -> Self {
        Self {
            menu_background_dim: 0.46,
        }
    }
}

impl ApplicationSettings {
    fn path() -> Option<PathBuf> {
        crate::project::ProjectLayout::default_workspace()
            .ok()
            .map(|layout| layout.config.join("application.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str::<Self>(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("Failed to create application settings directory: {error}");
                return;
            }
        }
        match serde_json::to_vec_pretty(self) {
            Ok(json) => {
                if let Err(error) = std::fs::write(path, json) {
                    eprintln!("Failed to save application settings: {error}");
                }
            }
            Err(error) => eprintln!("Failed to serialize application settings: {error}"),
        }
    }
}
