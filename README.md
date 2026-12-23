# Rustymeter

**A Windows-native desktop customization engine, powered by Rust.**

Rustymeter is a native Windows reimplementation of the Rainmeter desktop customization experience. It is organized as a Rust workspace with a graphics layer, skin runtime, plugin compatibility DLL, application host, and standalone skin installer.

Compatibility is developed incrementally. Support for Rainmeter-style configuration does **not** imply that every skin, measure, meter, bang, Lua API, or third-party plugin works unchanged. See the [compatibility guide](Docs/COMPATIBILITY.md) for the current scope and test approach.

## At a glance

| Area | Implementation |
|---|---|
| Platform | Windows x64 |
| Language | Rust |
| Graphics | Direct2D, DirectWrite, WIC, GDI |
| Configuration | Rainmeter-style INI |
| Scripting | Embedded Lua 5.1 via mlua |
| Plugin interface | Native rustymeter.dll C ABI compatibility layer |
| Skin packages | .rmskin |
| License | GNU GPL-2.0-only |

## Documentation

| Guide | Description |
|---|---|
| [Architecture](Docs/ARCHITECTURE.md) | Workspace crates, dependency boundaries, and runtime flow |
| [Compatibility](Docs/COMPATIBILITY.md) | Rainmeter-style feature coverage, limitations, and compatibility testing |
| [Engine](Docs/ENGINE.md) | Skin lifecycle, measures, meters, scripting, and rendering |
| [Core](Docs/CORE.md) | rustymeter-core responsibilities and module map |
| [DLL and plugin ABI](Docs/DLL.md) | Plugin loading, exported host functions, ABI constraints, and known gaps |

## Workspace

| Crate | Responsibility |
|---|---|
| rustymeter-common | Shared parsing utilities, math, dates, colors, logging, localization, and Win32 helpers |
| rustymeter-gfx | Native drawing surfaces and Direct2D/DirectWrite/WIC/GDI rendering |
| rustymeter-core | Skin runtime, INI configuration, measures, meters, Lua, commands, registry, and installer logic |
| rustymeter-dll | rustymeter.dll exports and the C variadic logging shim |
| rustymeter-app | Main Rustymeter.exe, desktop host, command forwarding, and headless skin validation |
| rustymeter-installer | Standalone SkinInstaller.exe entry point |

## Current implementation areas

- Rainmeter-style INI parsing, includes, variables, styles, formulas, and bang-command handling.
- Built-in measures and meters implemented in core.
- Embedded Lua 5.1 scripting.
- Native Windows rendering.
- External plugin DLL loading through the plugin measure bridge.
- .rmskin inspection and installation with archive path and size checks.
- Headless validation of bundled skins.

These are areas of implementation, not a claim of complete Rainmeter parity. Consult the compatibility and DLL guides before relying on a specific skin or plugin.

## Build from source

### Requirements

- Windows x64.
- Rust stable toolchain and Cargo.
- Visual Studio Build Tools with the MSVC C/C++ toolchain and Windows SDK.
- Rust target x86_64-pc-windows-msvc.

### Commands

~~~powershell
git clone https://github.com/notgamermx/Rustymeter.git
cd Rustymeter

rustup target add x86_64-pc-windows-msvc
cargo test --workspace
cargo build --workspace --release

.\target\release\Rustymeter.exe --check-skins Build\Skins\illustro
.\target\release\Rustymeter.exe
~~~

The GitHub Actions workflows build and test the workspace on Windows and run the bundled-skin validation step.

## Security notes

- Treat skin packages as untrusted ZIP archives.
- Lua scripts and native plugin DLLs execute code in the user's account context. Only install content from sources you trust.
- WebParser behavior depends on skin configuration and may access network resources.
- Archive extraction validates paths and enforces entry and size limits; report security issues with a minimal reproduction.

## Contributing

Compatibility fixtures, parser/runtime tests, measures, meters, graphics fixes, plugin ABI work, and installer hardening are all useful contributions.

1. Fork the repository and create a focused branch.
2. Include a minimal reproduction or fixture for behavior changes.
3. Run cargo test --workspace on Windows.
4. Explain expected behavior, actual behavior, and any compatibility limitation in the pull request.

## License

Rustymeter is licensed under the **GNU General Public License v2.0 only**. See [LICENSE](LICENSE) for the complete terms.

## Links

- [Source code](https://github.com/notgamermx/Rustymeter)
- [Rainmeter](https://rainmeter.net/)
- [Releases](https://github.com/notgamermx/Rustymeter/releases)

---
**Rustymeter — Your desktop, your way.**
