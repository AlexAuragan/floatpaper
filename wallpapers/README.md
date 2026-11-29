# Static wallpapers

This directory is the high-resolution gallery. Generate 3840 × 2160 PNGs directly from the procedural renderer, not by upscaling thumbnails.

From a checkout with a working GPU:

```sh
cargo build --release --locked
python scripts/generate-wallpapers.py
```

Each scene family gets a shared 640 × 360 `preview.png` next to its TOML files and a 4K `<family>.png` in this directory. The family-named TOML is the representative scene; if absent, the first TOML alphabetically is used. The script skips existing files unless `--overwrite` is supplied. Use `--time` to choose an animation timestamp. Offline renders use default command text and no live audio input.
