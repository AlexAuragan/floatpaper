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
