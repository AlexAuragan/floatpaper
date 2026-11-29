# Static wallpapers

Generate 3840 × 2160 PNGs directly from the procedural renderer, not by upscaling thumbnails.

From a checkout with a working GPU, using Bash:

```bash
cargo build --release --locked --bin floatpaper
(
    set -e
    shopt -s nullglob
    mkdir -p wallpapers

    for dir in scenes/*/; do
        family=${dir%/}
        family=${family##*/}
        scene="$dir$family.toml"
        if [[ ! -f "$scene" ]]; then
            variants=("$dir"*.toml)
            (( ${#variants[@]} > 0 )) || continue
            scene="${variants[0]}"
        fi

        [[ -f "${dir}preview.png" ]] ||
            ./target/release/floatpaper screenshot "$scene" -o "${dir}preview.png" --width 640 --height 360

        [[ -f "wallpapers/$family.png" ]] ||
            ./target/release/floatpaper screenshot "$scene" -o "wallpapers/$family.png" --width 3840 --height 2160
    done
)
```

Each scene family gets a shared 640 × 360 `preview.png` next to its TOML files and a 4K `<family>.png` in this directory. The family-named TOML is the representative scene; if absent, the first TOML alphabetically is used. Existing images are skipped. Offline renders use default command text and no live audio input. Windows users receive these images in the release bundle and do not need Bash or Python.
