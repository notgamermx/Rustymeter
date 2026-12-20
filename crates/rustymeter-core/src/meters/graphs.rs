//! `Histogram`, `Line`, and `RoundLine` graph meters.

use super::{find_measure, Meter, MeterBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_common::string_parser::Color;
use rustymeter_gfx::{Canvas, ColorF, ImageCache, RectF};
use std::collections::VecDeque;

pub struct HistogramMeter {
    base: MeterBase,
    primary_color: Color,
    secondary_color: Color,
    history: VecDeque<f64>,
}

impl HistogramMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "Histogram"),
            primary_color: Color::rgba(0, 128, 0, 255),
            secondary_color: Color::rgba(255, 0, 0, 255),
            history: VecDeque::new(),
        }
    }
}

impl Meter for HistogramMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        self.primary_color = parser.read_color(s, "PrimaryColor", Color::rgba(0, 128, 0, 255), true, resolver);
        self.secondary_color = parser.read_color(s, "SecondaryColor", Color::rgba(255, 0, 0, 255), true, resolver);
    }

    fn update(&mut self, measures: &[Box<dyn Measure>]) {
        let cap = self.base.w.max(1) as usize;
        let val = self
            .base
            .measure_names
            .first()
            .and_then(|n| find_measure(measures, n))
            .map(|m| m.base().relative_value())
            .unwrap_or(0.0);
        self.history.push_back(val);
        while self.history.len() > cap {
            self.history.pop_front();
        }
    }

    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden || self.base.w <= 0 || self.base.h <= 0 {
            return;
        }
        self.base.draw_background(canvas);
        let h = self.base.h as f32;
        let start_x = self.base.x + self.base.w - self.history.len() as i32;
        let color = ColorF::from_color(self.primary_color);
        for (i, &v) in self.history.iter().enumerate() {
            let bh = (v.clamp(0.0, 1.0) as f32) * h;
            if bh > 0.0 {
                canvas.fill_rect(
                    RectF::xywh((start_x + i as i32) as f32, self.base.y as f32 + h - bh, 1.0, bh),
                    color,
                );
            }
        }
    }
}

pub struct LineMeter {
    base: MeterBase,
    line_color: Color,
    line_width: f32,
    history: VecDeque<f64>,
}

impl LineMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "Line"),
            line_color: Color::WHITE,
            line_width: 1.0,
            history: VecDeque::new(),
        }
    }
}

impl Meter for LineMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        self.line_color = parser.read_color(s, "LineColor", Color::WHITE, true, resolver);
        self.line_width = parser.read_float(s, "LineWidth", 1.0, true, resolver) as f32;
    }

    fn update(&mut self, measures: &[Box<dyn Measure>]) {
        let cap = self.base.w.max(2) as usize;
        let val = self
            .base
            .measure_names
            .first()
            .and_then(|n| find_measure(measures, n))
            .map(|m| m.base().relative_value())
            .unwrap_or(0.0);
        self.history.push_back(val);
        while self.history.len() > cap {
            self.history.pop_front();
        }
    }

    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden || self.history.len() < 2 || self.base.w <= 0 || self.base.h <= 0 {
            return;
        }
        self.base.draw_background(canvas);
        let h = self.base.h as f32;
        let start_x = (self.base.x + self.base.w - self.history.len() as i32) as f32;
        let color = ColorF::from_color(self.line_color);
        for i in 1..self.history.len() {
            let y1 = self.base.y as f32 + h * (1.0 - self.history[i - 1].clamp(0.0, 1.0) as f32);
            let y2 = self.base.y as f32 + h * (1.0 - self.history[i].clamp(0.0, 1.0) as f32);
            canvas.draw_line(start_x + (i - 1) as f32, y1, start_x + i as f32, y2, color, self.line_width);
        }
    }
}

pub struct RoundLineMeter {
    base: MeterBase,
    line_color: Color,
    line_width: f32,
    start_angle: f64,
    rotation_angle: f64,
    line_length: f32,
    line_start: f32,
    value: f64,
}

impl RoundLineMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "RoundLine"),
            line_color: Color::WHITE,
            line_width: 2.0,
            start_angle: 0.0,
            rotation_angle: std::f64::consts::TAU,
            line_length: 20.0,
            line_start: 0.0,
            value: 0.0,
        }
    }
}

impl Meter for RoundLineMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        self.line_color = parser.read_color(s, "LineColor", Color::WHITE, true, resolver);
        self.line_width = parser.read_float(s, "LineWidth", 2.0, true, resolver) as f32;
        self.start_angle = parser.read_float(s, "StartAngle", 0.0, true, resolver);
        self.rotation_angle = parser.read_float(s, "RotationAngle", std::f64::consts::TAU, true, resolver);
        self.line_length = parser.read_float(s, "LineLength", (self.base.w.min(self.base.h) / 2).max(1) as f64, true, resolver) as f32;
        self.line_start = parser.read_float(s, "LineStart", 0.0, true, resolver) as f32;
    }

    fn update(&mut self, measures: &[Box<dyn Measure>]) {
        self.value = self
            .base
            .measure_names
            .first()
            .and_then(|n| find_measure(measures, n))
            .map(|m| m.base().relative_value())
            .unwrap_or(0.0);
    }

    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden {
            return;
        }
        self.base.draw_background(canvas);
        let cx = self.base.x as f32 + self.base.w as f32 / 2.0;
        let cy = self.base.y as f32 + self.base.h as f32 / 2.0;
        let angle = self.start_angle + self.rotation_angle * self.value;
        let (sin_a, cos_a) = (angle.sin() as f32, angle.cos() as f32);
        canvas.draw_line(
            cx + cos_a * self.line_start,
            cy + sin_a * self.line_start,
            cx + cos_a * self.line_length,
            cy + sin_a * self.line_length,
            ColorF::from_color(self.line_color),
            self.line_width,
        );
    }
}
