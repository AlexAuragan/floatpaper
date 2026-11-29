# Shader reference

Every shared effect is a native TOML `kind`; no `shader` path is needed. Materials are effects too, usually applied to a single layer. The source files live in [assets/shaders](../assets/shaders) and [assets/materials](../assets/materials). Scene-local shaders remain custom.

## Naming

The first algorithm has no numeric suffix. Additional numbered algorithms use _2, _3, etc. The original broad-band glitch remains `glitch`, digital macroblocks remain `glitch_2`, and analog interference is `glitch_3`. Fine signal tearing is a style of `glitch`, not a separate kind.

## Common arguments

All effects take these engine-level controls; only the spatial arguments listed in the individual sections affect that shader. Omitted controls use the defaults below, not the suggested example values.

| TOML argument | Default / range | Meaning |
|---|---|---|
| kind | required | Native effect name, or custom |
| intensity | 0.1; 0..100 | Base strength. Many shaders clamp the effective strength to 0..1, as noted below. |
| period | 10 seconds; 0.001..10000000 | Duration of one phase cycle. Looping scenes snap the cycle rate to a nonzero integer number of cycles per loop. A static shader ignores phase. |
| pulse | 0; 0..1 | Sinusoidally lowers base intensity from its maximum to intensity × (1 − pulse); uses period. |
| spacing | 48 unless specified below; positive | Shader-specific scale; usually physical pixels, not universally density or strength. |
| rotation | omitted (0° in most shaders) | Degrees. Positive angles follow screen coordinates (clockwise); blur uses two axes when omitted. Alias: orientation. |
| offset | [0, 0] | Shader-specific origin or center. Usually pixels, but some scene-local shaders and grass use normalized coordinates. |
| color | #000000ff | Hex sRGB color, converted to linear straight RGBA. Some shaders ignore its alpha. |
| audio | omitted | Adds a response-driven intensity contribution. Enable the scene audio analyzer first. |
| static | false | Author guarantee for custom/bundled shaders that they do not depend on phase, time, day clock or audio. Cannot combine with nonzero pulse or audio. Static inputs may be cached. Grid, CRT and blur already have automatic static classification. |
| shader | required only for custom | Path relative to the scene file. Invalid for native kinds. |
| continuous | true | Only native glitch: continuous displacement rather than periodic burst gating. |
| glitch_style | legacy | Only native glitch: legacy or fine. |

Effective strength before shader-specific clamping is base intensity × (1 − pulse/2 + pulse/2 × sin(2π × phase)), plus audio intensity × the shaped audio signal when configured (engine clamps that audio-modulated total to 0..100). The shader may clamp it further. Unsupported non-default arguments warn. Arguments not listed for a given shader below do not directly alter its spatial algorithm.

### Audio modulation

```toml
[audio]
enabled = true
sensitivity = 1.0
# Put the effects array at the scene root (before [audio]), or in a layer:
# { kind = "chromatic_aberration", intensity = 0.15, offset = [0, 200],
#   audio = { signal = "volume", intensity = 0.85, attack = 0.04, decay = 0.25 } }
```

| audio field | Meaning |
|---|---|
| signal | Analyzer signal, e.g. volume, bass, mid, treble, kick_strength or onset_strength. See [REFERENCE.md](REFERENCE.md) for the complete list. |
| intensity | Additive gain, default 0, −100..100. Negative values reduce the effect as audio increases. |
| attack | Rise smoothing in seconds, default 0.01. |
| decay | Fall smoothing in seconds, default 0.15. |
| power | Response exponent, default 1; larger values emphasize stronger signals. |
| logarithmic | Default true; boosts quiet input via logarithmic response. |

## Shared effects

### Chromatic aberration — chromatic_aberration

Source: [chromatic_aberration.wgsl](../assets/shaders/chromatic_aberration.wgsl). Three samples; radial RGB separation. Time-independent unless pulsed or audio-modulated.

