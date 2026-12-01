# Main menu and application modes

The application starts in `AppMode::MainMenu`. The renderer and egui context are initialized once, while the editor scene (grid, cursor, gizmos and scene snapshot) is deferred until the user chooses **Create new map** in the Editor section.

## Agreed product direction

- Visual style: Modern.
- Background: static, not a live 3D scene.
- Startup behavior: always show the main menu.
- Main sections: Home, Editor, Free Room, Scenarios, Settings, Exit.

## Current implementation boundary

This first shell provides working navigation between menu pages and launches the existing editor with a new blank scene. Free Room and Scenarios are informative placeholders until their runtime and catalog systems are implemented. The Settings page establishes the destination but does not yet persist graphics, controls, audio or interface preferences.

The current background is a lightweight static vector treatment drawn by egui. It is intentionally not a live scene; a branded static image can be supplied later without changing the navigation architecture.

## Runtime lifecycle

1. Create the application window and shared renderer/egui context.
2. Show the main menu; do not create the editor scene or gizmos.
3. On Editor -> Create new map, create the default scene and gizmos and enter editor mode.
4. Keep editor input routing disabled while the main menu is active.

The next steps are the map picker and recent projects, safe return-to-menu handling, persistent application settings, and the Free Room/Scenario launch flows.
