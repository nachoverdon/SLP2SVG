# SLP2SVG

Convert a **Slippi** (Super Smash Bros. Melee) `.slp` replay into a self-contained, animated SVG.


## What the SVG shows

- **Full match, start to finish** — every gameplay frame, including the pre-game READY/GO countdown frames, looping at real-time 60 fps with a 3 second hold on the final frame before restarting.
- **Exact SlippiLab vector fighters** — character poses come from the real SlippiLab `.lab` vector packs (all 27 characters, including separate Ice Climbers follower rendering). Each frame uses the pack's exact SVG path for the current action state and state frame, with discrete SMIL transitions, proper facing, up-B/DamageFlyRoll rotation, shield circles and Fox/Falco shine rings. During death animations (including star KO) the fighter fades to transparent, stays hidden while dead, and returns on the angel platform during Rebirth/RebirthWait.
- **Accurate stages, six supported stages only** — Battlefield, Final Destination, Yoshi's Story, Dream Land, Pokémon Stadium (frozen layout) and Fountain of Dreams. Geometry matches SlippiLab's stage definitions. Fountain of Dreams' side platforms move over time from the replay's stage events, and Yoshi's Story's Randall moves along its per-frame path. **Any other stage fails with a clear unsupported-stage error instead of a fallback.**
- **Follow camera and offscreen magnifier** — the camera smoothly follows the visible fighters and zooms to keep them framed. When a visible fighter leaves the camera area, a magnifying-glass bubble appears at the screen edge showing that fighter's current pose with a directional pointer.
- **Projectiles and items** — Fox/Falco lasers, Dr. Mario's pills, fireballs, needles, eggs, turnips, Samus's projectiles and other projectile entries are drawn from the replay's item stream and move with their recorded positions. Cosmetic item entries with no useful visual (shadows, capes, the Fox/Falco blaster prop) are skipped.
- **Live player HUD** — Player name, character, live damage percent and stock count. Values animate in sync with the match using discrete SMIL steps.
- **Timeline and replay date** — a progress bar tracks the match duration, with the total duration label and the replay's date/time in small text at the bottom right.
- **Transparent and theme-aware** — the SVG has no opaque background; stage, HUD outlines and stock outlines adapt to `prefers-color-scheme` (light/dark). There is no replay chrome, match hash, frame count, footer, pulsing dot or movement trail.
- **Responsive sizing** — default width is 900px; any positive `--width` value is honored. Height defaults to the proportional 730×600 viewBox height.

The SVG uses only embedded SMIL animation and CSS, with no scripts or external resources.

## Requirements

- Rust 1.80 or newer (built with stable Rust 1.100)
- A Slippi `.slp` replay (Project Slippi / Slippi Launcher / Dolphin netplay)

The crate dependencies are `flate2` (for gzip-compressed SlippiLab packs) and `encoding_rs` (for CP932/Shift_JIS Slippi settings strings).

## Build and install

```bash
# Build the optimized binary at target/release/slp2svg
cargo build --release

# Optional: install it into ~/.cargo/bin
cargo install --path .
```

The SlippiLab character packs are bundled under `assets/slippilab/` (gzip-compressed `.lab.gz` files plus `action-names.json` and the MIT license). They are required at runtime.

## Quick start

```bash
# Render a replay next to itself (creates my-match.svg)
cargo run --release -- /path/to/my-match.slp

# Or use the built binary
./target/release/slp2svg /path/to/my-match.slp

# Choose the output file
./target/release/slp2svg /path/to/my-match.slp -o out/match.svg

# Render several replays into a directory
./target/release/slp2svg game1.slp game2.slp -o out/

# Render every .slp in a folder (add --recursive for subfolders)
./target/release/slp2svg --dir /path/to/Slippi/Replays --recursive --out-dir out/
```

Example with this repo's sample replay:

```bash
cargo run --release -- test/fod_drmario_fox.slp -o out/fod_drmario_fox.svg
# Rendered fod_drmario_fox.slp -> out/fod_drmario_fox.svg
#   Fountain of Dreams · 10,999 frames (3:03) · Promanuel2009 (Dr. Mario) vs bazoo (Fox)
#   5.53 MB SVG in 0.58s
```

## Options

| Option | Description |
| --- | --- |
| `--dir <folder>` | Render every `.slp` file in a folder (aliases: `--input-dir`, `--folder`). |
| `-r, --recursive` | Include subfolders when using `--dir`. |
| `-o, --out <path>` | Output `.svg` file, or a directory for multiple inputs / folder / watch mode. Defaults to `<replay>.svg` next to each input. |
| `--out-dir <dir>` | Output directory (alias: `--output-dir`); useful for `--dir` batch rendering. Cannot be combined with `--out`. |
| `--width <px>` | SVG width attribute (default `900`). |
| `--height <px>` | SVG height attribute (default proportional to the 730×600 viewBox). |
| `--from <frame>` / `--to <frame>` | Render only a frame window (clamped to the available frames). |
| `--watch <dir>` | Watch a replay folder and render every new/modified stable `.slp` to `--out` (default `./renders`). |
| `--poll <ms>` / `--stability <ms>` | Watch scan interval (default `1000`) and how long a file must stay unchanged before rendering (default `4000`). |
| `--json` | Print a machine-readable summary to stdout. |
| `-q, --quiet` | Suppress progress output. |
| `-h, --help`, `-v, --version` | Help and version. |

