//! Meter trait, `MeterBase`, layout/padding/relative positioning, mouse actions, and factory for
//! all 12 built-in Rainmeter meters.

pub mod bar;
pub mod graphs;
pub mod image;
pub mod special;
pub mod string;

use crate::config_parser::{ConfigParser, SectionResolver};
use crate::measures::Measure;
use rustymeter_common::string_parser::{Color, RectI};
use rustymeter_gfx::{Canvas, ColorF, ImageCache, RectF};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RelativePos {
    #[default]
    Absolute,
    RelativeTL, // 'r'
    RelativeBR, // 'R'
}

#[derive(Debug, Clone, Default)]
pub struct MouseActions {
    pub left_down: String,
    pub left_up: String,
    pub left_double: String,
    pub right_down: String,
    pub right_up: String,
    pub middle_down: String,
    pub middle_up: String,
    pub mouse_over: String,
    pub mouse_leave: String,
    pub scroll_up: String,
    pub scroll_down: String,
}

impl MouseActions {
    pub fn read(&mut self, parser: &ConfigParser, section: &str) {
        self.left_down = parser.read_action_string(section, "LeftMouseDownAction", true);
        self.left_up = parser.read_action_string(section, "LeftMouseUpAction", true);
        self.left_double = parser.read_action_string(section, "LeftMouseDoubleClickAction", true);
        self.right_down = parser.read_action_string(section, "RightMouseDownAction", true);
        self.right_up = parser.read_action_string(section, "RightMouseUpAction", true);
        self.middle_down = parser.read_action_string(section, "MiddleMouseDownAction", true);
        self.middle_up = parser.read_action_string(section, "MiddleMouseUpAction", true);
        self.mouse_over = parser.read_action_string(section, "MouseOverAction", true);
        self.mouse_leave = parser.read_action_string(section, "MouseLeaveAction", true);
        self.scroll_up = parser.read_action_string(section, "MouseScrollUpAction", true);
        self.scroll_down = parser.read_action_string(section, "MouseScrollDownAction", true);
    }

