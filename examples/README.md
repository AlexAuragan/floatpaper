# Development scene fixtures

These scenes exercise individual engine features and are not part of the installed wallpaper collection.

- `minimal/`: minimal geometry and motion.
- `audio_reactive/`: audio energy and optional CAVA diagnostics.
- `png_gradients/`: native PNG and gradient rendering.
- `shader_lab/`: comparable geometry for individual shader effects.

From a source checkout, use an explicit path, for example:

```bash
floatpaper preview examples/shader_lab/shader_lab_glitch_2.toml
```

The production gallery and installer only include `scenes/` and its corresponding wallpapers.
