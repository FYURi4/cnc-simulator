use super::{capture_snapshot, despawn_all};
use crate::project::{
    new_stable_id, AssetRegistry, MapFile, MapReference, ProjectLayout, ProjectManifest,
    MAP_FORMAT, MAP_VERSION, PROJECT_FORMAT, PROJECT_VERSION,
};
use crate::types::*;
use anyhow::{Context, Result};
use bevy_ecs::prelude::*;
use engine_core::Scene;
use engine_render::mesh::{Mesh, MeshKind};
use engine_render::state::{ObjectKind, State};
use std::fs;

pub fn save_project(scene: &mut Scene, path: &str, grid_settings: &GridSettings) -> Result<()> {
    let layout = ProjectLayout::from_manifest(path)?;
    layout.create_directories()?;

    let existing_manifest = fs::read_to_string(&layout.manifest)
        .ok()
        .and_then(|json| serde_json::from_str::<ProjectManifest>(&json).ok());

    let project_name = layout
        .manifest
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("CNC Project")
        .to_owned();
    let project_id = existing_manifest
        .as_ref()
        .map(|manifest| manifest.project_id.clone())
        .unwrap_or_else(|| new_stable_id("project"));

    let map_reference = existing_manifest
        .as_ref()
        .and_then(|manifest| {
            manifest
                .maps
                .iter()
                .find(|map| map.id == manifest.active_map_id)
                .cloned()
        })
        .unwrap_or_else(|| MapReference {
            id: "main_workshop".to_owned(),
            name: "MainWorkshop".to_owned(),
            path: "Maps/MainWorkshop/map.cncmap".to_owned(),
        });

    let mut maps = existing_manifest
        .as_ref()
        .map(|manifest| manifest.maps.clone())
        .unwrap_or_default();
    if !maps.iter().any(|map| map.id == map_reference.id) {
        maps.push(map_reference.clone());
    }

    let map_path = layout.map_file(&map_reference.path)?;
    if let Some(parent) = map_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let map_file = MapFile {
        format: MAP_FORMAT.to_owned(),
        version: MAP_VERSION,
        id: map_reference.id.clone(),
        name: map_reference.name.clone(),
        scene: capture_snapshot(scene),
    };
    fs::write(&map_path, serde_json::to_vec_pretty(&map_file)?)?;

    let manifest = ProjectManifest {
        format: PROJECT_FORMAT.to_owned(),
        version: PROJECT_VERSION,
        project_id,
        name: project_name,
        active_map_id: map_reference.id.clone(),
        maps,
        grid_settings: grid_settings.clone(),
    };
    fs::write(&layout.manifest, serde_json::to_vec_pretty(&manifest)?)?;

    let registry_path = layout.assets.join("asset_registry.json");
    if !registry_path.exists() {
        fs::write(&registry_path, serde_json::to_vec_pretty(&AssetRegistry::default())?)?;
    }
    Ok(())
}

pub fn load_project(
    scene: &mut Scene,
    render_map: &mut Vec<(Entity, usize)>,
    state: &mut State,
    path: &str,
    grid_settings: &mut GridSettings,
) -> Result<(Entity, Entity)> {
    let data = fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&data)?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .context("Project file is missing a numeric version")?;

    // Version 1 stored the complete scene in the .cncproj file.
    if version == 1 {
        let project: ProjectFile = serde_json::from_value(value)?;
        if project.format != PROJECT_FORMAT {
            anyhow::bail!("Unsupported project format: {}", project.format);
        }
        *grid_settings = project.grid_settings;
        return load_saved_scene(scene, render_map, state, project.scene);
    }

    if version != u64::from(PROJECT_VERSION) {
        anyhow::bail!("Unsupported CNC project version: {version}");
    }

    let manifest: ProjectManifest = serde_json::from_value(value)?;
    if manifest.format != PROJECT_FORMAT {
        anyhow::bail!("Unsupported project format: {}", manifest.format);
    }
    *grid_settings = manifest.grid_settings.clone();

    let active_map = manifest
        .maps
        .iter()
        .find(|map| map.id == manifest.active_map_id)
        .context("Project manifest references a missing active map")?;
    let layout = ProjectLayout::from_manifest(path)?;
    let map_path = layout.map_file(&active_map.path)?;
    let map_data = fs::read_to_string(&map_path)
        .with_context(|| format!("Failed to read map {}", map_path.display()))?;
    let map: MapFile = serde_json::from_str(&map_data)?;
    if map.format != MAP_FORMAT || map.version != MAP_VERSION {
        anyhow::bail!("Unsupported map format or version");
    }
    if map.id != active_map.id {
        anyhow::bail!("Map ID does not match the project manifest");
    }

    load_saved_scene(scene, render_map, state, map.scene)
}

