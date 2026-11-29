# Floatpaper

A lightweight, programmable animated wallpaper engine for Wayland (Hyprland) and Windows, written in Rust and WGSL.

Build layered scenes from TOML: geometric shapes, SVGs, animated text, live system information, audio-reactive visuals and custom shaders. Run them directly on your desktop or export seamless MP4 loops.

## Install (Linux x64 release)

Extract the release archive and run:

```bash
bash scripts/install-linux.sh
```

The installer copies the engine, GUI, scenes and assets to `$XDG_DATA_HOME/floatpaper` (default `~/.local/share/floatpaper`), links both executables into `~/.local/bin`, and registers a desktop launcher. Ensure `~/.local/bin` is on your PATH. No root privileges needed. Existing installations are not overwritten: back up and move the old installation and links aside before reinstalling.

A compatible Wayland compositor supporting layer-shell and graphics drivers are required. FFmpeg is optional for export; mpvpaper is optional for video playback. Prebuilt binaries require compatible system libraries.

## Install (Arch Linux from source)

```bash
sudo pacman -S --needed rust base-devel pkgconf wayland vulkan-icd-loader libxkbcommon mesa
git clone https://github.com/AlexAuragan/floatpaper.git
cd floatpaper
bash scripts/install-linux.sh --from-source
```

Install the Vulkan driver for your GPU if needed.

## Install (Windows x64)

