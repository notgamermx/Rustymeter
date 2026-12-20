//! Simple compact white "Rustymeter — Manage Skins" window with ON/OFF button in front of each skin.

use rustymeter_common::ini::read_value;
use rustymeter_gfx::{Canvas, ColorF, RectF, StringAlign, TextFormat};
use std::path::PathBuf;

pub const WIN_W: i32 = 540;
pub const WIN_H: i32 = 420;

const BG_WIN: ColorF = ColorF::new(1.0, 1.0, 1.0, 1.0);
const BG_LIST: ColorF = ColorF::new(1.0, 1.0, 1.0, 1.0);
const BG_ROW_HOVER: ColorF = ColorF::new(0.957, 0.965, 0.976, 1.0);
const BG_ROW_SEL: ColorF = ColorF::new(0.898, 0.941, 0.996, 1.0);
const BORDER: ColorF = ColorF::new(0.750, 0.770, 0.800, 1.0);
const BTN_BG: ColorF = ColorF::new(0.980, 0.980, 0.980, 1.0);
const BTN_HOVER: ColorF = ColorF::new(0.925, 0.945, 0.980, 1.0);
const ON_BG: ColorF = ColorF::new(0.133, 0.655, 0.345, 1.0);
const ON_HOVER: ColorF = ColorF::new(0.106, 0.565, 0.294, 1.0);
const OFF_BG: ColorF = ColorF::new(0.940, 0.945, 0.955, 1.0);
const OFF_HOVER: ColorF = ColorF::new(0.875, 0.886, 0.906, 1.0);
const TEXT_PRI: ColorF = ColorF::new(0.08, 0.08, 0.08, 1.0);
const TEXT_MUTED: ColorF = ColorF::new(0.38, 0.41, 0.46, 1.0);
const TEXT_WHITE: ColorF = ColorF::new(1.0, 1.0, 1.0, 1.0);

#[derive(Debug, Clone)]
pub struct ManageSkinRow {
    pub config: String,
    pub ini_file: String,
    pub path: PathBuf,
    pub active_idx: usize,
    pub active: bool,
    pub author: String,
    pub version: String,
    pub info: String,
    pub draggable: bool,
    pub click_through: bool,
    pub keep_on_screen: bool,
    pub pos_x: i32,
    pub pos_y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManageAction {
    None,
    OpenFile,
    RefreshAll,
    ToggleSelected,
    ToggleRow(usize),
    RefreshSelected,
    EditSelected,
    OpenSelectedFolder,
    ToggleDraggable,
    ToggleClickThrough,
    ToggleKeepOnScreen,
    OpenSkinsFolder,
    RemoveSelected,
    LiveWallpaper,
    EditSettings,
    ExitApp,
    SelectRow(usize),
}

#[derive(Debug, Clone, Copy)]
struct ButtonHit {
    rect: RectF,
    action: ManageAction,
}

pub struct ManageUiState {
    pub rows: Vec<ManageSkinRow>,
    pub selected: usize,
    pub scroll: i32,
    pub hover_pt: (f32, f32),
    pub canvas: Option<Canvas>,
    buttons: Vec<ButtonHit>,
    list_rect: RectF,
    row_h: f32,
}

impl ManageUiState {
    pub fn new() -> Self {
        Self {
            rows: Vec::new(),
            selected: 0,
            scroll: 0,
            hover_pt: (-1.0, -1.0),
            canvas: None,
            buttons: Vec::new(),
            list_rect: RectF::xywh(12.0, 12.0, 355.0, 356.0),
            row_h: 28.0,
        }
    }

    pub fn set_rows(&mut self, rows: Vec<ManageSkinRow>) {
        let prev_key = self
            .rows
            .get(self.selected)
            .map(|r| (r.config.clone(), r.ini_file.clone()));
        self.rows = rows;
        if let Some((cfg, file)) = prev_key {
            if let Some(pos) = self
                .rows
                .iter()
                .position(|r| r.config.eq_ignore_ascii_case(&cfg) && r.ini_file.eq_ignore_ascii_case(&file))
            {
                self.selected = pos;
            }
        }
        if self.selected >= self.rows.len() {
            self.selected = self.rows.len().saturating_sub(1);
        }
        self.clamp_scroll();
    }

