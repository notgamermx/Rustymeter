use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use rustymeter_common::string_parser::to_wide;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_CONFIG, HKEY_CURRENT_USER,
    HKEY_LOCAL_MACHINE, HKEY_USERS, RRF_RT_ANY,
};

pub struct RegistryMeasure {
    base: MeasureBase,
    hkey: HKEY,
    subkey: String,
    value_name: String,
}

impl RegistryMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Registry"),
            hkey: HKEY_CURRENT_USER,
            subkey: String::new(),
            value_name: String::new(),
        }
    }
}

unsafe impl Send for RegistryMeasure {}

impl Measure for RegistryMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let root = parser.read_string(&self.base.name, "RegHKey", "HKEY_CURRENT_USER", false, resolver);
        self.hkey = match root.to_ascii_uppercase().as_str() {
            "HKEY_LOCAL_MACHINE" | "HKLM" => HKEY_LOCAL_MACHINE,
            "HKEY_CLASSES_ROOT" | "HKCR" => HKEY_CLASSES_ROOT,
            "HKEY_USERS" | "HKU" => HKEY_USERS,
            "HKEY_CURRENT_CONFIG" | "HKCC" => HKEY_CURRENT_CONFIG,
            _ => HKEY_CURRENT_USER,
        };
        self.subkey = parser.read_string(&self.base.name, "RegKey", "", false, resolver);
        self.value_name = parser.read_string(&self.base.name, "RegValue", "", false, resolver);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if self.subkey.is_empty() {
            return;
        }
        let sk = to_wide(&self.subkey);
        let vn = to_wide(&self.value_name);
        let mut buf = vec![0u8; 4096];
        let mut size = buf.len() as u32;
        let mut reg_type = Default::default();
        let status = unsafe {
            RegGetValueW(
                self.hkey,
                PCWSTR(sk.as_ptr()),
                if self.value_name.is_empty() {
                    PCWSTR::null()
                } else {
                    PCWSTR(vn.as_ptr())
                },
                RRF_RT_ANY,
                Some(&mut reg_type),
                Some(buf.as_mut_ptr() as *mut c_void),
                Some(&mut size),
            )
        };
        if status.is_ok() {
            let data = &buf[..(size as usize).min(buf.len())];
            match reg_type.0 {
                4 if data.len() >= 4 => {
                    let v = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as f64;
                    self.base.apply_value(v);
                    self.base.string_value = Some(self.base.apply_substitute(&(v as u32).to_string()));
                }
                11 if data.len() >= 8 => {
                    let v = u64::from_le_bytes(data[..8].try_into().unwrap()) as f64;
                    self.base.apply_value(v);
                    self.base.string_value = Some(self.base.apply_substitute(&(v as u64).to_string()));
                }
                _ => {
                    let u16s: Vec<u16> = data
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .take_while(|&c| c != 0)
                        .collect();
                    let s = String::from_utf16_lossy(&u16s);
                    if let Ok(n) = s.trim().parse::<f64>() {
                        self.base.apply_value(n);
                    }
                    self.base.string_value = Some(self.base.apply_substitute(&s));
                }
            }
        }
        self.base.initialized = true;
    }
}
