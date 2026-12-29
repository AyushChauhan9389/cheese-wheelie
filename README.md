# Cheese Wheelie

A mouse balancing on a wheel of cheese, above the clouds. A native desktop game in Rust.

- `core/`: physics, map generator, bots and meshes; no window or GPU needed
- `render/`: the wgpu renderer
- `ui/`: menus and the riding display
- `src/`: the game itself (Bevy for the window and input), sound, saves and settings

## Commands
- Play: `cargo run`
- Test: `cargo test`, and `cargo test --release --manifest-path core/Cargo.toml` for the maps, bots and obstacles
- Zip for players: `python tools/bundle.py`

Maps come from codes such as `HARD-K7QF2M`. If the generator changes, raise `VERSION` in `core/src/generate.rs`.
