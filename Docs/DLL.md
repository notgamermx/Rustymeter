# DLL and Plugin Compatibility

Rustymeter has two related plugin mechanisms:

1. rustymeter.dll exports a set of Rainmeter-style host functions for compatibility.
2. The core plugin measure loads an external plugin DLL and invokes its plugin callbacks.

This is a compatibility layer, not a complete implementation of every Rainmeter plugin API.

## Host-side exports

The current rustymeter-dll source includes host functions for reading strings and formulas, replacing variables, resolving paths, retrieving selected plugin context, executing commands, logging, language strings, and starting the app/installer entry points.

Some exports are compatibility placeholders rather than complete implementations. In particular, the current source documents ReadConfigString as returning the supplied default, PluginBridge as a no-op placeholder, and RmGet(RMG_SKINWINDOWHANDLE) as returning a null handle. Consult the export definitions before relying on a specific function. Verify the produced binary's export table when changing names or ordinals.

## External plugin loading
The core plugin measure searches for a configured DLL relative to the skin, in the application's Plugins directory, and in the user's Rustymeter settings Plugins directory.

The loader recognizes optional callbacks including Initialize, Reload, Update, GetString, ExecuteBang, and Finalize. A missing optional callback is not proof that all plugin behavior is supported.

The plugin is loaded into the Rustymeter process. Use only trusted native DLLs built for the process architecture and compatible calling convention.

## Plugin context
The loader passes an opaque context with information such as the measure section, skin, settings file, current skin path, and parser access. The parser pointer is scoped to synchronous initialization/reload callbacks and must not be retained beyond the callback.

## Known limitations
- The exported API is a subset, not full Rainmeter SDK parity.
- RmGet(RMG_SKINWINDOWHANDLE) currently returns a null handle.
- ReadConfigString currently returns the caller-provided default.
- PluginBridge currently returns a no-op placeholder.
- Optional callbacks absent from a plugin are skipped.
- A successful DLL load does not prove that the plugin's full behavior is supported.
- The current workspace targets Windows x64; plugin architecture must match the host process.

## ABI maintenance checklist
- Preserve exact symbol names, calling conventions, pointer widths, and string encoding.
- Keep returned UTF-16 string storage valid for its documented lifetime.
- Validate null pointers before dereferencing.
- Keep parser pointers scoped to synchronous callbacks.
- Test missing exports and initialization/update/finalization ordering.
- Inspect the built DLL export table after changing symbols or ordinal mappings.
- Add a small native test plugin where possible; Rust unit tests alone do not validate a C ABI.

## Build output
The release build produces rustymeter.dll from the rustymeter-dll crate. The exact output path depends on Cargo's target directory and build profile.
