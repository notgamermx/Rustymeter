//! Text format, font collection, inline formatting, and caret helpers.

use crate::color::ColorF;
use rustymeter_common::string_parser::{parse_color, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StringAlign {
    #[default]
    Left,
    Center,
    Right,
    LeftTop,
    CenterTop,
    RightTop,
    LeftCenter,
    CenterCenter,
    RightCenter,
    LeftBottom,
    CenterBottom,
    RightBottom,
}

impl StringAlign {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "LEFT" | "LEFTTOP" => Self::LeftTop,
            "CENTER" | "CENTERTOP" => Self::CenterTop,
            "RIGHT" | "RIGHTTOP" => Self::RightTop,
            "LEFTCENTER" => Self::LeftCenter,
            "CENTERCENTER" => Self::CenterCenter,
            "RIGHTCENTER" => Self::RightCenter,
            "LEFTBOTTOM" => Self::LeftBottom,
            "CENTERBOTTOM" => Self::CenterBottom,
            "RIGHTBOTTOM" => Self::RightBottom,
            _ => Self::LeftTop,
        }
    }

    pub fn is_center_x(self) -> bool {
        matches!(self, Self::Center | Self::CenterTop | Self::CenterCenter | Self::CenterBottom)
    }

    pub fn is_right_x(self) -> bool {
        matches!(self, Self::Right | Self::RightTop | Self::RightCenter | Self::RightBottom)
    }

    pub fn is_center_y(self) -> bool {
        matches!(self, Self::LeftCenter | Self::CenterCenter | Self::RightCenter)
    }

    pub fn is_bottom_y(self) -> bool {
        matches!(self, Self::LeftBottom | Self::CenterBottom | Self::RightBottom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Bold,
    Italic,
    BoldItalic,
}

impl FontStyle {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "BOLD" => Self::Bold,
            "ITALIC" => Self::Italic,
            "BOLDITALIC" => Self::BoldItalic,
            _ => Self::Normal,
        }
    }

    pub fn is_bold(self) -> bool {
        matches!(self, Self::Bold | Self::BoldItalic)
    }

    pub fn is_italic(self) -> bool {
        matches!(self, Self::Italic | Self::BoldItalic)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StringEffect {
    #[default]
    None,
    Shadow,
    Border,
}

impl StringEffect {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "SHADOW" => Self::Shadow,
            "BORDER" => Self::Border,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum InlineSetting {
    Color(ColorF),
    Size(f32),
    Face(String),
    Weight(u32),
    Italic,
    Oblique,
    Underline,
    Strikethrough,
    Case(String),
    Shadow { ox: f32, oy: f32, blur: f32, color: ColorF },
    CharacterSpacing(f32, f32),
    Stretch(u32),
}

impl InlineSetting {
    /// Parses Rainmeter `InlineSetting=Type | Arg1 | ...`
    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split('|').map(|p| p.trim()).collect();
        let kind = parts.first()?.to_ascii_lowercase();
        match kind.as_str() {
            "color" => {
                let c = parse_color(parts.get(1)?)?;
                Some(Self::Color(c.into()))
            }
            "size" => Some(Self::Size(parts.get(1)?.parse().ok()?)),
            "face" => Some(Self::Face((*parts.get(1)?).to_owned())),
            "weight" => Some(Self::Weight(parts.get(1)?.parse().ok()?)),
            "italic" => Some(Self::Italic),
            "oblique" => Some(Self::Oblique),
            "underline" => Some(Self::Underline),
            "strikethrough" => Some(Self::Strikethrough),
            "case" => Some(Self::Case((*parts.get(1)?).to_owned())),
            "shadow" => {
                let ox = parts.get(1).and_then(|v| v.parse().ok()).unwrap_or(1.0);
                let oy = parts.get(2).and_then(|v| v.parse().ok()).unwrap_or(1.0);
                let blur = parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(1.0);
                let color = parts
                    .get(4)
                    .and_then(|v| parse_color(v))
                    .unwrap_or(Color::rgba(0, 0, 0, 128));
                Some(Self::Shadow { ox, oy, blur, color: color.into() })
            }
            "characterspacing" => {
                let lead = parts.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let trail = parts.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                Some(Self::CharacterSpacing(lead, trail))
            }
            "stretch" => Some(Self::Stretch(parts.get(1)?.parse().ok()?)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextFormat {
    pub font_face: String,
    pub font_size: f32, // in points
    pub font_weight: u32,
    pub italic: bool,
    pub align: StringAlign,
    pub clip_string: u32, // 0=none, 1=clip, 2=wrap
    pub word_wrap: bool,
    pub effect: StringEffect,
    pub effect_color: ColorF,
    pub anti_alias: bool,
    pub letter_spacing: f32,
}

impl Default for TextFormat {
    fn default() -> Self {
        Self {
            font_face: "Arial".into(),
            font_size: 10.0,
            font_weight: 400,
            italic: false,
            align: StringAlign::LeftTop,
            clip_string: 0,
            word_wrap: false,
            effect: StringEffect::None,
            effect_color: ColorF::new(0.0, 0.0, 0.0, 0.5),
            anti_alias: true,
            letter_spacing: 0.0,
        }
    }
}

impl TextFormat {
    /// Converts Rainmeter font size (points) to Direct2D DIPs (96/72).
    pub fn font_size_dips(&self) -> f32 {
        (self.font_size.max(1.0)) * (96.0 / 72.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_inline_settings() {
        assert_eq!(
            InlineSetting::parse("Size | 14"),
            Some(InlineSetting::Size(14.0))
        );
        assert_eq!(
            InlineSetting::parse("Face | Segoe UI"),
            Some(InlineSetting::Face("Segoe UI".into()))
        );
        assert_eq!(InlineSetting::parse("Italic"), Some(InlineSetting::Italic));
        assert!(matches!(
            InlineSetting::parse("Color | 255,0,0,255"),
            Some(InlineSetting::Color(_))
        ));
    }
}
