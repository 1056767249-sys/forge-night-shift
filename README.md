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
  moment. Let the gauge fill and the weapons jam instead — except for the
  Stoker, who banks the overheat and keeps firing slowly until it drains.
- **For whom:** every Gizlet OS handheld player; a run is 20 short, crowded
  waves and a final boss, about a quarter of an hour, and can carry on into
  endless waves after the boss. The run is saved between waves.
- **What is in it:** 19 weapons (six carried at once, hovering around the
  robot; buying a matching copy merges it up a level) in four sets — Toolbox,
  Smelter, Heavy and Lab — that boost every weapon once two, four or six pieces
  of the same set are carried (Lab adds critical chance). The Lab set brings
  the pulse rifle, cryo lance, tesla coil, grinder and beacon, each with its
  own 36×36 HD icon and its own attack effect: steel bolts with warm tails, ice
  splinters, crackling tesla orbs, rope-trailed harpoons, jagged welding arcs,
  rail beams, teal pulse beams with travelling rings, white steam billows,
  orange fire jets, spinning saw blades and a lingering blaze where a flask
  lands. 28 passive items that each help and cost something (some boost one
  weapon tag — melee, ranged or thrown — some light up a set bonus; Ember Sack
  raises burn, Frost Coil deepens the chill, Tinder makes a burning kill erupt
  and ignite its neighbours); 15 stat upgrades (including evasion, lifesteal
  and luck); eight robots that each have their own rule rather than just
  numbers (Apprentice sees five choices on every level-up, Rigger doubles
  armor, Sparky arcs a critical hit to a second slag, Welder doubles the
  overdrive after a vent, Stoker banks overheat instead of jamming, Mender heals
  on vent, Sapper detonates on kill, Vulcan fires faster when hot); fire and
  frost matter: torch, flamer, flask, beacon, steam cannon and lava pools set
  slag burning (damage over time, with embers rising off the sprite), cryo
  bolts, vents and coolant spills chill them (a slow, with ice shards orbiting
  the sprite), and Tinder turns a burning death into a chain reaction; eight
  enemies with gold-ringed elites and a boss; four danger levels D0–D3 with
  their own best-wave records, more cores, and richer but tougher slag; floor
  hazards seeded per wave — molten pools that scald and burn, conveyor belts
  that shove robots and slag, and coolant spills that cool the gauge and chill
  slag; a daily seed challenge shared by every player on the same day at a
  fixed danger with a local best-wave record; wave kinds — swarm waves,
  treasure waves with crates and hearts on the floor, elite waves, and the
  returning boss every ten waves in endless; a supply room that sells, recycles
  a carried weapon for half its price, swaps a bought weapon into a full rack,
  and lets you lock one offer across a reroll or wave; hearts from plain slag
  and crates from elites and the boss (a crate gives a missing item, or scrap
  when you own them all); permanent unlocks kept between runs; eight robots,
  eight slag kinds and the Furnace Heart drawn as HD multi-frame pixel
  animations — every creature is rasterised at the pixel size it is drawn at
  (48 px robots, 39–66 px slag, a 146 px Furnace Heart) instead of being
  stretched up, with rim-lit outlines and eight frames each: idle, steps,
  blink, dazed, spark-swept overdrive, vent burst and hurt wince for the
  robots; beat, flare, settle, emerge and lunge for the slag; eight beat frames
  for the boss — all on a compact 1280 × 960 foundry floor drawn through a close
  0.92 px-per-unit camera so the robot, slag and hovering weapons read large on
  the 640 × 480 panel; a short four-panel opening film that slides by before
  the first wave and can be skipped with any face button; a title screen with
  the menu on the left and a live self-playing demo on the right (a robot with
  six weapons fighting real slag, hazards and vents, restarting on a fresh
  floor every so often); English and Simplified Chinese; synthesized sound
  effects; and a looping toy-workshop soundtrack that gets faster for the boss.
