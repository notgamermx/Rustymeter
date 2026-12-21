# Rustymeter

**A native Windows desktop customization engine, powered by Rust.**

Rustymeter is a pure-Rust, Windows-native reimplementation of [Rainmeter](https://rainmeter.net/), designed to bring the familiar Rainmeter skin ecosystem to a modern, native Rust architecture.

It aims to preserve the flexibility and extensibility of the original Rainmeter experience while leveraging Rust's performance, memory safety, and modern systems-programming capabilities.

Run your existing Rainmeter skins, build custom desktop widgets, display system information, and personalize your Windows desktop — all through a native application without requiring the original Rainmeter runtime.

> **Compatibility-first. Rust-powered. Windows-native.**

---

## Overview

| Property | Details |
|---|---|
| Project | Rustymeter |
| Language | Rust |
| Platform | Windows |
| Graphics | Direct2D, DirectWrite, WIC, GDI |
| Scripting | Embedded Lua 5.1 |
| Configuration | Rainmeter-compatible INI |
| Plugin Interface | C ABI ([Plugin Compatibility](Docs/PluginCompatibility.md)) |
| Package Format | `.rmskin` |
| License | GNU General Public License v2 |
| Repository | [notgamermx/Rustymeter](https://github.com/notgamermx/Rustymeter) |

## Key Features

### Rainmeter Compatibility

Rustymeter is designed around compatibility with the existing Rainmeter skin ecosystem.

- Rainmeter-compatible `.ini` configuration files.
- `@Include` directives and shared configuration files.
- `MeterStyle` inheritance and reuse.
- Nested `#Variables#` and section variables.
- Mathematical expressions and formulas.
- Rainmeter `!Bang` commands.
- Embedded Lua 5.1 scripting through `mlua`.
- `.rmskin` skin package installation.
- Live Desktop Wallpaper (`WorkerW`).
- C-ABI plugin exports through `rustymeter.dll` (see [Docs/PluginCompatibility.md](Docs/PluginCompatibility.md)).

### Native Graphics Engine

A native Windows graphics pipeline built around established Windows APIs.

- Direct2D rendering.
- DirectWrite text rendering.
- Windows Imaging Component (WIC) image support.
- GDI DIB-section rendering.
- Layered-window transparency.
- 9-slice image scaling.
- Text effects and rendering enhancements.
- Shape DSL parsing.

### Scripting and Extensibility

Rustymeter integrates embedded Lua 5.1 scripting and a native plugin compatibility layer.

- Embedded Lua execution.
- Plugin bridge infrastructure.
- C-compatible DLL exports.
- Rainmeter-style command execution.
- Variable substitution and formula evaluation.
- Native Windows system utilities.

### Skin Management

- `.rmskin` package installation.
- Skin discovery and registration.
- Skin configuration parsing.
- Headless skin validation.
- Bundled reference skins.

---

## Workspace Architecture

Rustymeter is organized as a modular Cargo workspace. Each crate has a clearly defined responsibility, keeping the configuration engine, graphics pipeline, desktop host, and compatibility interfaces separate.

| Crate | Responsibility |
|---|---|
| `rustymeter-common` | Shared infrastructure, INI parsing, math expressions, date/time parsing, color utilities, wildcard helpers, logging, localization, and Win32 utilities. |
| `rustymeter-gfx` | Native graphics engine using Direct2D, DirectWrite, WIC, and GDI DIB sections. Handles rendering, text effects, 9-slice scaling, and Shape DSL parsing. |
| `rustymeter-core` | Core runtime containing `ConfigParser`, `IfActions`, `CommandHandler`, `LuaScript`, built-in measures, 12 meters, skin engine, registry, installer integration, and desktop host. |
| `rustymeter-dll` | Rainmeter-compatible C-ABI DLL interface, including exported plugin functions, compatibility helpers, and the C variadic logging shim. |
| `rustymeter-app` | Main `Rustymeter.exe` application, desktop launcher, CLI `!Bang` forwarder, and headless skin validator. |
| `rustymeter-installer` | Standalone `SkinInstaller.exe` for `.rmskin` package installation. |

### DLL Compatibility Interface

The `rustymeter.dll` crate provides compatibility-oriented exports, including:

- `RmReadString`
- `RmReadFormula`
- `RmReplaceVariables`
- `RmPathToAbsolute`
- `RmExecute`
- `RmGet`
- `RmLog`
- `RmLogF`
- `LSLog`
- `ReadConfigString`
- `PluginBridge`

Additional ordinal exports:

- `@1`
- `@8`
- `@9`

A small C shim (`src/varargs.c`) handles the variadic `RmLogF` interface.

---

## Project Structure

```text
Rustymeter/
│
├── crates/
│   ├── rustymeter-common/
│   ├── rustymeter-gfx/
│   ├── rustymeter-core/
│   ├── rustymeter-dll/
│   ├── rustymeter-app/
│   └── rustymeter-installer/
│
├── ThirdParty/
├── Build/
│   └── Skins/
│       └── illustro/
│
├── Language/
├── Docs/
├── assets/
│
├── Cargo.toml
└── README.md
```

### Preserved Original Assets

The following original Rainmeter-related resources are retained:

- `ThirdParty/` — preserved third-party resources.
- `Build/Skins/illustro/` — bundled reference skins.
- `Language/` — localization and language `.inc` files.
- `Docs/` — reference documentation.
- `assets/` — migrated application icons and Windows manifest.

---

## Building from Source

### Requirements

- Windows operating system.
- Rust toolchain.
- Cargo.
- MSVC C/C++ build tools.
- `x86_64-pc-windows-msvc` Rust target.

### 1. Clone the repository

```powershell
git clone https://github.com/notgamermx/Rustymeter.git

cd Rustymeter
```

### 2. Install the Windows Rust target

```powershell
rustup target add x86_64-pc-windows-msvc
```

### 3. Run the test suite

```powershell
cargo test --workspace
```

The workspace test suite includes unit and integration tests, including tests for the bundled illustro skins.

### 4. Build release binaries

```powershell
cargo build --workspace --release
```

### 5. Validate bundled skins

```powershell
.\target\release\Rustymeter.exe --check-skins Build\Skins\illustro
```

### 6. Launch Rustymeter

```powershell
.\target\release\Rustymeter.exe
```

### Build Outputs

The release build produces the following applications and library:

| Binary | Description |
|---|---|
| `Rustymeter.exe` | Main desktop application |
| `SkinInstaller.exe` | Skin package installer |
| `rustymeter.dll` | Plugin compatibility library |

---

## Rainmeter Skin Compatibility

Compatibility is a central design objective of Rustymeter.

Rather than introducing an entirely new skin format, Rustymeter uses Rainmeter-style configuration and scripting conventions to support existing skins.

| Component | Compatibility |
|---|---|
| INI configuration | Supported |
| `@Include` | Supported |
| `MeterStyle` | Supported |
| Nested variables | Supported |
| Section variables | Supported |
| Math expressions | Supported |
| `!Bang` commands | Supported |
| Lua 5.1 | Embedded |
| `.rmskin` packages | Supported |
| C-ABI plugin interface | Compatibility layer |

**Compatibility note:** Rainmeter skins and third-party plugins may depend on APIs, measures, meters, or behaviors that are not yet fully implemented. Compatibility should be evaluated against the specific skin or plugin rather than assumed to be universal.

---

## Privacy and Security

Rustymeter is designed to operate locally.

- No telemetry or analytics transmission by default.
- No account registration or cloud service required for normal local operation.
- Skin configurations are processed locally.
- User-installed skins control their own external network behavior.
- **`.rmskin` Installer:** Enforces strict ZIP path-traversal validation, symlink rejection, and archive extraction size/entry limits.
- **`WebParser`:** Only `http://` and `https://` URLs are fetched by default. Local `file://` reads are disabled unless `AllowLocalFiles=1` is explicitly set in the measure, and are restricted to Rustymeter's permitted directories with a 4 MiB size cap.

### Network Access

Rustymeter itself does not transmit user data to external systems by default.

However, skins may intentionally access external resources. For example, Rainmeter-compatible `WebParser` configurations can retrieve remote information.

Network activity therefore depends on the skins and configurations installed by the user.

### Third-Party Code

Lua scripts, third-party plugins, and skin packages may execute code or access external resources.

Only install skins and plugins from sources you trust. Compatibility does not imply that third-party extensions are safe.

---

## Design Philosophy

Rustymeter follows several engineering principles:

**1. Native Windows Integration**

Use Windows-native graphics and system APIs instead of relying on a browser-based rendering environment.

**2. Compatibility Before Reinvention**

Preserve familiar Rainmeter configuration formats and workflows wherever practical.

**3. Modular Architecture**

Separate parsing, rendering, runtime execution, plugin compatibility, and application hosting into independent components.

**4. Rust-First Implementation**

Leverage Rust's type system, ownership model, and memory-safety guarantees throughout the native implementation.

**5. Local-First Operation**

Keep the desktop customization experience independent of mandatory cloud services.

---

## Contributing

Contributions are welcome!

You can help improve Rustymeter through:

- Bug reports and reproducible test cases.
- Rainmeter compatibility improvements.
- Graphics and rendering optimizations.
- New measure and meter implementations.
- Plugin compatibility improvements.
- Documentation and testing.
- Windows-specific performance improvements.

### Getting Started

1. Fork the repository.
2. Create a feature branch.
3. Make your changes.
4. Run `cargo test --workspace`.
5. Submit a pull request with a clear description of the changes.

For significant architectural changes, consider opening an issue before implementation.

---

## License

Rustymeter is distributed under the **GNU General Public License v2 (GPL-2.0)**.

See the repository's license file for the complete license terms.

---

## Acknowledgements

Rustymeter builds upon the ideas and extensibility of the Rainmeter desktop customization ecosystem.

- [Rainmeter](https://rainmeter.net/) — original desktop customization project.
- [Rust](https://www.rust-lang.org/) — systems programming language.
- [Direct2D](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-portal) — native 2D graphics API.
- [DirectWrite](https://learn.microsoft.com/en-us/windows/win32/directwrite/direct-write-portal) — text rendering infrastructure.
- [mlua](https://github.com/mlua-rs/mlua) — Lua integration for Rust.

---

<p align="center">

**Rustymeter — Your desktop, your way.**

Built with Rust for Windows.

[Repository](https://github.com/notgamermx/Rustymeter) · [Rainmeter](https://rainmeter.net/)

</p>