## Watch a replay folder

```bash
./target/release/slp2svg --watch /path/to/Slippi/Replays -o ./renders
# or
cargo run --release -- --watch /path/to/Slippi/Replays -o ./renders
```

The watcher polls the folder (no extra dependency), waits for each replay's size and mtime to stay unchanged, then renders it to `<out>/<replay-name>.svg`. Existing replays are picked up on startup. It never uploads anything.

## SVG details

- **Timing:** replay animation duration is `(lastFrame - firstFrame) / 60` seconds (minimum `0.017s`), followed by a 3 second hold of the final frame before looping. Every animated attribute uses matching, strictly increasing `keyTimes` spanning 0 to 1.
- **Position / facing:** `<animateTransform type="translate">` with linear interpolation; facing flips via discrete `scale(±1 1)`.
- **Poses:** each unique SlippiLab path is emitted once per fighter with a discrete `opacity` timeline, avoiding duplicated multi-megabyte `d` animations while keeping exact per-frame poses.
- **Camera:** dynamic follow camera in Melee world units (`y` up), using SlippiLab-style smoothing to pan and zoom between living fighters; KO'd players are ignored when focusing the camera. Fighters outside the visible area appear in an edge magnifying-glass bubble (with their live pose and a pointer toward their offscreen position); dead fighters are not shown in the bubble.
- **Shields and shine:** shield radius uses SlippiLab's `shieldSize` formula and trigger strength; Fox/Falco down-B renders the blue hexagon ring. Their positions use discrete per-frame keyframes so they are already correctly placed on the exact frame they become visible.
- **Compact SVG output:** SlippiLab pose paths are re-encoded with rounded absolute geometry and compact relative commands; world coordinates use 2 decimals and keyTimes use 5 decimals. Repeated pose paths (mirror matches, Ice Climbers Popo/Nana) and repeated projectile/item shapes are emitted once in `<defs>` and referenced with `<use>`.
- **Death / respawn opacity:** the player group fades out over 60 frames during Dead* action states (`DeadDown` through `DeadUpFallHitCameraIce`), stays at opacity 0 while dead, and returns to opacity 1 on `Rebirth`/`RebirthWait`. The fade is tracked from the full replay, so clipped frame windows starting mid-death keep the correct opacity.
- **L-cancel / intangible / smash-charge state:** the outer stroke is red when an action's l-cancel was missed, yellow while charging a smash attack, blue when the hurtbox is invulnerable/intangible, otherwise black.

## Architecture

```text
src/
  main.rs             CLI: argument parsing, single-file/batch rendering, watch entry point, JSON summaries
  lib.rs              library exports
  slp.rs              native .slp event-stream parser, settings/frames/items/stage events, UBJSON metadata
  replay.rs           file -> parsed replay -> match model
  model.rs            normalization of settings/frames, FoD platform timeline, item tracks, live sample fields
  action_states.rs    Melee action-state id names
  characters.rs       character names, SlippiLab id mapping and color palette
  items.rs            projectile/item SVG shapes and hidden-effect filtering
  slippilab_assets.rs MLAB character pack reader/cache/sampler (.lab.gz via flate2)
  stages.rs           exact geometry for the six supported stages, FoD constants and Randall path
  svg.rs              SVG renderer (world, stage, fighters, items, HUD, timeline, theme CSS, SMIL retiming)
  watch.rs            polling folder watcher (local output only)
  path_opt.rs         compact SVG path re-encoder (rounding + relative commands)
  util.rs             JS-compatible number/date formatting, escaping and path helpers
assets/
  slippilab/          SlippiLab character packs (`*.lab.gz`), action names and MIT license
test/
  \*.slp              .slp replay files for testing.
tests/
  model.rs, svg.rs, integration.rs
```

## Tests

```bash
cargo test
```

The suite covers model normalization (frame window, countdown, stock losses, action-start inputs, FoD stage-event timeline, item tracks, 4 players, Ice Climbers follower, unsupported stages), SVG output (transparent/dark-mode CSS, no replay chrome/trails/hash/blastzones, exact SlippiLab paths and colors, live HUD percent/stocks, player+character names above percent and stocks, timeline/date, projectiles/items, valid SMIL keyTimes, 3 second hold, moving FoD platforms, Randall, shields/shine/rotation, follow camera and offscreen magnifier, width sizing), and end-to-end CLI renders of the real `test/fod_drmario_fox.slp` and `test/unfrozen_ps_falco_marth.slp` replays. End-to-end tests render both bundled real replays and verify counts, timings, assets, HUD values and opacity behavior.

## Limitations

- This is a 2D vector view, not a resimulation of Melee's 3D renderer: no audio, hitboxes, dynamic zoom, or full coverage of every cosmetic item/effect. Projectiles and items present in the replay's item-update stream are drawn; shadows, capes and the Fox/Falco blaster prop are omitted.
- Only the six listed stages are supported; other stages return a clear error.
- Pokémon Stadium is always rendered in its frozen layout (stage transformations are not drawn).
- Fighters outside the follow-camera view are shown in the edge magnifier; dead fighters are hidden.
- Up to 4 fighters are supported (1v1 and 2v2, plus Ice Climbers follower).

## Known issues

- Sleep animation not implemented
- Missing Mr. Game & Watch props — rendered as item bubbles as if they were projectiles

## Third-party notices

See [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).
