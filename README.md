<div align="center">

<img src="assets/gemdex-logo.png?v=2" alt="GemDex Logo" width="120" />

# GemDex

**Ultra-lightweight edge utility drawer for Windows. Pure Rust. Under 35 MB RAM.**

![Pure Rust](https://img.shields.io/badge/Rust-Pure_Rust-FF1F1F?style=flat-square&logo=rust&logoColor=white&labelColor=141414)
![Windows](https://img.shields.io/badge/Platform-Windows-FF1F1F?style=flat-square&logo=windows&logoColor=white&labelColor=141414)
![MIT License](https://img.shields.io/badge/License-MIT-FF1F1F?style=flat-square&labelColor=141414)
![RAM](https://img.shields.io/badge/Idle_RAM-%3C_35_MB-FF1F1F?style=flat-square&labelColor=141414)

**[Live Site](https://gemdex.pages.dev)** · **[Direct Download](https://github.com/SpandanBiswaz/GemDex/releases/latest/download/gemdex.exe)** · **[Issues](https://github.com/SpandanBiswaz/GemDex/issues)**

</div>

---

## Why GemDex?

| | **GemDex** | Typical Electron / Tauri Utilities |
| :--- | :--- | :--- |
| **UI Stack** | Pure Rust (`egui` / `eframe` + DWM Acrylic) | WebView2 / Chromium / Node.js |
| **Idle RAM** | **~20–35 MB** | 80–150+ MB |
| **WebView Overhead** | **Zero** | Full browser engine |
| **Window Behavior** | `WS_EX_TOOLWINDOW` (no taskbar / Alt+Tab clutter) | Often heavier overlay footprint |

## Features & Built-In Tools

- **Edge-Docked Handle:** Subtle always-on-top handle docked on the **right edge, 40% down** (`30%` idle opacity, `100%` on hover). Drag to snap to any screen edge (`Left`, `Right`, `Top`, `Bottom`) with persistence at `%APPDATA%/GemDex/config.json`.
- **Acrylic Slide-Out Drawer:** Dark matte charcoal (`#141414` / `#1A1A1A`) panel with razor-red (`#FF1F1F` / `#FF3D3D`) accents and smooth **~180 ms ease-out cubic** slide animation.
- **Translator:** Debounced HTTP translation via `ureq` (zero async runtime bloat).
- **Offline Calculator:** Instant math expression evaluation via `meval`.
- **Offline Time Converter:** Local timezone conversions via `chrono` + `chrono-tz`.
- **System Integration:** Tray icon menu (*Reset Position*, *Launch at Startup*, *Quit*) and silent `HKCU` Windows auto-launch.

## Quick Start & Deploy

```powershell
# Run in debug mode (Windows)
cargo run

# Build optimized release binary (held until v0.1.0 release prep)
cargo build --release
```

<details>
<summary><strong>Landing Page Deployment (Cloudflare Pages)</strong></summary>

The single-file static website lives in `site/index.html` and is live at [https://gemdex.pages.dev](https://gemdex.pages.dev).

```powershell
npx wrangler pages deploy site --project-name=gemdex
```

</details>

## Roadmap

- [x] Base Rust scaffold, charcoal/razor-red theme, 4-pointed star logo, MIT license
- [x] Redesigned single-page landing site ([https://gemdex.pages.dev](https://gemdex.pages.dev))
- [x] Wire up compact 8-tool suite (Translator, Calc, Time, Units, Scratchpad, Clipboard Pins, Text Utils, Color Picker & Timer) & edge handle
- [ ] Cropped `.ico` app/tray icon & first `v0.1.0` GitHub Release (`gemdex.exe`)

---

<div align="center">
  <sub><a href="LICENSE">MIT License</a> © 2026 Spandan Biswas</sub>
</div>
