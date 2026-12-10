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

/// Preferences owned exclusively by the launcher. Runtime receives the selected
/// locale as a command-line argument; the editor never reads this file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherSettings {
    pub language: String,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            language: "ru".to_owned(),
        }
    }
}

impl LauncherSettings {
    fn path() -> Option<PathBuf> {
        crate::project::ProjectLayout::default_workspace()
            .ok()
            .map(|layout| layout.config.join("launcher.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str::<Self>(&json).ok())
            .map(|mut settings| {
                if settings.language != "en" {
                    settings.language = "ru".to_owned();
                }
                settings
            })
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("Failed to create launcher settings directory: {error}");
                return;
            }
        }
        match serde_json::to_vec_pretty(self) {
            Ok(json) => {
                if let Err(error) = std::fs::write(path, json) {
                    eprintln!("Failed to save launcher settings: {error}");
                }
            }
            Err(error) => eprintln!("Failed to serialize launcher settings: {error}"),
        }
    }
}

/// Editor locale is stored separately from launcher preferences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
    pub language: String,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            language: "ru".to_owned(),
        }
    }
}

impl EditorSettings {
    fn path() -> Option<PathBuf> {
        crate::project::ProjectLayout::default_workspace()
            .ok()
            .map(|layout| layout.config.join("editor.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|json| serde_json::from_str::<Self>(&json).ok())
            .map(|mut settings| {
                if settings.language != "en" {
                    settings.language = "ru".to_owned();
                }
                settings
            })
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                eprintln!("Failed to create editor settings directory: {error}");
                return;
            }
        }
        match serde_json::to_vec_pretty(self) {
            Ok(json) => {
                if let Err(error) = std::fs::write(path, json) {
                    eprintln!("Failed to save editor settings: {error}");
                }
            }
            Err(error) => eprintln!("Failed to serialize editor settings: {error}"),
        }
    }
}
