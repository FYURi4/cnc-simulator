use super::{capture_snapshot, despawn_all};
use crate::types::*;
use anyhow::{Context, Result};
use bevy_ecs::prelude::*;
use engine_core::Scene;
use engine_render::mesh::{Mesh, MeshKind};
use engine_render::state::{ObjectKind, State};
use serde::Deserialize;
use std::fs;

pub fn save_project(scene: &mut Scene, path: &str, grid_settings: &GridSettings) -> Result<()> {
    let layout = crate::project::ProjectLayout::from_map_file(path)?;
    layout.create_directories()?;
    if let Some(parent) = layout.map_file.parent() {
        fs::create_dir_all(parent)?;
    }

    // A .cncproj file is a complete map: settings and scene are stored together.
    let project = ProjectFile {
        format: crate::project::PROJECT_FORMAT.to_owned(),
        version: crate::project::PROJECT_VERSION,
        grid_settings: grid_settings.clone(),
        scene: capture_snapshot(scene),
    };
    fs::write(&layout.map_file, serde_json::to_vec_pretty(&project)?)?;
    Ok(())
}

#[derive(Deserialize)]
struct LegacyProjectManifest {
    format: String,
    version: u32,
    active_map_id: String,
    maps: Vec<LegacyMapReference>,
    grid_settings: GridSettings,
}

#[derive(Deserialize)]
struct LegacyMapReference {
    id: String,
    path: String,
}

#[derive(Deserialize)]
struct LegacyMapFile {
    format: String,
    version: u32,
    id: String,
    scene: SavedScene,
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
        .context("Map file is missing a numeric version")?;

    // Version 1 is the canonical format: one .cncproj file contains one map.
    if version == 1 {
        let project: ProjectFile = serde_json::from_value(value)?;
        if project.format != crate::project::PROJECT_FORMAT {
            anyhow::bail!("Unsupported map format: {}", project.format);
        }
        *grid_settings = project.grid_settings;
        return load_saved_scene(scene, render_map, state, project.scene);
    }

    // Read the short-lived v2 manifest format created by earlier development builds.
    if version == 2 {
        let manifest: LegacyProjectManifest = serde_json::from_value(value)?;
        if manifest.format != crate::project::PROJECT_FORMAT {
            anyhow::bail!("Unsupported legacy project format: {}", manifest.format);
        }
        let active_map = manifest
            .maps
            .iter()
            .find(|map| map.id == manifest.active_map_id)
            .context("Legacy manifest references a missing active map")?;
        let root = std::path::Path::new(path)
            .parent()
            .context("Legacy project file must be inside a directory")?;
        let map_path = root.join(&active_map.path);
        let map_data = fs::read_to_string(&map_path)
            .with_context(|| format!("Failed to read legacy map {}", map_path.display()))?;
        let map: LegacyMapFile = serde_json::from_str(&map_data)?;
        if map.format != "cnc-simulator-map" || map.version != 1 {
            anyhow::bail!("Unsupported legacy map format or version");
        }
        if map.id != active_map.id {
            anyhow::bail!("Legacy map ID does not match its manifest");
        }
        *grid_settings = manifest.grid_settings;
        return load_saved_scene(scene, render_map, state, map.scene);
    }

    anyhow::bail!("Unsupported CNC map version: {version}");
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
