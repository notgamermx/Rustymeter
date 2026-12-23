# Rainmeter Compatibility

Rustymeter aims to load Rainmeter-style skins and support familiar configuration, scripting, command, and plugin workflows. Compatibility is incremental and must be evaluated per feature and per skin. A parser accepting an option does not automatically mean the full Rainmeter behavior is reproduced.

## Compatibility areas

| Area | Current implementation evidence | Qualification |
|---|---|---|
| INI configuration | Core ConfigParser and shared INI utilities | Parsing edge cases need fixture coverage |
| Includes and variables | Parser support for includes and variable substitution | Complex nesting/order semantics require comparison |
| Meter styles | Section resolver and style-aware reads | Inheritance edge cases need tests |
| Formulas | Shared expression utilities and parser numeric reads | Function/operator parity is not assumed |
| Bang commands | Core command handler and app forwarding | Command coverage and argument semantics may differ |
| Measures | Built-in modules under core/src/measures | Only implemented measures/options are available |
| Meters | Built-in modules under core/src/meters | Only implemented meter types/options are available |
| Lua | Embedded Lua 5.1 runtime | Rainmeter-specific Lua API parity is separate |
| External plugins | Plugin measure loader and compatibility DLL | ABI exports and callbacks are partial; see DLL.md |
| .rmskin | ZIP inspection and extraction | Metadata and install destinations are limited to implemented behavior |

## What compatibility does not mean

- It does not mean every Rainmeter skin works unchanged.
- It does not mean every measure, meter, bang, option, or Lua API exists.
- It does not mean every third-party plugin can load or behave correctly.
- A plugin built for another architecture cannot be assumed to load into the x64 process.
- Compatibility is not a security guarantee for third-party skins, scripts, packages, or plugins.

## Compatibility test format

Every compatibility fix should include a minimal skin fixture and an expected result.

~~~ini
[Rainmeter]
Update=1000

[MeasureExample]
Measure=Calc
Formula=2 + 3

[MeterExample]
Meter=String
Text=Expected value: [MeasureExample]
~~~

This fixture is illustrative; verify syntax and expected behavior against the Rainmeter version used as the reference.

For each test, record:
1. Rainmeter version and Windows version.
2. Minimal INI/Lua/plugin fixture.
3. Expected behavior in Rainmeter.
4. Actual behavior in Rustymeter.
5. Whether the difference is unsupported, intentional, or a regression.

## Suggested test matrix

- Parser: includes, case handling, comments, escaped values, variables, section variables, and style precedence.
- Measures: update cadence, disabled/paused behavior, averaging, substitutions, and boundary values.
- Meters: layout, clipping, alpha, image sizing, text alignment, and interaction.
- Commands: quoting, argument splitting, forwarding, refresh, and unload lifecycle.
- Lua: callback order, return types, errors, and repeated refresh.
- Plugins: x64 loading, callback ordering, missing optional exports, string lifetime, and shutdown.
- Packages: malformed ZIPs, traversal paths, symlinks/reparse points, duplicate entries, and extraction limits.

## Reporting an issue

Include the smallest skin or plugin that reproduces the issue. Do not upload private tokens, personal paths, or untrusted plugin binaries. State expected Rainmeter behavior and Rustymeter behavior separately.
