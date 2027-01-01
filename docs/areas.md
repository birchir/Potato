# Areas

Potato is split by what the code is about. `tests/areas.rs` fails when these mix.

## The window

- `app.rs`: the frame: side menu, art, banners, which page is open. One file per page in `app/`: `overview`, `accounts`, `rdps`, `servers`, `performance`, `settings`, `play` (an alt inside Potato) and `setup`. Pages never use each other.
- `widgets.rs`: buttons, cards, switches. Knows nothing about Roblox.

## The work

Never draws anything.

- `engine.rs`: runs everything every two seconds and holds what the window shows.
- `config.rs`: saved settings. `tweaks.rs`: graphics presets and Fast Flags. `files.rs`: writes them into Roblox.
- `rdp.rs`: Remote Desktop accounts. `light.rs`: what an alt's own Windows runs. `power.rs`: the Windows switches. `rejoin.rs`: restarting into the same server.
- `balance.rs`: slows down programs hogging a full CPU.
- `viewer.rs`: one alt's window, a process of its own. `relay.rs`: how often its picture is read. `stage.rs`: which alt is played, shown small or hidden. `watch.rs`: when an alt counts as frozen.
- `setup.rs`: the restore point, Roblox in new alts, and Uninstall.
- `report.rs`, `card.rs`: Discord reports. `live.rs`, `preview.rs`: live pictures. `fps.rs`: frames a second of every Roblox. `avatars.rs`: profile pictures.
- `helper.rs`: runs as each signed-in user. `system.rs`: every call to Windows. `tray.rs`: the tray icon.
- `*_demo.rs`: pretend accounts, so the window can be tested on any computer.

## Features, and what proves them

| Feature | Where | Proof |
|---|---|---|
| Lowest graphics, FPS cap, Ultra Low | Accounts, Performance | `cargo test --lib` (tweaks, files, config) |
| Slow Down CPU Hogs | Performance | `cargo test --lib` (balance), window test; the effect only shows on Windows |
| Remove Windows Bloat, BIOS Settings | Performance | window test; the script only opens on Windows |
| Free RAM, CPU cores and priority, restart Roblox | Overview, Accounts | `cargo test --lib`; the effect only shows on Windows |
| Restart into the same server | Overview | `cargo test --lib` (rejoin) |
| Lighter RDPs | Performance | `cargo test --lib` (light); the effect only shows on Windows |
| What things cost | Performance | window test; the numbers come from `docs/benchmarks.md` |
| Remote Desktop accounts and repair | RDPs | `cargo test --lib` (rdp) |
| Play alts inside Potato, fewer pictures when hidden | Overview | `cargo test --lib` (relay, stage), window test; the picture only shows on Windows |
| Alts stay connected when Potato closes, and closing one's own window asks first | everywhere | only shows on Windows: force-close Potato, wait 25 seconds, `quser` still says Active |
| Fix Frozen Alts | RDPs | `cargo test --lib` (watch) |
| Private servers | RDPs | `cargo test --lib` (config, rejoin), window test |
| Set Up, Uninstall | RDPs, Settings | `cargo test --lib` (setup), window test; the changes only happen on Windows |
| Other tools are named only in the README and benchmarks | everywhere | `cargo test --test areas` |
| Every page draws and every control saves | all pages | `cargo test --test window -- --ignored` |
| Updates itself | Settings | `cargo test --lib` (version) |

## Versions

[Semantic Versioning](https://semver.org): `feat:` commits make 1.X.0, `fix:` 1.0.X, `feat!:` X.0.0. Release Please
(`.github/workflows/build.yml`) works the number out, writes `CHANGELOG.md` and keeps a release pull request open. Nobody types a
version by hand.
