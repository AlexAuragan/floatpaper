# Le Désespéré

Animated reinterpretation of Gustave Courbet's *Le Désespéré* (1843–1845).
Most of the face, including the forehead, nose, mouth and viewer-right eye,
fractures into noisy vertical spans that follow the painting’s color and
contrast. The viewer-left eye is protected from the sort as an anchor
for the expression.

## Run

From the repository root:

```sh
floatpaper preview scenes/le_desespere/le_desespere.toml
floatpaper live scenes/le_desespere/le_desespere.toml
```

This scene is self-contained and requires no commands, audio capture, network
access or engine changes. Use an explicit path when testing an uninstalled
scene. The current PNG size and centered position crop the painting to
fill a 16:9 viewport. If the sprite framing changes, update the matching
dimensions in `portrait_uv()` and `screen_uv()` so the mask stays aligned.

## Tune

- `intensity` controls sorted/original blending.
- `spacing` is the vertical sample-cell pitch, normalized to 1080p.
  Larger values allow longer streaks; smaller ones allow finer streaks.
- `offset = [12.0, 0.0]`: the first value controls the horizontal
  coherence of the animated noise. Larger values make neighboring columns
  behave more similarly. It no longer forces a fixed strip width.
  Zero uses the default of 12.
- The second offset value is the color tolerance. Zero uses the default
  of 0.22. Try 0.12 for stricter color boundaries or 0.35 to let spans
  cross stronger color transitions. This tolerance varies over time.
- `period` controls the repeating noise cycle (subject to Floatpaper's
  loop timing). Each noise anchor has independently randomized thresholds,
  interval offsets, chromatic fringe and occasional sort-direction reversals.
- `sort_mask()` in `assets/pixel_sort.wgsl` controls the affected image regions.
  `OUTER_EDGE_NOISE` and `EYE_EDGE_NOISE` control the irregularity of the
  feathered outer and inner contours respectively. The protected eye core
  remains excluded from the sort. Set either to zero for a smooth contour.
- `low` and `high` in that shader control the luminance threshold range.
- Global grain and chromatic aberration are separate from the sort; they
  can still affect pixels outside its mask.

The shader performs a bounded stable histogram sort of up to 40 sample
cells by 32 perceptual-luminance bins. A span ends at a mask boundary,
brightness threshold, or sufficiently strong color change between
adjacent original samples. Nearby columns are sampled independently but
share smoothly interpolated animation parameters. This keeps the GPU
work bounded without imposing fixed-width rectangular strips. It is not
a global two-dimensional connected-component sort.

## Artwork

Gustave Courbet (1819–1877), *Le Désespéré*, public-domain painting.
[Source reproduction on Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Gustave_Courbet_-_Le_D%C3%A9sesp%C3%A9r%C3%A9_(1843).jpg).
The supplied JPEG was converted to 1500 × 1228 RGB PNG without resizing
for Floatpaper's PNG sprite loader.

## Preview and verification

`wallpapers/le_desespere.png` is a native 3840 × 2160 frame rendered with the scene's
actual WGSL under a headless wgpu software adapter, using the configured sprite
geometry and both global effects. `preview.png` is the downscaled gallery thumbnail.
The Floatpaper executable itself was not run for this proof of concept. Real-time GPU performance depends on resolution
and hardware.