    pub fn scroll_by(&mut self, delta_px: i32) {
        self.scroll -= delta_px;
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let content_h = (self.rows.len() as f32 * self.row_h) as i32;
        let max_scroll = (content_h - self.list_rect.height() as i32 + 6).max(0);
        self.scroll = self.scroll.clamp(0, max_scroll);
    }

    pub fn hit_test(&self, x: f32, y: f32) -> ManageAction {
        for b in &self.buttons {
            if contains(b.rect, x, y) {
                return b.action;
            }
        }
        if contains(self.list_rect, x, y) {
            let rel_y = y - (self.list_rect.top + 3.0) + self.scroll as f32;
            if rel_y >= 0.0 {
                let idx = (rel_y / self.row_h) as usize;
                if idx < self.rows.len() {
                    return ManageAction::SelectRow(idx);
                }
            }
        }
        ManageAction::None
    }

    pub fn hit_test_row(&self, x: f32, y: f32) -> Option<usize> {
        if let ManageAction::SelectRow(i) = self.hit_test(x, y) {
            Some(i)
        } else {
            None
        }
    }

    pub fn render(&mut self, width: i32, height: i32) -> Result<&Canvas, String> {
        let w = width.max(360);
        let h = height.max(240);
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(w, h)?);
        }
        let wf = w as f32;
        let hf = h as f32;

        let btn_w = 136.0;
        let pad = 12.0;
        let list_w = (wf - btn_w - pad * 3.0).max(180.0);
        let list_h = (hf - pad * 2.0).max(160.0);
        self.list_rect = RectF::xywh(pad, pad, list_w, list_h);
        self.clamp_scroll();

        let bx = pad * 2.0 + list_w;
        self.buttons.clear();
        let (hx, hy) = self.hover_pt;

        let side_buttons = [
            (RectF::xywh(bx, pad, btn_w, 30.0), "Load / Unload", ManageAction::ToggleSelected),
            (RectF::xywh(bx, pad + 38.0, btn_w, 30.0), "Open .ini / .rmskin...", ManageAction::OpenFile),
            (RectF::xywh(bx, pad + 76.0, btn_w, 30.0), "Remove Skin", ManageAction::RemoveSelected),
            (RectF::xywh(bx, pad + 114.0, btn_w, 30.0), "Refresh All", ManageAction::RefreshAll),
            (RectF::xywh(bx, pad + 152.0, btn_w, 30.0), "Skins Folder", ManageAction::OpenSkinsFolder),
            (RectF::xywh(bx, pad + 190.0, btn_w, 30.0), "Live Wallpaper...", ManageAction::LiveWallpaper),
            (RectF::xywh(bx, hf - pad - 30.0, btn_w, 30.0), "Exit Rustymeter", ManageAction::ExitApp),
        ];
        for &(rect, _, action) in &side_buttons {
            self.buttons.push(ButtonHit { rect, action });
        }

        // Per-row ON / OFF button in front of each skin name
        let mut row_btns: Vec<(usize, RectF)> = Vec::new();
        for i in 0..self.rows.len() {
            let ry = self.list_rect.top + 3.0 + i as f32 * self.row_h - self.scroll as f32;
            if ry + self.row_h < self.list_rect.top || ry > self.list_rect.bottom {
                continue;
            }
            let btn = RectF::xywh(self.list_rect.left + 6.0, ry + 3.0, 42.0, self.row_h - 6.0);
            self.buttons.push(ButtonHit { rect: btn, action: ManageAction::ToggleRow(i) });
            row_btns.push((i, btn));
        }

        let canvas = self.canvas.as_mut().unwrap();
        canvas.resize(w, h)?;
        canvas.begin_draw();
        canvas.clear(BG_WIN);

        // Simple white bordered list box
        canvas.fill_rect(self.list_rect, BG_LIST);
        canvas.draw_rect(self.list_rect, BORDER, 1.0);

        canvas.push_clip(RectF::new(
            self.list_rect.left + 1.0,
            self.list_rect.top + 1.0,
            self.list_rect.right - 1.0,
            self.list_rect.bottom - 1.0,
        ));

        let tf_row = make_tf(9.5, 400, StringAlign::LeftCenter);
        let tf_onoff = make_tf(8.0, 600, StringAlign::CenterCenter);

