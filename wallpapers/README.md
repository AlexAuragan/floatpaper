# Static wallpapers

This directory is the high-resolution gallery. Generate 3840 × 2160 PNGs directly from the procedural renderer, not by upscaling thumbnails.

From a checkout with a working GPU:

```sh
cargo build --release --locked
python scripts/generate-wallpapers.py
```

Each scene variant gets a separate 640 × 360 image next to its TOML, named `<scene>.preview.png`, and a 4K PNG in this directory. The script skips existing files unless `--overwrite` is supplied. Use `--time` to choose an animation timestamp. Offline renders use default command text and no live audio input.