- **intensity**: 0..1, clamped. Linearly scales channel displacement; values above 1 do nothing.
- **offset**: [x,y] in pixels from the viewport center. Moves the optical center; the channel separation is zero there. Positive x moves it right, positive y down. Moving the center outside the viewport can produce a much stronger, asymmetrical effect without changing intensity.

The displacement is calculated as `delta = p * r2 * clamp(strength, 0, 1) * 0.025`, where `p = uv − (0.5,0.5) − offset/resolution` and `r2 = (p.x × aspect)² + p.y²`. Along any fixed direction it grows cubically with distance from the optical center. Therefore doubling that distance multiplies the unconstrained displacement by eight. At large offsets, sample coordinates are clamped to the screen edges. Green stays in place, red samples +delta and blue −delta. Aspect ratio matters; offset is in actual pixels, so changing resolution changes its relative effect.

```toml
{ kind = "chromatic_aberration", intensity = 0.5, offset = [0, 0] }
# More pronounced asymmetric split (e.g. Sistine hands):
{ kind = "chromatic_aberration", intensity = 0.5, offset = [10, 600] }
```

Use offset to choose the location and spatial strength distribution, intensity to scale it or animate it. Spacing, rotation and color are unused.

### Glitch — glitch

Sources: [glitch.wgsl](../assets/shaders/glitch.wgsl), [glitch_fine.wgsl](../assets/shaders/glitch_fine.wgsl). Three samples, animated.

- **intensity**: 0..1; scales displacement and RGB split. Legacy max displacement 9% of viewport width, RGB split up to 0.9%; fine max 1.5% and 0.2% respectively (before multiplying by intensity/burst).
- **spacing**: band height in pixels, clamped to at least 1. Omit for 32 legacy bands or 216 fine lines across the viewport height (minimum one pixel). Fine tears span four lines.
- **rotation**: direction of displacement; 0 horizontal, 90 vertical. Band orientation rotates with it.
- **offset**: pixel shift of the band pattern, not the source geometry.
- **period**: pattern variation/burst cycle.
- **continuous**: true keeps displacement active and varies the pattern smoothly; false gates displacement with a periodic burst.
- **glitch_style**: legacy for broad interference, fine for sparse thin tears.

```toml
{ kind = "glitch", glitch_style = "fine", intensity = 0.12, spacing = 4, rotation = 90, period = 8 }
```

### Digital glitch — glitch_2

Source: [glitch_2.wgsl](../assets/shaders/glitch_2.wgsl). One source sample; no previous-frame feedback.

- **intensity**: 0..1; increases affected-block probability (up to 15%), horizontal shift (up to 8.5% of viewport width), channel shuffle and color quantization blend.
- **spacing**: macroblock height in pixels, minimum 4; width is three times height. Larger creates larger blocks.
- **period**: 64 discrete pattern ticks per cycle.

```toml
{ kind = "glitch_2", intensity = 0.6, spacing = 24, period = 8 }
```

### Analog glitch — glitch_3

Source: [glitch_3.wgsl](../assets/shaders/glitch_3.wgsl). Three samples; moving horizontal sync tear, line jitter and RGB drift.

- **intensity**: 0..1; scales jitter, moving tear displacement and RGB separation.
- **spacing**: scanline height in pixels, minimum 1. Controls random row grouping, not tear width.
- **period**: 96 jitter ticks per cycle; the broad tear sweeps three times per cycle, with internally timed bursts.

```toml
{ kind = "glitch_3", intensity = 0.15, spacing = 8, period = 48, pulse = 0.6 }
```

Neither numbered glitch variant reads rotation, offset, color, continuous or glitch_style. Use native glitch for directional interference.

### Noise — noise

Sources: [noise_fast.wgsl](../assets/shaders/noise_fast.wgsl) (default), [noise.wgsl](../assets/shaders/noise.wgsl) (legacy via FLOATPAPER_LEGACY_NOISE). Animated grayscale additive noise, alpha preserved.

- **intensity**: amplitude of additive linear RGB grain, not clamped to 1 internally; output RGB clamps to 0..alpha. Large values rapidly clip.
- **spacing**: pixel grain pitch, default 1, minimum 1. Larger makes blockier grain.
- **offset**: grain lattice origin in pixels.
- **period**: 256 smoothly interpolated hash frames per cycle.

