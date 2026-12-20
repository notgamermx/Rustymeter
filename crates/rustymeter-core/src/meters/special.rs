//! `Rotator`, `Bitmap`, `Button`, `Shape`, `Svg`, and `TextEdit` meters.

use super::{find_measure, Meter, MeterBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_gfx::{parse_shape_def, Canvas, ImageCache, Matrix3x2, RectF, ShapeDef};
use std::path::PathBuf;

pub struct RotatorMeter {
    base: MeterBase,
    image_path: Option<PathBuf>,
    start_angle: f64,
    rotation_angle: f64,
    value: f64,
}

impl RotatorMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "Rotator"),
            image_path: None,
            start_angle: 0.0,
            rotation_angle: std::f64::consts::TAU,
            value: 0.0,
        }
    }
}

impl Meter for RotatorMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        let name = parser.read_string(s, "ImageName", "", true, resolver);
        self.image_path = if name.is_empty() { None } else { Some(parser.make_path_absolute(&name)) };
        self.start_angle = parser.read_float(s, "StartAngle", 0.0, true, resolver);
        self.rotation_angle = parser.read_float(s, "RotationAngle", std::f64::consts::TAU, true, resolver);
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

    fn draw(&self, canvas: &mut Canvas, images: &ImageCache) {
        if self.base.hidden { return; }
        self.base.draw_background(canvas);
        if let Some(p) = &self.image_path {
            if let Some(bmp) = images.load(p) {
                let w = if self.base.w > 0 { self.base.w as f32 } else { bmp.width as f32 };
                let h = if self.base.h > 0 { self.base.h as f32 } else { bmp.height as f32 };
                let deg = (self.start_angle + self.rotation_angle * self.value).to_degrees() as f32;
                canvas.set_transform(Matrix3x2::rotation_around(
                    deg,
                    self.base.x as f32 + w / 2.0,
                    self.base.y as f32 + h / 2.0,
                ));
                canvas.draw_bitmap(&bmp, RectF::xywh(self.base.x as f32, self.base.y as f32, w, h), None, 1.0);
                canvas.reset_transform();
            }
        }
    }
}

pub struct BitmapMeter {
    base: MeterBase,
    image_path: Option<PathBuf>,
    frames: u32,
    value: f64,
}

impl BitmapMeter {
    pub fn new(name: &str) -> Self {
        Self { base: MeterBase::new(name, "Bitmap"), image_path: None, frames: 1, value: 0.0 }
    }
}

impl Meter for BitmapMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        let name = parser.read_string(s, "BitmapImage", "", true, resolver);
        self.image_path = if name.is_empty() { None } else { Some(parser.make_path_absolute(&name)) };
        self.frames = parser.read_uint(s, "BitmapFrames", 1, true, resolver).max(1);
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
    fn draw(&self, canvas: &mut Canvas, images: &ImageCache) {
        if self.base.hidden { return; }
        self.base.draw_background(canvas);
        if let Some(p) = &self.image_path {
            if let Some(bmp) = images.load(p) {
                let frame_h = bmp.height as f32 / self.frames as f32;
                let idx = ((self.value * (self.frames as f64 - 1.0)).round() as u32).min(self.frames - 1);
                let src = RectF::xywh(0.0, idx as f32 * frame_h, bmp.width as f32, frame_h);
                let dst = RectF::xywh(self.base.x as f32, self.base.y as f32, bmp.width as f32, frame_h);
                canvas.draw_bitmap(&bmp, dst, Some(src), 1.0);
            }
        }
    }
}

pub struct ButtonMeter {
    base: MeterBase,
    image_path: Option<PathBuf>,
    state: u32,
}

impl ButtonMeter {
    pub fn new(name: &str) -> Self {
        Self { base: MeterBase::new(name, "Button"), image_path: None, state: 0 }
    }
}

impl Meter for ButtonMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let name = parser.read_string(&self.base.name, "ButtonImage", "", true, resolver);
        self.image_path = if name.is_empty() { None } else { Some(parser.make_path_absolute(&name)) };
    }
    fn update(&mut self, _measures: &[Box<dyn Measure>]) {}
    fn draw(&self, canvas: &mut Canvas, images: &ImageCache) {
        if self.base.hidden { return; }
        self.base.draw_background(canvas);
        if let Some(p) = &self.image_path {
            if let Some(bmp) = images.load(p) {
                let fw = bmp.width as f32 / 3.0;
                let src = RectF::xywh(self.state.min(2) as f32 * fw, 0.0, fw, bmp.height as f32);
                canvas.draw_bitmap(&bmp, RectF::xywh(self.base.x as f32, self.base.y as f32, fw, bmp.height as f32), Some(src), 1.0);
            }
        }
    }
}

pub struct ShapeMeter {
    base: MeterBase,
    shapes: Vec<ShapeDef>,
}

impl ShapeMeter {
    pub fn new(name: &str) -> Self {
        Self { base: MeterBase::new(name, "Shape"), shapes: Vec::new() }
    }
}

impl Meter for ShapeMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.shapes.clear();
        let s = self.base.name.as_str();
        for i in 1..=64 {
            let key = if i == 1 { "Shape".into() } else { format!("Shape{i}") };
            let raw = parser.read_string(s, &key, "", true, resolver);
            if raw.is_empty() {
                if i == 1 { continue; }
                break;
            }
            if let Some(def) = parse_shape_def(&raw) {
                self.shapes.push(def);
            }
        }
    }
    fn update(&mut self, _measures: &[Box<dyn Measure>]) {}
    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden { return; }
        self.base.draw_background(canvas);
        for def in &self.shapes {
            canvas.draw_shape(def, self.base.x as f32, self.base.y as f32);
        }
    }
}

pub struct SvgMeter {
    base: MeterBase,
    svg_path: Option<PathBuf>,
}

impl SvgMeter {
    pub fn new(name: &str) -> Self {
        Self { base: MeterBase::new(name, "Svg"), svg_path: None }
    }
}

impl Meter for SvgMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let name = parser.read_string(&self.base.name, "SvgName", "", true, resolver);
        self.svg_path = if name.is_empty() { None } else { Some(parser.make_path_absolute(&name)) };
    }
    fn update(&mut self, _measures: &[Box<dyn Measure>]) {}
    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if !self.base.hidden {
            self.base.draw_background(canvas);
        }
    }
}

pub struct TextEditMeter {
    base: MeterBase,
    text: String,
}

impl TextEditMeter {
    pub fn new(name: &str) -> Self {
        Self { base: MeterBase::new(name, "TextEdit"), text: String::new() }
    }
}

impl Meter for TextEditMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn get_text(&self) -> Option<&str> { Some(&self.text) }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.text = parser.read_string(&self.base.name, "Text", "", true, resolver);
    }
    fn update(&mut self, _measures: &[Box<dyn Measure>]) {}
    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if !self.base.hidden {
            self.base.draw_background(canvas);
        }
    }
}
