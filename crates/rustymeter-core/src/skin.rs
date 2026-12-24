//! `Skin`: parses a Rainmeter `.ini` skin, instantiates all measures & meters, handles relative
//! layout, bangs, update ticks, headless Canvas rendering, and Win32 layered desktop windows.

use crate::command_handler::{parse_bang_int, parse_commands, Bang, ParsedCommand};
use crate::config_parser::{BuiltinVars, ConfigParser, SectionResolver};
use crate::measures::{create_measure, Measure};
use crate::meters::{create_meter, Meter, RelativePos};
use rustymeter_common::logger::Logger;
use rustymeter_common::string_parser::{Color, RectI};
use rustymeter_common::win_util::shell_open;
use rustymeter_gfx::{Canvas, ColorF, ImageCache, RectF};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackgroundMode {
    #[default]
    Image = 0,
    Copy = 1,
    Solid = 2,
    ScaledImage = 3,
    TiledImage = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ZPosition {
    OnDesktop = -2,
    OnBottom = -1,
    #[default]
    Normal = 0,
    OnTop = 1,
    StayTopmost = 2,
}

struct LiveResolver<'a> {
    measures: &'a [Box<dyn Measure>],
    meters: &'a [Box<dyn Meter>],
}

impl<'a> SectionResolver for LiveResolver<'a> {
    fn measure_string(&self, name: &str, autoscale: bool, num_format: Option<&str>) -> Option<String> {
        let m = self
            .measures
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))?;
        if let Some(sv) = m.get_string_value() {
            if num_format.is_none() {
                return Some(sv);
            }
        }
        let scale = if autoscale { 1 } else { 0 };
        let dec = num_format
            .and_then(|s| s.split(',').nth(1))
            .and_then(|d| d.trim().parse::<i32>().ok())
            .unwrap_or(0);
        Some(m.base().format_number(scale, dec, false))
    }

    fn measure_number(&self, name: &str) -> Option<f64> {
        self.measures
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))
            .map(|m| m.base().value)
    }

    fn meter_property(&self, name: &str, prop: &str) -> Option<String> {
        let mt = self
            .meters
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))?;
        let b = mt.base();
        match prop.to_ascii_lowercase().as_str() {
            "x" => Some(b.x.to_string()),
            "y" => Some(b.y.to_string()),
            "w" => Some(b.w.to_string()),
            "h" => Some(b.h.to_string()),
            "xw" => Some((b.x + b.w).to_string()),
            "yh" => Some((b.y + b.h).to_string()),
            _ => None,
        }
    }

    fn measure_custom_func(&self, name: &str, func: &str, args: &[String]) -> Option<String> {
        let m = self
            .measures
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))?;
        m.call_custom_func(func, args)
    }
}

pub struct Skin {
    pub parser: ConfigParser,
    pub measures: Vec<Box<dyn Measure>>,
    pub meters: Vec<Box<dyn Meter>>,
    pub images: ImageCache,

    pub update_ms: u32,
    pub bg_mode: BackgroundMode,
    pub bg_image: Option<PathBuf>,
    pub bg_margins: RectI,
    pub solid_color: Color,
    pub skin_w: i32,
    pub skin_h: i32,
    pub window_x: i32,
    pub window_y: i32,
    pub z_pos: ZPosition,
    pub alpha: u8,
    pub click_through: bool,
    pub draggable: bool,
    pub snap_edges: bool,
    pub keep_on_screen: bool,
    pub hidden: bool,
    pub on_refresh_action: String,
    pub metadata_name: String,
    pub metadata_author: String,
    pub pending_global_bangs: Vec<(Bang, Vec<String>)>,
}

impl Skin {
    pub fn load_from_file(
        ini_path: impl AsRef<Path>,
        skins_root: impl AsRef<Path>,
        builtins: &BuiltinVars,
    ) -> std::io::Result<Self> {
        let mut parser = ConfigParser::new();
        parser.load_file(ini_path, skins_root, builtins)?;

        let mut skin = Self {
            parser,
            measures: Vec::new(),
            meters: Vec::new(),
            images: ImageCache::new(),
            update_ms: 1000,
            bg_mode: BackgroundMode::Solid,
            bg_image: None,
            bg_margins: RectI::default(),
            solid_color: Color::TRANSPARENT,
            skin_w: 0,
            skin_h: 0,
            window_x: 0,
            window_y: 0,
            z_pos: ZPosition::Normal,
            alpha: 255,
            click_through: false,
            draggable: true,
            snap_edges: true,
            keep_on_screen: true,
            hidden: false,
            on_refresh_action: String::new(),
            metadata_name: String::new(),
            metadata_author: String::new(),
            pending_global_bangs: Vec::new(),
        };
        skin.read_rainmeter_section();
        skin.build_sections();
        skin.update();
        Ok(skin)
    }

