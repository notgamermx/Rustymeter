use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetDir {
    In,
    Out,
    Total,
}

pub struct NetMeasure {
    base: MeasureBase,
    dir: NetDir,
    prev_bytes: u64,
    prev_time: Option<std::time::Instant>,
    cumulative: bool,
}

impl NetMeasure {
    pub fn new(name: &str, dir: NetDir) -> Self {
        let mut base = MeasureBase::new(name, "Net");
        base.max_value = 1024.0 * 1024.0;
        Self {
            base,
            dir,
            prev_bytes: 0,
            prev_time: None,
            cumulative: false,
        }
    }

    fn sample_bytes(&self) -> u64 {
        unsafe {
            let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table_ptr).is_err() || table_ptr.is_null() {
                return 0;
            }
            let table = &*table_ptr;
            let count = table.NumEntries as usize;
            let rows = std::slice::from_raw_parts(table.Table.as_ptr(), count);
            let mut total = 0u64;
            for row in rows {
                // Skip loopback (type 24) and virtual down interfaces
                if row.Type == 24 {
                    continue;
                }
                match self.dir {
                    NetDir::In => total = total.saturating_add(row.InOctets),
                    NetDir::Out => total = total.saturating_add(row.OutOctets),
                    NetDir::Total => total = total.saturating_add(row.InOctets).saturating_add(row.OutOctets),
                }
            }
            FreeMibTable(table_ptr as *const _);
            total
        }
    }
}

impl Measure for NetMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.cumulative = parser.read_bool(&self.base.name, "Cumulative", false, false, resolver);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let now = std::time::Instant::now();
        let bytes = self.sample_bytes();
        if self.cumulative {
            self.base.apply_value(bytes as f64);
        } else if let Some(prev_t) = self.prev_time {
            let dt = (now - prev_t).as_secs_f64().max(0.05);
            let delta = bytes.saturating_sub(self.prev_bytes) as f64;
            self.base.apply_value(delta / dt);
        } else {
            self.base.apply_value(0.0);
        }
        self.prev_bytes = bytes;
        self.prev_time = Some(now);
        self.base.initialized = true;
    }
}
