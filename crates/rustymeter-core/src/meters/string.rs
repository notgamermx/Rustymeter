use super::{find_measure, Meter, MeterBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_common::string_parser::Color;
use rustymeter_gfx::{Canvas, ColorF, FontStyle, ImageCache, RectF, StringAlign, StringEffect, TextFormat};

pub struct StringMeter {
    base: MeterBase,
    raw_text: String,
    rendered_text: String,
    font_color: Color,
    format: TextFormat,
    string_case: String,
    autoscale: i32,
    percentual: bool,
    num_decimals: i32,
    prefix: String,
    postfix: String,
}

impl StringMeter {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeterBase::new(name, "String"),
            raw_text: String::new(),
            rendered_text: String::new(),
            font_color: Color::BLACK,
            format: TextFormat::default(),
            string_case: "NONE".into(),
            autoscale: 0,
            percentual: false,
            num_decimals: -1,
            prefix: String::new(),
            postfix: String::new(),
        }
    }
}

impl Meter for StringMeter {
    fn base(&self) -> &MeterBase { &self.base }
    fn base_mut(&mut self) -> &mut MeterBase { &mut self.base }
    fn get_text(&self) -> Option<&str> { Some(&self.rendered_text) }

    fn extent_x(&self) -> (i32, i32) {
        let x = self.base.x;
        let w = if self.base.w > 0 { self.base.w } else { self.estimated_w() };
        if self.format.align.is_center_x() {
            (x - w / 2, x + w / 2)
        } else if self.format.align.is_right_x() {
            (x - w, x)
        } else {
            (x, x + w)
        }
    }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let s = self.base.name.as_str();
        self.raw_text = parser.read_string(s, "Text", "", true, resolver);
        self.prefix = parser.read_string(s, "Prefix", "", true, resolver);
        self.postfix = parser.read_string(s, "Postfix", "", true, resolver);
        self.font_color = parser.read_color(s, "FontColor", Color::BLACK, true, resolver);
        self.string_case = parser.read_string(s, "StringCase", "NONE", true, resolver);
        self.autoscale = parser.read_int(s, "AutoScale", 0, true, resolver);
        self.percentual = parser.read_bool(s, "Percentual", false, true, resolver);
        let dec_raw = parser.get_raw_with_inherit(s, "NumOfDecimals", true);
        self.num_decimals = if dec_raw.is_some() {
            parser.read_int(s, "NumOfDecimals", 0, true, resolver)
        } else {
            -1
        };