    pub fn has_any(&self) -> bool {
        !self.left_down.is_empty()
            || !self.left_up.is_empty()
            || !self.left_double.is_empty()
            || !self.right_down.is_empty()
            || !self.right_up.is_empty()
            || !self.middle_down.is_empty()
            || !self.middle_up.is_empty()
            || !self.mouse_over.is_empty()
            || !self.mouse_leave.is_empty()
            || !self.scroll_up.is_empty()
            || !self.scroll_down.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct MeterBase {
    pub name: String,
    pub meter_type: String,
    pub raw_x: i32,
    pub raw_y: i32,
    pub rel_x: RelativePos,
    pub rel_y: RelativePos,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub w_defined: bool,
    pub h_defined: bool,
    pub padding: RectI,
    pub hidden: bool,
    pub anti_alias: bool,
    pub dynamic_variables: bool,
    pub update_divider: i32,
    pub solid_color: Color,
    pub solid_color2: Color,
    pub bevel_type: i32,
    pub groups: Vec<String>,
    pub measure_names: Vec<String>,
    pub mouse: MouseActions,
    pub tooltip_text: String,
    pub container: String,
}

impl MeterBase {
    pub fn new(name: &str, meter_type: &str) -> Self {
        Self {
            name: name.to_owned(),
            meter_type: meter_type.to_owned(),
            raw_x: 0,
            raw_y: 0,
            rel_x: RelativePos::Absolute,
            rel_y: RelativePos::Absolute,
            x: 0,
            y: 0,
            w: 0,
            h: 0,
            w_defined: false,
            h_defined: false,
            padding: RectI::default(),
            hidden: false,
            anti_alias: true,
            dynamic_variables: false,
            update_divider: 1,
            solid_color: Color::TRANSPARENT,
            solid_color2: Color::TRANSPARENT,
            bevel_type: 0,
            groups: Vec::new(),
            measure_names: Vec::new(),
            mouse: MouseActions::default(),
            tooltip_text: String::new(),
            container: String::new(),
        }
    }

    pub fn read_common_options(
        &mut self,
        parser: &ConfigParser,
        resolver: Option<&dyn SectionResolver>,
    ) {
        let s = self.name.as_str();
        let x_str = parser.read_string(s, "X", "0", true, resolver);
        let (x, rx) = parse_pos(&x_str);
        self.raw_x = x;
        self.rel_x = rx;
        self.x = x;

        let y_str = parser.read_string(s, "Y", "0", true, resolver);
        let (y, ry) = parse_pos(&y_str);
        self.raw_y = y;
        self.rel_y = ry;
        self.y = y;

        self.padding = parser.read_rect(s, "Padding", RectI::default(), true, resolver);

        let w_raw = parser.get_raw_with_inherit(s, "W", true);
        self.w_defined = w_raw.is_some();
        if self.w_defined {
            self.w = parser.read_int(s, "W", 0, true, resolver) + self.padding.left + self.padding.right;
        }
        let h_raw = parser.get_raw_with_inherit(s, "H", true);
        self.h_defined = h_raw.is_some();
        if self.h_defined {
            self.h = parser.read_int(s, "H", 0, true, resolver) + self.padding.top + self.padding.bottom;
        }

        self.hidden = parser.read_bool(s, "Hidden", false, true, resolver);
        self.anti_alias = parser.read_bool(s, "AntiAlias", true, true, resolver);
        self.dynamic_variables = parser.read_bool(s, "DynamicVariables", false, true, resolver);
        self.update_divider = parser.read_int(s, "UpdateDivider", 1, true, resolver);
        self.solid_color = parser.read_color(s, "SolidColor", Color::TRANSPARENT, true, resolver);
        self.solid_color2 = parser.read_color(s, "SolidColor2", self.solid_color, true, resolver);
        self.bevel_type = parser.read_int(s, "BevelType", 0, true, resolver);
        self.tooltip_text = parser.read_string(s, "ToolTipText", "", true, resolver);
        self.container = parser.read_string(s, "Container", "", true, resolver);

        let group_s = parser.read_string(s, "Group", "", true, resolver);
        self.groups = group_s
            .split('|')
            .map(|g| g.trim().to_ascii_lowercase())
            .filter(|g| !g.is_empty())
            .collect();

        self.measure_names.clear();
        let m1 = parser.read_string(s, "MeasureName", "", true, resolver);
        if !m1.is_empty() {
            self.measure_names.push(m1);
        }
        for i in 2..=16 {
            let mn = parser.read_string(s, &format!("MeasureName{i}"), "", true, resolver);
            if mn.is_empty() {
                break;
            }
            self.measure_names.push(mn);
        }

        self.mouse.read(parser, s);
    }

    pub fn in_group(&self, group: &str) -> bool {
        let g = group.to_ascii_lowercase();
        self.groups.iter().any(|x| x == &g)
    }

    pub fn draw_background(&self, canvas: &mut Canvas) {
        if self.solid_color.a > 0.0 && self.w > 0 && self.h > 0 {
            canvas.fill_rect(
                RectF::xywh(self.x as f32, self.y as f32, self.w as f32, self.h as f32),
                ColorF::from_color(self.solid_color),
            );
        }
    }

    pub fn hit_test(&self, px: i32, py: i32) -> bool {
        !self.hidden
            && px >= self.x
            && py >= self.y
            && px < self.x + self.w.max(0)
            && py < self.y + self.h.max(0)
    }
}

pub fn parse_pos(s: &str) -> (i32, RelativePos) {
    let t = s.trim();
    let (expr, rel) = if let Some(rest) = t.strip_suffix('R') {
        (rest.trim(), RelativePos::RelativeBR)
    } else if let Some(rest) = t.strip_suffix('r') {
        (rest.trim(), RelativePos::RelativeTL)
    } else {
        (t, RelativePos::Absolute)
    };
    let val = expr
        .parse::<f64>()
        .or_else(|_| rustymeter_common::math_parser::MathParser::parse_simple(expr))
        .unwrap_or(0.0);
    (val.round() as i32, rel)
}

pub trait Meter: Send {
    fn base(&self) -> &MeterBase;
    fn base_mut(&mut self) -> &mut MeterBase;
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>);
    fn update(&mut self, measures: &[Box<dyn Measure>]);
    fn draw(&self, canvas: &mut Canvas, images: &ImageCache);
    fn get_text(&self) -> Option<&str> { None }
    /// Horizontal extent `(left, right)` occupied by the meter. Right/center aligned strings
    /// extend left of / around their X position, like in Rainmeter.
    fn extent_x(&self) -> (i32, i32) {
        let b = self.base();
        (b.x, b.x + b.w.max(0))
    }
}

pub fn find_measure<'a>(measures: &'a [Box<dyn Measure>], name: &str) -> Option<&'a dyn Measure> {
    measures
        .iter()
        .find(|m| m.base().name.eq_ignore_ascii_case(name))
        .map(|b| b.as_ref())
}

pub fn create_meter(name: &str, raw_type: &str) -> Box<dyn Meter> {
    match raw_type.trim().to_ascii_lowercase().as_str() {
        "string" => Box::new(string::StringMeter::new(name)),
        "image" => Box::new(image::ImageMeter::new(name)),
        "bar" => Box::new(bar::BarMeter::new(name)),
        "histogram" => Box::new(graphs::HistogramMeter::new(name)),
        "line" => Box::new(graphs::LineMeter::new(name)),
        "roundline" => Box::new(graphs::RoundLineMeter::new(name)),
        "rotator" => Box::new(special::RotatorMeter::new(name)),
        "bitmap" => Box::new(special::BitmapMeter::new(name)),
        "button" => Box::new(special::ButtonMeter::new(name)),
        "shape" => Box::new(special::ShapeMeter::new(name)),
        "svg" => Box::new(special::SvgMeter::new(name)),
        "textedit" => Box::new(special::TextEditMeter::new(name)),
        _ => Box::new(string::StringMeter::new(name)),
    }
}
