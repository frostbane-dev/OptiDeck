<p align="center">
  <img src="banner.svg" alt="OptiDeck — Modular OptiScaler & Frame-Gen Manager" width="100%" />
</p>

<p align="center">
  <a href="../README.md">English</a> | <strong>Español</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Version-v1.1.0-06b6d4?style=flat-square&labelColor=11151d" alt="Version v1.1.0" />
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-1e293b?style=flat-square&labelColor=11151d" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/Built%20with-Tauri%20v2%20%2B%20Rust-8b5cf6?style=flat-square&labelColor=11151d" alt="Tauri v2 + Rust" />
  <img src="https://img.shields.io/badge/License-MIT-0ea5e9?style=flat-square&labelColor=11151d" alt="MIT License" />
</p>

<p align="center">
  Gestor de escritorio modular para <strong>OptiScaler v10</strong> y mods de upscaling y frame-generation (DLSS, XeSS, FSR3/XeFG) en <strong>Windows 11</strong> y <strong>Linux / SteamOS / Proton</strong>.<br />
  Diseñado para instalar, configurar y actualizar componentes en juegos single-player de forma limpia y reversible.
</p>

---

## Características principales

### Games / Install
- Biblioteca visual con buscador, soporte *drag & drop*, carátulas personalizadas y extracción automática de iconos.
- Detección inteligente de ejecutables (incluyendo `Binaries/Win64`), búsqueda *case-insensitive* para Linux y recomendación automática de Proxy DLL (`dxgi.dll`, `winmm.dll`, `version.dll`, etc.).
- Presets rápidos (`Mínimo`, `Estándar`, `Full Stack`), actualización masiva desde caché y editor integrado de `OptiScaler.ini`.

### Downloads & Cache
- Catálogo modular (`sources.json`) con descargas directas desde GitHub Releases, progreso en tiempo real y notas de versión en Markdown.
- Soporte para canales de OptiScaler (*Nightly*, *Stable*, *cdozdil Fork*), `OptiScaler.dll` custom, repositorios propios (`custom_mods.json`) y GitHub PAT.
- Gestión de caché configurable, importación local y exportación de **Pack Portable**.

### Activity Log
- Consola en tiempo real con niveles (`INFO`, `OK`, `WARN`, `ERR`), contador de errores, copia al portapapeles e interfaz bilingüe (`ES` / `EN`).
- Registro automático de errores fatales en `crash.log`.

### Seguridad y Rollback
- Verificación de integridad `SHA-256`, respaldo automático en `_opti_backup/` y manifiesto `_opti_manifest.json` por juego.
- **Rollback automático** ante cualquier error durante la instalación y desinstalación limpia sin residuos.
- Detección preventiva de ReShade y sistemas Anti-Cheat antes de modificar la carpeta del juego.

---

## Instalación

Descarga el instalador para tu sistema desde la pestaña **[Releases](https://github.com/frostbane-dev/OptiDeck/releases)**:

- **Windows (x64):** instalador `.msi`, `-setup.exe` (NSIS) o ejecutable portable `optideck.exe`.
- **Linux / SteamOS (x64):** `.AppImage` (`chmod +x OptiDeck*.AppImage`) o paquete `.deb` (`sudo apt install ./OptiDeck*.deb`).
- **Verificación de integridad:** cada Release incluye su archivo `SHA256SUMS.txt` con los hashes SHA-256 de todos los instaladores y ejecutables.

---

## Uso rápido

1. Abre **Downloads & Cache** y descarga los componentes recomendados.
2. En **Games**, añade o arrastra la carpeta del juego que quieras configurar.
3. Revisa el **Proxy DLL** sugerido, selecciona un preset o los mods deseados y pulsa **Instalar**.
4. *(Linux / Proton)* Copia el parámetro de lanzamiento desde el botón integrado y pégalo en las propiedades del juego en Steam:
   ```bash
   WINEDLLOVERRIDES="<proxy>=n,b" %command%
   ```

> **Aviso importante:** Usa OptiDeck únicamente en juegos **single-player / offline**; nunca lo utilices en títulos multijugador con sistemas Anti-Cheat.

---

## Compilar desde código fuente

Requisitos: **Node.js 20+**, **Rust 1.77.2+** y dependencias de WebKitGTK/Tauri en Linux.

```bash
npm install
npm run tauri dev
npm run tauri build
```