```toml
{ kind = "noise", intensity = 0.02, spacing = 1, period = 12 }
```

### Film grain — film_grain

Source: [film_grain.wgsl](../assets/shaders/film_grain.wgsl). One sample; luminance-dependent grain, alpha preserved.

- **intensity**: 0..1; small additive grain (fixed 0.055 factor), strongest in midtones and zero at pure black/white.
- **spacing**: grain cell size in pixels, minimum 1; specify 1 for photographic fine grain (engine default 48 is coarse).
- **period**: 120 discrete hash frames per cycle.

```toml
{ kind = "film_grain", intensity = 0.65, spacing = 1, period = 4 }
```

### CRT — crt

Source: [crt.wgsl](../assets/shaders/crt.wgsl). Static curvature, scanlines and vignette; one sample.

- **intensity**: 0..1; simultaneously scales all three effects. Max scanline darkening 32%, vignette factor up to 35%, curvature coefficient 0.045.
- **spacing**: scanline pitch in physical pixels, default 3, minimum 1.
- **rotation**: scanline angle in degrees.
- **offset**: scanline origin in pixels; does not move the lens curvature or vignette center.

```toml
{ kind = "crt", intensity = 0.4, spacing = 6 }
```

### Blur — blur

Source: [blur.wgsl](../assets/shaders/blur.wgsl). Gaussian-style five-tap filter per pass.

- **intensity**: sample step in pixels (not capped at 1). Farthest tap is 3.230769 × intensity pixels away in each direction.
- **rotation**: explicit angle gives a single directional pass; omit for horizontal and vertical passes.

```toml
{ kind = "blur", intensity = 2 }
# Directional blur:
{ kind = "blur", intensity = 2, rotation = 45 }
```

Spacing is not the blur radius.

### Grid — grid

Source: [grid.wgsl](../assets/shaders/grid.wgsl). Static anti-aliased overlay, limited to source coverage.

- **intensity**: ink blend strength; per-pixel blend clamps to 0..1. Values above 1 can further strengthen faint lines.
- **spacing**: minor line pitch in pixels, default 48. Major lines every four cells.
- **rotation**: grid angle.
- **offset**: grid origin relative to screen center in pixels.
- **color**: ink RGB, alpha multiplies blend strength.

```toml
{ kind = "grid", intensity = 1, spacing = 40, rotation = -1.5, offset = [70, 210], color = "#000000" }
```

### Vignette — vignette

Source: [vignette.wgsl](../assets/shaders/vignette.wgsl). Static edge darkening.

- **intensity**: 0..1; scales the darkening from a fixed centered radial mask. The mask is in UV space and begins at squared radius 0.1, reaching full at 1.7. No size or center control.

```toml
{ kind = "vignette", intensity = 0.6 }
```

### Fog — fog

Source: [fog.wgsl](../assets/shaders/fog.wgsl). Domain-warped drifting cloud overlay; one source sample. Can add alpha to transparent regions.

- **intensity**: multiplies fog opacity before final 0..1 clamp; not independently capped at 1.
- **spacing**: cloud scale in pixels, minimum 16; larger produces broader clouds.
- **rotation**: cloud coordinate orientation in degrees.
- **color**: tint; alpha multiplies opacity.
- **period**: one periodic cloud-drift cycle.

```toml
{ kind = "fog", intensity = 0.35, spacing = 260, rotation = -18, color = "#6f829f", period = 16 }
```

### Snow — snow

Source: [snow.wgsl](../assets/shaders/snow.wgsl). Three procedural flake strata; one source sample. Can add alpha to transparent areas.

- **intensity**: multiplies combined flake opacity before final 0..1 clamp.
- **spacing**: density/size scale (48 / max(spacing,12)), not literal flake spacing in pixels. Larger means fewer, larger flakes; it also changes their screen travel speed at fixed period.
- **rotation**: wind shear, tan(angle) clamped to ±0.8; changes fall direction, not particle sprite rotation.
- **color**: snow tint; alpha multiplies opacity.
- **period**: one repeating travel cycle; smaller values accelerate fall and flutter.

