//! Rainmeter-compatible `.ini` configuration parser with `@Include`, `MeterStyle`, `@Inherit`,
//! nested `#Variable#` expansion, `[Section]`/`[&Measure]` variables, and `(formula)` evaluation.

use indexmap::IndexMap;
use rustymeter_common::ini::{parse_key_value, parse_section_header, trim_win, DecodedText};
use rustymeter_common::logger::Logger;
use rustymeter_common::math_parser::{MathParser, ParseMode};
use rustymeter_common::path_util::{ensure_trailing_backslash, resolve_path};
use rustymeter_common::string_parser::{parse_color, parse_rect_i, Color, RectI};
use rustymeter_common::win_util::{enumerate_monitors, primary_screen_size, virtual_screen_rect};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct SectionData {
    pub name: String,
    /// lowercase key -> (orig key, raw value)
    pub options: IndexMap<String, (String, String)>,
}

impl SectionData {
    pub fn get_raw(&self, key: &str) -> Option<&str> {
        self.options
            .get(&key.to_ascii_lowercase())
            .map(|(_, v)| v.as_str())
    }

    pub fn set_raw(&mut self, key: &str, value: &str) {
        let lk = key.to_ascii_lowercase();
        self.options.insert(lk, (key.to_owned(), value.to_owned()));
    }
}

/// Optional resolver callback so section variables `[Measure]` / `[&Measure:Func()]` / `[Meter:X]`
/// can query live measures & meters during option reads.
pub trait SectionResolver {
    fn measure_string(&self, name: &str, autoscale: bool, num_format: Option<&str>) -> Option<String>;
    fn measure_number(&self, name: &str) -> Option<f64>;
    fn meter_property(&self, name: &str, prop: &str) -> Option<String>;
    fn measure_custom_func(&self, name: &str, func: &str, args: &[String]) -> Option<String>;
}

pub struct BuiltinVars {
    pub program_path: PathBuf,
    pub settings_path: PathBuf,
    pub skins_path: PathBuf,
    pub plugins_path: PathBuf,
    pub addons_path: PathBuf,
    pub config_editor: String,
}

impl Default for BuiltinVars {
    fn default() -> Self {
        let exe = rustymeter_common::path_util::exe_dir();
        let settings = rustymeter_common::path_util::appdata_settings_dir();
        Self {
            skins_path: settings.join("Skins"),
            plugins_path: exe.join("Plugins"),
            addons_path: settings.join("Addons"),
            program_path: exe,
            settings_path: settings,
            config_editor: "notepad.exe".into(),
        }
    }
}

pub struct ConfigParser {
    /// lowercase section name -> SectionData (preserves file order)
    sections: IndexMap<String, SectionData>,
    /// lowercase variable name -> value
    variables: HashMap<String, String>,
    /// builtin lowercase variable name -> value
    builtins: HashMap<String, String>,
    pub file_path: PathBuf,
    pub current_path: PathBuf,
    pub config_name: String,
    pub resource_path: PathBuf,
    pub dynamic_variables_enabled: bool,
    pub skin_rect: RectI,
}

impl ConfigParser {
    pub fn new() -> Self {
        Self {
            sections: IndexMap::new(),
            variables: HashMap::new(),
            builtins: HashMap::new(),
            file_path: PathBuf::new(),
            current_path: PathBuf::new(),
            config_name: String::new(),
            resource_path: PathBuf::new(),
            dynamic_variables_enabled: true,
            skin_rect: RectI::default(),
        }
    }

