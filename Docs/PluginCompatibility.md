# Rainmeter Plugin C-ABI Compatibility

Rustymeter implements Rainmeter's C-ABI plugin interface in `rustymeter-dll` (`rustymeter.dll`) and loads external plugin DLLs via `PluginMeasure` in `crates/rustymeter-core/src/measures/plugin.rs`.

## Plugin Lifecycle Exports (Plugin → Host)

| Export | Status | Notes |
| --- | --- | --- |
| `Initialize(void** data, void* rm)` | Supported | Called once when the plugin measure loads; `rm` points to `PluginContext` with live `ConfigParser`. |
| `Reload(void* data, void* rm, double* maxValue)` | Supported | Called after `Initialize`; updates `maxValue` if `> 0.0`. |
| `Update(void* data)` | Supported | Called each measure update cycle; returns `f64`. |
| `GetString(void* data)` | Supported | Returns wide string (`*const u16`) for string value. |
| `ExecuteBang(void* data, LPCWSTR args)` | Supported | Dispatches `!CommandMeasure` bangs to the plugin. |
| `Finalize(void* data)` | Supported | Called on drop to free plugin state. |

## Host API Exports (`rustymeter.dll` → Plugin)

| Export | Status | Notes |
| --- | --- | --- |
| `RmReadString` | Supported | Reads option from plugin section; honors `replace_measures != 0`. |
| `RmReadStringFromSection` | Supported | Reads option from target section (with `MeterStyle` resolution for meters); honors `replace_measures != 0`. |
| `RmReadFormula` | Supported | Evaluates numeric formula from plugin section. |
| `RmReadFormulaFromSection` | Supported | Evaluates numeric formula from target section. |
| `RmReplaceVariables` | Supported | Expands `#Variables#` and `[Section]` references. |
| `RmPathToAbsolute` | Supported | Resolves relative paths against the skin's `current_path`. |
| `RmGet` | Partial | Supports `RMG_MEASURENAME` (`0`), `RMG_SKIN` (`1`), `RMG_SETTINGSFILE` (`2`), `RMG_SKINNAME` (`3`), `RMG_APIVERSION` (`12`, returns `3`). `RMG_SKINWINDOWHANDLE` (`4`) currently returns `NULL`. |
| `RmExecute` | Supported | Forwards `!Bang` commands to the running Rustymeter instance. |
| `RmLog` / `RmLogF` | Supported | Logs plugin messages (`RmLogF` via `src/varargs.c` shim). |
| `LSLog` | Supported | Legacy LiteStep-compatible logging export. |
| `ReadConfigString` | Stub | Returns `def_value` for legacy config lookups. |
| `PluginBridge` | Stub | Returns `"noop"`. |

## Architecture & Bit-width

- 64-bit (`x86_64-pc-windows-msvc`) plugins are supported when compiled for 64-bit Windows. 32-bit Rainmeter plugins cannot be loaded into a 64-bit process.
