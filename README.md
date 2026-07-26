# BetterM913

BetterM913 is Windows control software for the Areson-based Redragon M913 Impact Elite. It manages the mouse's profiles, button assignments, DPI stages, polling rate, lighting, software macros, connection preference and battery status.

## Development note

BetterM913 was developed largely with assistance from large language models (LLMs). The project owner remains responsible for the final design decisions, code review, testing, licensing checks and release contents.

## Supported hardware

The 1.0.0 release supports the Areson hardware revision:

| Connection | USB vendor ID | USB product ID |
| --- | ---: | ---: |
| Wireless receiver | `25A7` | `FA07` |
| USB cable | `25A7` | `FA08` |

The newer Compx hardware revision is not supported by this release.

## Features

- Profiles for buttons, DPI, polling rate, lighting and software macros.
- Direct keyboard, mouse, media, browser and DPI assignments stored in the mouse.
- BetterScript for keyboard input, text, delays, mouse actions, program launches, profile changes, variables, conditions and repeat blocks.
- A saved macro library for reusing complete software macros on different buttons.
- Software macros triggered by F13–F24 while BetterM913 is running.
- Automatic profile switching based on the foreground application.
- Static, breathing, rainbow and disabled lighting modes.
- Wireless and wired connection indicators with automatic, wireless-only and wired-only preferences.
- Explicit reconnect when the preferred connection path changes.
- Battery percentage and charging state from the supported Areson telemetry exchange, including a USB cable connected to a power adapter without USB data.
- Tray operation with battery information, Windows startup and a shortcut to Windows mouse settings.
- Configuration backups, import/export and daily diagnostic logs.

## Install and run

Download `BetterM913-1.0.0-Setup.exe` from the GitHub release and run the installer. The setup package is the recommended distribution format. It installs the application and uses the standard WebView2 bootstrapper when WebView2 is not already available.

`BetterM913-1.0.0-Standalone.exe` is a portable alternative. It requires WebView2 and stores its configuration in the current Windows user profile.

Connect either the receiver or the mouse by USB before applying a profile. If both paths are connected, choose **Automatic** in Settings to prefer the wired path, or select a specific path and use **Reconnect** after changing it.

## Software macros

Software macros run on Windows while BetterM913 is open and the relevant profile is active. They are assigned to an F13–F24 trigger so the physical button can continue to provide a direct keyboard event when pass-through is enabled.

The macro editor supports individual actions and BetterScript. Use **Save macro** to store the complete sequence in the macro library. A saved macro can be selected from another button without rebuilding it. The library is included in configuration export files.

See [BETTERSCRIPT.md](BETTERSCRIPT.md) for the language reference and examples.

## Configuration and logs

BetterM913 stores its configuration in the Windows user configuration directory under `BetterM913`. The directory contains the active configuration, a backup and preserved copies of invalid imports or configurations. Diagnostic logs are written daily and can be opened from **Settings → Logs**.

The application does not require an online account or a project-specific service. Hardware access, configuration and logs are local to the Windows installation.

## Build from source

The build targets 64-bit Windows with the MSVC Rust toolchain. Install Node.js, npm, Rust with the `x86_64-pc-windows-msvc` target, Visual Studio Build Tools with the Desktop C++ workload, and the NSIS toolchain used by Tauri.

Install dependencies and run the development application:

```powershell
npm ci
.\scripts\dev-windows.ps1
```

Build the frontend:

```powershell
npm run build
```

Build the Windows installer and standalone executable:

```powershell
.\scripts\build-exe.ps1 -SkipDependencies -SkipTests
```

Run the Rust test suite and strict static checks directly when developing:

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml --check
cargo test --manifest-path .\src-tauri\Cargo.toml
cargo clippy --manifest-path .\src-tauri\Cargo.toml --all-targets -- -D warnings
```

The release build writes these files to `release/`:

- `BetterM913-1.0.0-Setup.exe`
- `BetterM913-1.0.0-Standalone.exe`
- `SHA256SUMS.txt`

## Repository layout

- `src/` — React and TypeScript user interface.
- `src-tauri/src/` — Rust application, HID transport, device protocol, profile storage and macro runtime.
- `src-tauri/icons/` — application and tray icons.
- `scripts/` — Windows development and packaging helpers.
- `BETTERSCRIPT.md` — BetterScript language reference.
- `THIRD-PARTY-NOTICES.md` — dependency and protocol-reference notices.

Original vendor binaries, installed vendor assets, local reverse-engineering projects and generated temporary files are not part of the public source distribution.

## License

BetterM913 source code is licensed under the GNU General Public License, version 3 or any later version. See [LICENSE](LICENSE) and [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for the separate licenses and notices that apply to dependencies and referenced protocol research.
