use super::{find_measure, Meter, MeterBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_common::string_parser::Color;
use rustymeter_gfx::{Canvas, ColorF, ImageCache, RectF};

pub struct BarMeter {
    base: MeterBase,
    bar_color: Color,
    horizontal: bool,
    flip: bool,
    value: f64,
}

impl BarMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "Bar"),
            bar_color: Color::rgba(0, 128, 0, 255),
            horizontal: true,
            flip: false,
            value: 0.0,
        }
    }
}

impl Meter for BarMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        self.bar_color = parser.read_color(s, "BarColor", Color::rgba(0, 128, 0, 255), true, resolver);
        let orient = parser.read_string(s, "BarOrientation", "VERTICAL", true, resolver);
        self.horizontal = orient.eq_ignore_ascii_case("HORIZONTAL");
        self.flip = parser.read_bool(s, "Flip", false, true, resolver);
    }

    fn update(&mut self, measures: &[Box<dyn Measure>]) {
        if let Some(mn) = self.base.measure_names.first() {
            if let Some(m) = find_measure(measures, mn) {
                self.value = m.base().relative_value();
            }
        }
    }

    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden || self.base.w <= 0 || self.base.h <= 0 {
            return;
        }
        self.base.draw_background(canvas);
        let p = self.base.padding;
        let x = (self.base.x + p.left) as f32;
        let y = (self.base.y + p.top) as f32;
        let w = (self.base.w - p.left - p.right).max(0) as f32;
        let h = (self.base.h - p.top - p.bottom).max(0) as f32;
        let pct = self.value.clamp(0.0, 1.0) as f32;
        let rect = if self.horizontal {
            let bw = w * pct;
            if self.flip { RectF::xywh(x + w - bw, y, bw, h) } else { RectF::xywh(x, y, bw, h) }
        } else {
            let bh = h * pct;
            if self.flip { RectF::xywh(x, y, w, bh) } else { RectF::xywh(x, y + h - bh, w, bh) }
        };
        canvas.fill_rect(rect, ColorF::from_color(self.bar_color));
    }
}
