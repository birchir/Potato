# Areas

Potato is split by what the code is about. `tests/areas.rs` fails when these mix.

## The window

- `app.rs`: the frame: side menu, art, banners, which page is open. One file per page in `app/`: `overview`, `accounts`, `rdps`, `performance`, `settings`. Pages never use each other.
- `widgets.rs`: buttons, cards, switches. Knows nothing about Roblox.

## The work

Never draws anything.

- `engine.rs`: runs everything every two seconds and holds what the window shows.
- `config.rs`: saved settings. `tweaks.rs`: graphics presets and Fast Flags. `files.rs`: writes them into Roblox.
- `rdp.rs`: Remote Desktop accounts. `light.rs`: what an alt's own Windows runs. `power.rs`: the Windows switches. `rejoin.rs`: restarting into the same server.
- `report.rs`, `card.rs`: Discord reports. `live.rs`, `preview.rs`: live pictures. `avatars.rs`: profile pictures.
- `helper.rs`: runs as each signed-in user. `system.rs`: every call to Windows. `tray.rs`: the tray icon.
- `*_demo.rs`: pretend accounts, so the window can be tested on any computer.

## Features, and what proves them

| Feature | Where | Proof |
|---|---|---|
| Lowest graphics, FPS cap, Ultra Low | Accounts, Performance | `cargo test --lib` (tweaks, files, config) |
| Free RAM, CPU limits, restart Roblox | Overview, Accounts | `cargo test --lib`; the effect only shows on Windows |
| Restart into the same server | Overview | `cargo test --lib` (rejoin) |
| Lighter RDPs | Performance | `cargo test --lib` (light); the effect only shows on Windows |
| Remote Desktop accounts and repair | RDPs | `cargo test --lib` (rdp) |
| Every page draws and every control saves | all pages | `cargo test --test window -- --ignored` |
| Updates itself | Settings | `cargo test --lib` (version) |
