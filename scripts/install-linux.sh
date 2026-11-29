#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
dest="${XDG_DATA_HOME:-$HOME/.local/share}/floatpaper"
bin="$HOME/.local/bin"
case "${1:-}" in
    --from-source)
        cd "$root"
        cargo build --release --locked
        cargo build --release --locked --manifest-path gui/Cargo.toml --target-dir target
        cargo build --release --locked --manifest-path scenes/ascii_ocean/assets/day_clock/Cargo.toml --target-dir scenes/ascii_ocean/assets/day_clock/target
        build="$root/target/release"
        ;;
    "") build="$root" ;;
    *) echo "Usage: bash scripts/install-linux.sh [--from-source]" >&2; exit 1 ;;
esac
for file in floatpaper floatpaper-gui; do
    [[ -x "$build/$file" ]] || { echo "Missing $build/$file" >&2; exit 1; }
done
for path in "$dest" "$bin/floatpaper" "$bin/floatpaper-gui"; do
    if [[ -e "$path" || -L "$path" ]]; then
        echo "Existing installation or file: $path. Back it up and move it aside first." >&2
        exit 1
    fi
done
mkdir -p -- "$(dirname -- "$dest")" "$bin"
stage=$(mktemp -d "$(dirname -- "$dest")/.floatpaper-install.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cp -- "$build/floatpaper" "$build/floatpaper-gui" "$stage/"
for dir in assets materials scenes docs wallpapers; do
    mkdir -p "$stage/$dir"
    # Preserve the native day-clock helper but omit build caches.
    (cd "$root" && tar --exclude=target --exclude='*.mp4' -cf - "$dir") | (cd "$stage" && tar -xf -)
done
helper=scenes/ascii_ocean/assets/day_clock/target/release
mkdir -p "$stage/$helper"
cp -- "$root/$helper/day_clock" "$stage/$helper/"
mkdir -p "$stage/scripts"
cp -- "$root/scripts/install-linux-launcher.sh" "$root/scripts/install-linux.sh" "$stage/scripts/"
cp -- "$root/README.md" "$root/LICENSE" "$root/CHANGELOG.md" "$stage/"
"$stage/floatpaper" validate "$stage/scenes/spaceship/spaceship.toml"
mv -T --no-clobber -- "$stage" "$dest"
[[ ! -d "$stage" ]] || { echo "Installation destination already exists" >&2; exit 1; }
ln -s -- "$dest/floatpaper" "$bin/floatpaper"
ln -s -- "$dest/floatpaper-gui" "$bin/floatpaper-gui"
launcher="${XDG_DATA_HOME:-$HOME/.local/share}/applications/floatpaper.desktop"
if [[ -e "$launcher" || -L "$launcher" ]]; then
    printf 'Preserving existing launcher: %s\nRemove it and run the installed launcher script if it points to an old checkout.\n' "$launcher"
else
    bash "$dest/scripts/install-linux-launcher.sh"
fi
printf 'Installed Floatpaper at %s\nEnsure %s is on your PATH.\n' "$dest" "$bin"
