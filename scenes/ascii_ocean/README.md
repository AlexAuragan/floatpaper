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

The reactive scene uses a trusted command to supply a normalized day phase.
Build the updated engine, trust this scene, and preview. The normal 120-second
loop is independent of the day clock.

```sh
cargo build --release
./target/release/floatpaper trust scenes/ascii_ocean/ascii_ocean_reactive.toml
./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

To see a full day in two minutes starting at 08:00:

```sh
FLOATPAPER_DAY_TEST_SECONDS=120 FLOATPAPER_DAY_TEST_EPOCH=$(date +%s) \
  ./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

The same setting can be edited in `assets/day_clock.py`. No clock script runs
during untrusted playback or export; the configured 14:00 fallback is used.
Clock updates are sampled every 250 ms. Sun/moon centers cross the horizon
at 08:00 and 20:00, with exact half-cycle opposition. Native text and gradient
objects use the day orbit; sky/water shaders use the same clock phase.