- **Not in the first version:** achievements, multiplayer, rumble, touch, and
  third-party art.
- **Target:** Gizlet OS handhelds only (`aarch64-unknown-linux-gnu`, `lite`),
  laid out for the R36S's 640×480 and the R36MAX2's 1024×768, and tuned for
  the two boards inside them: the RK3326 (R36S) runs a light tier and the
  H700 (R36MAX2, and desktops) the full one. `src/perf.rs` picks the tier
  from the CPU's device-tree name, `/proc/cpuinfo` or clock (override with
  `FORGE_QUALITY`). Both tiers share one batched additive light pass per
  frame, baked backdrop and floor textures, cached text widths, preloaded
  sprite atlases and a capped catch-up step; the light tier also draws
  4-way text outlines instead of 8, keeps fewer particles and embers, and
  trims glow radii and decorative ambient lights. No Windows, macOS
  or web package, by the owner's decision.
- **Publication:** from GitHub. A push to `main` publishes a development
  release; the tag `v<version>` publishes the stable one.

## Layout

| Path | Holds |
|---|---|
| `forge-core/` | Every rule of the game, with no dependency beyond Rust: simulation, weapons, items, heat, waves, floor hazards, the daily seed challenge, upgrades, shop, unlocks, saves, texts. `cargo test` here needs no network and no display. |
| `src/` | The front-end: raylib drawing, input through gizlet-device-input, synthesized sound and the looping workshop tune (both generated in `src/audio.rs`), the opening film in `src/intro.rs`, and the capture mode that renders the Store's screenshots. HD multi-frame pixel sprites live in `src/sprites.rs` and the 36×36 weapon icons in `src/weapon_art.rs` (both generated by the Python art scripts in `_design/` at `D://2026-12-15-20-31-08//_design`); the per-weapon attack effects are in `src/fx.rs` and `src/draw.rs`; the static foundry floor and radial glow are baked into cached textures so a frame draws quads instead of many shapes and software gradients. |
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
`<dir>/<name>.png` (`icon`, `cover`, `title`, `character`, `unlocks`, `levelup`,
`shop`, `treasure`, `wave`, `heat`, `endless`, `pause`, `boss`, `intro`, plus
`intro0`–`intro3` for each panel of the opening film). `.github/workflows/captures.yml` runs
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

In the supply room: A buys, or picks a weapon slot to swap into when the rack is
full; left recycles the highlighted carried weapon for half its price; right
locks or unlocks the highlighted offer (one at a time, kept through a reroll or
the next wave); B starts the next wave. On the robot-select screen, up/down picks
the robot and left/right picks the danger level D0–D3.

## Environment

| Variable | Meaning |
|---|---|
| `GIZLET_SAVE_DIR` | Where the save file is kept (`./save` otherwise). |
| `GIZLET_LANG` | `en` for English; Simplified Chinese otherwise. |
| `GIZLET_FONT_DIR` | The Runtime's shared fonts (Gizlet Sans). |
| `FORGE_FONT` | A TTF or OTF file to draw text with when there is no Gizlet Sans. Without a font that draws both English and Chinese the game falls back to English. |
| `FORGE_QUALITY` | `low` or `high` forces the performance tier instead of detecting RK3326 (low) or H700 / desktop (high). |

## Credits and licence

© 2026 圆教授 · 代码采用 MIT 许可，欢迎社区自由游玩与贡献。
(Code licensed under MIT — free to play and open to community contributions.)

The code is MIT (see `LICENSE`). `scripts/package.sh`, `scripts/pack.py`,
`scripts/zig-cc` and `build.rs` are adapted from
[gizlet/overeaten](https://github.com/gizlet/overeaten) (MIT, Copyright (c)
2026 gizlet); its notice is in `licenses/overeaten-MIT.txt`. The project ships
no third-party art, audio or fonts: see `ASSETS.md`.
