"""Render the scene gallery using the built Floatpaper CLI, on Windows or Linux."""
import argparse
import os
from pathlib import Path
import subprocess

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    root = Path(__file__).resolve().parent.parent
    parser.add_argument("--exe", type=Path, default=root / "target" / "release" / ("floatpaper.exe" if os.name == "nt" else "floatpaper"))
    parser.add_argument("--time", type=float, default=0.0)
    parser.add_argument("--overwrite", action="store_true")
    args = parser.parse_args()
    exe = args.exe.resolve()
    if not exe.is_file():
        parser.error(f"Build Floatpaper first: {exe}")
    wallpapers = root / "wallpapers"
    wallpapers.mkdir(exist_ok=True)
    for scene in sorted((root / "scenes").glob("*/*.toml")):
        # A family can contain multiple TOML variants. Never overwrite another variant.
        preview = scene.with_name(scene.stem + ".preview.png")
        full = wallpapers / (scene.stem + ".png")
        for output, width, height in ((preview, 640, 360), (full, 3840, 2160)):
            if output.exists() and not args.overwrite:
                print(f"Skipping existing {output}", flush=True)
                continue
            command = [str(exe), "screenshot", str(scene), "-o", str(output),
                       "--width", str(width), "--height", str(height), "--time", str(args.time)]
            if args.overwrite:
                command.append("--overwrite")
            subprocess.run(command, check=True)

if __name__ == "__main__":
    main()
