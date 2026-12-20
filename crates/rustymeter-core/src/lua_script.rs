//! Embedded Lua 5.1 scripting runtime (`mlua` vendored) for Rainmeter `Measure=Script`.

use mlua::{Function, Lua, MultiValue, Value};
use rustymeter_common::logger::Logger;
use std::path::Path;

pub struct LuaScript {
    lua: Lua,
    initialized: bool,
    pub script_file: String,
}

impl LuaScript {
    pub fn new() -> Result<Self, String> {
        let lua = Lua::new();
        {
            let globals = lua.globals();
            let print_fn = lua
                .create_function(|_, args: MultiValue| {
                    let parts: Vec<String> = args
                        .into_iter()
                        .map(|v| match v {
                            Value::String(s) => s.to_string_lossy().to_string(),
                            Value::Integer(i) => i.to_string(),
                            Value::Number(n) => n.to_string(),
                            Value::Boolean(b) => b.to_string(),
                            Value::Nil => "nil".into(),
                            other => format!("{other:?}"),
                        })
                        .collect();
                    Logger::global().notice("Lua", parts.join("\t"));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            globals.set("print", print_fn).map_err(|e| e.to_string())?;

            // Provide default SKIN / SELF tables so scripts don't nil-index
            let skin_tbl = lua.create_table().map_err(|e| e.to_string())?;
            let get_var = lua
                .create_function(|_, (_self, _name, def): (Value, String, Option<String>)| {
                    Ok(def.unwrap_or_default())
                })
                .map_err(|e| e.to_string())?;
            let bang_fn = lua
                .create_function(|_, (_self, cmd): (Value, String)| {
                    Logger::global().debug("Lua", format!("SKIN:Bang({cmd})"));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            skin_tbl.set("GetVariable", get_var).map_err(|e| e.to_string())?;
            skin_tbl.set("Bang", bang_fn).map_err(|e| e.to_string())?;
            globals.set("SKIN", skin_tbl).map_err(|e| e.to_string())?;

            let self_tbl = lua.create_table().map_err(|e| e.to_string())?;
            globals.set("SELF", self_tbl).map_err(|e| e.to_string())?;
        }
        Ok(Self {
            lua,
            initialized: false,
            script_file: String::new(),
        })
    }

    pub fn load_file(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let p = path.as_ref();
        let code = std::fs::read_to_string(p)
            .map_err(|e| format!("Failed to read Lua script {}: {e}", p.display()))?;
        self.lua
            .load(&code)
            .set_name(p.to_string_lossy())
            .exec()
            .map_err(|e| e.to_string())?;
        self.script_file = p.to_string_lossy().into_owned();
        self.initialized = true;
        Ok(())
    }

    pub fn load_source(&mut self, code: &str, name: &str) -> Result<(), String> {
        self.lua
            .load(code)
            .set_name(name)
            .exec()
            .map_err(|e| e.to_string())?;
        self.initialized = true;
        Ok(())
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn call_void(&self, func_name: &str) -> Result<(), String> {
        let Ok(func) = self.lua.globals().get::<Function>(func_name) else {
            return Ok(());
        };
        func.call::<()>(()).map_err(|e| e.to_string())
    }

    pub fn call_update(&self) -> Result<(Option<f64>, Option<String>), String> {
        let Ok(func) = self.lua.globals().get::<Function>("Update") else {
            return Ok((None, None));
        };
        let val: Value = func.call(()).map_err(|e| e.to_string())?;
        Ok(match val {
            Value::Integer(i) => (Some(i as f64), None),
            Value::Number(n) => (Some(n), None),
            Value::String(s) => {
                let st = s.to_string_lossy().to_string();
                let num = st.parse::<f64>().ok();
                (num, Some(st))
            }
            _ => (None, None),
        })
    }

    pub fn call_get_string(&self) -> Option<String> {
        let func: Function = self.lua.globals().get("GetString").ok()?;
        let val: Value = func.call(()).ok()?;
        match val {
            Value::String(s) => Some(s.to_string_lossy().to_string()),
            Value::Integer(i) => Some(i.to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    pub fn call_custom(&self, func_name: &str, args: &[String]) -> Result<Option<String>, String> {
        let func: Function = self
            .lua
            .globals()
            .get(func_name)
            .map_err(|e| e.to_string())?;
        let mv: MultiValue = args
            .iter()
            .map(|a| {
                if let Ok(n) = a.parse::<f64>() {
                    Value::Number(n)
                } else {
                    self.lua
                        .create_string(a)
                        .map(Value::String)
                        .unwrap_or(Value::Nil)
                }
            })
            .collect();
        let ret: Value = func.call(mv).map_err(|e| e.to_string())?;
        Ok(match ret {
            Value::Nil => None,
            Value::String(s) => Some(s.to_string_lossy().to_string()),
            Value::Integer(i) => Some(i.to_string()),
            Value::Number(n) => Some(n.to_string()),
            Value::Boolean(b) => Some(b.to_string()),
            _ => None,
        })
    }

    pub fn exec_inline(&self, code: &str) -> Result<(), String> {
        self.lua.load(code).exec().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_update_and_custom_fn() {
        let mut s = LuaScript::new().unwrap();
        s.load_source(
            r#"
            counter = 0
            function Initialize() counter = 10 end
            function Update() counter = counter + 1; return counter end
            function Greet(name) return "Hello, " .. name end
            "#,
            "test.lua",
        )
        .unwrap();
        s.call_void("Initialize").unwrap();
        let (n, _) = s.call_update().unwrap();
        assert_eq!(n, Some(11.0));
        assert_eq!(s.call_custom("Greet", &["Rustymeter".into()]).unwrap(), Some("Hello, Rustymeter".into()));
    }
}
