use super::{Meter, MeterBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_gfx::{Canvas, ImageCache, RectF};
use std::path::PathBuf;

pub struct ImageMeter {
    base: MeterBase,
    image_path: Option<PathBuf>,
    alpha: f32,
}

impl ImageMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "Image"),
            image_path: None,
            alpha: 1.0,
        }
    }
}

impl Meter for ImageMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        let name = parser.read_string(s, "ImageName", "", true, resolver);
        let path_opt = parser.read_string(s, "ImagePath", "", true, resolver);
        self.image_path = if name.is_empty() {
            None
        } else if !path_opt.is_empty() {
            Some(parser.make_path_absolute(&format!("{path_opt}\\{name}")))
        } else {
            Some(parser.make_path_absolute(&name))
        };
        let a = parser.read_int(s, "ImageAlpha", 255, true, resolver).clamp(0, 255);
        self.alpha = a as f32 / 255.0;
    }

    fn update(&mut self, _measures: &[Box<dyn Measure>]) {}

    fn draw(&self, canvas: &mut Canvas, images: &ImageCache) {
        if self.base.hidden {
            return;
        }
        self.base.draw_background(canvas);
        if let Some(p) = &self.image_path {
            if let Some(bmp) = images.load(p) {
                let w = if self.base.w > 0 { self.base.w as f32 } else { bmp.width as f32 };
                let h = if self.base.h > 0 { self.base.h as f32 } else { bmp.height as f32 };
                canvas.draw_bitmap(
                    &bmp,
                    RectF::xywh(self.base.x as f32, self.base.y as f32, w, h),
                    None,
                    self.alpha,
                );
            }
        }
    }
}
