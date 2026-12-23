# Architecture

This guide describes the current Cargo workspace and the intended subsystem boundaries. It is an implementation map, not a claim that every Rainmeter subsystem is complete.

## Workspace overview

~~~text
Rustymeter.exe / SkinInstaller.exe
              |
              v
        rustymeter-core <----> rustymeter-gfx
              |
              v
       rustymeter-common

External plugin DLLs
       | load/callbacks
       v
rustymeter-core plugin measure

rustymeter.dll
       | exported host-side C ABI
       v
Rainmeter-style plugin API surface
~~~

The diagram is conceptual. The main application and skin installer are separate executable entry points. Core owns most skin/runtime behavior, while the DLL crate provides a native compatibility surface.

## Crate responsibilities

### rustymeter-common
Shared low-level utilities such as INI/text helpers, expression/date parsing, color/string/path utilities, logging, localization, and Windows helpers. It should not own skin lifecycle or UI policy.

### rustymeter-gfx
Windows-native drawing infrastructure built on Direct2D, DirectWrite, Windows Imaging Component, and GDI. It should not parse Rainmeter skin configuration.

### rustymeter-core
The runtime/domain layer: skin configuration, variables and styles, measures, meters, commands, Lua integration, skin state, and package installation.

### rustymeter-dll
The rustymeter.dll compatibility surface. It exports functions expected by Rainmeter-style plugins and adapts calls to the current plugin context and core functionality. A C shim handles the variadic logging entry point.

### rustymeter-app
The main Windows executable. It starts the desktop host, routes command-line operations, forwards commands to an existing instance, and provides headless skin validation.

### rustymeter-installer
The standalone SkinInstaller.exe entry point. Package inspection and extraction are implemented in core.

## High-level runtime flow

1. The application initializes its Windows host and discovers requested skin configurations.
2. Core loads the INI configuration and resolves sections, includes, variables, and styles.
3. Measures are initialized and updated according to their configuration.
4. Meters consume resolved configuration and measure values to produce drawing work.
5. The graphics crate renders to a native surface; the host presents it in a Windows window.
6. Bang commands and user interactions are routed into the core/application command path.
7. Lua scripts and external plugin DLLs are invoked through their runtime adapters.

Consult implementation when changing scheduling, threading, rendering, or lifecycle ordering.

## Dependency rules

- Put shared low-level utilities in rustymeter-common.
- Keep Windows drawing and surface management in rustymeter-gfx.
- Keep skin semantics and runtime state in rustymeter-core.
- Keep ABI adaptation in rustymeter-dll; do not leak C ABI concerns into parser and meter code.
- Keep executable startup and OS orchestration in app/installer crates.
- Add regression tests at the lowest layer that owns the behavior.

## Where to start

| Task | Source location |
|---|---|
| INI, variables, styles | crates/rustymeter-core/src/config_parser.rs |
| Measures | crates/rustymeter-core/src/measures/ |
| Meters | crates/rustymeter-core/src/meters/ |
| Lua | crates/rustymeter-core/src/lua_script.rs |
| Commands | crates/rustymeter-core/src/command_handler.rs |
| Skin lifecycle | crates/rustymeter-core/src/skin.rs and app.rs |
| Native drawing | crates/rustymeter-gfx/src/ |
| Plugin ABI | crates/rustymeter-dll/src/lib.rs |
| Package extraction | crates/rustymeter-core/src/skin_installer.rs |
