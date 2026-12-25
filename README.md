# AxisHub

*[Español](README.es.md)*

A small desktop launcher for Windows 10/11 (x64) to install, update, open and uninstall the five Axis Suite apps:

| App | What it does |
|---|---|
| [BackAxis](https://github.com/miguelserrac/BackAxis) | Backtesting and quantitative analysis |
| [StatAxis](https://github.com/miguelserrac/StatAxis) | Statistics, risk and optimization |
| [FlowAxis](https://github.com/miguelserrac/FlowAxis) | Queue and process simulation |
| [GraphAxis](https://github.com/miguelserrac/GraphAxis) | Graphs and networks |
| [MathAxis](https://github.com/miguelserrac/MathAxis) | Graphing calculator and calculus |

![AxisHub](docs/img/light-en.png)

## Install

1. Download **[AxisHub-Setup.exe](https://github.com/miguelserrac/Axis-Launcher/releases/latest/download/AxisHub-Setup.exe)**.
2. Open it. It installs for your user only and never asks for administrator permission.

### Why does Windows SmartScreen warn me?

The installer is **not code-signed**, so Windows does not know its publisher and shows "Windows protected your PC". To continue, choose **More info → Run anyway**. If you want to check the file first, compare its hash with the one in `SHA256SUMS.txt` on the [release page](https://github.com/miguelserrac/Axis-Launcher/releases/latest):

```powershell
Get-FileHash .\AxisHub-Setup.exe -Algorithm SHA256
```

On computers with Smart App Control turned on, Windows may block unsigned apps with no option to continue. AxisHub does not try to get around that.

## How it works

- **No accounts, telemetry or servers.** AxisHub only talks to GitHub, over HTTPS, using the Windows proxy and certificates.
- **Every download is verified** with SHA-256 before it runs. If the hash does not match, the file is deleted and never run.
- **It never closes your programs or deletes your data.** If an app or its MCP server is open, AxisHub asks you to close it.
- **The Windows registry decides what is installed.** AxisHub keeps no list of its own, so it also sees apps you installed by hand.
- Apps installed for the whole computer keep that mode, and Windows asks for permission to update them.
- Apps installed with an MSI package can be opened, but are updated and removed from Windows.
- Offline, you can still open what is installed.

The app installers may download Microsoft WebView2 if your Windows does not have it. That is done by them, not by AxisHub.

Settings, the last check, temporary downloads and the error log live in `%LOCALAPPDATA%\AxisHub`. Uninstalling AxisHub removes that folder and leaves the apps alone.

## Build

You need Windows, stable [Rust](https://rustup.rs), Python 3 and [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo test --workspace
cargo run -p axishub
./scripts/package.ps1 -Version 0.1.0   # dist/AxisHub-Setup.exe
```

- `crates/axishub-core`: catalog, detection, versions, downloads, verification and installers. No user interface.
- `crates/axishub`: the window (egui).
- [docs/arquitectura.md](docs/arquitectura.md): design decisions, in Spanish.
- [docs/publicar.md](docs/publicar.md): how to publish a version, in Spanish.

## License

[MIT](LICENSE) © 2026 Miguel Serra Cortés. The Inter and JetBrains Mono fonts use the [SIL Open Font License](assets/fonts).