fn load_saved_scene(
    scene: &mut Scene,
    render_map: &mut Vec<(Entity, usize)>,
    state: &mut State,
    saved: SavedScene,
) -> Result<(Entity, Entity)> {
    for (_, idx) in render_map.iter() {
        state.set_object_transform(*idx, glam::Mat4::from_scale(glam::Vec3::ZERO));
    }
    render_map.clear();
    despawn_all(scene);
    let mut new_grid = None;
    let mut new_cursor = None;
    for node in saved.roots {
        let is_grid = node.name == "Grid";
        let is_cursor = node.name == "3D Cursor";
        let entity = spawn_saved_node(scene, render_map, state, node, None);
        if is_grid {
            new_grid = Some(entity);
        }
        if is_cursor {
            new_cursor = Some(entity);
        }
    }
    Ok((
        new_grid.ok_or_else(|| anyhow::anyhow!("Project does not contain a root Grid"))?,
        new_cursor.ok_or_else(|| anyhow::anyhow!("Project does not contain a 3D Cursor"))?,
    ))
}

pub fn save_scene(scene: &mut Scene, path: &str) -> Result<()> {
    let snap = capture_snapshot(scene);
    let json = serde_json::to_string_pretty(&snap)?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn load_scene(
    scene: &mut Scene,
    render_map: &mut Vec<(Entity, usize)>,
    state: &mut State,
    path: &str,
) -> Result<(Entity, Entity)> {
    let data = fs::read_to_string(path)?;
    let saved: SavedScene = serde_json::from_str(&data)?;

    for (_, idx) in render_map.iter() {
        state.set_object_transform(*idx, glam::Mat4::from_scale(glam::Vec3::ZERO));
    }
    render_map.clear();
    despawn_all(scene);

    let mut new_grid = None;
    let mut new_cursor = None;
    for node in saved.roots {
        let is_grid = node.name == "Grid";
        let is_cursor = node.name == "3D Cursor";
        let entity = spawn_saved_node(scene, render_map, state, node, None);
        if is_grid {
            new_grid = Some(entity);
        }
        if is_cursor {
            new_cursor = Some(entity);
        }
    }

    Ok((
        new_grid.ok_or_else(|| anyhow::anyhow!("No Grid found"))?,
        new_cursor.ok_or_else(|| anyhow::anyhow!("No 3D Cursor found"))?,
    ))
}

pub fn spawn_saved_node(
    scene: &mut Scene,
    render_map: &mut Vec<(Entity, usize)>,
    state: &mut State,
    node: SavedNode,
    parent: Option<Entity>,
) -> Entity {
    let e = scene.spawn(node.transform);
    scene.set_name(e, node.name.clone());
    if node.is_locked {
        scene.world.entity_mut(e).insert(Locked);
    }

    let is_grid = node.name == "Grid";
    let is_cursor = node.name == "3D Cursor";
    let is_folder = node.is_folder;
    if is_folder {
        scene.world.entity_mut(e).insert(Folder);
    }
    let obj_kind = if is_grid {
        ObjectKind::Grid
    } else if is_cursor {
        ObjectKind::Gizmo
    } else {
        ObjectKind::Solid
    };
    let kind_opt = if is_folder {
        None
    } else if is_grid {
        Some(MeshKind::Plane)
    } else if is_cursor {
        Some(MeshKind::Cursor3D)
    } else {
        node.mesh_kind
    };

    if let Some(kind) = kind_opt {
        scene.world.entity_mut(e).insert(MeshKindComp(kind));
        if let Some(cm) = node.custom_mesh {
            scene.world.entity_mut(e).insert(cm);
        }
        let mesh = if is_grid {
            Mesh::plane(&state.device, 1000.0)
        } else {
            kind.create(&state.device)
        };
        let idx = state.add_object(mesh, obj_kind, Some(kind));
        if is_cursor {
            state.set_object_tint(idx, [1.0, 0.2, 0.2, 1.0]);
        }
        render_map.push((e, idx));
        crate::editor::update_object_mesh(state, scene, render_map, e, &[]);
    }
    if let Some(p) = parent {
        scene.set_parent(e, p);
    }
    for child in node.children {
        spawn_saved_node(scene, render_map, state, child, Some(e));
    }
    e
}