```toml
{ kind = "snow", intensity = 0.65, spacing = 48, rotation = -18, color = "#999093", period = 24 }
```

## Materials

Materials are native effects with sources in [assets/materials](../assets/materials). These preserve input alpha. Use isolated layers if only one object should receive material shading.

### Atmosphere — atmosphere

[Source](../assets/materials/atmosphere.wgsl). Edge-weighted drifting haze.

- **intensity**: 0..1, haze blend amount.
- **spacing**: cloud scale in pixels, minimum 16.
- **color**: haze tint RGB; alpha ignored.
- **period**: drift cycle.

### Contact shadow — contact_shadow

[Source](../assets/materials/contact_shadow.wgsl). Darkens inside alpha-mask edges, not cast shadows onto other layers. Static.

- **intensity**: 0..1, occlusion strength.
- **spacing**: alpha sampling radius in pixels, minimum 1.
- **rotation**: light/sample direction.

### Crystal — crystal

[Source](../assets/materials/crystal.wgsl). Optical bands, reflected highlights and edge shading on pre-faceted artwork. Static.

- **intensity**: 0..1, contrast/reflection blend.
- **spacing**: optical variation scale in pixels, minimum 8.
- **rotation**: light and band direction.
- **color**: reflected light RGB; alpha ignored.

### Grass — grass

[Source](../assets/materials/grass.wgsl). Textures only source pixels close to the selected grass fill color and mostly opaque.

- **intensity**: 0..1, material contrast.
- **spacing**: tuft scale in reference-height pixels (1080 reference), minimum 1.
- **rotation**: initial texture angle.
- **offset**: normalized screen center [x,y], NOT pixels.
- **color**: exact source grass fill used as a color mask, not an overlay tint; alpha ignored.
- **period**: one complete texture revolution; match the rotating sprite's period and initial angle to keep texture attached.

### Ground — ground

[Source](../assets/materials/ground.wgsl). Wind-scoured soil, dust and subtle worn-metal details; source luminance separates soil and dark metal. Static.

- **intensity**: 0..1, texture contrast and wear amount.
- **spacing**: texture scale in pixels, minimum 4.
- **rotation**: wind/ridge direction.
- **color**: dust tint RGB; alpha ignored.

### Stone — stone

[Source](../assets/materials/stone.wgsl). Static screen-space relief and reflected light.

- **intensity**: 0..1, material contrast and bounce light.
- **spacing**: coarse grain size in pixels, minimum 4.
- **rotation**: light direction.
- **offset**: reflected light center in pixels relative to screen center; moves the bounce highlight, not the stone grain.
- **color**: reflected light tint RGB; alpha ignored.

```toml
effects = [
  { kind = "stone", static = true, intensity = 0.55, spacing = 74, rotation = -135, color = "#24415b" },
  { kind = "contact_shadow", static = true, intensity = 0.5, spacing = 12, rotation = -135 },
]
```

Vignette, chromatic aberration, contact shadow, crystal, ground and stone are time-independent and may use static=true if there is no pulse/audio. Atmosphere and grass read phase and must not be marked static. Static layers still process animated inputs when required.

## Scene-specific custom shaders

Use `kind = "custom", shader = "assets/<name>.wgsl"` inside the corresponding scene directory. These shaders intentionally contain wallpaper-specific logic. The table lists arguments read by the implementation, including special units. The renderer also supplies resolution, effect phase, whole-loop phase, day phase, time and audio uniforms as applicable; a shader that only reads whole-loop phase does not change animation rate when its effect period changes. Intensity, pulse and audio only influence output if the shader reads strength.

