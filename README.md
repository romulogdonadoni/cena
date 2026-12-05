# Cena

A desktop viewer and scene builder for **finished pixel-art sprites**. Cena never draws or
edits pixels: it loads sprites that were already rendered and finished by an art pipeline,
together with their maps (depth, normal, parts, materials, tone), and lets you compose rooms
with them on a 2:1 isometric grid, light them live and export the result.

The interface is in Portuguese (pt-BR).

## Install

Download and run the installer from the
[latest release](https://github.com/romulogdonadoni/cena/releases/latest)
(`Cena-win-Setup.exe`, Windows x64). The installed app checks this repository's releases,
downloads new versions in the background and installs them when you restart it.

## Features

- **Library** of packs (one folder per pack), with thumbnails and search; "open room" loads
  the scene the pack was exported with.
- **Composite by depth**, pixel for pixel: who is in front is decided per pixel from each
  sprite's depth map, outlines and object-on-object cast shadows are rebuilt when anything
  moves. The composite matches the art pipeline's own composite exactly (0 differing pixels).
- **Grid editing:** drag from the library, drag placed items, arrow keys, a move gizmo with
  axis arrows, plane handles and a free-move centre; height with Shift; floor/wall module
  pieces snap module by module; 4 rotations per object (each one rendered, not mirrored);
  undo, duplicate, delete, hide.
- **Scene toolbar** at the top of the Cena tab, as in Unity's Scene view: the map on screen,
  snap on/off with its step (1 to 16 grid steps, module pieces keep to their module), the floor
  grid on/off with its opacity, the lighting preset, object-on-object shadows and playing or
  stopping the animations.
- **Docking panels** (Cena, Biblioteca, Hierarquia, Inspetor, Luz): resize the splits, move
  tabs around, float a tab inside the window or drop it outside to get a native window.
  Double-click a tab's title (or Shift+Space over it) to maximize it, as in Unity; do it again
  to bring the layout back exactly as it was.
- **Hierarchy** with objects, floor/wall pieces and lights; filter, hide, frame, context menu.
- **Live lighting** from the normal maps that stays inside each material's palette: presets
  (standard, morning, noon, late afternoon, night), sun direction/height/intensity/color,
  ambient, glowing objects, point lights with their own shadows, and per-object settings in
  the inspector (light color, strength and reach of a lamp, cast shadows, receive scene light,
  animation speed).
- **Animated sprites** (a candle flame) whose glow follows the frames.
- **Maps view:** final, normal, depth, parts, materials, objects and cast shadow.
- Save/open scenes (`.cena.json`) and export PNG at 1x or 4x.

## Pack format

A pack is a folder:

```text
<pack>/pack.json                 camera, grid step, sprites, shadow maps and the original scene
<pack>/sprites/<id>.png          lit color
<pack>/sprites/<id>_shadow.png   the whole sprite as it looks inside another object's cast shadow
<pack>/sprites/<id>.bin          per pixel (h × w each): depth f32, core u8, normal f32×3,
                                 part i32, material i16, tone u8
<pack>/shadow_maps/<object>.bin  shadow map (f32 depth seen from the light)
```

`pack.json` describes the orthographic camera locked to the pixel grid (64 px per meter, 2:1),
each sprite's placement, materials (color ramp per tone, flags `emissive`, `metal`, `glass`,
`window`, light strength), light fixtures, rotations, animation frames and module family
(`floor`, `wall`, `door`). See `crates/cena/src/pack.rs` for the full schema.

## Command line

Without opening the window:

```text
cena compose <pack dir> <out.png> [--no-object-shadows]
cena light <pack dir> <out.png> [preset] [--sun-angle DEG --sun-height DEG] [--lit GAIN]
           [--point x,y,z] [--with Pack:sprite:x,y,z] [--anim FRAMES] [--bench RUNS]
```

Presets: `standard`, `morning`, `noon`, `late-afternoon`, `night`. With `--anim` and `--bench`,
`light` also times a full animation loop the way the app plays it.

Performance: the per-pixel work runs on every CPU core (`CENA_THREADS=1` forces one thread,
`CENA_PROFILE=1` prints the time of each compositing and lighting stage). While an animation
plays, each frame's composition, shadows and lit image are kept, so after one loop the frames
come from memory until the scene or the lighting changes.

## Build

Rust 1.95 or newer:

```text
cargo run --release -p cena
```

`crates/kit` is the design system the UI is built with (tokens, components, Lucide icons and
the Geist font, under the SIL Open Font License in `crates/kit/assets/fonts`).

Capture mode, for visual review: `CENA_LIBRARY=<library dir> CENA_CAPTURE=<out dir>` walks
through a list of screens, saves one image per screen and exits. Some screens play real
pointer and key input (a double-click on a tab title, for instance). It keeps its own throwaway
settings, so it never reads or writes the user's saved session.

## Release

`scripts/release.ps1` builds, packs with [Velopack](https://velopack.io) and publishes the
installer and update packages to this repository's releases (bump the version in
`crates/cena/Cargo.toml`, commit and push first). `-DryRun` packs without publishing.
Installed copies can be pointed at a local feed for testing with `CENA_UPDATE_SOURCE`.

## License

MIT, see [LICENSE](LICENSE).
