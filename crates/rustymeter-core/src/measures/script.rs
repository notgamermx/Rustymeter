use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::lua_script::LuaScript;
use rustymeter_common::logger::Logger;

pub struct ScriptMeasure {
    base: MeasureBase,
    script_file: String,
    lua: Option<LuaScript>,
}

impl ScriptMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Script"),
            script_file: String::new(),
            lua: None,
        }
    }
}

impl Measure for ScriptMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let file = parser.read_string(&self.base.name, "ScriptFile", "", false, resolver);
        if !file.is_empty() && file != self.script_file {
            let abs = parser.make_path_absolute(&file);
            match LuaScript::new() {
                Ok(mut lua) => {
                    if let Err(e) = lua.load_file(&abs) {
                        Logger::global().error(&self.base.name, format!("Lua load error: {e}"));
                    } else if let Err(e) = lua.call_void("Initialize") {
                        Logger::global().error(&self.base.name, format!("Lua Initialize error: {e}"));
                    }
                    self.lua = Some(lua);
                    self.script_file = file;
                }
                Err(e) => {
                    Logger::global().error(&self.base.name, format!("Lua init error: {e}"));
                }
            }
        }
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if let Some(lua) = &self.lua {
            match lua.call_update() {
                Ok((num, str_opt)) => {
                    if let Some(n) = num {
                        self.base.apply_value(n);
                    }
                    if let Some(s) = str_opt.or_else(|| lua.call_get_string()) {
                        self.base.string_value = Some(self.base.apply_substitute(&s));
                    }
                }
                Err(e) => {
                    Logger::global().error(&self.base.name, format!("Lua Update error: {e}"));
                }
            }
        }
        self.base.initialized = true;
    }

    fn execute_bang(&mut self, command: &str) {
        if let Some(lua) = &self.lua {
            if let Err(e) = lua.exec_inline(command) {
                Logger::global().error(&self.base.name, format!("Lua CommandMeasure error: {e}"));
            }
        }
    }

    fn call_custom_func(&self, func: &str, args: &[String]) -> Option<String> {
        self.lua.as_ref()?.call_custom(func, args).ok().flatten()
    }
}
