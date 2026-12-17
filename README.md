# Forge Night Shift · 熔炉夜班

An arena survivor for Gizlet OS handhelds. You are a small furnace robot on the
night shift: your weapons fire on their own, slag creatures pour in from every
side, and the only thing you decide while they shoot is where to stand and when
to vent the heat.

Original game: its characters, art, sound and levels are the project's own.

## The agreed goal

- **Game:** top-down arena survivor. Weapons attack by themselves around the
  robot; enemies swarm; each wave is timed; dropped materials buy weapons and
  upgrades between waves.
- **Signature mechanic, the heat gauge:** firing heats you up. Press A to vent:
  a shockwave clears the space around you and overdrives your weapons for a
  moment. Let the gauge fill and the weapons jam instead.
- **For whom:** every Gizlet OS handheld player; a run is 20 short, crowded
  waves and a final boss, about a quarter of an hour. The run is saved
  between waves.
- **First version:** 14 weapons (six carried at once, hovering around the
  robot; buying a matching copy merges it up a level) in three sets — Toolbox,
  Smelter and Heavy — that boost every weapon once two, four or six pieces of
  the same set are carried, 8 enemies and a boss with gold-ringed elites in
  the waves after every third one (4, 7, 10, 13, 16 and 19), 15 stat upgrades
  (including evasion, lifesteal and luck), five robots, a shop, permanent
  unlocks kept between runs, English and Simplified Chinese, synthesized sound
  effects, and a looping toy-workshop soundtrack that gets faster for the boss.
- **Not in the first version:** achievements, multiplayer, rumble, touch, and
  third-party art.
- **Target:** Gizlet OS handhelds only (`aarch64-unknown-linux-gnu`, `lite`),
  laid out for the R36S's 640×480 and the R36MAX2's 1024×768. No Windows, macOS
  or web package, by the owner's decision.
- **Publication:** from GitHub. A push to `main` publishes a development
  release; the tag `v<version>` publishes the stable one.

## Layout

| Path | Holds |
|---|---|
| `forge-core/` | Every rule of the game, with no dependency beyond Rust: simulation, weapons, heat, waves, upgrades, shop, unlocks, saves, texts. `cargo test` here needs no network and no display. |
| `src/` | The front-end: raylib drawing, input through gizlet-device-input, synthesized sound and the looping workshop tune (both generated in `src/audio.rs`), and the capture mode that renders the Store's screenshots. Cute pixel sprites live in `src/sprites.rs` and the weapon icons in `src/weapon_art.rs`; the static foundry floor and radial glow are baked into cached textures so a frame draws quads instead of many shapes and software gradients. |
| `scripts/` | `dev.sh` (the entry point), the device build and the packer. |
| `store/` | The Store listing: icon, cover, screenshots and the about pages. |
| `gizlet.toml` | What the Store and the devices read. |

## Commands

Run these from the repository root.

| Command | Does |
|---|---|
| `./scripts/dev.sh run` | Runs the desktop build in a window (keyboard or controller). |
| `./scripts/dev.sh build` | Builds the desktop executable. |
| `./scripts/dev.sh test` | Tests `forge-core`, then the front-end crate. |
| `./scripts/dev.sh package` | Builds the Gizlet OS package and writes its `.gzl` to `dist/`. Needs zig, Python 3.11+, the `aarch64-unknown-linux-gnu` target and `GIZLET_RAYLIB_LIB` (runtime 1's `libraylib.so`, which `gizlet/os` builds with `bazel build --config=r36s //runtime:raylib`). |

The device build and the desktop build both need libclang (raylib-sys runs
bindgen). On a host without it, `cd forge-core && cargo test --locked` still
tests the whole rule set.

The Store's icon, cover and screenshots are rendered by the game itself:
`forge-night-shift --capture <dir> --scene <name>` plays to a scene and writes
`<dir>/<name>.png` (`icon`, `cover`, `title`, `character`, `wave`, `heat`,
`boss`, `shop`, `levelup`, `unlocks`). `.github/workflows/captures.yml` runs
them on a virtual display and uploads the pictures for review. `forge-night-shift --music-wav
<file>` writes the synthesized background tune to a WAV file for listening
offline.

## Controls

Read through [gizlet/device-input](https://github.com/gizlet/device-input), so
the player's own mapping and the system's A/B setting apply everywhere.

| Gizlet control | Default keys | In a wave | In menus |
|---|---|---|---|
| D-pad, left stick | Arrows, W A S D | Move | Move the selection |
| A | Space, Enter, K | Vent heat | Confirm |
| B | Backspace, J | Resume, when paused | Back |
| Start | O, P | Pause | — |
| Select and Start, held 1.5 s | — | Quit | Quit |

## Environment

| Variable | Meaning |
|---|---|
| `GIZLET_SAVE_DIR` | Where the save file is kept (`./save` otherwise). |
| `GIZLET_LANG` | `en` for English; Simplified Chinese otherwise. |
| `GIZLET_FONT_DIR` | The Runtime's shared fonts (Gizlet Sans). |
| `FORGE_FONT` | A TTF or OTF file to draw text with when there is no Gizlet Sans. Without a font that draws both English and Chinese the game falls back to English. |

## Credits and licence

The code is MIT (see `LICENSE`). `scripts/package.sh`, `scripts/pack.py`,
`scripts/zig-cc` and `build.rs` are adapted from
[gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT, Copyright (c)
2026 gizlet); its notice is in `licenses/overeaten-MIT.txt`. The project ships
no third-party art, audio or fonts: see `ASSETS.md`.
