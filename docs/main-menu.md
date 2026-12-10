# Main menu and application modes

The application starts in `AppMode::MainMenu`. The renderer and egui context are initialized once, while the editor scene (grid, cursor, gizmos and scene snapshot) is deferred until the user chooses **Create new map** in the Editor section.

## Agreed product direction

- Visual style: Modern.
- Background: static, not a live 3D scene.
- Startup behavior: always show the main menu.
- Main sections: Home, Editor, Free Room, Scenarios, Settings, Exit.

## Current implementation boundary

This first shell provides working navigation between menu pages and launches the existing editor with a new blank scene. Free Room and Scenarios are informative placeholders until their runtime and catalog systems are implemented. The Settings page establishes the destination but does not yet persist graphics, controls, audio or interface preferences.

The main menu accepts a custom static photograph from the workspace at `Assets/UI/MainMenu/background.png`. JPEG files are also supported as `background.jpg` or `background.jpeg`. The image is cropped to fill the window without distortion and darkened slightly so menu text remains readable. If no image is present or it cannot be decoded, the built-in vector background is used. The image is loaded once when the menu first renders; restart the application after replacing it.

## Runtime lifecycle

1. Create the application window and shared renderer/egui context.
2. Show the main menu; do not create the editor scene or gizmos.
3. On Editor -> Create new map, create the default scene and gizmos and enter editor mode.
4. Keep editor input routing disabled while the main menu is active.

The next steps are the map picker and recent projects, safe return-to-menu handling, persistent application settings, and the Free Room/Scenario launch flows.


## Main menu background image

Place one image in the default workspace folder `Documents/CNC Simulator/Assets/UI/MainMenu/` and name it `background.png`, `background.jpg`, or `background.jpeg`. Recommended source: landscape 16:9 or 16:10, at least 1920×1080. Avoid putting important details near the edges because the image is cropped to cover different window aspect ratios. The menu applies a dark overlay for contrast.


## Application settings (separate from Editor)

Application-level preferences are stored in `Config/application.json` in the default CNC Simulator workspace. They are intentionally separate from editor preferences and currently affect only the main-menu shell.

Implemented preference:
- `menu_background_dim`: darkness overlay opacity for the main-menu background image (0.0–0.85).

The Settings page saves changes automatically. Editor camera, viewport, grid, tools, panels and other editor-specific preferences remain in the editor settings system and are not changed by this file.