    fn read_rainmeter_section(&mut self) {
        let p = &self.parser;
        self.update_ms = p.read_uint("Rainmeter", "Update", 1000, false, None).max(16);
        let bg_mode_i = p.read_int("Rainmeter", "BackgroundMode", 0, false, None);
        self.bg_mode = match bg_mode_i {
            1 => BackgroundMode::Copy,
            2 => BackgroundMode::Solid,
            3 => BackgroundMode::ScaledImage,
            4 => BackgroundMode::TiledImage,
            _ => BackgroundMode::Image,
        };
        let bg_name = p.read_string("Rainmeter", "Background", "", false, None);
        self.bg_image = if bg_name.is_empty() {
            None
        } else {
            Some(p.make_path_absolute(&bg_name))
        };
        self.bg_margins = p.read_rect("Rainmeter", "BackgroundMargins", RectI::default(), false, None);
        self.solid_color = p.read_color("Rainmeter", "SolidColor", Color::TRANSPARENT, false, None);
        self.skin_w = p.read_int("Rainmeter", "SkinWidth", 0, false, None);
        self.skin_h = p.read_int("Rainmeter", "SkinHeight", 0, false, None);
        self.on_refresh_action = p.read_action_string("Rainmeter", "OnRefreshAction", false);
        self.metadata_name = p.read_string("Metadata", "Name", "", false, None);
        self.metadata_author = p.read_string("Metadata", "Author", "", false, None);
    }

    fn build_sections(&mut self) {
        self.measures.clear();
        self.meters.clear();

        let names = self.parser.section_names();
        for sec_name in names {
            let lower = sec_name.to_ascii_lowercase();
            if lower == "rainmeter" || lower == "variables" || lower == "metadata" {
                continue;
            }
            if let Some(mtype) = self
                .parser
                .get_section(&sec_name)
                .and_then(|s| s.get_raw("measure"))
                .map(|s| s.to_owned())
            {
                let mut m = create_measure(&sec_name, &mtype, &self.parser);
                m.read_options(&self.parser, None);
                self.measures.push(m);
            } else if let Some(t) = self
                .parser
                .get_section(&sec_name)
                .and_then(|s| s.get_raw("meter"))
                .map(|s| s.to_owned())
            {
                let mut mt = create_meter(&sec_name, &t);
                mt.read_options(&self.parser, None);
                self.meters.push(mt);
            }
        }
        self.resolve_layout();
    }

    pub fn update(&mut self) {
        let mut actions = Vec::new();
        for i in 0..self.measures.len() {
            if !self.measures[i].base_mut().should_update() {
                continue;
            }
            let (left, rest) = self.measures.split_at_mut(i);
            let res = LiveResolver {
                measures: left,
                meters: &self.meters,
            };
            if rest[0].base().dynamic_variables {
                rest[0].read_options(&self.parser, Some(&res));
            }
            rest[0].update(&self.parser, Some(&res));
            actions.extend(rest[0].base_mut().take_actions(&self.parser, Some(&res)));
        }

        // Update meters with resolved section variables
        for i in 0..self.meters.len() {
            if self.meters[i].base().dynamic_variables {
                let res = LiveResolver {
                    measures: &self.measures,
                    meters: &[],
                };
                self.meters[i].read_options(&self.parser, Some(&res));
            }
            self.meters[i].update(&self.measures);
        }
        self.resolve_layout();

        for act in actions {
            self.execute_command(&act);
        }
    }

