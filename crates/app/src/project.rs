use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const PROJECT_FORMAT: &str = "cnc-simulator-project";
pub const PROJECT_VERSION: u32 = 1;
pub const ASSET_REGISTRY_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct ProjectLayout {
    pub root: PathBuf,
    pub maps: PathBuf,
    pub map_file: PathBuf,
    pub assets: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

impl ProjectLayout {
    /// Returns the default workspace created when the editor starts.
    pub fn default_workspace() -> Result<Self> {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .context("Could not determine the user's home directory")?;
        let root = PathBuf::from(home).join("Documents").join("CNC Simulator");
        let map_file = root.join("Maps").join("MainWorkshop.cncproj");
        Ok(Self::at_root(root, map_file))
    }

    /// Resolve the shared workspace from a map stored in its Maps directory.
    pub fn from_map_file(map_file: impl AsRef<Path>) -> Result<Self> {
        let map_file = map_file.as_ref().to_path_buf();
        let parent = map_file
            .parent()
            .context("Map file must be inside a directory")?;
        let root = if parent.file_name().and_then(|name| name.to_str()) == Some("Maps") {
            parent
                .parent()
                .context("Maps directory must be inside a workspace")?
                .to_path_buf()
        } else {
            parent.to_path_buf()
        };
        Ok(Self::at_root(root, map_file))
    }

    /// Save As accepts a map filename. If the selected location is already a
    /// Maps directory, keep it; otherwise create a workspace named after the map.
    pub fn for_new_map(selected_path: impl AsRef<Path>) -> Result<Self> {
        let selected_path = selected_path.as_ref();
        let map_name = selected_path
            .file_stem()
            .and_then(|name| name.to_str())
            .context("Map filename must contain a valid name")?;
        validate_name(map_name)?;

        let parent = selected_path
            .parent()
            .context("Map must be saved inside a workspace")?;
        if parent.file_name().and_then(|name| name.to_str()) == Some("Maps") {
            let root = parent
                .parent()
                .context("Maps directory must be inside a workspace")?
                .to_path_buf();
            Ok(Self::at_root(root, selected_path.to_path_buf()))
        } else {
            let root = selected_path.with_extension("");
            let map_file = root.join("Maps").join(format!("{map_name}.cncproj"));
            Ok(Self::at_root(root, map_file))
        }
    }

    fn at_root(root: PathBuf, map_file: PathBuf) -> Self {
        Self {
            maps: root.join("Maps"),
            assets: root.join("Assets"),
            config: root.join("Config"),
            cache: root.join("Cache"),
            root,
            map_file,
        }
    }

    pub fn create_directories(&self) -> Result<()> {
        for directory in [
            self.maps.clone(),
            self.assets.join("Models"),
            self.assets.join("Textures"),
            self.assets.join("Materials"),
            self.assets.join("Sounds"),
            self.assets.join("Animations"),
            self.assets.join("Prefabs"),
            self.assets.join("UI"),
            self.assets.join("UI").join("MainMenu"),
            self.root.join("Scripts").join("Entities"),
            self.config.clone(),
            self.cache.clone(),
        ] {
            fs::create_dir_all(&directory).with_context(|| {
                format!(
                    "Failed to create workspace directory {}",
                    directory.display()
                )
            })?;
        }

        let registry_path = self.assets.join("asset_registry.json");
        if !registry_path.exists() {
            fs::write(
                &registry_path,
                serde_json::to_vec_pretty(&AssetRegistry::default())?,
            )?;
        }

        let settings_path = self.config.join("project.json");
        if !settings_path.exists() {
            fs::write(
                &settings_path,
                serde_json::to_vec_pretty(&ProjectSettings::default())?,
            )?;
        }
        Ok(())
    }

    pub fn resolve_map_path(&self, relative_path: &str) -> Result<PathBuf> {
        let relative = Path::new(relative_path);
        if relative.is_absolute()
            || relative.components().any(|component| {
                matches!(
                    component,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            anyhow::bail!("Map path must be a safe workspace-relative path");
        }
        Ok(self.root.join(relative))
    }
}

pub fn validate_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed
            .chars()
            .any(|ch| matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        anyhow::bail!("Map names must be valid file and folder names");
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub version: u32,
    pub default_map: String,
    pub units: String,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            version: 1,
            default_map: "MainWorkshop.cncproj".to_owned(),
            units: "mm".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetRegistry {
    pub version: u32,
    pub assets: Vec<AssetRecord>,
}

impl Default for AssetRegistry {
    fn default() -> Self {
        Self {
            version: ASSET_REGISTRY_VERSION,
            assets: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: String,
    pub name: String,
    pub kind: AssetKind,
    pub path: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Model,
    Texture,
    Material,
    Script,
    Sound,
    Animation,
    Prefab,
    Ui,
}
