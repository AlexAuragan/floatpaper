#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
if [[ -x "$root/floatpaper-gui" && -x "$root/floatpaper" ]]; then
    bin="$root/floatpaper-gui"
elif [[ -x "$root/target/release/floatpaper-gui" && -x "$root/target/release/floatpaper" ]]; then
    bin="$root/target/release/floatpaper-gui"
else
    echo "Build both Floatpaper binaries or extract the release bundle first." >&2
    exit 1
fi
# Keep Desktop Entry Exec escaping simple and reject ambiguous paths.
if [[ "$bin" == *['"\`$%']* || "$bin" == *$'\n'* || "$bin" == *$'\r'* ]]; then
    echo "Launcher path contains unsupported characters." >&2
    exit 1
fi
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p -- "$apps"
dest="$apps/floatpaper.desktop"
if [[ -e "$dest" || -L "$dest" ]]; then
    echo "Launcher already exists: $dest (remove it yourself to replace it)." >&2
    exit 1
fi
(
    set -o noclobber
    printf '[Desktop Entry]\nType=Application\nName=Floatpaper\nComment=Browse and export wallpapers\nExec="%s"\nTerminal=false\nCategories=Graphics;Utility;\n' "$bin" > "$dest"
)
printf 'Installed %s\n' "$dest"
