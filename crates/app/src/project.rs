use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PROJECT_FORMAT: &str = "cnc-simulator-project";
pub const PROJECT_VERSION: u32 = 2;
pub const MAP_FORMAT: &str = "cnc-simulator-map";
pub const MAP_VERSION: u32 = 1;
pub const ASSET_REGISTRY_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct ProjectLayout {
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub maps: PathBuf,
    pub assets: PathBuf,
    pub config: PathBuf,
    pub cache: PathBuf,
}

impl ProjectLayout {
    pub fn from_manifest(manifest: impl AsRef<Path>) -> Result<Self> {
        let manifest = manifest.as_ref().to_path_buf();
        let root = manifest
            .parent()
            .context("Project manifest must be inside a project directory")?
            .to_path_buf();
        Ok(Self::at_root(root, manifest))
    }

    pub fn for_new_project(root: impl AsRef<Path>, project_name: &str) -> Result<Self> {
        validate_name(project_name)?;
        let root = root.as_ref().to_path_buf();
        let manifest = root.join(format!("{project_name}.cncproj"));
        Ok(Self::at_root(root, manifest))
    }

    fn at_root(root: PathBuf, manifest: PathBuf) -> Self {
        Self {
            maps: root.join("Maps"),
            assets: root.join("Assets"),
            config: root.join("Config"),
            cache: root.join("Cache"),
            root,
            manifest,
        }
    }

    pub fn create_directories(&self) -> Result<()> {
        for directory in [
            self.maps.join("MainWorkshop"),
            self.assets.join("Models"),
            self.assets.join("Textures"),
            self.assets.join("Materials"),
            self.assets.join("Scripts"),
            self.assets.join("Sounds"),
            self.assets.join("Animations"),
            self.assets.join("Prefabs"),
            self.assets.join("UI"),
            self.config.clone(),
            self.cache.clone(),
        ] {
            fs::create_dir_all(&directory)
                .with_context(|| format!("Failed to create project directory {}", directory.display()))?;
        }

        let registry_path = self.assets.join("asset_registry.json");
        if !registry_path.exists() {
            let registry = AssetRegistry::default();
            fs::write(&registry_path, serde_json::to_vec_pretty(&registry)?)?;
        }

        let settings_path = self.config.join("project.json");
        if !settings_path.exists() {
            let settings = ProjectSettings::default();
            fs::write(&settings_path, serde_json::to_vec_pretty(&settings)?)?;
        }
        Ok(())
    }

    pub fn map_file(&self, relative_path: &str) -> Result<PathBuf> {
        let relative = Path::new(relative_path);
        if relative.is_absolute()
            || relative.components().any(|component| {
                matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_))
            })
        {
            anyhow::bail!("Map path must be a safe project-relative path");
        }
        Ok(self.root.join(relative))
    }
}

pub fn validate_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.chars().any(|ch| matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        anyhow::bail!("Project and map names must be valid folder names");
    }
    Ok(())
}

pub fn new_stable_id(prefix: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("{prefix}_{timestamp:032x}")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectManifest {
    pub format: String,
    pub version: u32,
    pub project_id: String,
    pub name: String,
    pub active_map_id: String,
    pub maps: Vec<MapReference>,
    pub grid_settings: crate::types::GridSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapReference {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapFile {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub name: String,
    pub scene: crate::types::SavedScene,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub version: u32,
    pub default_map_id: String,
    pub units: String,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            version: 1,
            default_map_id: "main_workshop".to_owned(),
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