| Scene / shader | Purpose and arguments |
|---|---|
| ASCII ocean / sea | Procedural ASCII waves and foam. intensity = glyph alpha (0..1); spacing = cell height at 1080p; offset = normalized boat/waterline pivot; rotation = normalized moon x (not degrees); color = wave/foam RGB; animation uses scene loop. |
| ASCII ocean / day_sea | Day/night water palette and moving reflection. Same intensity, spacing, offset and color as sea; reflection follows day_phase instead of rotation. |
| ASCII ocean / buoyancy | Rigid boat-layer heave, roll and waterline clipping. intensity = heave multiplier; offset = normalized waterline pivot; rotation = maximum roll in degrees; scene loop. Match the sea pivot. |
| ASCII ocean / day_boat_mask | Legacy day-colored boat mask and buoyancy transform; intensity = heave multiplier, offset = normalized waterline pivot, rotation = maximum roll; day_phase drives palette. |
| ASCII ocean / day_sky | Sky palette and golden hour; day_phase only. |
| ASCII ocean / day_birds | Day/night sprite tint; color = daytime RGB, night uses 18% of original RGB; day_phase controls blend. |
| ASCII ocean / day_tint | Lighting for native object fills; intensity = minimum night brightness (linear RGB, 0..1); day_phase blends to full brightness. |
| ASCII ocean / night_stars | Day/night visibility; day_phase controls fading. |
| Circles of Death / battle_sky | Animated battle sky; period controls effect phase. |
| Circles of Death / battle_snow | Legacy soft snowfall; intensity scales opacity, period controls travel cycle. |
| Crystallized / crystal_light | Animated cavern lighting; period controls phase. |
| Outer Wilds / outer_wilds_sky | Static interstellar dust; intensity controls haze strength. |
| Outer Wilds / outer_wilds_ambient | Ambient night lighting for foreground occluders; offset = normalized planet center, spacing = SVG quad height as viewport-height fraction, rotation = initial angle, period = planet revolution. |
| Outer Wilds / outer_wilds_campfire | Campfire light, river, smoke and particles; intensity = power (0..1); offset, spacing, rotation and period as ambient; additional motion follows whole scene loop. |
| Spaceship / flight_rays | Sparse converging flight streaks; intensity = streak alpha multiplier, period = travel cycle. |
| Sweet and Wicked / worlds | Graphic territories, fracture and fragments; scene loop and resolution only. |
| Sweet and Wicked / ribbon_frame | Inset ribbon and shared fracture; scene loop and resolution only. |

## Internal rendering shaders

Not selectable effect kinds; these do not accept TOML effect arguments directly.

| File | Role |
|---|---|
| common.wgsl | Shared EffectUniform, fullscreen vertex/fragment interface, source sampling, hashing and coordinate rotation. |
| geometry.wgsl | Native analytic shape and gradient rasterization, including cutout geometry. |
| sprite.wgsl | Sprite rasterization for SVG, PNG and text. |
| composite.wgsl | Layer compositing pass. |
| present.wgsl | Final color conversion/presentation. |

See [REFERENCE.md](REFERENCE.md) for shared uniform types, linear premultiplied RGBA, shader authoring, caching, fusion and profiling. Native bundled effects are embedded at compile time; scene-local custom shaders load from their scene-relative paths.

## Isolated previews

The fixtures in [examples/shader_lab](../examples/shader_lab) use identical geometry to compare the different algorithms. They are named shader_lab_chromatic_aberration, shader_lab_film_grain, shader_lab_fog, shader_lab_glitch_2, shader_lab_glitch_3 and shader_lab_snow.

## Technique references

These references informed the design; the WGSL implementations are original, not source ports.

- [KinoGlitch](https://github.com/keijiro/KinoGlitch): analog signal interference versus digital block corruption.
- [The Book of Shaders: Fractal Brownian Motion](https://thebookofshaders.com/13/): multiscale noise and domain warping.
- [SnowSystemThreeJS](https://github.com/achrefelouafi/SnowSystemThreeJS): wind, individual flutter and soft flakes.
- [GPU Gems 3: Practical Post-Process Depth of Field](https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-28-practical-post-process-depth-field): focus as a depth cue.
- [GPU Gems: Fire in the Vulcan Demo](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-6-fire-vulcan-demo): film grain as a finishing treatment.


