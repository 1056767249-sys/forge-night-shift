# Assets

The game ships no third-party art, audio or fonts.

- **Art:** every shape on screen is drawn by the game's own code. The cute
  pixel sprites are colour grids embedded in `src/sprites.rs`, and the weapon
  icons in `src/weapon_art.rs`, rasterised to textures at runtime; the foundry
  floor is likewise generated in code.
- **Store pictures:** the icon, the cover and the screenshots in `store/` are
  rendered by the game's own capture mode, not painted or photographed.
- **Sound:** every effect and the looping background tune are synthesized by
  the game's own code when it starts; the tune is a 32-bar toy-workshop loop
  mixing round bass, off-beat organ stabs, bell arpeggios, hammer clanks,
  steam-hiss hats and a shift whistle.
- **Text:** on Gizlet OS the game draws with the Runtime's shared font, Gizlet
  Sans. On a desktop it uses a system font named by `FORGE_FONT`, and falls
  back to English when it finds no font that draws both English and Chinese.

## Copied code

`scripts/package.sh`, `scripts/pack.py`, `scripts/zig-cc` and `build.rs` are
adapted from [gizlet/overeaten](https://github.com/gizlet/overeaten), MIT,
Copyright (c) 2026 gizlet. Its notice is kept in
`licenses/overeaten-MIT.txt`.
