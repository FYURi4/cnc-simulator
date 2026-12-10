# Main menu and application modes

The launcher is a standalone executable. It starts independently from `CNCEditor` and `CNCRuntime`; choosing a destination starts the corresponding process. The editor initializes its scene only after `CNCEditor` starts.

## Agreed product direction

- Visual style: Modern.
- Background: static, not a live 3D scene.
- Startup behavior: always show the main menu.
- Main sections: Home, Editor, Free Room, Scenarios, Settings, Exit.

## Current implementation boundary

The launcher starts the standalone editor and runtime processes. Free Room and Scenarios currently open the separate Runtime shell; the workshop scene, scenario catalog, and simulation systems remain future implementation work. The Settings page establishes the destination but does not yet persist graphics, controls, audio or interface preferences.

The main menu accepts a custom static photograph from the workspace at `Assets/UI/MainMenu/background.png`. JPEG files are also supported as `background.jpg` or `background.jpeg`. The image is cropped to fill the window without distortion and darkened slightly so menu text remains readable. If no image is present or it cannot be decoded, the built-in vector background is used. The image is loaded once when the menu first renders; restart the application after replacing it.

## Runtime lifecycle

1. `CNCLauncher` displays the main menu and stores launcher preferences.
2. Editor launches `CNCEditor` as a separate process.
3. Free Room and Scenarios launch `CNCRuntime` with mode and language arguments.
4. `CNCEditor` initializes the editor scene and uses its own settings file.

The next steps are the map picker and recent projects, and implementing the actual Free Room and scenario runtime.


## Main menu background image

Place one image in the default workspace folder `Documents/CNC Simulator/Assets/UI/MainMenu/` and name it `background.png`, `background.jpg`, or `background.jpeg`. Recommended source: landscape 16:9 or 16:10, at least 1920×1080. Avoid putting important details near the edges because the image is cropped to cover different window aspect ratios. The menu applies a dark overlay for contrast.


## Application settings (separate from Editor)

Application-level preferences are stored in `Config/application.json` in the default CNC Simulator workspace. They are intentionally separate from editor preferences and currently affect only the main-menu shell.

Implemented preference:
- `menu_background_dim`: darkness overlay opacity for the main-menu background image (0.0–0.85).

The Settings page saves changes automatically. Editor camera, viewport, grid, tools, panels and other editor-specific preferences remain in the editor settings system and are not changed by this file.


## Language ownership

- The launcher language selector is located in the upper-right corner. Supported locales are Russian (`ru`) and English (`en`).
- Launcher preferences are stored in `Config/launcher.json`.
- The selected launcher locale is passed to `CNCRuntime` with `--language`; it affects Free Room and Scenarios.
- The editor has its own language selector under **Settings** and stores its locale in `Config/editor.json`. It does not read or modify the launcher locale.
