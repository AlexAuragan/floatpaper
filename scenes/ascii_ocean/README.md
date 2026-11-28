# ASCII Ocean

A procedural character-cell seascape. The shader draws original 5×7 bitmap glyphs on a fixed grid, including the sailboat, stars, moon and waves. No font or external images are needed.

The ocean uses perspective-projected travelling wave interference. The boat samples a shared swell at its center and across its keel to derive vertical movement and roll. A foreground crest can cover the bottom of the hull. The animation uses integer harmonics of the 120-second scene loop.

Preview:

```sh
floatpaper preview scenes/ascii_ocean/ascii_ocean.toml
```

The first iteration uses an approximately 60-row grid at 1080p, a restrained navy/seafoam palette, and a single sailboat. GPU compilation and visual tuning are still required.
