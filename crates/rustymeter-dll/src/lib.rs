//! Rainmeter C-ABI compatible DLL exports (`rustymeter.dll`).

use rustymeter_common::language::Language;
use rustymeter_common::logger::{LogLevel, Logger};
use rustymeter_common::path_util::resolve_path;
use rustymeter_common::string_parser::{from_wide_ptr, to_wide};
use rustymeter_core::measures::plugin::PluginContext;
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    static TLS_BUF: RefCell<Vec<u16>> = RefCell::new(vec![0]);
}

static DEBUG_MODE: AtomicBool = AtomicBool::new(false);

fn return_wide(s: &str) -> *const u16 {
    TLS_BUF.with(|buf| {
        let mut b = buf.borrow_mut();
        *b = to_wide(s);
        b.as_ptr()
    })
}

unsafe fn as_context<'a>(rm: *mut c_void) -> Option<&'a PluginContext> {
    if rm.is_null() {
        None
    } else {
        Some(&*(rm as *const PluginContext))
    }
}

fn is_meter_section(parser: &rustymeter_core::ConfigParser, section: &str) -> bool {
    parser
        .get_section(section)
        .and_then(|s| s.get_raw("meter"))
        .is_some()
}

const RMG_MEASURENAME: i32 = 0;
const RMG_SKIN: i32 = 1;
const RMG_SETTINGSFILE: i32 = 2;
const RMG_SKINNAME: i32 = 3;
const RMG_SKINWINDOWHANDLE: i32 = 4;
const RMG_APIVERSION: i32 = 12;

#[no_mangle]
pub unsafe extern "system" fn RmReadString(
    rm: *mut c_void,
    option: *const u16,
    def_value: *const u16,
    replace_measures: i32,
) -> *const u16 {
    let def = if def_value.is_null() {
        String::new()
    } else {
        from_wide_ptr(def_value)
    };
    if let Some(ctx) = as_context(rm) {
        if !ctx.parser.is_null() && !option.is_null() {
            let opt = from_wide_ptr(option);
            let parser = &*ctx.parser;
            let mut val = parser.read_string(&ctx.section_name, &opt, &def, false, None);
            if replace_measures != 0 {
                val = parser.replace_variables(&val, Some(&ctx.section_name));
            }
            return return_wide(&val);
        }
    }
    return_wide(&def)
}

#[no_mangle]
pub unsafe extern "system" fn RmReadStringFromSection(
    rm: *mut c_void,
    section: *const u16,
    option: *const u16,
    def_value: *const u16,
    replace_measures: i32,
) -> *const u16 {
    let def = if def_value.is_null() {
        String::new()
    } else {
        from_wide_ptr(def_value)
    };
    if let Some(ctx) = as_context(rm) {
        if !ctx.parser.is_null() && !section.is_null() && !option.is_null() {
            let sec = from_wide_ptr(section);
            let opt = from_wide_ptr(option);
            let parser = &*ctx.parser;
            let use_style = is_meter_section(parser, &sec);
            let mut val = parser.read_string(&sec, &opt, &def, use_style, None);
            if replace_measures != 0 {
                val = parser.replace_variables(&val, Some(&sec));
            }
            return return_wide(&val);
        }
    }
    return_wide(&def)
}

#[no_mangle]
pub unsafe extern "system" fn RmReadFormula(
    rm: *mut c_void,
    option: *const u16,
    def_value: f64,
) -> f64 {
    if let Some(ctx) = as_context(rm) {
        if !ctx.parser.is_null() && !option.is_null() {
            let opt = from_wide_ptr(option);
            let parser = &*ctx.parser;
            return parser.read_float(&ctx.section_name, &opt, def_value, false, None);
        }
    }
    def_value
}

#[no_mangle]
pub unsafe extern "system" fn RmReadFormulaFromSection(
    rm: *mut c_void,
    section: *const u16,
    option: *const u16,
    def_value: f64,
) -> f64 {
    if let Some(ctx) = as_context(rm) {
        if !ctx.parser.is_null() && !section.is_null() && !option.is_null() {
            let sec = from_wide_ptr(section);
            let opt = from_wide_ptr(option);
            let parser = &*ctx.parser;
            let use_style = is_meter_section(parser, &sec);
            return parser.read_float(&sec, &opt, def_value, use_style, None);
        }
    }
    def_value
}