        self.format.font_face = parser.read_string(s, "FontFace", "Arial", true, resolver);
        self.format.font_size = parser.read_float(s, "FontSize", 10.0, true, resolver) as f32;
        let style = FontStyle::parse(&parser.read_string(s, "StringStyle", "NORMAL", true, resolver));
        self.format.font_weight = if let Some(_) = parser.get_raw_with_inherit(s, "FontWeight", true) {
            parser.read_uint(s, "FontWeight", 400, true, resolver)
        } else if style.is_bold() {
            700
        } else {
            400
        };
        self.format.italic = style.is_italic();
        self.format.align = StringAlign::parse(&parser.read_string(s, "StringAlign", "LEFT", true, resolver));
        self.format.clip_string = parser.read_uint(s, "ClipString", 0, true, resolver);
        self.format.effect = StringEffect::parse(&parser.read_string(s, "StringEffect", "NONE", true, resolver));
        self.format.effect_color = ColorF::from_color(parser.read_color(
            s,
            "FontEffectColor",
            Color::rgba(0, 0, 0, 128),
            true,
            resolver,
        ));
        self.format.anti_alias = self.base.anti_alias;
        // Rustymeter extension: extra spacing between letters, in DIPs.
        self.format.letter_spacing =
            parser.read_float(s, "LetterSpacing", 0.0, true, resolver) as f32;
        // Standard Rainmeter InlineSetting support (e.g. CharacterSpacing | 10 | 10)
        for i in 1..=16 {
            let key = if i == 1 { "InlineSetting".into() } else { format!("InlineSetting{i}") };
            let raw = parser.read_string(s, &key, "", true, resolver);
            if raw.is_empty() {
                if i == 1 { continue; }
                break;
            }
            if let Some(setting) = rustymeter_gfx::InlineSetting::parse(&raw) {
                match setting {
                    rustymeter_gfx::InlineSetting::CharacterSpacing(lead, trail) => {
                        self.format.letter_spacing = lead + trail;
                    }
                    rustymeter_gfx::InlineSetting::Size(sz) => self.format.font_size = sz,
                    rustymeter_gfx::InlineSetting::Face(face) => self.format.font_face = face,
                    rustymeter_gfx::InlineSetting::Weight(w) => self.format.font_weight = w,
                    rustymeter_gfx::InlineSetting::Italic | rustymeter_gfx::InlineSetting::Oblique => {
                        self.format.italic = true;
                    }
                    _ => {}
                }
            }
        }
    }

    fn update(&mut self, measures: &[Box<dyn Measure>]) {
        let mut text = if self.raw_text.is_empty() && !self.base.measure_names.is_empty() {
            "%1".to_owned()
        } else {
            self.raw_text.clone()
        };
        for (idx, mname) in self.base.measure_names.iter().enumerate() {
            let token = format!("%{}", idx + 1);
            if text.contains(&token) {
                let replacement = if let Some(m) = find_measure(measures, mname) {
                    if let Some(sv) = m.get_string_value() {
                        sv
                    } else {
                        m.base().format_number(self.autoscale, self.num_decimals, self.percentual)
                    }
                } else {
                    String::new()
                };
                text = text.replace(&token, &replacement);
            }
        }
        let mut full = format!("{}{text}{}", self.prefix, self.postfix);
        match self.string_case.to_ascii_uppercase().as_str() {
            "UPPER" => full = full.to_uppercase(),
            "LOWER" => full = full.to_lowercase(),
            "PROPER" => {
                let mut cap = true;
                full = full
                    .chars()
                    .map(|c| {
                        if c.is_whitespace() {
                            cap = true;
                            c
                        } else if cap {
                            cap = false;
                            c.to_uppercase().next().unwrap_or(c)
                        } else {
                            c.to_lowercase().next().unwrap_or(c)
                        }
                    })
                    .collect();
            }
            _ => {}
        }
        self.rendered_text = full;
        if !self.base.w_defined {
            self.base.w = self.estimated_w() + self.base.padding.left + self.base.padding.right;
        }
        if !self.base.h_defined {
            self.base.h = self.estimated_h() + self.base.padding.top + self.base.padding.bottom;
        }
    }

    fn draw(&self, canvas: &mut Canvas, _images: &ImageCache) {
        if self.base.hidden {
            return;
        }
        self.base.draw_background(canvas);
        if self.rendered_text.is_empty() {
            return;
        }
        let p = self.base.padding;
        let w = if self.base.w > 0 { self.base.w } else { self.estimated_w() };
        let h = if self.base.h > 0 { self.base.h } else { self.estimated_h() };

        // In Rainmeter, StringAlign=Center centers around X, and Right aligns right edge to X.
        let left = if self.format.align.is_center_x() {
            (self.base.x - w / 2 + p.left) as f32
        } else if self.format.align.is_right_x() {
            (self.base.x - w + p.left) as f32
        } else {
            (self.base.x + p.left) as f32
        };
        let top = (self.base.y + p.top) as f32;
        let inner_w = (w - p.left - p.right).max(1) as f32;
        let inner_h = (h - p.top - p.bottom).max(1) as f32;

        canvas.draw_text(
            &self.rendered_text,
            &self.format,
            RectF::xywh(left, top, inner_w, inner_h),
            ColorF::from_color(self.font_color),
        );
    }
}

impl StringMeter {
    fn estimated_w(&self) -> i32 {
        let chars = self.rendered_text.chars().count().max(1) as f32;
        let glyph_w = self.format.font_size_dips() * 0.78 + self.format.letter_spacing.max(0.0);
        ((chars * glyph_w + 24.0).ceil() as i32).max(60)
    }

    fn estimated_h(&self) -> i32 {
        let lines = self.rendered_text.lines().count().max(1) as f32;
        (self.format.font_size_dips() * 1.5 * lines).ceil() as i32
    }
}
