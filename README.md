# Notas

Aplicación sencilla de notas para Linux escrita en **Rust** con **GTK4**.

## Características

- **Editor limpio** con soporte para negritas (`Ctrl + B`) y cursivas (`Ctrl + I`).
- **Guardar y Guardar como** (`Ctrl + S` / `Ctrl + Shift + S`) en formato **Markdown (`.md`)** o **texto plano (`.txt`)**, y abrir notas (`Ctrl + O`).
- **Protección contra cierre**: no permite cerrar la ventana sin guardar cuando hay cambios pendientes.
- **Temas persistentes**: Claro, **Oscuro** (por defecto), Dracula y Catppuccin (Mocha).
- **Tipografía y zoom**: selector de fuente del sistema, tamaño de letra y zoom (`Ctrl + +`, `Ctrl + -`, `Ctrl + 0`).
- **Barra superior ocultable** con animación de desplazamiento usando `Ctrl + Tab`.

## Compilación e instalación

Requisitos: Rust (`cargo`) y `gtk4`.

```bash
cargo build --release
mkdir -p ~/.local/bin
cp target/release/notas ~/.local/bin/notas
```