#[no_mangle]
pub unsafe extern "system" fn RmReplaceVariables(rm: *mut c_void, str_ptr: *const u16) -> *const u16 {
    if str_ptr.is_null() {
        return return_wide("");
    }
    let raw = from_wide_ptr(str_ptr);
    if let Some(ctx) = as_context(rm) {
        if !ctx.parser.is_null() {
            let parser = &*ctx.parser;
            let expanded = parser.replace_variables(&raw, Some(&ctx.section_name));
            return return_wide(&expanded);
        }
    }
    return_wide(&raw)
}

#[no_mangle]
pub unsafe extern "system" fn RmPathToAbsolute(
    rm: *mut c_void,
    relative_path: *const u16,
) -> *const u16 {
    if relative_path.is_null() {
        return return_wide("");
    }
    let raw = from_wide_ptr(relative_path);
    if let Some(ctx) = as_context(rm) {
        if !ctx.current_path.as_os_str().is_empty() {
            let abs = resolve_path(&ctx.current_path, &raw);
            return return_wide(&abs.to_string_lossy());
        }
    }
    return_wide(&raw)
}

#[no_mangle]
pub unsafe extern "system" fn RmGet(rm: *mut c_void, get_type: i32) -> *mut c_void {
    if let Some(ctx) = as_context(rm) {
        match get_type {
            RMG_MEASURENAME => return return_wide(&ctx.section_name) as *mut c_void,
            RMG_SETTINGSFILE => return return_wide(&ctx.settings_file) as *mut c_void,
            RMG_SKINNAME => return return_wide(&ctx.skin_name) as *mut c_void,
            RMG_SKIN => return rm,
            RMG_SKINWINDOWHANDLE => return std::ptr::null_mut(),
            RMG_APIVERSION => return 3usize as *mut c_void,
            _ => return std::ptr::null_mut(),
        }
    }
    match get_type {
        RMG_MEASURENAME | RMG_SETTINGSFILE | RMG_SKINNAME => return_wide("") as *mut c_void,
        RMG_SKIN | RMG_SKINWINDOWHANDLE => std::ptr::null_mut(),
        RMG_APIVERSION => 3usize as *mut c_void,
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "system" fn RmExecute(_skin: *mut c_void, command: *const u16) {
    if command.is_null() {
        return;
    }
    let cmd = from_wide_ptr(command);
    if !cmd.is_empty() {
        let _ = rustymeter_core::app::forward_bang_to_running_instance(&cmd);
    }
}

#[no_mangle]
pub unsafe extern "system" fn RmLog(rm: *mut c_void, level: i32, message: *const u16) {
    if message.is_null() {
        return;
    }
    let lvl = LogLevel::from_i32(level);
    if lvl != LogLevel::Debug || DEBUG_MODE.load(Ordering::Relaxed) || Logger::global().is_debug() {
        let source = as_context(rm)
            .map(|c| c.section_name.as_str())
            .unwrap_or("Plugin");
        Logger::global().log(lvl, source, &from_wide_ptr(message));
    }
}

#[no_mangle]
pub unsafe extern "system" fn LSLog(level: i32, _unused: *const u16, message: *const u16) -> i32 {
    if !message.is_null() {
        Logger::global().log(LogLevel::from_i32(level), "", &from_wide_ptr(message));
    }
    1
}

#[no_mangle]
pub unsafe extern "system" fn ReadConfigString(
    _section: *const u16,
    _option: *const u16,
    def_value: *const u16,
) -> *const u16 {
    if def_value.is_null() {
        return return_wide("");
    }
    return_wide(&from_wide_ptr(def_value))
}

#[no_mangle]
pub unsafe extern "system" fn PluginBridge(command: *const u16, _data: *const u16) -> *const u16 {
    if command.is_null() {
        return return_wide("noop");
    }
    return_wide("noop")
}

#[no_mangle]
pub unsafe extern "system" fn RainmeterMain(_cmd_line: *const u16) -> i32 {
    rustymeter_core::app::run_main()
}

#[no_mangle]
pub unsafe extern "system" fn SkinInstallerMain(cmd_line: *const u16) -> i32 {
    let raw = if cmd_line.is_null() {
        String::new()
    } else {
        from_wide_ptr(cmd_line)
    };
    let args = rustymeter_core::command_handler::split_args(&raw);
    rustymeter_core::skin_installer::run_skin_installer(&args)
}

#[no_mangle]
pub unsafe extern "system" fn GetLanguageString(id: u32) -> *const u16 {
    let s = Language::global().get_string(id);
    return_wide(&s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustymeter_core::{BuiltinVars, ConfigParser};
    use std::path::PathBuf;

    #[test]
    fn plugin_context_c_abi_lookups() {
        let tmp = std::env::temp_dir().join(format!("rustymeter_dll_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let skin_dir = tmp.join("DemoSkin");
        std::fs::create_dir_all(&skin_dir).unwrap();
        let ini_path = skin_dir.join("Skin.ini");
        std::fs::write(
            &ini_path,
            "[Variables]\nGreeting=Hello\nBase=15\n[styleText]\nFontSize=12\n[MyPlugin]\nMeasure=Plugin\nPlugin=Custom.dll\nLabel=#Greeting# World\nValue=(#Base# * 2 + 12)\n[MyMeter]\nMeter=String\nMeterStyle=styleText\nText=MeterText\n",
        )
        .unwrap();

        let builtins = BuiltinVars {
            skins_path: tmp.clone(),
            ..Default::default()
        };
        let mut parser = ConfigParser::new();
        parser.load_file(&ini_path, &tmp, &builtins).unwrap();

        let mut ctx = PluginContext {
            section_name: "MyPlugin".into(),
            skin_name: "DemoSkin".into(),
            settings_file: "C:\\Settings\\Rustymeter.ini".into(),
            current_path: skin_dir.clone(),
            parser: &parser as *const ConfigParser,
        };
        let rm = &mut ctx as *mut PluginContext as *mut c_void;

        unsafe {
            let label = from_wide_ptr(RmReadString(
                rm,
                to_wide("Label").as_ptr(),
                to_wide("fallback").as_ptr(),
                1,
            ));
            assert_eq!(label, "Hello World");

            let missing = from_wide_ptr(RmReadString(
                rm,
                to_wide("Missing").as_ptr(),
                to_wide("fallback").as_ptr(),
                1,
            ));
            assert_eq!(missing, "fallback");

            let sec_str = from_wide_ptr(RmReadStringFromSection(
                rm,
                to_wide("MyMeter").as_ptr(),
                to_wide("FontSize").as_ptr(),
                to_wide("8").as_ptr(),
                1,
            ));
            assert_eq!(sec_str, "12");

            let val = RmReadFormula(rm, to_wide("Value").as_ptr(), -1.0);
            assert_eq!(val, 42.0);

            let sec_val = RmReadFormulaFromSection(
                rm,
                to_wide("MyMeter").as_ptr(),
                to_wide("FontSize").as_ptr(),
                0.0,
            );
            assert_eq!(sec_val, 12.0);

            let expanded = from_wide_ptr(RmReplaceVariables(
                rm,
                to_wide("#Greeting# from #CURRENTSECTION#").as_ptr(),
            ));
            assert_eq!(expanded, "Hello from MyPlugin");

            let abs = from_wide_ptr(RmPathToAbsolute(rm, to_wide("sub\\file.txt").as_ptr()));
            assert_eq!(PathBuf::from(abs), skin_dir.join("sub\\file.txt"));

            assert_eq!(
                from_wide_ptr(RmGet(rm, RMG_MEASURENAME) as *const u16),
                "MyPlugin"
            );
            assert_eq!(
                from_wide_ptr(RmGet(rm, RMG_SKINNAME) as *const u16),
                "DemoSkin"
            );
            assert_eq!(
                from_wide_ptr(RmGet(rm, RMG_SETTINGSFILE) as *const u16),
                "C:\\Settings\\Rustymeter.ini"
            );
            assert_eq!(RmGet(rm, RMG_APIVERSION) as usize, 3);
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
