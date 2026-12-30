# Cheese Wheelie

A mouse balancing on a wheel of cheese, above the clouds. A native desktop game in Rust.

- `core/`: physics, map generator, bots and meshes; no window or GPU needed
- `render/`: the wgpu renderer
- `ui/`: menus and the riding display
- `src/`: the game itself (Bevy for the window and input), sound, saves and settings

## Commands
- Play: `CHEESE_SERVER=http://127.0.0.1:8080 cargo run`, with the server from the private repo running; debug builds take pictures and models from `assets/`
- Test: `cargo test`, and `cargo test --release --manifest-path core/Cargo.toml` for the maps, bots and obstacles
- Installer for players: `python tools/bundle.py`, with [Inno Setup](https://jrsoftware.org/isinfo.php)

Maps come from codes such as `HARD-K7QF2M`. If the generator changes, raise `VERSION` in `core/src/generate.rs`. Each of the 20 official maps has a trap that no other has; `cargo run --release --example tour` in `core/` says how hard they are.

The 20 official maps before these are under Legacy. Their generator is gone: the server keeps their layouts, and their times stay with version 5.

## Server and bucket
Maps and accounts come from the server, pictures and models from a bucket. After changing anything in `assets/`:

1. `python tools/assets.py upload s3://BUCKET --endpoint-url URL` (leave out the URL for Amazon). It also updates `assets.json`; commit that.
2. Files are named after their content, so older versions of the game keep finding theirs. Never delete old ones.

The bucket must allow public reading. Its address goes into `ASSETS_URL` on the server, and the server's address into this repository's variable `CHEESE_SERVER`.

## Skins
`python tools/skins.py <folder of pictures>` makes the wheels in `assets/skins` (needs numpy, pillow and scipy; `DRAFT=2` is quicker). Then, in `render/`, `cargo run --example wheels -- <folder> cards` takes the pictures for their cards. The list is `WHEELS` in `render/src/lib.rs`.

## Releasing
Raise `version` in `Cargo.toml` and push to `main`. When every test has passed, GitHub publishes the installer as a release with that version. Installed games then offer it on their title screen. Pushes that leave the version alone are only tested.