    pub fn resolve_layout(&mut self) {
        let mut prev_x = 0i32;
        let mut prev_y = 0i32;
        let mut prev_w = 0i32;
        let mut prev_h = 0i32;
        let mut max_w = self.skin_w;
        let mut max_h = self.skin_h;

        if let Some(bg_path) = &self.bg_image {
            if self.bg_mode == BackgroundMode::Image {
                if let Some(bmp) = self.images.load(bg_path) {
                    max_w = max_w.max(bmp.width as i32);
                    max_h = max_h.max(bmp.height as i32);
                }
            }
        }

        for mt in &mut self.meters {
            let b = mt.base_mut();
            b.x = match b.rel_x {
                RelativePos::Absolute => b.raw_x,
                RelativePos::RelativeTL => prev_x + b.raw_x,
                RelativePos::RelativeBR => prev_x + prev_w + b.raw_x,
            };
            b.y = match b.rel_y {
                RelativePos::Absolute => b.raw_y,
                RelativePos::RelativeTL => prev_y + b.raw_y,
                RelativePos::RelativeBR => prev_y + prev_h + b.raw_y,
            };
            prev_x = b.x;
            prev_y = b.y;
            prev_w = b.w;
            prev_h = b.h;
            let hidden = b.hidden;
            let (by, bh) = (b.y, b.h);
            if !hidden {
                let (_, right) = mt.extent_x();
                max_w = max_w.max(right.max(0));
                max_h = max_h.max(by.max(0) + bh.max(0));
            }
        }

        self.parser.skin_rect = RectI::new(
            self.window_x,
            self.window_y,
            self.window_x + max_w.max(1),
            self.window_y + max_h.max(1),
        );
    }

    pub fn bounds(&self) -> (i32, i32) {
        (
            self.parser.skin_rect.width().max(1),
            self.parser.skin_rect.height().max(1),
        )
    }

    pub fn render_to_canvas(&self, canvas: &mut Canvas) -> Result<(), String> {
        let fonts_dir = self.parser.resource_path.join("Fonts");
        if fonts_dir.is_dir() {
            canvas.load_fonts_from_dir(&fonts_dir);
        }
        let (w, h) = self.bounds();
        canvas.resize(w, h)?;
        canvas.begin_draw();
        canvas.clear(ColorF::TRANSPARENT);

        if self.solid_color.a > 0.0 {
            canvas.fill_rect(
                RectF::xywh(0.0, 0.0, w as f32, h as f32),
                ColorF::from_color(self.solid_color),
            );
        }

        if let Some(bg_path) = &self.bg_image {
            if let Some(bmp) = self.images.load(bg_path) {
                let dst = RectF::xywh(0.0, 0.0, w as f32, h as f32);
                match self.bg_mode {
                    BackgroundMode::ScaledImage => {
                        canvas.draw_bitmap_9slice(&bmp, dst, self.bg_margins, 1.0);
                    }
                    BackgroundMode::Image => {
                        canvas.draw_bitmap(&bmp, RectF::xywh(0.0, 0.0, bmp.width as f32, bmp.height as f32), None, 1.0);
                    }
                    BackgroundMode::TiledImage => {
                        let bw = bmp.width as f32;
                        let bh = bmp.height as f32;
                        let mut y = 0.0;
                        while y < h as f32 {
                            let mut x = 0.0;
                            while x < w as f32 {
                                canvas.draw_bitmap(&bmp, RectF::xywh(x, y, bw, bh), None, 1.0);
                                x += bw;
                            }
                            y += bh;
                        }
                    }
                    _ => {}
                }
            }
        }

        for mt in &self.meters {
            mt.draw(canvas, &self.images);
        }
        canvas.end_draw()
    }

    pub fn execute_command(&mut self, raw: &str) {
        let expanded = self.parser.replace_variables(raw, None);
        for cmd in parse_commands(&expanded) {
            match cmd {
                ParsedCommand::Shell { target, args } => {
                    shell_open(&target, &args, Some(&self.parser.current_path.to_string_lossy()));
                }
                ParsedCommand::Bang { bang, args } => self.execute_bang(bang, &args),
            }
        }
    }

