# Changelog

## 1.0.0

First cross-platform release candidate.

- Native Windows desktop wallpaper and preview alongside the Linux Wayland engine.
- Windows WASAPI and Linux playback-audio reactivity.
- Runtime pause, resume, status, toggle and graceful stop for controlled live instances; manual pause retains audio modulation.
- Native deterministic PNG export and seamless-loop MP4 export.
- Native Windows video wallpaper playback; external mpvpaper playback on Linux.
- Graphical wallpaper browser with scene variants, shared previews, output selection, live controls, export and persistent preferences.
- Nine curated scene-family previews and native 4K static wallpapers.
- Windows per-user installer, upgrade and manifest-based safe uninstaller, plus desktop launcher integration.
- Locked Rust dependencies for engine and GUI; automated Linux and Windows builds and packaging.

Known limitations: Windows native video repeat can have a small loop-boundary stutter; hardware video decoding is not guaranteed. Linux live rendering requires a compatible Wayland compositor. Linux mpvpaper playback is not controlled by the engine IPC. Trusted scene commands run with user privileges and are not sandboxed. Prebuilt Linux binaries require compatible system libraries.