        for (i, onoff_rect) in row_btns {
            let row = &self.rows[i];
            let ry = self.list_rect.top + 3.0 + i as f32 * self.row_h - self.scroll as f32;
            let rrect = RectF::xywh(self.list_rect.left + 2.0, ry, self.list_rect.width() - 4.0, self.row_h);

            if i == self.selected {
                canvas.fill_rect(rrect, BG_ROW_SEL);
            } else if contains(rrect, hx, hy) {
                canvas.fill_rect(rrect, BG_ROW_HOVER);
            }

            // ON / OFF button right in front of the skin name
            let hov = contains(onoff_rect, hx, hy);
            if row.active {
                canvas.fill_rounded_rect(onoff_rect, 4.0, 4.0, if hov { ON_HOVER } else { ON_BG });
                canvas.draw_text("ON", &tf_onoff, onoff_rect, TEXT_WHITE);
            } else {
                canvas.fill_rounded_rect(onoff_rect, 4.0, 4.0, if hov { OFF_HOVER } else { OFF_BG });
                canvas.draw_rounded_rect(onoff_rect, 4.0, 4.0, BORDER, 1.0);
                canvas.draw_text("OFF", &tf_onoff, onoff_rect, TEXT_MUTED);
            }

            let label = format!("{}\\{}", row.config, row.ini_file);
            canvas.draw_text(
                &label,
                &tf_row,
                RectF::xywh(onoff_rect.right + 8.0, ry, rrect.right - onoff_rect.right - 12.0, self.row_h),
                TEXT_PRI,
            );
        }
        canvas.pop_clip();

        // Standard white buttons on the right
        let tf_btn = make_tf(9.0, 400, StringAlign::CenterCenter);
        for &(rect, label, _) in &side_buttons {
            let hov = contains(rect, hx, hy);
            canvas.fill_rounded_rect(rect, 4.0, 4.0, if hov { BTN_HOVER } else { BTN_BG });
            canvas.draw_rounded_rect(rect, 4.0, 4.0, BORDER, 1.0);
            canvas.draw_text(label, &tf_btn, rect, TEXT_PRI);
        }

        canvas.end_draw()?;
        Ok(self.canvas.as_ref().unwrap())
    }
}

pub fn read_skin_metadata(path: &std::path::Path) -> (String, String, String) {
    let author = read_value(path, "Metadata", "Author", "");
    let version = read_value(path, "Metadata", "Version", "");
    let info = read_value(path, "Metadata", "Information", "");
    (author, version, info)
}

fn make_tf(size: f32, weight: u32, align: StringAlign) -> TextFormat {
    TextFormat {
        font_face: "Segoe UI".into(),
        font_size: size,
        font_weight: weight,
        align,
        clip_string: 1,
        word_wrap: false,
        ..Default::default()
    }
}

fn contains(r: RectF, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_manage_ui_smoke() {
        let mut ui = ManageUiState::new();
        ui.set_rows(vec![
            ManageSkinRow {
                config: "Horizon\\Clock".into(),
                ini_file: "Clock.ini".into(),
                path: PathBuf::from("Horizon\\Clock\\Clock.ini"),
                active_idx: 1,
                active: false,
                author: String::new(),
                version: String::new(),
                info: String::new(),
                draggable: true,
                click_through: false,
                keep_on_screen: true,
                pos_x: 0,
                pos_y: 0,
            },
            ManageSkinRow {
                config: "Mond\\Clock".into(),
                ini_file: "Clock.ini".into(),
                path: PathBuf::from("Mond\\Clock\\Clock.ini"),
                active_idx: 1,
                active: true,
                author: String::new(),
                version: String::new(),
                info: String::new(),
                draggable: true,
                click_through: false,
                keep_on_screen: true,
                pos_x: 532,
                pos_y: 288,
            },
            ManageSkinRow {
                config: "Mond\\Player".into(),
                ini_file: "Player.ini".into(),
                path: PathBuf::from("Mond\\Player\\Player.ini"),
                active_idx: 1,
                active: true,
                author: String::new(),
                version: String::new(),
                info: String::new(),
                draggable: true,
                click_through: false,
                keep_on_screen: true,
                pos_x: 463,
                pos_y: 488,
            },
        ]);
        let canvas = ui.render(WIN_W, WIN_H).expect("Manage UI should render");
        assert_eq!(canvas.width(), WIN_W);
        let preview = std::env::temp_dir().join("rustymeter_manage_preview.bmp");
        canvas.save_bmp(&preview, (255, 255, 255)).unwrap();
    }
}
