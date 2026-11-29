# Windows support

## Architecture

The shared scene loader, renderer, sprite cache, effects, export pipeline, FFT analysis, playback clock and text-command scheduling remain at the root of src. Native platform services are selected through src/platform. Linux dependencies are Cargo target-specific; no new dependencies or lockfile changes are needed for this refactor.

The Linux implementations are moved, not replaced: Wayland desktop, PulseAudio-compatible capture, Unix IPC, POSIX process-group cancellation, command trust storage and Hyprland visibility keep their existing semantics.

## Current capability

| Command | Linux | Windows |
|---|---|---|
| validate | existing implementation | shared implementation, CI passing |
| export | existing implementation | shared implementation; FFmpeg with libx264, runtime verified |
| preview | existing Wayland backend | native Win32/WGPU preview, verified |
| live | existing Wayland backend | multi-monitor WorkerW attachment, verified |
| audio-test | parec | WASAPI loopback, verified |
| pause/resume/toggle/status/stop | Unix IPC | private named pipe, verified |
| trust/untrust | private POSIX store | current-user registry authorization, verified |
| play | mpvpaper | native Media Foundation Media Engine, verified |

Windows executes explicitly authorized scene commands in preview/live only; export remains deterministic. Export retains the existing deterministic defaults for command text and silence for audio. No security checks are relaxed.

## Verification

GitHub Actions builds and tests on ubuntu-latest and windows-latest, using cargo test --locked and cargo build --release --locked. The Windows-port branch triggers this workflow directly.

On Linux:
```sh
cargo test --locked
cargo build --release --locked
./target/release/floatpaper preview scenes/sistine/sistine.toml
```

On Windows (PowerShell, Rust stable MSVC toolchain, Visual Studio C++ build tools):
```powershell
cargo test --locked
cargo build --release --locked
.\target\release\floatpaper.exe validate scenes/sistine/sistine.toml
```

Windows preview (command text uses defaults; audio-reactive scenes use WASAPI loopback):
```powershell
.\target\release\floatpaper.exe preview scenes/sistine/sistine.toml
```

After installing an FFmpeg build with libx264 and confirming a working GPU:
```powershell
.\target\release\floatpaper.exe export scenes/sistine/sistine.toml -o smoke.mp4 --width 640 --height 360 --duration 1 --allow-non-loop
```

CI compilation does not prove GPU compatibility or Windows desktop integration.

## Remaining verification and known limitations

- Clean-machine dependency installation, hardware decoder utilization, power usage, mixed-GPU and mixed-DPI setups remain unmeasured or unverified.
- Native video repeat may have a small visible stutter; independent monitor players can diverge after suspension or hotplug.
- Explorer restart requires restarting Floatpaper. WorkerW is an undocumented convention; unsupported shell layouts fail explicitly.
- Scene commands execute with the user's permissions, not in a security sandbox. Trust matches canonical scene path and exact argv, not the content of scripts or executables. Review changed dependencies and assets before trusting them again.
- Installation upgrades are not transactional. Keep user scenes backed up; a legacy PATH entry is not automatically removed.

## Live wallpaper

```powershell
.\target\release\floatpaper.exe live scenes/sistine/sistine_reactive.toml --output primary
```

