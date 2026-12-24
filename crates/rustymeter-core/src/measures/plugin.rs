//! External Rainmeter C-ABI plugin DLL loader (`Initialize`, `Reload`, `Update`, `GetString`,
//! `ExecuteBang`, `Finalize`).

use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use libloading::{Library, Symbol};
use rustymeter_common::logger::Logger;
use rustymeter_common::path_util::{appdata_settings_dir, exe_dir};
use rustymeter_common::string_parser::{from_wide_ptr, to_wide};
use std::ffi::c_void;
use std::path::PathBuf;

type FnInitialize = unsafe extern "system" fn(data: *mut *mut c_void, rm: *mut c_void);
type FnReload = unsafe extern "system" fn(data: *mut c_void, rm: *mut c_void, max_value: *mut f64);
type FnUpdate = unsafe extern "system" fn(data: *mut c_void) -> f64;
type FnGetString = unsafe extern "system" fn(data: *mut c_void) -> *const u16;
type FnExecuteBang = unsafe extern "system" fn(data: *mut c_void, args: *const u16);
type FnFinalize = unsafe extern "system" fn(data: *mut c_void);

/// Live context passed as the opaque `rm` pointer to C-ABI Rainmeter plugins.
///
/// `parser` is only non-null during synchronous `Initialize`/`Reload` callbacks.
pub struct PluginContext {
    pub section_name: String,
    pub skin_name: String,
    pub settings_file: String,
    pub current_path: PathBuf,
    pub parser: *const ConfigParser,
}

unsafe impl Send for PluginContext {}

pub struct PluginMeasure {
    base: MeasureBase,
    plugin_name: String,
    lib: Option<Library>,
    data: *mut c_void,
    ctx: Box<PluginContext>,
    loaded: bool,
}

unsafe impl Send for PluginMeasure {}

impl PluginMeasure {
    pub fn new(name: &str, plugin_name: &str) -> Self {
        let settings_file = appdata_settings_dir()
            .join("Rustymeter.ini")
            .to_string_lossy()
            .into_owned();
        Self {
            base: MeasureBase::new(name, "Plugin"),
            plugin_name: plugin_name.to_owned(),
            lib: None,
            data: std::ptr::null_mut(),
            ctx: Box::new(PluginContext {
                section_name: name.to_owned(),
                skin_name: String::new(),
                settings_file,
                current_path: PathBuf::new(),
                parser: std::ptr::null(),
            }),
            loaded: false,
        }
    }

    fn sync_context(&mut self, parser: &ConfigParser) {
        self.ctx.section_name = self.base.name.clone();
        self.ctx.skin_name = parser.config_name.clone();
        self.ctx.current_path = parser.current_path.clone();
    }

    fn ensure_loaded(&mut self, parser: &ConfigParser) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.sync_context(parser);
        let file = if self.plugin_name.to_ascii_lowercase().ends_with(".dll") {
            self.plugin_name.clone()
        } else {
            format!("{}.dll", self.plugin_name)
        };
        let candidates = [
            parser.make_path_absolute(&file),
            exe_dir().join("Plugins").join(&file),
            appdata_settings_dir().join("Plugins").join(&file),
            // .rmskin packages place DLLs in an architecture subfolder.
            appdata_settings_dir()
                .join("Plugins")
                .join(if cfg!(target_pointer_width = "64") { "64bit" } else { "32bit" })
                .join(&file),
        ];
        for path in &candidates {
            if path.exists() {
                match unsafe { Library::new(path) } {
                    Ok(lib) => {
                        self.ctx.parser = parser as *const ConfigParser;
                        let rm_ptr = self.ctx.as_mut() as *mut PluginContext as *mut c_void;
                        unsafe {
                            if let Ok(init) = lib.get::<Symbol<FnInitialize>>(b"Initialize\0") {
                                init(&mut self.data, rm_ptr);
                            }
                            if let Ok(reload) = lib.get::<Symbol<FnReload>>(b"Reload\0") {
                                let mut max_v = self.base.max_value;
                                reload(self.data, rm_ptr, &mut max_v);
                                if max_v > 0.0 {
                                    self.base.max_value = max_v;
                                }
                            }
                        }
                        self.ctx.parser = std::ptr::null();
                        self.lib = Some(lib);
                        return;
                    }
                    Err(e) => {
                        Logger::global().error(
                            &self.base.name,
                            format!("Failed to load plugin {}: {e}", path.display()),
                        );
                    }
                }
            }
        }
        Logger::global().warn(
            &self.base.name,
            format!("Plugin DLL not found: {file}"),
        );
    }
}

impl Drop for PluginMeasure {
    fn drop(&mut self) {
        if let Some(lib) = &self.lib {
            unsafe {
                if let Ok(fin) = lib.get::<Symbol<FnFinalize>>(b"Finalize\0") {
                    fin(self.data);
                }
            }
        }
    }
}

impl Measure for PluginMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.sync_context(parser);
        if !self.loaded {
            self.ensure_loaded(parser);
        } else if let Some(lib) = &self.lib {
            self.ctx.parser = parser as *const ConfigParser;
            let rm_ptr = self.ctx.as_mut() as *mut PluginContext as *mut c_void;
            unsafe {
                if let Ok(reload) = lib.get::<Symbol<FnReload>>(b"Reload\0") {
                    let mut max_v = self.base.max_value;
                    reload(self.data, rm_ptr, &mut max_v);
                    if max_v > 0.0 {
                        self.base.max_value = max_v;
                    }
                }
            }
            self.ctx.parser = std::ptr::null();
        }
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if let Some(lib) = &self.lib {
            unsafe {
                if let Ok(upd) = lib.get::<Symbol<FnUpdate>>(b"Update\0") {
                    let v = upd(self.data);
                    self.base.apply_value(v);
                }
                if let Ok(gs) = lib.get::<Symbol<FnGetString>>(b"GetString\0") {
                    let ptr = gs(self.data);
                    if !ptr.is_null() {
                        let s = from_wide_ptr(ptr);
                        self.base.string_value = Some(self.base.apply_substitute(&s));
                    }
                }
            }
        }
        self.base.initialized = true;
    }

    fn execute_bang(&mut self, command: &str) {
        if let Some(lib) = &self.lib {
            let wide = to_wide(command);
            unsafe {
                if let Ok(eb) = lib.get::<Symbol<FnExecuteBang>>(b"ExecuteBang\0") {
                    eb(self.data, wide.as_ptr());
                }
            }
        }
    }
}
