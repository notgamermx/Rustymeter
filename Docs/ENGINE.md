# Runtime Engine

This guide follows a skin from configuration input to a visible desktop window. See [Architecture](ARCHITECTURE.md) and [Core](CORE.md) for crate/module maps.

## 1. Configuration
A skin is described by Rainmeter-style INI files. Core reads sections and options, resolves includes and variables, and provides typed accessors for strings, integers, booleans, and numeric expressions. Section resolution supports style-aware option lookup.

Configuration compatibility is not identical to full Rainmeter compatibility. Unsupported options may be ignored or behave differently; report gaps with a minimal fixture.

## 2. Measures
Measures are runtime data sources. The source tree separates implementations into modules for calculation, CPU, disk space, memory, network, registry, scripts, time, WebParser, plugins, and other system information.

The shared measure base tracks current/previous values, ranges, inversion, disabled/paused state, update dividers, groups, averaging, substitutions, and conditional actions. Concrete measures read their own options and update their value.

A measure's presence does not imply every Rainmeter option for that measure is implemented.

## 3. Meters
Meters consume configuration and measure values to describe visible skin content. Core meter modules implement supported meter types and options. The graphics crate supplies native rendering primitives; it does not own INI semantics.

New meter behavior should include a fixture covering parsing, value binding, geometry, and rendering.

## 4. Update and render lifecycle
1. The host loads or refreshes a skin.
2. The parser and skin runtime resolve configuration state.
3. Measures are initialized and updated according to their scheduling options.
4. Meters resolve their inputs and produce drawing work.
5. The graphics layer renders into a native surface.
6. The Windows host presents the surface and handles window/input messages.
7. Commands and user actions can request refresh, unload, or other supported operations.

This is the architectural lifecycle, not a guarantee that every action is synchronous or occurs on one thread. Check implementation before changing ordering or locking.

## 5. Scripting
Core embeds Lua 5.1 using mlua. Lua language support and Rainmeter's complete Lua host API are separate compatibility concerns; verify host functions individually.

Test callback order, return values, errors, and repeated refresh with repeatable fixtures.

## 6. Native graphics
The graphics crate uses Windows APIs including Direct2D, DirectWrite, WIC, and GDI. The project uses native surfaces and Windows windowing rather than a browser renderer.

Rendering work should preserve alpha behavior, DPI correctness, resource lifetime, and predictable cleanup. Add screenshot or pixel-level regression cases where feasible.

## 7. Skin package installation
The installer reads .rmskin as a ZIP archive, inspects RMSKIN.ini, and extracts recognized content categories into configured skin/settings locations. It enforces entry-count and uncompressed-size limits and validates paths before writing.

Treat packages as untrusted. Tests should cover traversal, symlink/reparse-point destinations, malformed archives, and resource limits.

## 8. Trust boundaries
- INI files and package metadata are untrusted input.
- Lua scripts and third-party plugins execute code in the user's account context.
- WebParser can access network resources; local-file behavior is separately gated in its implementation.
- A native plugin DLL has the trust implications of any other native code loaded into the process.

Compatibility is not a security guarantee.
