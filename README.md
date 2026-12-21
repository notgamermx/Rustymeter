# Rustymeter

**Rustymeter** is a pure-Rust, Windows-native rewrite of [Rainmeter](https://rainmeter.net/), licensed under the GNU GPL v2 license.

* **Repository:** [https://github.com/notgamermx/Rustymeter](https://github.com/notgamermx/Rustymeter)
* **Compatibility:** Rainmeter `.ini` skins, `@Include`, `MeterStyle`, nested `#Variables#`, section variables, math formulas, `!Bang` commands, embedded Lua 5.1 scripting (`mlua`), `.rmskin` packages, Live Desktop Wallpaper (`WorkerW`), and C-ABI plugin DLL exports (`rustymeter.dll` — see [Docs/PluginCompatibility.md](Docs/PluginCompatibility.md)).

## Workspace Architecture

| Crate | Purpose |
| --- | --- |
| `crates/rustymeter-common` | INI parser (ANSI/UTF-8/UTF-16LE), math expression parser, strftime date/time parser, color/entity/wildcard helpers, logger, localization, Win32 system utilities |
| `crates/rustymeter-gfx` | Direct2D, DirectWrite, WIC, and GDI DIB-section layered-window graphics engine (including 9-slice scaling, text effects, and Shape DSL parser) |
| `crates/rustymeter-core` | `ConfigParser`, `IfActions`, `CommandHandler`, `LuaScript`, all built-in measures & 12 meters, `Skin` engine, `SkinRegistry`, `SkinInstaller`, and desktop host |
| `crates/rustymeter-dll` | C-ABI compatible `rustymeter.dll` exporting `RmReadString`, `RmReadFormula`, `RmReplaceVariables`, `RmPathToAbsolute`, `RmExecute`, `RmGet`, `RmLog`, `RmLogF`, `LSLog`, `ReadConfigString`, `PluginBridge`, plus ordinals `@1`/`@8`/`@9` (with a tiny C shim in `src/varargs.c` for variadic `RmLogF`) |
| `crates/rustymeter-app` | `Rustymeter.exe` desktop launcher, CLI `!Bang` forwarder, and headless `--check-skins` validator |
| `crates/rustymeter-installer` | `SkinInstaller.exe` `.rmskin` package installer |

### Preserved Assets

* `ThirdParty/` — kept intact as requested
* `Build/Skins/illustro/` — bundled reference skins
* `Language/` — localization `.inc` files
* `Docs/` — reference documentation
* `assets/` — migrated application icons and manifest

## Build & Test

Requires Rust (MSVC toolchain `x86_64-pc-windows-msvc`) on Windows:

```powershell
# Run all unit and integration tests (including all 8 bundled illustro skins)
cargo test --workspace

# Build release binaries (Rustymeter.exe, SkinInstaller.exe, rustymeter.dll)
cargo build --workspace --release

# Validate skins headlessly
.\target\release\Rustymeter.exe --check-skins Build\Skins\illustro

# Run on desktop
.\target\release\Rustymeter.exe
```

## Security & Privacy

* **`.rmskin` Installer:** Enforces strict ZIP path-traversal validation, symlink rejection, and archive extraction size/entry limits.
* **`WebParser`:** Only `http://` and `https://` URLs are fetched by default. Local `file://` reads are disabled unless `AllowLocalFiles=1` is explicitly set in the measure, and are restricted to Rustymeter's permitted directories with a 4 MiB size cap.
* **Network Privacy:** Rustymeter transmits no telemetry or data by default. Skins installed by the user may transmit data — for example, via `WebParser` — only as configured by that skin.