From a reviewed source checkout, in PowerShell:

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts/install-windows.ps1 -FromSource
```

For a prebuilt Windows ZIP, extract the complete archive and run the same command without `-FromSource`. The installer defaults to `%LOCALAPPDATA%\Floatpaper`, adds it to the user PATH, and checks FFmpeg with libx264 (optional `-SkipFFmpeg`). Source builds also need Rust MSVC and C++ Build Tools; the installer detects or installs them through WinGet. Reopen your terminal after installation. Rerun the installer to upgrade; modified scene files are preserved. For installations created before manifest support, use `-AdoptLegacy` once. To uninstall, run the installed `scripts/uninstall-windows.ps1` with PowerShell. See [Windows documentation](docs/windows.md).

## Graphical wallpaper browser

Build from a checkout with:

```sh
cargo build --release --locked
cargo build --release --locked --manifest-path gui/Cargo.toml --target-dir target
```

Launch `target/release/floatpaper-gui` (or `floatpaper-gui.exe` on Windows). The Windows installer and release bundles include both executables. The browser discovers one entry per scene family, shares the family preview, selects a variant, and delegates playback and exports to the existing CLI. Generate missing gallery images using the Bash commands in [wallpapers/README.md](wallpapers/README.md). The GUI does not automatically authorize scene commands. The Stop button requests graceful shutdown of the controlled wallpaper in the current session. Switching GUI-started scenes waits for the previous renderer to exit. Linux mpvpaper playback remains outside this IPC protocol.

On Windows the default per-user installer also creates a Floatpaper Start menu shortcut (use `-NoShortcut` to skip). On Linux run `bash scripts/install-linux-launcher.sh` from a built checkout or extracted release to register the desktop launcher. Keep the bundle in place; remove `~/.local/share/applications/floatpaper.desktop` (or the corresponding XDG data directory entry) to unregister it.

## Wallpaper gallery

Download the ready-to-use native 4K PNGs from [wallpapers/](wallpapers/), or browse the shared scene previews below. Each family can have several interactive or static variants.

| | | |
|---|---|---|
| [![ascii ocean](scenes/ascii_ocean/preview.png)](wallpapers/ascii_ocean.png) | [![audio reactive](scenes/audio_reactive/preview.png)](wallpapers/audio_reactive.png) | [![circles of death](scenes/circles_of_death/preview.png)](wallpapers/circles_of_death.png) |
| [![crystallized](scenes/crystallized/preview.png)](wallpapers/crystallized.png) | [![cutout](scenes/cutout/preview.png)](wallpapers/cutout.png) | [![minimal](scenes/minimal/preview.png)](wallpapers/minimal.png) |
| [![outer wilds](scenes/outer_wilds/preview.png)](wallpapers/outer_wilds.png) | [![png gradients](scenes/png_gradients/preview.png)](wallpapers/png_gradients.png) | [![pure black](scenes/pure_black/preview.png)](wallpapers/pure_black.png) |
| [![shader lab](scenes/shader_lab/preview.png)](wallpapers/shader_lab.png) | [![sistine](scenes/sistine/preview.png)](wallpapers/sistine.png) | [![spaceship](scenes/spaceship/preview.png)](wallpapers/spaceship.png) |
| [![sweet and wicked](scenes/sweet_and_wicked/preview.png)](wallpapers/sweet_and_wicked.png) |  |  |

## Run

From any working directory after installation, use the scene's TOML filename directly.

**Linux (Bash):**

```bash
floatpaper-gui
floatpaper preview spaceship.toml
floatpaper live spaceship.toml
floatpaper live spaceship.toml --output DP-1
```

**Windows (PowerShell):**

```powershell
floatpaper-gui.exe
floatpaper preview spaceship.toml
floatpaper live spaceship.toml
floatpaper live spaceship.toml --output primary
floatpaper live spaceship.toml --output DISPLAY2
```

Explicit paths such as `./scenes/spaceship/spaceship.toml` still work for development and custom scenes. Bare names search the bundled scene families; use an explicit path if a name is ambiguous.

Edit the scene while running to hot-reload it. Use `floatpaper pause`, `resume`, `toggle`, `status` or `stop` to control a live wallpaper.

## Examples

| Scene | Demonstrates |
|---|---|
| [circles_of_death](scenes/circles_of_death/circles_of_death.toml) | Crimson battlefield, rotating cog and procedural snowfall |
| [outer_wilds](scenes/outer_wilds/outer_wilds.toml) | Quiet rotating planet, campfire, drifting smoke and stars |
| [png_gradients](scenes/png_gradients/png_gradients.toml) | Native PNG sprites and linear/radial gradients |
| [crystallized](scenes/crystallized/crystallized.toml) | Layered crystal cavern, procedural materials and floating diamond emblem |
| [minimal](scenes/minimal/minimal.toml) | Basic shapes and animation |
| [pure_black](scenes/pure_black/pure_black.toml) | Layered effects |
| [cutout](scenes/cutout/cutout.toml) | Cutouts, grids and glitch |
| [cutout_reactive](scenes/cutout/cutout_reactive.toml) | Kick-driven glitch accents |
| [pure_black_reactive](scenes/pure_black/pure_black_reactive.toml) | Kick-driven glitch and bass-driven motion/rotation |
| [spaceship](scenes/spaceship/spaceship.toml) | Standalone sci-fi flight HUD; suitable for video export |
| [spaceship_reactive](scenes/spaceship/spaceship_reactive.toml) | Live ASCII telemetry, output volume and reactive orbital glow |
| [audio_reactive](scenes/audio_reactive/audio_reactive.toml) | Audio-driven glow, glitch, rotation and spectrum |

On Linux, for the reactive spacecraft, install `wireplumber` for `wpctl` (PipeWire output volume) and `libpulse` for audio capture:

```sh
floatpaper trust spaceship_reactive.toml
floatpaper preview spaceship_reactive.toml
floatpaper live spaceship_reactive.toml
```

The standalone `spaceship.toml` requires no command trust or audio capture and can be exported to MP4 for playback on other platforms. Floatpaper also supports native Windows desktop playback.

**Only trust scenes and scripts you have reviewed.** Commands run with your user permissions. Trust is stored per canonical scene path and exact command names/arguments; changed declarations require reauthorization. Scripts and programs invoked by an approved command are not pinned or sandboxed. Use `floatpaper untrust <scene>` to revoke approval, then restart or reload the running scene. Without trust, command text uses defaults.

On Windows use the native variant after reviewing its command declarations:

```powershell
floatpaper trust spaceship_reactive_windows.toml
floatpaper live spaceship_reactive_windows.toml
```

## Audio reactivity (optional)

On Linux, install `libpulse` for `parec` and use a running PulseAudio-compatible server (such as PipeWire with pipewire-pulse).

```sh
floatpaper preview audio_reactive.toml
floatpaper live audio_reactive.toml
```

Playback audio is captured when the scene sets `[audio] enabled = true`. It is processed locally, not recorded to disk. Audio-reactive properties and spectrum bars are described in the reference.

## Video export (optional)

Install FFmpeg with libx264 for export. Linux playback requires mpvpaper (AUR); Windows playback uses native Media Foundation. Windows native repeat may exhibit a small loop-boundary stutter.

```sh
floatpaper export pure_black.toml -o wallpaper.mp4
floatpaper play wallpaper.mp4
```

MP4 cannot display live command output or audio reactivity; export warns and uses base parameters and text defaults. For a native still image without FFmpeg, use `floatpaper screenshot sistine.toml -o wallpaper.png --width 3840 --height 2160`.

## Repository layout

```
assets/
  shaders/       Shared built-in and custom WGSL effects
  scripts/       Shared telemetry and audio helpers
assets/materials/ Reusable surface/material effects
scenes/
  outer_wilds/
    outer_wilds.toml
    assets/      Planet artwork and scene-specific WGSL
  spaceship/
    spaceship.toml
    spaceship_reactive.toml
    assets/      Artwork and spacecraft HUD script
```

Each scene family owns its TOML variants and private assets. Relative paths resolve from the individual TOML file. If migrating an existing checkout, update wallpaper launch commands to the new paths and reauthorize moved command-enabled scenes after reviewing their scripts.

## Documentation

- [Scene format, shaders, runtime controls and performance options](docs/REFERENCE.md)
- [Shader library, variant previews and technique references](docs/shaders.md)
- `floatpaper --help` and `floatpaper <command> --help`

License: [MIT](LICENSE).

## Platform development

Windows supports native preview, desktop wallpaper, audio reactivity, runtime controls, trusted commands, MP4 export and native video playback. See [Windows documentation](docs/windows.md) for validation details and limitations.
