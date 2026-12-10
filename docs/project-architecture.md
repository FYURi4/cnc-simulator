# Map and workspace architecture

A `.cncproj` file is a complete map. There is no separate project manifest and no secondary `.cncmap` format.

On editor startup, the default workspace is initialized in the user's Documents directory:

`Documents/CNC Simulator/`

The workspace groups maps and shared resources:

```text
CNC Simulator/
├── Maps/
│   ├── MainWorkshop.cncproj
│   ├── Factory.cncproj
│   └── Warehouse.cncproj
├── Assets/
│   ├── asset_registry.json
│   ├── Models/
│   ├── Textures/
│   ├── Materials/
│   ├── Sounds/
│   ├── Animations/
│   ├── Prefabs/
│   └── UI/
├── Scripts/
│   └── Entities/
│       └── table/
│           ├── init.lua
│           ├── cl_init.lua
│           ├── shared.lua
│           └── entity.json
├── Config/
│   ├── project.json
│   ├── launcher.json
│   └── editor.json
└── Cache/
```

The `Scripts/Entities/<entity_name>/` layout follows the Garry's Mod convention:

- `init.lua` — server-side entity behavior.
- `cl_init.lua` — client-side presentation and behavior.
- `shared.lua` — shared entity definition and methods.
- `entity.json` — entity metadata such as ID, display name, category, base class, model, and spawnability.

The editor currently creates the workspace and the `Scripts/Entities` directory at startup. This is a directory/layout foundation; Lua execution, entity discovery/registration, and the entity editor integration are separate implementation steps.

## Ownership boundaries

- Each `.cncproj` owns the complete serialized scene graph and map-specific settings.
- `Maps/` contains every map belonging to the workspace. Maps are independent files and can be opened individually.
- `Assets/` contains reusable source resources shared by maps. A map instance references an asset; it does not own or duplicate the source file.
- The asset registry assigns stable IDs to imported resources and stores workspace-relative paths.
- `Scripts/` contains user-authored behavior scripts. Entity scripts live in their own folder under `Scripts/Entities/`.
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


## Executable boundaries

The workspace builds three binaries from the shared Rust application package:

- `CNCLauncher` owns the main menu and launcher preferences.
- `CNCEditor` starts directly in the project editor and owns editor preferences.
- `CNCRuntime` hosts Free Room and scenario modes. The launcher passes the selected mode and locale as command-line arguments.

All three applications reuse the engine crates; they are separate processes, not separate copies of the engine source.

Locale ownership is intentionally isolated:
- `Config/launcher.json` is read and written only by launcher UI code. Its language is forwarded to Runtime.
- `Config/editor.json` is read and written by the editor. Launcher locale changes never overwrite it.
