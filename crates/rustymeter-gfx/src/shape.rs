//! Rainmeter `Shape` meter DSL parser (`Rectangle`, `Ellipse`, `Line`, `Arc`, `Curve`, `Path`, `Combine`).

use crate::color::{ColorF, PointF};
use rustymeter_common::string_parser::parse_color;

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeKind {
    Rectangle { x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32 },
    Ellipse { x: f32, y: f32, rx: f32, ry: f32 },
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
    Arc { x1: f32, y1: f32, x2: f32, y2: f32, rx: f32, ry: f32, angle: f32, sweep: bool, large: bool },
    Curve { x1: f32, y1: f32, x2: f32, y2: f32, cx1: f32, cy1: f32, cx2: f32, cy2: f32 },
    Path { name: String },
    Combine { base: String, op: String, other: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeFill {
    None,
    Color(ColorF),
    LinearGradient { angle_deg: f32, stops: Vec<(f32, ColorF)> },
    RadialGradient { center: PointF, rx: f32, ry: f32, stops: Vec<(f32, ColorF)> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapeStroke {
    pub width: f32,
    pub color: ColorF,
    pub dashes: Vec<f32>,
}

impl Default for ShapeStroke {
    fn default() -> Self {
        Self {
            width: 1.0,
            color: ColorF::BLACK,
            dashes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapeDef {
    pub kind: ShapeKind,
    pub fill: ShapeFill,
    pub stroke: Option<ShapeStroke>,
    pub offset: PointF,
    pub rotate_deg: f32,
    pub scale: PointF,
}

fn fnum(parts: &[&str], idx: usize, def: f32) -> f32 {
    parts.get(idx).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(def)
}

pub fn parse_shape_def(def: &str) -> Option<ShapeDef> {
    let segments: Vec<&str> = def.split('|').map(|s| s.trim()).collect();
    let header = segments.first()?;
    let (kind_name, args_str) = header.split_once(char::is_whitespace).unwrap_or((header, ""));
    let args: Vec<&str> = args_str.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();

    let kind = match kind_name.to_ascii_lowercase().as_str() {
        "rectangle" => ShapeKind::Rectangle {
            x: fnum(&args, 0, 0.0),
            y: fnum(&args, 1, 0.0),
            w: fnum(&args, 2, 0.0),
            h: fnum(&args, 3, 0.0),
            rx: fnum(&args, 4, 0.0),
            ry: fnum(&args, 5, fnum(&args, 4, 0.0)),
        },
        "ellipse" => {
            let rx = fnum(&args, 2, 0.0);
            ShapeKind::Ellipse {
                x: fnum(&args, 0, 0.0),
                y: fnum(&args, 1, 0.0),
                rx,
                ry: fnum(&args, 3, rx),
            }
        }
        "line" => ShapeKind::Line {
            x1: fnum(&args, 0, 0.0),
            y1: fnum(&args, 1, 0.0),
            x2: fnum(&args, 2, 0.0),
            y2: fnum(&args, 3, 0.0),
        },
        "arc" => ShapeKind::Arc {
            x1: fnum(&args, 0, 0.0),
            y1: fnum(&args, 1, 0.0),
            x2: fnum(&args, 2, 0.0),
            y2: fnum(&args, 3, 0.0),
            rx: fnum(&args, 4, 0.0),
            ry: fnum(&args, 5, 0.0),
            angle: fnum(&args, 6, 0.0),
            sweep: fnum(&args, 7, 0.0) != 0.0,
            large: fnum(&args, 8, 0.0) != 0.0,
        },
        "curve" => ShapeKind::Curve {
            x1: fnum(&args, 0, 0.0),
            y1: fnum(&args, 1, 0.0),
            x2: fnum(&args, 2, 0.0),
            y2: fnum(&args, 3, 0.0),
            cx1: fnum(&args, 4, 0.0),
            cy1: fnum(&args, 5, 0.0),
            cx2: fnum(&args, 6, fnum(&args, 4, 0.0)),
            cy2: fnum(&args, 7, fnum(&args, 5, 0.0)),
        },
        "path" => ShapeKind::Path { name: args_str.trim().to_owned() },
        "combine" => {
            let parts: Vec<&str> = args_str.split_whitespace().collect();
            ShapeKind::Combine {
                base: parts.first().copied().unwrap_or_default().to_owned(),
                op: parts.get(1).copied().unwrap_or("Union").to_owned(),
                other: parts.get(2).copied().unwrap_or_default().to_owned(),
            }
        }
        _ => return None,
    };

    let mut fill = ShapeFill::Color(ColorF::WHITE);
    let mut stroke: Option<ShapeStroke> = Some(ShapeStroke::default());
    let mut offset = PointF::new(0.0, 0.0);
    let mut rotate_deg = 0.0;
    let mut scale = PointF::new(1.0, 1.0);

    for seg in &segments[1..] {
        let (mod_name, mod_val) = seg.split_once(char::is_whitespace).unwrap_or((seg, ""));
        match mod_name.to_ascii_lowercase().as_str() {
            "fillcolor" => {
                if let Some(c) = parse_color(mod_val) {
                    fill = if c.a <= 0.0 { ShapeFill::None } else { ShapeFill::Color(c.into()) };
                }
            }
            "fill" => {
                if let Some(rest) = mod_val.trim().strip_prefix("Color").or_else(|| mod_val.trim().strip_prefix("color")) {
                    if let Some(c) = parse_color(rest.trim()) {
                        fill = if c.a <= 0.0 { ShapeFill::None } else { ShapeFill::Color(c.into()) };
                    }
                } else if let Some(parsed) = parse_gradient(mod_val) {
                    fill = parsed;
                }
            }
            "strokewidth" => {
                let w = mod_val.trim().parse::<f32>().unwrap_or(1.0);
                if w <= 0.0 {
                    stroke = None;
                } else {
                    stroke.get_or_insert_with(ShapeStroke::default).width = w;
                }
            }
            "strokecolor" => {
                if let Some(c) = parse_color(mod_val) {
                    if let Some(st) = &mut stroke {
                        st.color = c.into();
                    }
                }
            }
            "stroke" => {
                let color_str = mod_val
                    .trim()
                    .strip_prefix("Color")
                    .or_else(|| mod_val.trim().strip_prefix("color"))
                    .unwrap_or(mod_val)
                    .trim();
                if let Some(c) = parse_color(color_str) {
                    if let Some(st) = &mut stroke {
                        st.color = c.into();
                    }
                }
            }
            "strokedashes" => {
                let dashes: Vec<f32> = mod_val
                    .split(',')
                    .filter_map(|p| p.trim().parse::<f32>().ok())
                    .collect();
                if let Some(st) = &mut stroke {
                    st.dashes = dashes;
                }
            }
            "offset" => {
                let p: Vec<&str> = mod_val.split(',').collect();
                offset = PointF::new(fnum(&p, 0, 0.0), fnum(&p, 1, 0.0));
            }
            "rotate" => {
                rotate_deg = mod_val.split(',').next().and_then(|v| v.trim().parse().ok()).unwrap_or(0.0);
            }
            "scale" => {
                let p: Vec<&str> = mod_val.split(',').collect();
                let sx = fnum(&p, 0, 1.0);
                let sy = fnum(&p, 1, sx);
                scale = PointF::new(sx, sy);
            }
            _ => {}
        }
    }

    Some(ShapeDef { kind, fill, stroke, offset, rotate_deg, scale })
}

fn parse_gradient(val: &str) -> Option<ShapeFill> {
    let parts: Vec<&str> = val.split('|').map(|s| s.trim()).collect();
    let header = parts.first()?;
    let (gtype, rest) = header.split_once(char::is_whitespace).unwrap_or((header, ""));
    let mut stops = Vec::new();
    for p in &parts[1..] {
        let mut sp = p.split(';');
        if let (Some(color_s), Some(pos_s)) = (sp.next(), sp.next()) {
            if let (Some(c), Ok(pos)) = (parse_color(color_s), pos_s.trim().parse::<f32>()) {
                stops.push((pos.clamp(0.0, 1.0), c.into()));
            }
        }
    }
    match gtype.to_ascii_lowercase().as_str() {
        "lineargradient" => Some(ShapeFill::LinearGradient {
            angle_deg: rest.trim().parse().unwrap_or(0.0),
            stops,
        }),
        "radialgradient" => {
            let nums: Vec<&str> = rest.split(',').collect();
            Some(ShapeFill::RadialGradient {
                center: PointF::new(fnum(&nums, 0, 0.0), fnum(&nums, 1, 0.0)),
                rx: fnum(&nums, 4, fnum(&nums, 2, 10.0)),
                ry: fnum(&nums, 5, fnum(&nums, 3, 10.0)),
                stops,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_rectangle_and_ellipse() {
        let s = parse_shape_def("Rectangle 10,20,100,50,5 | Fill Color 255,0,0,200 | StrokeWidth 2").unwrap();
        assert!(matches!(s.kind, ShapeKind::Rectangle { x: 10.0, y: 20.0, w: 100.0, h: 50.0, rx: 5.0, ry: 5.0 }));
        assert_eq!(s.stroke.unwrap().width, 2.0);
    }
}