    pub fn execute_bang(&mut self, bang: Bang, args: &[String]) {
        match bang {
            Bang::Hide => self.hidden = true,
            Bang::Show => self.hidden = false,
            Bang::Toggle => self.hidden = !self.hidden,
            Bang::HideMeter => {
                if let Some(name) = args.first() {
                    self.set_meter_hidden(name, Some(true), false);
                }
            }
            Bang::ShowMeter => {
                if let Some(name) = args.first() {
                    self.set_meter_hidden(name, Some(false), false);
                }
            }
            Bang::ToggleMeter => {
                if let Some(name) = args.first() {
                    self.set_meter_hidden(name, None, false);
                }
            }
            Bang::HideMeterGroup => {
                if let Some(g) = args.first() {
                    self.set_meter_hidden(g, Some(true), true);
                }
            }
            Bang::ShowMeterGroup => {
                if let Some(g) = args.first() {
                    self.set_meter_hidden(g, Some(false), true);
                }
            }
            Bang::ToggleMeterGroup => {
                if let Some(g) = args.first() {
                    self.set_meter_hidden(g, None, true);
                }
            }
            Bang::MoveMeter => {
                if args.len() >= 3 {
                    let (dx, rx) = parse_bang_int(&args[1], true).unwrap_or((0, false));
                    let (dy, ry) = parse_bang_int(&args[2], true).unwrap_or((0, false));
                    if let Some(mt) = self
                        .meters
                        .iter_mut()
                        .find(|m| m.base().name.eq_ignore_ascii_case(&args[0]))
                    {
                        let b = mt.base_mut();
                        b.raw_x = if rx { b.x + dx } else { dx };
                        b.raw_y = if ry { b.y + dy } else { dy };
                        b.rel_x = RelativePos::Absolute;
                        b.rel_y = RelativePos::Absolute;
                    }
                    self.resolve_layout();
                }
            }
            Bang::DisableMeasure => {
                if let Some(n) = args.first() {
                    self.set_measure_disabled(n, Some(true));
                }
            }
            Bang::EnableMeasure => {
                if let Some(n) = args.first() {
                    self.set_measure_disabled(n, Some(false));
                }
            }
            Bang::ToggleMeasure => {
                if let Some(n) = args.first() {
                    self.set_measure_disabled(n, None);
                }
            }
            Bang::CommandMeasure => {
                if args.len() >= 2 {
                    if let Some(m) = self
                        .measures
                        .iter_mut()
                        .find(|m| m.base().name.eq_ignore_ascii_case(&args[0]))
                    {
                        m.execute_bang(&args[1]);
                    }
                }
            }
            Bang::SetVariable => {
                if args.len() >= 2 {
                    self.parser.set_variable(&args[0], &args[1]);
                }
            }
            Bang::SetOption => {
                if args.len() >= 3 {
                    self.parser.set_value(&args[0], &args[1], &args[2]);
                    if let Some(mt) = self
                        .meters
                        .iter_mut()
                        .find(|m| m.base().name.eq_ignore_ascii_case(&args[0]))
                    {
                        mt.read_options(&self.parser, None);
                    }
                    if let Some(m) = self
                        .measures
                        .iter_mut()
                        .find(|m| m.base().name.eq_ignore_ascii_case(&args[0]))
                    {
                        m.read_options(&self.parser, None);
                    }
                }
            }
            Bang::Update => self.update(),
            Bang::UpdateMeter => {
                if let Some(target) = args.first() {
                    let all = target == "*";
                    for mt in &mut self.meters {
                        if all || mt.base().name.eq_ignore_ascii_case(target) {
                            mt.update(&self.measures);
                        }
                    }
                }
            }
            Bang::UpdateMeasure => {
                if let Some(target) = args.first() {
                    let all = target == "*";
                    for i in 0..self.measures.len() {
                        if all || self.measures[i].base().name.eq_ignore_ascii_case(target) {
                            self.measures[i].update(&self.parser, None);
                        }
                    }
                }
            }
            Bang::Move => {
                if args.len() >= 2 {
                    if let (Some((x, rx)), Some((y, ry))) =
                        (parse_bang_int(&args[0], true), parse_bang_int(&args[1], true))
                    {
                        self.window_x = if rx { self.window_x + x } else { x };
                        self.window_y = if ry { self.window_y + y } else { y };
                    }
                }
            }
            Bang::SetTransparency => {
                if let Some(v) = args.first().and_then(|s| s.parse::<i32>().ok()) {
                    self.alpha = v.clamp(0, 255) as u8;
                }
            }
            Bang::ClickThrough => {
                self.click_through = toggle_arg(args.first(), self.click_through);
            }
            Bang::Draggable => {
                self.draggable = toggle_arg(args.first(), self.draggable);
            }
            Bang::SnapEdges => {
                self.snap_edges = toggle_arg(args.first(), self.snap_edges);
            }
            Bang::KeepOnScreen => {
                self.keep_on_screen = toggle_arg(args.first(), self.keep_on_screen);
            }
            Bang::ZPos => {
                if let Some(z) = args.first().and_then(|s| s.parse::<i32>().ok()) {
                    self.z_pos = match z {
                        -2 => ZPosition::OnDesktop,
                        -1 => ZPosition::OnBottom,
                        1 => ZPosition::OnTop,
                        2 => ZPosition::StayTopmost,
                        _ => ZPosition::Normal,
                    };
                }
            }
            Bang::WriteKeyValue => {
                if args.len() >= 3 {
                    let file = args
                        .get(3)
                        .map(|f| self.parser.make_path_absolute(f))
                        .unwrap_or_else(|| self.parser.file_path.clone());
                    let _ = rustymeter_common::ini::write_key_value(&file, &args[0], &args[1], &args[2]);
                }
            }
            Bang::SetClip => {
                if let Some(text) = args.first() {
                    rustymeter_common::win_util::set_clipboard_text(text);
                }
            }
            Bang::Log => {
                let msg = args.first().map(|s| s.as_str()).unwrap_or("");
                let lvl = args
                    .get(1)
                    .map(|l| match l.to_ascii_lowercase().as_str() {
                        "error" => rustymeter_common::logger::LogLevel::Error,
                        "warning" => rustymeter_common::logger::LogLevel::Warning,
                        "debug" => rustymeter_common::logger::LogLevel::Debug,
                        _ => rustymeter_common::logger::LogLevel::Notice,
                    })
                    .unwrap_or(rustymeter_common::logger::LogLevel::Notice);
                Logger::global().log(lvl, &self.parser.config_name, msg);
            }
            Bang::Refresh => {
                self.read_rainmeter_section();
                self.build_sections();
                self.update();
            }
            Bang::Redraw => {}
            other => {
                self.pending_global_bangs.push((other, args.to_vec()));
            }
        }
    }

