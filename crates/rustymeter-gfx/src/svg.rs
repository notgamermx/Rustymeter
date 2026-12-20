//! SVG document loader stub/wrapper for Rainmeter SVG meters.

use std::path::Path;

#[derive(Debug, Clone)]
pub struct SvgDoc {
    pub path: String,
    pub raw_xml: String,
}

impl SvgDoc {
    pub fn from_file(path: impl AsRef<Path>) -> Option<Self> {
        let p = path.as_ref();
        let raw_xml = std::fs::read_to_string(p).ok()?;
        Some(Self {
            path: p.to_string_lossy().into_owned(),
            raw_xml,
        })
    }
}
