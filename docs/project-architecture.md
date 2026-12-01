# Map and workspace architecture

A `.cncproj` file is a complete map. There is no separate project manifest and no secondary `.cncmap` format.

A workspace is a directory that groups maps and shared resources:

```text
MyWorkshop/
├── Maps/
│   ├── MainWorkshop.cncproj
│   ├── Factory.cncproj
│   └── Warehouse.cncproj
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
```

## Ownership boundaries

- Each `.cncproj` owns the complete serialized scene graph and map-specific settings.
- `Maps/` contains every map belonging to the workspace. Maps are independent files and can be opened individually.
- `Assets/` contains reusable source resources shared by maps. A map instance references an asset; it does not own or duplicate the source file.
- The asset registry assigns stable IDs to imported resources and stores workspace-relative paths.
- Config stores workspace-wide defaults. Map-specific environment, lighting, and grid settings belong to the map file.
- Cache is disposable generated data and must never be required to open a map.

Paths stored in map and asset data are relative to the workspace root. Absolute machine-specific paths and parent-directory traversal are invalid.

## Map object taxonomy

- `Prop::Static`: non-moving scene geometry and fixtures.
- `Prop::Dynamic`: movable physical objects.
- `Entity`: a scene object with behavior/components and optional scripts; it may own child objects.
- `SpawnPoint`: a dedicated runtime spawn marker with enabled/group/weight settings.

The taxonomy is metadata on scene instances, not a folder convention for source assets.

## Compatibility

Version 1 `.cncproj` files contain the complete map snapshot and remain the canonical format. The loader also accepts the temporary version 2 manifest format from earlier development builds and reads its active map.
