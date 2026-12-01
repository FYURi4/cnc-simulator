# Project architecture

A CNC Simulator project is a directory, not a single scene file. The .cncproj file is the project manifest; maps and reusable resources live beside it.

\`\`\`text
MyWorkshop/
├── MyWorkshop.cncproj
├── Maps/
│   └── MainWorkshop/
│       └── map.cncmap
├── Assets/
│   ├── asset_registry.json
│   ├── Models/
│   ├── Textures/
│   ├── Materials/
│   ├── Scripts/
│   ├── Sounds/
│   ├── Animations/
│   ├── Prefabs/
│   └── UI/
├── Config/
│   └── project.json
└── Cache/
\`\`\`

## Ownership boundaries

- Project manifest owns project identity, map catalog, and the active map reference.
- Map file owns the serialized scene graph for one map.
- Assets owns reusable source resources. A map instance references an asset; it does not own or duplicate the source file.
- Asset registry assigns stable IDs to imported resources and stores project-relative paths.
- Config stores project-wide defaults. Map-specific environment and lighting settings belong to that map.
- Cache is disposable generated data and must never be required to open a project.

Paths stored in project data are relative to the project root. Absolute machine-specific paths and parent-directory traversal are not valid asset/map references.

## Object taxonomy

- Prop::Static: non-moving scene geometry and fixtures.
- Prop::Dynamic: movable physical objects.
- Entity: a scene object with behavior/components and optional scripts; it may own child objects.
- SpawnPoint: a dedicated runtime spawn marker with enabled/group/weight settings.

The taxonomy is metadata on scene instances, not a folder convention for source assets.

## Compatibility

Version 1 .cncproj files contain the complete scene snapshot. The loader keeps that format readable. Version 2 separates the project manifest from Maps/<map>/map.cncmap.
