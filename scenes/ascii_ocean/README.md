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

The reactive scene invokes the native Rust `solar-clock` command through the
trusted command mechanism. It uses the offline `sunrise` crate. Set latitude
and longitude in `assets/day_clock.toml`, separate from the scene TOML.
No Python or network is required. The normal 120-second animation loop is
independent of the solar clock. Sunrise and sunset use actual astronomical
event times; the artistic orbit maps them to canonical 08:00 and 20:00 phases
and interpolates independently across day and night. The moon remains exactly
opposite the sun (not an astronomical lunar position).

```sh
cargo build --release
./target/release/floatpaper solar-clock scenes/ascii_ocean/assets/day_clock.toml
./target/release/floatpaper trust scenes/ascii_ocean/ascii_ocean_reactive.toml
./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

Re-trust the scene because its command declaration changed. To test a full
artistic day in two minutes starting at sunrise:

```sh
FLOATPAPER_DAY_TEST_SECONDS=120 FLOATPAPER_DAY_TEST_EPOCH=$(date +%s) \
  ./target/release/floatpaper preview scenes/ascii_ocean/ascii_ocean_reactive.toml
```

The same test settings can be set in the standalone clock TOML.
Clock updates are sampled every 250 ms. No clock runs during untrusted playback
or export; the configured 14:00 fallback is used. Locations without alternating
sunrise and sunset (polar day/night) currently report an error and use that
fallback rather than inventing event times. Golden-hour colors remain artistic,
not separately calculated twilight events.
