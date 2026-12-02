<p align="center">
  <img src=".github/assets/banner.png" alt="Ecliptica HUD" width="100%">
</p>

<p align="center">
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/RealWhyKnot/EclipticaHUD/ci.yml?branch=main&label=ci&style=flat-square&labelColor=1a1226&color=7c4dff"></a>
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/RealWhyKnot/EclipticaHUD?label=release&style=flat-square&labelColor=1a1226&color=b04ad8"></a>
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/RealWhyKnot/EclipticaHUD/total?label=downloads&style=flat-square&labelColor=1a1226&color=7c4dff"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/windows-x64-7c4dff?style=flat-square&labelColor=1a1226">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-7c4dff?style=flat-square&labelColor=1a1226"></a>
</p>

<p align="center">
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases/latest">Download</a> ·
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/issues/new">Report a bug</a> ·
  <a href="docs/privacy.md">Privacy</a> ·
  <a href=".github/SECURITY.md">Security</a>
</p>

Reads your VRChat log to show live boss info, aggro target, damage, and run history for Ecliptica as a desktop window and a SteamVR overlay on your left controller.

## Install

Download `ecliptica-hud-<version>.exe` from the [latest release](https://github.com/RealWhyKnot/EclipticaHUD/releases/latest) and run it. It checks for updates on launch and can update directly from the panel.

## Local history

EclipticaHUD copies Ecliptica log lines and finished shared fights into `%APPDATA%\EclipticaHUD\history.db`, so your runs stay available after VRChat rotates old logs. Use the arrows at the bottom of the party window to browse past fights. This file stays on your PC.

## Optional online features

Three opt-in features talk to `ecliptica.whyknot.dev`. All three are off by default, ignore anything outside Ecliptica or before you turn them on, and stop sending new data when switched off. See [docs/privacy.md](docs/privacy.md) for full details.

- Shared damage (party window): shares your boss damage dealt/taken, current run stages/bosses, and hashed instance + VRChat user IDs so players in your instance can see each other's numbers. Kept in memory only on the server.
- Share fight data (settings, prompts once): uploads Ecliptica log lines roughly every 10 minutes with player names and user IDs stripped locally first. Stored as files on the server.
- Leaderboard (settings): posts boss kills made while enabled to [ecliptica.whyknot.dev](https://ecliptica.whyknot.dev) under your VRChat display name (kills appear as pending until checked). Entries include kill time, player count, class, stage, damage dealt/taken, hits taken, biggest hit, deaths, and damage graphs. On first use, the HUD creates `%APPDATA%\EclipticaHUD\board-key.txt` to claim your name. Click **Delete** next to **BOARD KILLS** in settings to remove submitted kills.

## Build

Requires 64-bit Windows with:
- Stable Rust (`1.99+` per `Cargo.toml`)
- Visual Studio C++ build tools (MSVC)
- CMake
- LLVM with `LIBCLANG_PATH` set to its `bin` folder (e.g. `C:\Program Files\LLVM\bin`) for bindgen

```powershell
cargo build --release
```

Output goes to `target/release/ecliptica-hud.exe`.

## Links

- Game wiki: [ecliptica.miraheze.org](https://ecliptica.miraheze.org)
- Bugs and ideas: open an [issue](https://github.com/RealWhyKnot/EclipticaHUD/issues/new) before sending a PR (see [CONTRIBUTING.md](CONTRIBUTING.md))
- Security: [SECURITY.md](.github/SECURITY.md)

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
