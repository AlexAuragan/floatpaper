# ASCII Ocean

The scene is authored in `ascii_ocean.toml`. The moon, stars, seabirds, sailboat and sailor are native Floatpaper text shapes; the glow is a native radial gradient. Animation frames are ordinary text sequences. No engine changes or external assets are required.

- Edit the ship and moon anchors to move them. For the ship, also update both effect offsets; for the moon, update the sea effect's reflection coordinate (rotation).
- Edit text art, colors, sizes, native bird motion and sequence frames directly in TOML.
- The sailor uses leading spaces on a shared 33-column layout to align with the right side of the boat. Its vertical anchor offset controls foot placement.
- `assets/sea.wgsl` draws only the procedural water, reflection and foam.
- `assets/buoyancy.wgsl` transforms and clips the already-rendered boat/sailor layer. It does not draw any glyphs.
- The two effects share the same swell function. The loop remains 120 seconds.

The engine's default monospace font rasterizer replaces the original custom bitmap font for all objects except waves. The native bird paths use sinusoidal altitude variation rather than the previous per-crossing random waypoints. A native background-colored block-character text silhouette masks the sea inside the sail and hull; update it alongside the outline when changing the geometry. Visual calibration of the font-dependent deck alignment and shader compilation requires a Floatpaper preview.

```sh
floatpaper preview scenes/ascii_ocean/ascii_ocean.toml
```

## Reactive variant

```sh
floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

The reactive variant adds a native ASCII stereo and three drifting Unicode music notes to the boat layer. Each note starts with zero opacity and uses native audio modulation (volume, mid or treble). Notes fade back out when playback stops. Edit the drawings, colors, drift, attack, decay and opacity directly in the reactive TOML. No additional shader or engine changes. Audio capture requires `parec` and a PulseAudio-compatible playback monitor; offline export has no live audio input. The original non-reactive scene is unchanged.


### Local day cycle (reactive variant)

The reactive scene invokes an independent Rust clock through the ordinary trusted
command mechanism. Location and test settings live in
`assets/day_clock/config.toml`, owned by the helper. The helper prints one
integer in 0..359 degrees: 0 sunrise, 90 daytime apex, 180 sunset, 270 nighttime
apex. Actual sunrise/sunset are calculated offline; the moon remains opposite
the sun. No Python, network, or astronomical dependency in Floatpaper itself.

```sh
cargo build --release --manifest-path scenes/ascii_ocean/assets/day_clock/Cargo.toml
cargo build --release
./target/release/floatpaper trust scenes/ascii_ocean/ascii_ocean_reactive.toml
./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

Test the helper by running `sh scenes/ascii_ocean/assets/day_clock/run.sh`.
For accelerated playback:

```sh
FLOATPAPER_DAY_TEST_SECONDS=120 FLOATPAPER_DAY_TEST_EPOCH=$(date +%s) \
  ./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

The helper is polled every 250 ms, not rebuilt at runtime. Its configuration
can also set test speed and start angle. Untrusted or failed commands use the
scene fallback (90 degrees). Polar day/night without alternating events is
not supported; golden-hour colors remain artistic.

### Windows

The static scene works unchanged. The Windows reactive variant uses the same Rust helper directly, without a POSIX shell. From the repository root:

```powershell
cargo build --release --locked --manifest-path scenes/ascii_ocean/assets/day_clock/Cargo.toml
.\scenes\ascii_ocean\assets\day_clock\target\release\day_clock.exe scenes/ascii_ocean/assets/day_clock/config.toml
.\target\release\floatpaper.exe trust scenes/ascii_ocean/ascii_ocean_reactive_windows.toml
.\target\release\floatpaper.exe preview scenes/ascii_ocean/ascii_ocean_reactive_windows.toml
```

For an accelerated day cycle, set `$env:FLOATPAPER_DAY_TEST_SECONDS = "120"` and `$env:FLOATPAPER_DAY_TEST_EPOCH = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds().ToString()` before launching Floatpaper. WASAPI supplies playback audio on Windows. The original Linux scene and launcher are unchanged. Windows reactive variant differs only in the helper command declaration.
