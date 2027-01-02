<p align="center"><img src="docs/img/banner.png" alt="BoosterClick"></p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="egui interface" src="https://img.shields.io/badge/UI-egui-2a9d8f">
  <img alt="GPL v3 license" src="https://img.shields.io/badge/license-GPL--3.0-blue">
</p>

**BoosterClick** is a visual creator for games and applications: place objects in a scene, give them movement, and define what happens with a table of conditions and actions, without writing code. Make 2D or 3D games and export them to Windows, Linux and macOS.

<p align="center"><a href="https://github.com/sejerodeveloper/BoosterClick/releases/latest/download/BoosterClick-Setup.exe"><b>⬇ Download for Windows</b></a> · <a href="#screenshots">Screenshots</a> · <a href="#3d">3D</a> · <a href="#online-extensions">Online extensions</a> · <a href="#performance">Performance</a></p>

![3D game made with BoosterClick](docs/img/juego3d.png)

## Features

| | |
| --- | --- |
| **Editor** | Toolbars, workspace tree, properties, frame editor with layers and grid, storyboard, animation editor |
| **Events** | Table of conditions and actions with groups and comments, and an expression language |
| **Runtime** | Sound, MIDI, gamepads, networking, 2D joints, pop-up windows and a live debugger |
| **Games** | Health, experience, cooldowns, combos, quests, achievements, weather, day and night, loot, spawners |
| **Interface** | Tabs, calendar, data grid, dialogue boxes, inventory, real operating system windows |
| **Data and files** | SQLite, sandboxed Lua, CSV, JSON, ZIP, PDF reading and writing, FTP, email |
| **Export** | Windows, Linux and macOS from *Run > Export game…* |

<p align="center"><img src="docs/perf/extensions.svg" alt="Object types by category" width="640"></p>

## 3D

3D frames are programmed with the same event sheet as 2D ones. Everything is added with **+ 3D object…**.

- **Shapes**: block, sphere, cylinder, wedge, cone, pyramid, ring, capsule, stairs, terrain and imported OBJ or GLB models with animations. 16 materials, including water, glass, gold, ice and lava.
- **Characters**: robot, person, cat, slime, knight, alien, your own parts or an imported model, with colors, hats and back items. Run, double jump, fly, tank or side-view controls. NPCs stand, wander, follow or flee.
- **Hierarchy**: attach objects to each other or to a character and they move together.
- **Camera**: third person, first person, top down, side, isometric, fixed or orbit, with distance, field of view, smoothing, shake and wall collision.
- **Ready-made objects**: water, doors, collectibles, jump pads, teleporters, hazards, checkpoints, zones, floating text, and sky with time of day, clouds and shadows.
- **Physics**: rigid bodies, ropes, springs, motors and welds.

## Online extensions

These work with **your own accounts**. Add the keys in *Tools > API keys…*.

| Object | What it does | Needs |
| --- | --- | --- |
| Steam | Profiles, achievements, owned games, players online | Steam Web API key (publisher key to unlock achievements) |
| Payments (Mercado Pago) | Creates a checkout and checks the payment | Access token |
| Payments (Stripe) | Creates a Checkout page and checks the payment | Secret key |
| Cloud Database (Supabase / Firebase) | Online scores, accounts, saved games | Project URL and key |
| Web API | Any service that takes a key (weather, translation, AI…) | Its address and key |
| Ad Banner | Shows a picture with a link from your ad server | Your server returns `{"image": "https://…", "title": "…", "link": "https://…"}` |
| Video (FFmpeg) | Plays MP4, AVI, MOV, WebM | [FFmpeg](https://ffmpeg.org) installed |

> **Keys and security.** Keys are saved on your computer only, never inside a project or an exported game. A game you give to others reads them from `boosterclick-keys.json` placed next to it, for example `{"supabase.url": "https://…", "supabase.key": "…"}`. Anyone with that file can read them: only ship keys meant to be public (such as a Supabase *anon* key with row security). Never ship payment or publisher keys; charge through your own server with the Web API object.

## Screenshots

Click a picture to see it full size.

<details open>
<summary><b>3D</b></summary>

| 3D editor | 3D game running |
| :---: | :---: |
| <a href="docs/img/escena3d.png"><img src="docs/img/escena3d.png" alt="3D editor" width="270"></a> | <a href="docs/img/juego3d.png"><img src="docs/img/juego3d.png" alt="3D game running" width="270"></a> |

</details>

<details>
<summary><b>Editor</b></summary>

| Frame editor | Storyboard | New object |
| :---: | :---: | :---: |
| <a href="docs/img/escena.png"><img src="docs/img/escena.png" alt="Frame editor" width="270"></a> | <a href="docs/img/guion.png"><img src="docs/img/guion.png" alt="Storyboard" width="270"></a> | <a href="docs/img/nuevo_objeto.png"><img src="docs/img/nuevo_objeto.png" alt="New object" width="270"></a> |

| Layers and data | Animations | Extensions |
| :---: | :---: | :---: |
| <a href="docs/img/datos.png"><img src="docs/img/datos.png" alt="Layers and data" width="270"></a> | <a href="docs/img/animacion.png"><img src="docs/img/animacion.png" alt="Animations" width="270"></a> | <a href="docs/img/extensiones.png"><img src="docs/img/extensiones.png" alt="Extensions" width="270"></a> |

</details>

<details>
<summary><b>Events</b></summary>

| Event editor | Event list | Expressions |
| :---: | :---: | :---: |
| <a href="docs/img/eventos.png"><img src="docs/img/eventos.png" alt="Event editor" width="270"></a> | <a href="docs/img/lista.png"><img src="docs/img/lista.png" alt="Event list" width="270"></a> | <a href="docs/img/expresion.png"><img src="docs/img/expresion.png" alt="Expressions" width="270"></a> |

</details>

<details>
<summary><b>Running and exporting</b></summary>

| Debugger | Interface objects | Real pop-up window |
| :---: | :---: | :---: |
| <a href="docs/img/ejecucion.png"><img src="docs/img/ejecucion.png" alt="Debugger" width="270"></a> | <a href="docs/img/interfaz.png"><img src="docs/img/interfaz.png" alt="Interface objects" width="270"></a> | <a href="docs/img/popup.png"><img src="docs/img/popup.png" alt="Real pop-up window" width="270"></a> |

| Export |
| :---: |
| <a href="docs/img/exportar.png"><img src="docs/img/exportar.png" alt="Export" width="270"></a> |

</details>

## Performance

Time the engine needs for each frame. Lower is better; at 60 FPS a frame lasts 16.7 ms.

<p align="center"><img src="docs/perf/sprites.svg" alt="Time per frame with moving sprites" width="640"></p>
<p align="center"><img src="docs/perf/physics.svg" alt="3D simulation time per frame" width="640"></p>

Median of 120 frames, release build, on a 2-core cloud virtual machine. The 2D figures include events, movement and drawing on the CPU. The 3D figures include events and physics, **not** the graphics card. Reproduce them with `cargo run --release --example bench`.

## How a frame works

```mermaid
flowchart LR
    I[Input] --> V[Events<br>conditions → actions]
    V --> M[Movements<br>and joints]
    M --> P[3D physics<br>rapier]
    P --> D[Drawing<br>2D canvas + OpenGL]
    D --> I
```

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

- Export: web, Android and iOS; signed macOS apps.
- Unimplemented extensions: see the `UNAVAILABLE` list in `src/catalog.rs`.
- Manual testing of sound, gamepads, system dialogs and web downloads.

## License

[GPL-3.0](LICENSE)
