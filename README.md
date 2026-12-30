<p align="center"><img src="docs/img/banner.png" alt="BoosterClick"></p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-orange?logo=rust">
  <img alt="Interfaz egui" src="https://img.shields.io/badge/UI-egui-2a9d8f">
  <img alt="Licencia GPL v3" src="https://img.shields.io/badge/licencia-GPL--3.0-blue">
</p>

**BoosterClick** es un creador visual de juegos y aplicaciones: colocas objetos en una escena, les das movimiento y defines lo que ocurre con una tabla de condiciones y acciones, sin escribir código.

![Editor de escena](docs/img/escena.png)

## Características

- **Editor de escenas** con capas, cuadrícula, alineación y propiedades por objeto.
- **Editor de eventos** en tabla, con grupos, comentarios y condiciones combinables.
- **Lenguaje de expresiones** para cálculos y textos.
- **Editor de animaciones** y movimientos configurables.
- **Motor propio** con sonido, mandos, red y depurador en tiempo real.
- **Proyectos en JSON** (`.bclick`).

## Capturas

| Editor de eventos | Ejecución con depurador |
| --- | --- |
| ![Eventos](docs/img/eventos.png) | ![Depurador](docs/img/ejecucion.png) |
| **Animaciones** | **Guion de escenas** |
| ![Animación](docs/img/animacion.png) | ![Guion](docs/img/guion.png) |
| **Expresiones** | **Extensiones** |
| ![Expresiones](docs/img/expresion.png) | ![Extensiones](docs/img/extensiones.png) |

## Empezar

1. Instala Rust desde <https://rustup.rs> y, en Windows, las herramientas de C++ de Visual Studio (Build Tools). En Linux (Debian/Ubuntu): `sudo apt install libasound2-dev libudev-dev`.
2. Clona y ejecuta:

   ```bash
   git clone https://github.com/sejerodeveloper/BoosterClick.git
   cd BoosterClick
   cargo run --release
   ```

3. En el editor, *Archivo > Abrir el proyecto de ejemplo* carga una demostración.

La primera compilación descarga las dependencias y puede tardar varios minutos. `cargo test` pasa las pruebas.

> En Windows, si el enlazador falla con `LNK1104`, la ruta de la carpeta es demasiado larga: define `CARGO_TARGET_DIR` con una ruta corta.

## Arquitectura

```mermaid
flowchart LR
    E[Editor<br>src/editor] --> M[Proyecto .bclick<br>src/model.rs]
    C[Catálogo<br>src/catalog.def] --> E
    M --> R[Motor<br>src/runtime]
    C --> R
    X[Expresiones<br>src/expr.rs] --> R
```

Para añadir una extensión, descríbela en `src/catalog.def` e implementa sus entradas en `src/runtime/`. La prueba `every_catalog_entry_is_implemented` falla si falta alguna.

## Pendiente

- Exportar juegos como ejecutables.
- Extensiones sin implementar: lista `UNAVAILABLE` en `src/catalog.rs`.
- Física con uniones, cuerdas y motores.
- Probar a mano sonido, mandos, diálogos del sistema y descargas web.

## Licencia

[GPL-3.0](LICENSE)