    pub fn load_file(
        &mut self,
        ini_path: impl AsRef<Path>,
        skins_root: impl AsRef<Path>,
        builtins: &BuiltinVars,
    ) -> std::io::Result<()> {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let ini_path = {
            let p = ini_path.as_ref();
            if p.is_absolute() { p.to_path_buf() } else { rustymeter_common::path_util::normalize_path(&cwd.join(p)) }
        };
        let skins_root_buf = {
            let p = skins_root.as_ref();
            if p.is_absolute() { p.to_path_buf() } else { rustymeter_common::path_util::normalize_path(&cwd.join(p)) }
        };
        let skins_root = skins_root_buf.as_path();
        self.sections.clear();
        self.variables.clear();
        self.builtins.clear();

        self.file_path = ini_path.clone();
        self.current_path = ini_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));

        let rel = ini_path
            .strip_prefix(skins_root)
            .ok()
            .and_then(|p| p.parent())
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .unwrap_or_else(|| {
                self.current_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
        self.config_name = rel.clone();

        let root_config = rel
            .split('\\')
            .next()
            .unwrap_or(&rel)
            .to_owned();
        let root_config_path = skins_root.join(&root_config);
        self.resource_path = root_config_path.join("@Resources");

        self.populate_builtins(builtins, &root_config, &root_config_path);

        let mut visited = HashSet::new();
        self.read_ini_recursive(&ini_path, &mut visited, 0)?;

        // Copy [Variables] into self.variables
        if let Some(vars) = self.sections.get("variables") {
            let pairs: Vec<(String, String)> = vars
                .options
                .values()
                .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
                .collect();
            for (k, v) in pairs {
                self.variables.insert(k, v);
            }
        }
        Ok(())
    }

    fn populate_builtins(&mut self, b: &BuiltinVars, root_config: &str, root_config_path: &Path) {
        let mut set = |k: &str, v: String| {
            self.builtins.insert(k.to_ascii_lowercase(), v);
        };
        let file_name = self
            .file_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        set("CURRENTPATH", ensure_trailing_backslash(&self.current_path.to_string_lossy()));
        set("CURRENTFILE", file_name);
        set("CURRENTCONFIG", self.config_name.clone());
        set("ROOTCONFIG", root_config.to_owned());
        set("ROOTCONFIGPATH", ensure_trailing_backslash(&root_config_path.to_string_lossy()));
        set("@", ensure_trailing_backslash(&self.resource_path.to_string_lossy()));
        set("SKINSPATH", ensure_trailing_backslash(&b.skins_path.to_string_lossy()));
        set("SETTINGSPATH", ensure_trailing_backslash(&b.settings_path.to_string_lossy()));
        set("PROGRAMPATH", ensure_trailing_backslash(&b.program_path.to_string_lossy()));
        set("PROGRAMDRIVE", rustymeter_common::path_util::get_drive(&b.program_path));
        set("PLUGINSPATH", ensure_trailing_backslash(&b.plugins_path.to_string_lossy()));
        set("ADDONSPATH", ensure_trailing_backslash(&b.addons_path.to_string_lossy()));
        set("CONFIGEDITOR", b.config_editor.clone());
        set("CRLF", "\r\n".into());

        let (sw, sh) = primary_screen_size();
        let vs = virtual_screen_rect();
        set("SCREENAREAWIDTH", sw.to_string());
        set("SCREENAREAHEIGHT", sh.to_string());
        set("VSCREENAREAX", vs.left.to_string());
        set("VSCREENAREAY", vs.top.to_string());
        set("VSCREENAREAWIDTH", vs.width().to_string());
        set("VSCREENAREAHEIGHT", vs.height().to_string());

        let mons = enumerate_monitors();
        if let Some(primary) = mons.iter().find(|m| m.is_primary).or_else(|| mons.first()) {
            set("WORKAREAX", primary.work.left.to_string());
            set("WORKAREAY", primary.work.top.to_string());
            set("WORKAREAWIDTH", primary.work.width().to_string());
            set("WORKAREAHEIGHT", primary.work.height().to_string());
            set("SCREENAREAX", primary.screen.left.to_string());
            set("SCREENAREAY", primary.screen.top.to_string());
        }
        for m in &mons {
            let idx = m.index;
            set(&format!("WORKAREAX@{idx}"), m.work.left.to_string());
            set(&format!("WORKAREAY@{idx}"), m.work.top.to_string());
            set(&format!("WORKAREAWIDTH@{idx}"), m.work.width().to_string());
            set(&format!("WORKAREAHEIGHT@{idx}"), m.work.height().to_string());
            set(&format!("SCREENAREAX@{idx}"), m.screen.left.to_string());
            set(&format!("SCREENAREAY@{idx}"), m.screen.top.to_string());
            set(&format!("SCREENAREAWIDTH@{idx}"), m.screen.width().to_string());
            set(&format!("SCREENAREAHEIGHT@{idx}"), m.screen.height().to_string());
        }
    }

    fn read_ini_recursive(
        &mut self,
        path: &Path,
        visited: &mut HashSet<PathBuf>,
        depth: u32,
    ) -> std::io::Result<()> {
        if depth > 16 {
            return Ok(());
        }
        let norm = rustymeter_common::path_util::normalize_path(path);
        if !visited.insert(norm.clone()) {
            return Ok(());
        }
        let decoded = DecodedText::from_file(&norm)?;
        let base_dir = norm.parent().unwrap_or_else(|| Path::new("."));
        let mut current_sec: Option<String> = None;
        let mut includes: Vec<String> = Vec::new();

        for raw_line in decoded.text.split(['\r', '\n']) {
            let line = trim_win(raw_line);
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(sec_name) = parse_section_header(line) {
                if !sec_name.is_empty() {
                    let key = sec_name.to_ascii_lowercase();
                    self.sections.entry(key.clone()).or_insert_with(|| SectionData {
                        name: sec_name.to_owned(),
                        options: IndexMap::new(),
                    });
                    current_sec = Some(key);
                }
                continue;
            }
            if let Some((k, v)) = parse_key_value(line) {
                if let Some(sec_key) = &current_sec {
                    let kl = k.to_ascii_lowercase();
                    if kl.starts_with("@include") {
                        includes.push(v.to_owned());
                        continue;
                    }
                    if let Some(sec) = self.sections.get_mut(sec_key) {
                        sec.options.entry(kl).or_insert_with(|| (k.to_owned(), v.to_owned()));
                        if sec_key == "variables" {
                            self.variables.entry(k.to_ascii_lowercase()).or_insert_with(|| v.to_owned());
                        }
                    }
                }
            }
        }

        for inc in includes {
            let expanded = self.replace_variables(&inc, None);
            let inc_path = resolve_path(base_dir, &expanded);
            if inc_path.exists() {
                let _ = self.read_ini_recursive(&inc_path, visited, depth + 1);
            } else {
                Logger::global().warn("ConfigParser", format!("@Include not found: {}", inc_path.display()));
            }
        }
        Ok(())
    }

    pub fn section_names(&self) -> Vec<String> {
        self.sections.values().map(|s| s.name.clone()).collect()
    }

    pub fn get_section(&self, name: &str) -> Option<&SectionData> {
        self.sections.get(&name.to_ascii_lowercase())
    }

    pub fn get_section_mut(&mut self, name: &str) -> Option<&mut SectionData> {
        self.sections.get_mut(&name.to_ascii_lowercase())
    }

    pub fn set_variable(&mut self, name: &str, value: &str) {
        let lk = name.to_ascii_lowercase();
        self.variables.insert(lk.clone(), value.to_owned());
        if let Some(sec) = self.sections.get_mut("variables") {
            sec.set_raw(name, value);
        }
    }

    pub fn get_variable(&self, name: &str) -> Option<&str> {
        let lk = name.to_ascii_lowercase();
        match lk.as_str() {
            "currentconfigx" => return None,
            _ => {}
        }
        self.variables
            .get(&lk)
            .or_else(|| self.builtins.get(&lk))
            .map(|s| s.as_str())
    }

    pub fn set_value(&mut self, section: &str, option: &str, value: &str) {
        let sk = section.to_ascii_lowercase();
        let sec = self.sections.entry(sk).or_insert_with(|| SectionData {
            name: section.to_owned(),
            options: IndexMap::new(),
        });
        sec.set_raw(option, value);
    }

    pub fn get_raw_with_inherit(&self, section: &str, option: &str, use_meter_style: bool) -> Option<&str> {
        let sec = self.get_section(section)?;
        if let Some(v) = sec.get_raw(option) {
            return Some(v);
        }
        // @Inherit
        if let Some(inh) = sec.get_raw("@inherit") {
            for parent in inh.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).rev() {
                if let Some(psec) = self.get_section(parent) {
                    if let Some(v) = psec.get_raw(option) {
                        return Some(v);
                    }
                }
            }
        }
        // MeterStyle (pipe-separated; last style wins)
        if use_meter_style {
            if let Some(styles_raw) = sec.get_raw("meterstyle") {
                let styles = self.replace_variables(styles_raw, None);
                for style in styles.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).rev() {
                    if let Some(ssec) = self.get_section(style) {
                        if let Some(v) = ssec.get_raw(option) {
                            return Some(v);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn read_string(
        &self,
        section: &str,
        option: &str,
        default: &str,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> String {
        let Some(raw) = self.get_raw_with_inherit(section, option, use_meter_style) else {
            return default.to_owned();
        };
        let mut s = self.replace_variables(raw, Some(section));
        if let Some(res) = resolver {
            s = self.replace_section_variables(&s, res);
        }
        s
    }

    pub fn read_action_string(&self, section: &str, option: &str, use_meter_style: bool) -> String {
        let Some(raw) = self.get_raw_with_inherit(section, option, use_meter_style) else {
            return String::new();
        };
        self.replace_variables(raw, Some(section))
    }

    pub fn read_float(
        &self,
        section: &str,
        option: &str,
        default: f64,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> f64 {
        let s = self.read_string(section, option, "", use_meter_style, resolver);
        let t = s.trim();
        if t.is_empty() {
            return default;
        }
        self.parse_formula(t, resolver).unwrap_or(default)
    }

    pub fn read_int(
        &self,
        section: &str,
        option: &str,
        default: i32,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> i32 {
        self.read_float(section, option, default as f64, use_meter_style, resolver) as i32
    }

    pub fn read_uint(
        &self,
        section: &str,
        option: &str,
        default: u32,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> u32 {
        self.read_float(section, option, default as f64, use_meter_style, resolver).max(0.0) as u32
    }

    pub fn read_bool(
        &self,
        section: &str,
        option: &str,
        default: bool,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> bool {
        let s = self.read_string(section, option, "", use_meter_style, resolver);
        let t = s.trim();
        if t.is_empty() {
            return default;
        }
        self.parse_formula(t, resolver)
            .map(|v| v != 0.0)
            .unwrap_or(default)
    }

    pub fn read_color(
        &self,
        section: &str,
        option: &str,
        default: Color,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> Color {
        let s = self.read_string(section, option, "", use_meter_style, resolver);
        if s.trim().is_empty() {
            return default;
        }
        parse_color(&s).unwrap_or(default)
    }

    pub fn read_rect(
        &self,
        section: &str,
        option: &str,
        default: RectI,
        use_meter_style: bool,
        resolver: Option<&dyn SectionResolver>,
    ) -> RectI {
        let s = self.read_string(section, option, "", use_meter_style, resolver);
        if s.trim().is_empty() {
            return default;
        }
        parse_rect_i(&s)
    }

    pub fn parse_formula(&self, expr: &str, resolver: Option<&dyn SectionResolver>) -> Result<f64, String> {
        let t = expr.trim();
        if let Ok(v) = t.parse::<f64>() {
            return Ok(v);
        }
        let expanded = self.replace_variables(t, None);
        let expanded = if let Some(res) = resolver {
            self.replace_section_variables(&expanded, res)
        } else {
            expanded
        };
        MathParser::parse_with_resolver(&expanded, ParseMode::EntireString, &|name| {
            resolver.and_then(|r| r.measure_number(name))
        })
        .map(|(v, _)| v)
        .map_err(|e| e.0)
    }

    /// Expands `#Var#` variables recursively up to 8 passes.
    pub fn replace_variables(&self, input: &str, current_section: Option<&str>) -> String {
        if !input.contains('#') {
            return input.to_owned();
        }
        let mut s = input.to_owned();
        for _ in 0..8 {
            if !s.contains('#') {
                break;
            }
            let mut out = String::with_capacity(s.len());
            let mut rest = s.as_str();
            let mut changed = false;
            while let Some(start) = rest.find('#') {
                out.push_str(&rest[..start]);
                let after = &rest[start + 1..];
                if let Some(end) = after.find('#') {
                    let var_name = &after[..end];
                    let replacement = self.lookup_var_dynamic(var_name, current_section);
                    if let Some(val) = replacement {
                        out.push_str(&val);
                        rest = &after[end + 1..];
                        changed = true;
                        continue;
                    }
                }
                out.push('#');
                rest = after;
            }
            out.push_str(rest);
            s = out;
            if !changed {
                break;
            }
        }
        s
    }

    fn lookup_var_dynamic(&self, name: &str, current_section: Option<&str>) -> Option<String> {
        let lk = name.to_ascii_lowercase();
        match lk.as_str() {
            "currentsection" => return current_section.map(|s| s.to_owned()),
            "currentconfigx" => return Some(self.skin_rect.left.to_string()),
            "currentconfigy" => return Some(self.skin_rect.top.to_string()),
            "currentconfigw" => return Some(self.skin_rect.width().to_string()),
            "currentconfigh" => return Some(self.skin_rect.height().to_string()),
            _ => {}
        }
        self.variables
            .get(&lk)
            .or_else(|| self.builtins.get(&lk))
            .cloned()
    }

    /// Expands `[MeasureName]`, `[MeasureName: /1024, 2]`, `[&Measure:Func()]`, `[Meter:X]`, `[#Var]`.
    pub fn replace_section_variables(&self, input: &str, resolver: &dyn SectionResolver) -> String {
        if !input.contains('[') {
            return input.to_owned();
        }
        let mut out = String::with_capacity(input.len());
        let bytes = input.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'[' {
                // Skip bangs like [!Refresh]
                if i + 1 < bytes.len() && bytes[i + 1] == b'!' {
                    out.push('[');
                    i += 1;
                    continue;
                }
                if let Some(rel_end) = input[i + 1..].find(']') {
                    let inner = &input[i + 1..i + 1 + rel_end];
                    if let Some(val) = self.eval_section_var(inner, resolver) {
                        out.push_str(&val);
                        i += rel_end + 2;
                        continue;
                    }
                }
            }
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn eval_section_var(&self, inner: &str, resolver: &dyn SectionResolver) -> Option<String> {
        let trimmed = inner.trim();
        if let Some(var_name) = trimmed.strip_prefix('#') {
            return self.get_variable(var_name).map(|s| s.to_owned());
        }
        let (target, mod_part) = if let Some(idx) = trimmed.find(':') {
            (trimmed[..idx].trim(), Some(trimmed[idx + 1..].trim()))
        } else {
            (trimmed, None)
        };
        let is_dynamic_measure = target.starts_with('&');
        let name = if is_dynamic_measure {
            target[1..].trim()
        } else {
            target
        };

        if let Some(m) = mod_part {
            if let Some(paren) = m.find('(') {
                let func = m[..paren].trim();
                let args_str = m[paren + 1..].trim_end_matches(')');
                let args: Vec<String> = if args_str.trim().is_empty() {
                    Vec::new()
                } else {
                    args_str.split(',').map(|a| a.trim().trim_matches('"').to_owned()).collect()
                };
                if let Some(v) = resolver.measure_custom_func(name, func, &args) {
                    return Some(v);
                }
            }
            if let Some(prop) = resolver.meter_property(name, m) {
                return Some(prop);
            }
            if is_dynamic_measure || resolver.measure_number(name).is_some() {
                return resolver.measure_string(name, true, Some(m));
            }
        } else {
            if is_dynamic_measure {
                return resolver.measure_string(name, false, None);
            }
            if let Some(v) = resolver.measure_string(name, false, None) {
                return Some(v);
            }
        }
        None
    }

    pub fn make_path_absolute(&self, rel_or_abs: &str) -> PathBuf {
        resolve_path(&self.current_path, rel_or_abs)
    }
}

impl Default for ConfigParser {
    fn default() -> Self {
        Self::new()
    }
}
