# Le Désespéré

Animated reinterpretation of Gustave Courbet's *Le Désespéré* (1843–1845).
Most of the face, including the forehead, nose, mouth and viewer-right eye,
fractures into noisy vertical strips. The viewer-left eye stays intact
as an anchor for the expression.

## Run

From the repository root:

```sh
floatpaper preview scenes/le_desespere/le_desespere.toml
floatpaper live scenes/le_desespere/le_desespere.toml
```

This scene is self-contained and requires no commands, audio capture, network
access or engine changes. Use an explicit path when testing an uninstalled
scene. The portrait fills the viewport while retaining its aspect ratio: wide screens
crop the top and bottom, while narrow screens crop the sides. The final
`portrait_cover.wgsl` effect reframes the already-sorted image, keeping the
eye protection and sort mask attached to the painting. Set its
`offset = [0.0, -1.0]` to favor the top, `[0.0, 0.0]` for center, or
`[0.0, 1.0]` to favor the bottom of the painting on wide screens.

To restore the letterboxed composition, replace that final effect with
`{ kind = "custom", shader = "assets/portrait_frame.wgsl", static = true }`.
Keep the sprite center and size unchanged for either fit mode.

## Tune

- `intensity` in the TOML controls sorted/original blending.
- `spacing` is the vertical sample-cell pitch at 1080p. Larger values
  create longer streaks; smaller ones create shorter ones.
- `offset = [12.0, 0.0]` controls strip width separately. The first value
  is the width in pixels at 1080p; increase it for thicker, blockier
  strips (try 18 or 24), or decrease it for finer strips (try 6 or 8).
  A zero/omitted width uses 12px. The second offset value is unused in the
  pixel-sort shader. The final cover zoom scales both streak dimensions.
- `period` controls the repeating noise cycle; each column independently
  updates 96–175 times per cycle, with randomized thresholds, interval
  offsets, chromatic fringe and occasional sort-direction reversals.
  The 24-second scene loop contains exactly three 8-second cycles.
- `sort_mask()` in `assets/pixel_sort.wgsl` controls the affected image regions.
- `low` and `high` in that shader control the luminance threshold range.
- The separate film grain effect can be removed for a completely undistorted
  image outside the sort region.

The shader performs a bounded stable histogram sort of 40 sample cells by
32 perceptual-luminance bins within contiguous eligible column intervals.
It is intentionally a coarse, GPU-friendly approximation of per-pixel sorting,
not a displacement shader or global unbounded sort.

## Artwork

Gustave Courbet (1819–1877), *Le Désespéré*, public-domain painting.
[Source reproduction on Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Gustave_Courbet_-_Le_D%C3%A9sesp%C3%A9r%C3%A9_(1843).jpg).
The supplied JPEG was converted to 1500 × 1228 RGB PNG without resizing
for Floatpaper's PNG sprite loader.

## Preview and verification

`preview.png` is a representative animation phase, rendered with the scene's
actual WGSL under a headless wgpu software adapter (with the portrait prepared
as a full-height sprite texture). The Floatpaper executable itself was not
run for this proof of concept. Real-time GPU performance depends on resolution
and hardware.