Omitting --output or passing --output all selects all connected monitors. --output primary selects the primary monitor; --output DISPLAY2 selects a named display (the full Windows device name is also accepted). Connected device names are printed at startup. A shared GPU device, animation clock, scene watcher and WASAPI capture feed separate renderers and surfaces per monitor. Monitor additions/removals and resolution changes are checked once per second. Mixed-GPU setups require all surfaces to be compatible with the selected adapter; incompatible surfaces fail explicitly. Multi-monitor rendering is verified; video monitor hotplug is verified. Procedural hotplug has not been separately confirmed. Ctrl-C stops the process and destroys its own child window. The backend recognizes both the legacy top-level WorkerW behind the icon host and the newer nested WorkerW under Progman, following SHELLDLL_DefView in sibling Z order (observed on Windows 11 26H2 build 26300.9974). It refuses unknown shell layouts rather than covering icons. For the nested layout, Floatpaper creates an opaque layered child of Progman, immediately below SHELLDLL_DefView and above WorkerW, rather than parenting into WorkerW itself. This follows the raised-desktop guidance shared by Microsoft engineers in [Lively issue #2074](https://github.com/lively-community/lively/issues/2074). On Windows 11 build 26300.9974, Vulkan initialized successfully but the wallpaper remained invisible; DirectX 12 displayed it correctly. Nested live mode therefore defaults to DirectX 12. Set WGPU_BACKEND=dx12 or WGPU_BACKEND=vulkan to override Windows desktop backend selection. Preview and legacy live mode retain automatic selection. Explorer restart or host changes stop the wallpaper with an error. No shell windows are hidden or destroyed. Audio and reload use the preview render loop. Command-backed text uses defaults until explicitly trusted. Windows live mode checks visible top-level windows every 250 ms and skips rendering on monitors fully covered by a borderless fullscreen window, or whose work area (excluding the taskbar) is covered by a maximized window (IsZoomed). Ordinary floating and partially snapped windows do not suspend rendering. Minimized, cloaked, shell and layered/transparent tool windows remain excluded. This is a conservative geometric heuristic, not a guarantee of actual compositor occlusion or exclusive fullscreen detection. Audio capture stops when no selected surface is visible, and resumes automatically. The shared animation clock continues during automatic suspension; manual pause remains independent. Set FLOATPAPER_DISABLE_FULLSCREEN_PAUSE=1 before launching live mode to disable all automatic visibility suspension (the existing variable name is retained for compatibility). Set FLOATPAPER_SUSPEND_ON_MAXIMIZE=0 to suspend only for true fullscreen windows. Preview is unaffected. Browser F11 fullscreen has been verified on Windows 11 26H2; maximized-window suspension is also verified. Runtime controls use a current-user/current-session named pipe; only one controlled live instance per session is supported. Preview is not controlled. Pause keeps the last frame visible, stops audio capture and freezes the shared animation clock and audio modulation; resume continues from that time. Stop requests graceful shutdown.

## Trusted commands on Windows

`floatpaper trust <scene>` authorizes the exact command names and argv at the canonical scene path. `floatpaper untrust <scene>` removes the authorization; restart or reload the running scene to apply revocation. Entries are stored as separate binary JSON registry values under `HKCU\Software\Floatpaper\TrustedScenes`, using case-preserving encoded paths. Windows user-profile permissions protect the hive; a process running as the same user can modify it. As on Linux, trust includes the programs/scripts invoked, not their content hashes. Only trust files and executables you control. Do not run elevated. Windows commands use native executables, not implicit shell interpretation; `.sh` helpers require a Windows port, and `.bat`/`.cmd` require an explicitly authorized interpreter. Output must be UTF-8, at most 16 KiB. Processes are created suspended and assigned to a kill-on-close Job Object before running, with explicit inherited handle lists. The shared scheduler cancels commands while manually paused or when all monitors are covered. No command execution occurs during export. Trusted command execution is runtime verified; process-tree cancellation under adversarial helper behavior has not been independently tested.

## Windows scene helpers

The non-reactive ASCII Ocean and Spaceship scenes require no platform-specific changes. Use the `*_reactive_windows.toml` variants for native command declarations on Windows. Build ASCII Ocean's Rust day-clock helper separately; Spaceship uses a Windows PowerShell helper with CIM telemetry and read-only Core Audio endpoint volume. CPU package temperature is not available through a reliable general unprivileged Windows API and remains `--`. See [ASCII Ocean](../scenes/ascii_ocean/README.md) and [Spaceship](../scenes/spaceship/README.md) for build, trust and test commands. Linux variants are unchanged. Both helpers are runtime verified.

Spaceship's Windows command declarations request PowerShell `-ExecutionPolicy RemoteSigned` per subprocess, avoiding persistent policy changes. The navigation helper was verified directly with this option; core and uplink were also verified after the working-directory fix. Reauthorize after command changes.

Windows command diagnostics capture stdout and stderr separately. Stderr is drained concurrently with stdout, retained up to 16 KiB, and included in exit/timeout errors; successful commands with stderr also log diagnostics. HUD text uses stdout only. This does not change the process-tree cancellation or authorization policy.

PowerShell can reject scripts resolved through a verbatim (`\\?\`) local working directory under RemoteSigned even when the normal local path succeeds. The Windows process backend now passes ordinary local drive paths to child processes where conversion is safe, retaining canonical paths for authorization and preserving UNC, long and normalization-sensitive paths. The original execution policy is retained. Runtime verified.

Spaceship Windows runtime verification: navigation clock, endpoint volume, CPU and GPU counters work after the working-directory normalization. CPU package temperature remains intentionally unsupported. The stderr regression test uses PowerShell inline commands rather than cmd.exe compound-command quoting; production execution is unchanged. ASCII Ocean runtime verification also passed.

## Native Windows video wallpaper

```powershell
.\target\release\floatpaper.exe play C:\Videos\wallpaper.mp4 --output primary
```

`play` uses the Windows Media Foundation Media Engine in HWND rendering mode, reusing the Explorer host and monitor selection from `live`. Videos are muted, loop through the native engine, and use centered aspect-ratio-preserving crop to fill each monitor. Use `--output all`, `primary`, or a printed `DISPLAYn` name. `pause`, `resume`, `toggle`, `status` and `stop` use the same private IPC endpoint as procedural live mode; only one controlled instance is allowed per session. Covered displays pause independently, including maximized windows by default; the existing visibility environment overrides apply. Display topology is reconciled once a second. Decoder selection is managed by Windows; only `--hwdec auto-safe` (default) or `auto` are accepted on Windows. Hardware decoding is possible but not guaranteed and may depend on installed codecs, GPU drivers and the file. Windows N may require the Media Feature Pack. Unlike procedural rendering, each monitor uses an independent player, so positions can diverge after per-monitor suspension or hotplug. Native repeat is enabled but gapless playback has not been measured or guaranteed. Layered Explorer compositing and H.264 playback are verified. A small visible loop-boundary stutter was observed even with a complete scene loop; gapless looping is not guaranteed. Hardware decoder utilization, power usage and other codecs have not been measured. No external mpv or FFmpeg installation is required for playback. Linux `play` remains unchanged.

ASCII Ocean reactive and Spaceship reactive have been verified on Windows; the Windows unit tests passed before introducing the new video backend (53 tests).

### Validate MP4 generation before playback

The existing cross-platform `export` command renders deterministic frames with WGPU and pipes RGBA pixels to FFmpeg with libx264. Windows needs an FFmpeg executable on PATH; no new export backend is required for this workflow. First check `ffmpeg -version` and `ffmpeg -encoders | Select-String libx264`. Then run a short smoke export from the repository root:

```powershell
.\target\release\floatpaper.exe export scenes/sistine/sistine.toml -o smoke.mp4 --width 640 --height 360 --fps 30 --duration 2 --allow-non-loop
```

The smoke test intentionally permits a partial loop; omit `--duration` and `--allow-non-loop` for a complete scene loop. Check the resulting MP4 before testing `play`. Live audio and command sources are not recorded: export uses deterministic defaults. Windows export is runtime verified.

## Windows installer checklist (future install script)

- Install or detect FFmpeg on PATH, including the `libx264` encoder, for MP4 export. Suggested WinGet command: `winget install --id Gyan.FFmpeg -e`. Refresh PATH for the current process or instruct the user to reopen their terminal. Verify with `ffmpeg -version` and `ffmpeg -encoders` (look for `libx264`). Missing FFmpeg was observed during the Windows export smoke test after successful GPU initialization.
- For source builds, detect Rust stable MSVC and Visual Studio C++ Build Tools; prebuilt releases should not require these. Build or package the ASCII Ocean day-clock executable if distributing that reactive scene.
- Native playback uses Media Foundation; Windows N may require the Media Feature Pack. Do not change system-wide PowerShell execution policy or automatically authorize scene commands.
- Prefer idempotent dependency checks and explicit errors. The installer is implemented; automatic dependency installation on a clean machine remains untested.

### Windows video validation results

User-confirmed: MP4 generation using FFmpeg after installation, and native Media Foundation playback of `smoke.mp4` on both monitors, work on Windows. Both players reported ready; maximized-window suspension and visibility transitions were observed. Manual video IPC controls and monitor hotplug during playback were subsequently verified. Complete-loop playback has a small visible stutter. Hardware decoder utilization is unmeasured.

## Windows installation and packaging

From a reviewed source checkout, run `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts/install-windows.ps1 -FromSource`. From an extracted prebuilt archive, omit `-FromSource`. The per-user destination defaults to `%LOCALAPPDATA%\Floatpaper`; `-InstallDir` selects another separate directory, `-NoPath` avoids modifying user PATH, and `-SkipFFmpeg` skips the optional export dependency. The script verifies the executable and validates Sistine after copying. Reopen the terminal to use the new PATH. If downloaded scripts are blocked, review their contents and origin before unblocking only the reviewed installer; do not change machine policy. No scene is automatically trusted. Windows N Media Feature Pack detection warns rather than enabling an OS feature. Close running Floatpaper before reinstalling. Identical assets are skipped; differing non-binary files cause an explicit conflict, including updated bundled assets and documentation. Use a new directory for upgrades with changed assets or back up existing files first. There is no automatic uninstall or in-place asset migration yet.

Build all three release binaries (engine, GUI and ASCII Ocean day-clock) before running `scripts/package-windows.ps1` in PowerShell. CI builds the helper, creates the x64 ZIP, extracts it, installs it into a temporary directory without PATH changes or FFmpeg installation, and validates the packaged scenes. This is a CI artifact, not an automatically published release. Installer and packaging were runtime verified, including prebuilt ZIP installation. Video-specific IPC and display hotplug passed; decode utilization remains unmeasured.

## Installation lifecycle

The source installer was verified by the user on Windows, including PATH and installed Sistine reactive live playback outside the checkout. New installs track file hashes in `.floatpaper-install.json`. Re-running the installer updates unchanged tracked files and preserves modified or untracked assets. Modified executables or maintenance scripts stop the upgrade explicitly. Obsolete tracked files remain until uninstall. For a pre-manifest installation, pass `-AdoptLegacy` once: matching files are registered, differing assets are preserved, and application binaries may be replaced. A pre-existing PATH entry is not claimed by the installer, even when adopting an old installation; remove that entry manually if desired. Uninstall with the installed `scripts/uninstall-windows.ps1` (supports `-WhatIf`); it removes only matching managed files and an installer-owned user PATH entry, preserving modified files, unknown files, trust records, directories and shared dependencies. Close Floatpaper first. Upgrades are not transactional; interrupted copying can require manual repair. The versioned CI archive is named `floatpaper-<version>-windows-x64.zip`. CI exercises clean installation, modified scene preservation, upgrade of an unchanged file and uninstall. Lifecycle tests passed on Windows PowerShell 5.1, including migration, upgrade, dry run, uninstall, ZIP packaging and prebuilt reinstall. GitHub Actions Linux/Windows checks were reported passing.

Windows PowerShell 5.1 compatibility: manifest replacement now uses a unique real backup filename instead of a null backup argument, and uninstall inspection hashes files directly through .NET so `-WhatIf` remains read-only without suppressing hash computation. CI includes an uninstall dry run. A failed prior upgrade can leave a newer maintenance script with an older manifest hash; back up the specific conflicting script outside the installation before retrying rather than overriding all ownership checks. Both fixes passed runtime verification.

## Tagged releases

The tagged-release workflow builds and tests Linux and Windows, verifies that the version tag matches the executable version, packages both x64 distributions, smoke-tests Windows installation and uninstall, and publishes both archives and SHA256SUMS.txt only after both matrix jobs succeed. To publish, update Cargo package version and lockfile, merge the reviewed changes into main, and push the matching v-prefixed tag. No tag has been created as part of this change. Linux binaries require compatible system libraries; clean-machine compatibility remains unverified.

The first cross-platform release is designated v1.0.0. Both the engine and GUI have committed lockfiles. Tagging and publishing require a green release candidate on main.
