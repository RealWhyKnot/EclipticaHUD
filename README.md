<p align="center">
  <img src=".github/assets/banner.png" alt="Ecliptica HUD" width="100%">
</p>

<p align="center">
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases/latest"><img src=".github/assets/download.svg" alt="Download Ecliptica HUD"></a>
  <a href="https://ecliptica.whyknot.dev"><img src=".github/assets/wiki.svg" alt="Ecliptica wiki"></a>
  <a href="https://ecliptica.whyknot.dev/leaderboard"><img src=".github/assets/leaderboard.svg" alt="Boss leaderboard"></a>
</p>

<p align="center">
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/RealWhyKnot/EclipticaHUD?label=release&amp;style=flat-square&amp;labelColor=211933&amp;color=5836a5"></a>
  <a href="https://github.com/RealWhyKnot/EclipticaHUD/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/RealWhyKnot/EclipticaHUD/total?label=downloads&amp;style=flat-square&amp;labelColor=211933&amp;color=513d76"></a>
</p>

Ecliptica HUD reads your VRChat log to show the current boss, who has aggro, damage, and past runs. You can keep it on your desktop or on your left controller in SteamVR.

## Install

On **64-bit Windows**, download `ecliptica-hud-<version>.exe` from the [latest release](https://github.com/RealWhyKnot/EclipticaHUD/releases/latest) and run it. It checks for updates on launch and can update directly from the panel.

## Local history

EclipticaHUD copies Ecliptica log lines and finished shared fights into `%APPDATA%\EclipticaHUD\history.db`, so your runs stay available after VRChat rotates old logs. Use the arrows at the bottom of the party window to browse past fights. This file stays on your PC.

## Optional online features

> [!NOTE]
> All three options start **off**. They only send data from Ecliptica to `ecliptica.whyknot.dev` while you have them turned on. They ignore earlier activity and stop sending data when you turn them off. [Read the privacy details](docs/privacy.md).

**Shared damage** · Party window

Players in your instance can compare damage dealt and taken. The server keeps those numbers, your current stages and bosses, and hashed instance and VRChat user IDs in memory only.

**Share fight data** · Settings

The HUD asks once about sharing fight data. If you opt in, it removes player names and user IDs on your PC before uploading Ecliptica log lines roughly every ten minutes. The server stores the logs as files.

**Leaderboard** · Settings

With the leaderboard enabled, new boss kills appear under your VRChat display name on [ecliptica.whyknot.dev](https://ecliptica.whyknot.dev). They stay pending until checked.

<details>
<summary>What goes on the board and how to remove a kill</summary>

Each entry includes kill time, player count, class, stage, damage dealt and taken, hits taken, biggest hit, deaths, and damage graphs.

The first time you use the leaderboard, the HUD creates `%APPDATA%\EclipticaHUD\board-key.txt` to claim your name. Open **Settings** and click **Delete** next to **BOARD KILLS** to remove submitted kills.

</details>

## Build

On 64-bit Windows, install these tools.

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

## License and legal

GPL-3.0-or-later. See [LICENSE](LICENSE), [Terms of Service](docs/terms.md), and [Privacy Policy](docs/privacy.md).
