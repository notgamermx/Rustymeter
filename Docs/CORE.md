# Core Runtime

The rustymeter-core crate owns the skin/runtime domain. It is the central implementation crate used by the Windows application and plugin compatibility layer.

## Responsibilities
- Parse and resolve skin INI configuration.
- Manage skin state and the skin registry.
- Instantiate and update measures.
- Resolve meter configuration and renderable state.
- Execute supported Rainmeter-style bang commands.
- Embed and invoke Lua 5.1 scripts.
- Coordinate skin management and application lifecycle.
- Inspect and install .rmskin packages.

## Module map

| Module/path | Responsibility |
|---|---|
| config_parser.rs | INI-backed configuration access, variable/style resolution, typed reads |
| command_handler.rs | Command parsing and supported bang-command dispatch |
| if_actions.rs | Conditional action configuration and evaluation |
| lua_script.rs | Embedded Lua state and callback invocation |
| measures/ | Measure trait/base, built-in measures, external plugin measure |
| meters/ | Meter trait/base and supported meter implementations |
| skin.rs | Skin model, configuration, and runtime behavior |
| skin_registry.rs | Skin registration/discovery state |
| manage_ui.rs | Data and interaction state for skin management UI |
| app.rs | Windows desktop host and application lifecycle integration |
| wallpaper.rs | Live wallpaper integration |
| skin_installer.rs | .rmskin metadata inspection and package extraction |

## Measure pipeline
Concrete measures implement the shared Measure interface. MeasureBase contains common scheduling and formatting state: current and previous values, min/max range, inversion, disabled/paused flags, update divider, groups, averaging, substitutions, and conditional actions.

The factory/registry selects the concrete implementation from the configured Measure type. New measure types should include tests for option parsing, initialization, update behavior, and errors.

## Meter pipeline
Meters are selected from their configured Meter type and use resolved configuration and measure values. Meter geometry and drawing are passed to rustymeter-gfx. Keep Rainmeter-specific parsing rules in core and native rendering primitives in the graphics crate.

## Commands and lifecycle
The command handler parses supported bang commands and coordinates operations such as refresh and skin management with the application host. The app also supports forwarding commands to an existing instance.

When changing lifecycle behavior, test first load, repeated refresh, missing/invalid INI, unload, duplicate open request, and shutdown. Pay attention to native window, graphics resource, plugin library, and Lua state ownership.

## Error handling
- Invalid user configuration should produce useful diagnostics rather than panics.
- Missing optional plugin exports should follow documented fallback behavior.
- Native handles and loaded libraries must not outlive their owning runtime state.
- Installer failures should not write outside configured destinations.

## Tests

~~~powershell
cargo test -p rustymeter-core
cargo test --workspace
~~~

Add regression tests close to the module that owns the behavior. Prefer minimal fixtures over relying only on the bundled illustro skin.
