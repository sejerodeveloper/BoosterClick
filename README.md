<p align="center"><img src="docs/img/banner.png" alt="BoosterClick"></p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="egui interface" src="https://img.shields.io/badge/UI-egui-2a9d8f">
  <img alt="GPL v3 license" src="https://img.shields.io/badge/license-GPL--3.0-blue">
</p>

**BoosterClick** is a visual creator for games and applications: place objects in a scene, give them movement, and define what happens with a table of conditions and actions, without writing code.

![Frame editor](docs/img/escena.png)

## Features

- **Classic event-creator workspace**: toolbars, a workspace tree, a properties panel and an object bar.
- **Frame editor** with layers, grid, alignment and per-object properties.
- **Table-based event editor** with groups, comments and combinable conditions.
- **Expression language** for calculations and text.
- **Animation editor** and configurable movements.
- **Custom runtime** with sound, gamepads, networking and a live debugger.
- **Pop-up windows, dialogue boxes, inventory, wallpaper and screen effects** (shake, flash, tint).
- **Joints**: ropes, rods, springs and motors in 2D (BoosterJoint) and ropes, springs, motors and welds in 3D.
- **3D terrain, textures and particles**: hills from a seed, pictures of your objects on parts, and particle emitters.
- **Imported 3D models**: OBJ and GLB, with textures, skeleton and animations (“+ 3D object… → Imported model” in a 3D frame).
- **Databases, scripts and services**: SQLite, sandboxed Lua, MIDI music, FTP, email (SMTP), reading PDF text, tabs, calendar and data grid.
- **Real pop-ups**: a Popup Window can be drawn in the game, be a separate window of the operating system, or a native message box (up to three buttons, with the labels of the system).
- **Game extensions**: health bars, experience, cooldowns, combos, quests, achievements, day/night, weather, dice, turns, loot, spawners, checkpoints and camera.
- **Data extensions**: stack, queue, set, dictionary, state machine, CSV table, JSON, statistics, translator, stopwatch, scheduler and tween.
- **System extensions**: clipboard, system information, links, notifications, speech, window control, folders, ZIP, PDF writer and printing. Speech and notifications use the tools of the operating system (on Linux, `espeak` and `notify-send`).
- **Update notices**: the installed app tells you when a new release is out.
- **3D frames**: shapes, materials, sun and sky, shadows, physics and a playable character, programmed with the same event sheet.
- **3D characters**: robot, person, cat, slime, knight, alien, your own parts or an imported model, with colors, hats and back items. NPCs can wander, follow or flee.
- **3D hierarchy**: attach objects to each other (or to a character) so they move together.
- **3D extensions** (“+ 3D object…”): camera (third person, first person, top, side, isometric, fixed, orbit), water, doors, collectibles, jump pads, teleporters, hazards, checkpoints, zones, floating text and sky.
- **Export to Windows, Linux and macOS** from *Run > Export game…*.
- **JSON projects** (`.bclick`).

## Screenshots

| Event editor | Running with the debugger |
| --- | --- |
| ![Events](docs/img/eventos.png) | ![Debugger](docs/img/ejecucion.png) |
| **Animations** | **Storyboard** |
| ![Animation](docs/img/animacion.png) | ![Storyboard](docs/img/guion.png) |
| **Expressions** | **Extensions** |
| ![Expressions](docs/img/expresion.png) | ![Extensions](docs/img/extensiones.png) |
| **Event list** | **New object** |
| ![Event list](docs/img/lista.png) | ![New object](docs/img/nuevo_objeto.png) |
| **Layers and application data** | **Export** |
| ![Layers and application data](docs/img/datos.png) | ![Export](docs/img/exportar.png) |
| **3D editor** | **3D game running** |
| ![3D editor](docs/img/escena3d.png) | ![3D game](docs/img/juego3d.png) |
| **Interface objects** | **Real pop-up window** |
| ![Interface objects](docs/img/interfaz.png) | ![Pop-up window](docs/img/popup.png) |

## Download (Windows)

[**Download the latest installer**](https://github.com/sejerodeveloper/BoosterClick/releases/latest/download/BoosterClick-Setup.exe). It requires 64-bit Windows 10 or later. Running a newer installer updates the existing installation.

The installed app checks GitHub for a newer release when it starts and offers to download it; nothing is installed without your confirmation. You can also use *Help > Check for updates*, or turn the startup check off in *File > Preferences*. Copies installed before this feature need one manual update.

## Build from source

1. Install Rust from <https://rustup.rs> and, on Windows, the Visual Studio C++ Build Tools. On Linux (Debian/Ubuntu): `sudo apt install libasound2-dev libudev-dev`.
2. Clone and run:

   ```bash
   git clone https://github.com/sejerodeveloper/BoosterClick.git
   cd BoosterClick
   cargo run --release
   ```

3. In the editor, *File > Open the example project* loads a demo.

The first build downloads the dependencies and may take several minutes. Run the tests with `cargo test`.

> On Windows, if the linker fails with `LNK1104`, the folder path is too long: set `CARGO_TARGET_DIR` to a short path.

## Architecture

```mermaid
flowchart LR
    E[Editor<br>src/editor] --> M[.bclick project<br>src/model.rs]
    C[Catalog<br>src/catalog.def] --> E
    M --> R[Runtime<br>src/runtime]
    C --> R
    X[Expressions<br>src/expr.rs] --> R
```

To add an extension, describe it in `src/catalog.def` and implement its entries in `src/runtime/`. The `every_catalog_entry_is_implemented` test fails if any is missing.

## Roadmap

- Export: Android, iOS and web; signed macOS apps.
- Unimplemented extensions: see the `UNAVAILABLE` list in `src/catalog.rs`.
- Manual testing of sound, gamepads, system dialogs and web downloads.

## License

[GPL-3.0](LICENSE)