    fn set_meter_hidden(&mut self, target: &str, state: Option<bool>, is_group: bool) {
        let all = target == "*";
        for mt in &mut self.meters {
            let matches = all
                || if is_group {
                    mt.base().in_group(target)
                } else {
                    mt.base().name.eq_ignore_ascii_case(target)
                };
            if matches {
                let b = mt.base_mut();
                b.hidden = state.unwrap_or(!b.hidden);
            }
        }
    }

    fn set_measure_disabled(&mut self, target: &str, state: Option<bool>) {
        let all = target == "*";
        for m in &mut self.measures {
            if all || m.base().name.eq_ignore_ascii_case(target) {
                let b = m.base_mut();
                b.disabled = state.unwrap_or(!b.disabled);
            }
        }
    }

    pub fn meter_at(&self, x: i32, y: i32) -> Option<usize> {
        self.meters
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| m.base().hit_test(x, y) && m.base().mouse.has_any())
            .map(|(i, _)| i)
    }

    /// Returns the action of the topmost visible meter at (x, y) that defines one.
    pub fn mouse_action_at(
        &self,
        x: i32,
        y: i32,
        pick: fn(&crate::meters::MouseActions) -> &str,
    ) -> Option<String> {
        self.meters
            .iter()
            .rev()
            .map(|m| m.base())
            .find(|b| !b.hidden && b.hit_test(x, y) && !pick(&b.mouse).is_empty())
            .map(|b| pick(&b.mouse).to_owned())
    }

    pub fn meter(&self, name: &str) -> Option<&dyn Meter> {
        self.meters
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))
            .map(|b| b.as_ref())
    }

    pub fn measure(&self, name: &str) -> Option<&dyn Measure> {
        self.measures
            .iter()
            .find(|m| m.base().name.eq_ignore_ascii_case(name))
            .map(|b| b.as_ref())
    }
}

fn toggle_arg(arg: Option<&String>, current: bool) -> bool {
    match arg.map(|s| s.as_str()) {
        Some("1") => true,
        Some("0") => false,
        Some("-1") | None => !current,
        _ => current,
    }
}
