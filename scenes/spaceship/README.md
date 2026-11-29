# Spaceship

The standalone `spaceship.toml` is platform-independent. The reactive scene uses trusted command sources for its navigation, systems and audio-link HUD panels, plus the existing audio-reactive rendering.

## Linux

```sh
floatpaper trust scenes/spaceship/spaceship_reactive.toml
floatpaper preview scenes/spaceship/spaceship_reactive.toml
```

## Windows

From the repository root, using Windows PowerShell:

```powershell
powershell.exe -NoProfile -NonInteractive -File scenes/spaceship/assets/spaceship_hud.ps1 nav
powershell.exe -NoProfile -NonInteractive -File scenes/spaceship/assets/spaceship_hud.ps1 core
powershell.exe -NoProfile -NonInteractive -File scenes/spaceship/assets/spaceship_hud.ps1 uplink
.\target\release\floatpaper.exe trust scenes/spaceship/spaceship_reactive_windows.toml
.\target\release\floatpaper.exe preview scenes/spaceship/spaceship_reactive_windows.toml
```

The Windows helper reads UTC time, CPU utilization, busiest GPU engine utilization, and default multimedia playback endpoint volume/mute. Unavailable readings display `--`; CPU package temperature is deliberately unavailable rather than substituting an unrelated ACPI sensor. GPU counters depend on driver support. Output is UTF-8. PowerShell startup and CIM queries may take longer than shell helpers, so Windows command timeouts are increased. The helper respects the machine's PowerShell execution policy; do not disable policy globally. Review scripts before trusting. No elevated privileges or external modules required. Windows variant retains the original scene's visuals and audio settings. Linux scene and helper remain unchanged. Runtime verification pending.
