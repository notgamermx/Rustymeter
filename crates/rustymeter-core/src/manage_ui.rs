//! Clean light-mode Windows-style "Rustymeter — Manage Skins" UI with per-skin buttons.

use rustymeter_common::ini::read_value;
use rustymeter_gfx::{Canvas, ColorF, RectF, StringAlign, TextFormat};
use std::path::PathBuf;

pub const WIN_W: i32 = 800;
pub const WIN_H: i32 = 540;

const BG_MAIN: ColorF = ColorF::new(0.953, 0.957, 0.965, 1.0);      // #F3F4F6
const BG_PANEL: ColorF = ColorF::new(1.0, 1.0, 1.0, 1.0);           // #FFFFFF
const BG_ROW_HOVER: ColorF = ColorF::new(0.961, 0.969, 0.980, 1.0); // #F5F7FA
const BG_ROW_SEL: ColorF = ColorF::new(0.910, 0.945, 0.996, 1.0);   // #E8F1FE
const BORDER: ColorF = ColorF::new(0.820, 0.835, 0.859, 1.0);       // #D1D5DB
const ACCENT: ColorF = ColorF::new(0.000, 0.404, 0.753, 1.0);       // #0067C0 (Win11 blue)
const ACCENT_HOVER: ColorF = ColorF::new(0.067, 0.467, 0.820, 1.0);
const GREEN: ColorF = ColorF::new(0.082, 0.502, 0.239, 1.0);        // #15803D
const GREEN_BG: ColorF = ColorF::new(0.863, 0.988, 0.906, 1.0);     // #DCFCE7
const DANGER: ColorF = ColorF::new(0.780, 0.149, 0.165, 1.0);       // #C7262A
const DANGER_BG: ColorF = ColorF::new(0.996, 0.922, 0.922, 1.0);    // #FEEBEB
const DANGER_HOVER: ColorF = ColorF::new(0.988, 0.855, 0.855, 1.0);
const BTN_BG: ColorF = ColorF::new(1.0, 1.0, 1.0, 1.0);             // #FFFFFF
const BTN_HOVER: ColorF = ColorF::new(0.945, 0.953, 0.965, 1.0);    // #F1F3F6
const TEXT_PRI: ColorF = ColorF::new(0.098, 0.118, 0.149, 1.0);     // #191E26
const TEXT_SEC: ColorF = ColorF::new(0.353, 0.392, 0.451, 1.0);     // #5A6473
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
            list_rect: RectF::xywh(18.0, 70.0, 440.0, 400.0),
            row_h: 50.0,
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
        let max_scroll = (content_h - self.list_rect.height() as i32 + 12).max(0);
        self.scroll = self.scroll.clamp(0, max_scroll);
    }

    pub fn hit_test(&self, x: f32, y: f32) -> ManageAction {
        for b in &self.buttons {
            if contains(b.rect, x, y) {
                return b.action;
            }
        }
        if contains(self.list_rect, x, y) {
            let rel_y = y - (self.list_rect.top + 6.0) + self.scroll as f32;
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
        let w = width.max(460);
        let h = height.max(340);
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(w, h)?);
        }
        let wf = w as f32;
        let hf = h as f32;

        let list_w = (wf * 0.56).clamp(300.0, 470.0);
        let list_top = 70.0;
        let footer_h = 52.0;
        let list_h = (hf - list_top - footer_h - 14.0).max(120.0);
        self.list_rect = RectF::xywh(18.0, list_top, list_w, list_h);
        self.clamp_scroll();

        let insp_x = 18.0 + list_w + 14.0;
        let insp_w = (wf - insp_x - 18.0).max(200.0);
        let insp_rect = RectF::xywh(insp_x, list_top, insp_w, list_h);

        self.buttons.clear();
        let (hx, hy) = self.hover_pt;

        let open_btn = RectF::xywh(wf - 284.0, 18.0, 160.0, 34.0);
        let ref_all_btn = RectF::xywh(wf - 114.0, 18.0, 96.0, 34.0);
        self.buttons.push(ButtonHit { rect: open_btn, action: ManageAction::OpenFile });
        self.buttons.push(ButtonHit { rect: ref_all_btn, action: ManageAction::RefreshAll });

        let footer_y = hf - footer_h + 10.0;
        let folder_btn = RectF::xywh(18.0, footer_y, 112.0, 32.0);
        let settings_btn = RectF::xywh(138.0, footer_y, 110.0, 32.0);
        let exit_btn = RectF::xywh(wf - 144.0, footer_y, 126.0, 32.0);
        self.buttons.push(ButtonHit { rect: folder_btn, action: ManageAction::OpenSkinsFolder });
        self.buttons.push(ButtonHit { rect: settings_btn, action: ManageAction::EditSettings });
        self.buttons.push(ButtonHit { rect: exit_btn, action: ManageAction::ExitApp });

        let selected_row = self.rows.get(self.selected).cloned();
        let active_count = self.rows.iter().filter(|r| r.active).count();

        let toggle_btn = RectF::xywh(insp_x + 16.0, list_top + 158.0, insp_w - 32.0, 34.0);
        let half_w = (insp_w - 40.0) / 2.0;
        let ref_sel_btn = RectF::xywh(insp_x + 16.0, list_top + 200.0, half_w, 30.0);
        let edit_sel_btn = RectF::xywh(insp_x + 24.0 + half_w, list_top + 200.0, half_w, 30.0);
        let open_sel_dir_btn = RectF::xywh(insp_x + 16.0, list_top + 238.0, insp_w - 32.0, 30.0);

        let chk_drag = RectF::xywh(insp_x + 16.0, list_top + 286.0, insp_w - 32.0, 26.0);
        let chk_click = RectF::xywh(insp_x + 16.0, list_top + 316.0, insp_w - 32.0, 26.0);
        let chk_keep = RectF::xywh(insp_x + 16.0, list_top + 346.0, insp_w - 32.0, 26.0);

        if selected_row.is_some() {
            self.buttons.push(ButtonHit { rect: toggle_btn, action: ManageAction::ToggleSelected });
            self.buttons.push(ButtonHit { rect: ref_sel_btn, action: ManageAction::RefreshSelected });
            self.buttons.push(ButtonHit { rect: edit_sel_btn, action: ManageAction::EditSelected });
            self.buttons.push(ButtonHit { rect: open_sel_dir_btn, action: ManageAction::OpenSelectedFolder });
            self.buttons.push(ButtonHit { rect: chk_drag, action: ManageAction::ToggleDraggable });
            self.buttons.push(ButtonHit { rect: chk_click, action: ManageAction::ToggleClickThrough });
            self.buttons.push(ButtonHit { rect: chk_keep, action: ManageAction::ToggleKeepOnScreen });
        }

        // Pre-compute visible per-row Load/Unload button rects so hit_test matches clicks
        let mut row_btns: Vec<(usize, RectF)> = Vec::new();
        for i in 0..self.rows.len() {
            let ry = self.list_rect.top + 6.0 + i as f32 * self.row_h - self.scroll as f32;
            if ry + self.row_h < self.list_rect.top || ry > self.list_rect.bottom {
                continue;
            }
            let rrect = RectF::xywh(self.list_rect.left + 6.0, ry, self.list_rect.width() - 12.0, self.row_h - 4.0);
            let btn = RectF::xywh(rrect.right - 78.0, rrect.top + 9.0, 70.0, 28.0);
            self.buttons.push(ButtonHit { rect: btn, action: ManageAction::ToggleRow(i) });
            row_btns.push((i, btn));
        }

        let canvas = self.canvas.as_mut().unwrap();
        canvas.resize(w, h)?;
        canvas.begin_draw();
        canvas.clear(BG_MAIN);

        // Header
        let tf_title = make_tf(14.5, 600, StringAlign::LeftTop);
        let tf_sub = make_tf(9.0, 400, StringAlign::LeftTop);
        canvas.draw_text("Rustymeter", &tf_title, RectF::xywh(20.0, 12.0, 220.0, 26.0), TEXT_PRI);
        let sub = format!("{} skins installed  •  {} active", self.rows.len(), active_count);
        canvas.draw_text(&sub, &tf_sub, RectF::xywh(20.0, 39.0, 340.0, 18.0), TEXT_SEC);

        draw_primary_button(canvas, open_btn, "+ Open .ini / .rmskin", ACCENT, ACCENT_HOVER, TEXT_WHITE, contains(open_btn, hx, hy));
        draw_light_button(canvas, ref_all_btn, "Refresh All", TEXT_PRI, contains(ref_all_btn, hx, hy));

        // Left list panel (crisp white)
        canvas.fill_rounded_rect(self.list_rect, 8.0, 8.0, BG_PANEL);
        canvas.draw_rounded_rect(self.list_rect, 8.0, 8.0, BORDER, 1.0);

        canvas.push_clip(RectF::new(
            self.list_rect.left + 2.0,
            self.list_rect.top + 4.0,
            self.list_rect.right - 2.0,
            self.list_rect.bottom - 4.0,
        ));

        let tf_row_title = make_tf(10.0, 600, StringAlign::LeftTop);
        let tf_row_sub = make_tf(8.5, 400, StringAlign::LeftTop);
        let tf_badge = make_tf(8.0, 600, StringAlign::CenterCenter);

        for (i, row_btn) in row_btns {
            let row = &self.rows[i];
            let ry = self.list_rect.top + 6.0 + i as f32 * self.row_h - self.scroll as f32;
            let rrect = RectF::xywh(self.list_rect.left + 6.0, ry, self.list_rect.width() - 12.0, self.row_h - 4.0);
            let is_sel = i == self.selected;
            let is_hov = contains(rrect, hx, hy);
            if is_sel {
                canvas.fill_rounded_rect(rrect, 6.0, 6.0, BG_ROW_SEL);
                canvas.draw_rounded_rect(rrect, 6.0, 6.0, ACCENT, 1.0);
            } else if is_hov {
                canvas.fill_rounded_rect(rrect, 6.0, 6.0, BG_ROW_HOVER);
            }

            // Status dot
            let dot_color = if row.active { GREEN } else { BORDER };
            canvas.fill_ellipse(rrect.left + 15.0, rrect.top + rrect.height() / 2.0, 4.0, 4.0, dot_color);

            let title = row.ini_file.trim_end_matches(".ini").trim_end_matches(".INI");
            canvas.draw_text(
                title,
                &tf_row_title,
                RectF::xywh(rrect.left + 28.0, rrect.top + 6.0, rrect.width() - 116.0, 18.0),
                TEXT_PRI,
            );
            canvas.draw_text(
                &row.config,
                &tf_row_sub,
                RectF::xywh(rrect.left + 28.0, rrect.top + 25.0, rrect.width() - 116.0, 16.0),
                TEXT_SEC,
            );

            // Per-skin Load / Unload button right on the row
            let btn_hov = contains(row_btn, hx, hy);
            if row.active {
                draw_tinted_button(canvas, row_btn, "Unload", DANGER_BG, DANGER_HOVER, DANGER, DANGER, btn_hov);
            } else {
                draw_light_button(canvas, row_btn, "Load", ACCENT, btn_hov);
            }
        }
        canvas.pop_clip();

        // Right inspector panel (crisp white)
        canvas.fill_rounded_rect(insp_rect, 8.0, 8.0, BG_PANEL);
        canvas.draw_rounded_rect(insp_rect, 8.0, 8.0, BORDER, 1.0);

        if let Some(row) = &selected_row {
            let tf_h2 = make_tf(13.0, 600, StringAlign::LeftTop);
            let title = row.ini_file.trim_end_matches(".ini").trim_end_matches(".INI");
            canvas.draw_text(title, &tf_h2, RectF::xywh(insp_x + 16.0, list_top + 14.0, insp_w - 32.0, 24.0), TEXT_PRI);
            canvas.draw_text(&row.config, &tf_sub, RectF::xywh(insp_x + 16.0, list_top + 40.0, insp_w - 32.0, 18.0), TEXT_SEC);

            let status_pill = RectF::xywh(insp_x + 16.0, list_top + 66.0, 74.0, 22.0);
            if row.active {
                canvas.fill_rounded_rect(status_pill, 11.0, 11.0, GREEN_BG);
                canvas.draw_text("ACTIVE", &tf_badge, status_pill, GREEN);
            } else {
                canvas.fill_rounded_rect(status_pill, 11.0, 11.0, BG_MAIN);
                canvas.draw_rounded_rect(status_pill, 11.0, 11.0, BORDER, 1.0);
                canvas.draw_text("UNLOADED", &tf_badge, status_pill, TEXT_SEC);
            }

            let mut meta_lines = Vec::new();
            if !row.author.is_empty() {
                meta_lines.push(format!("Author: {}", row.author));
            }
            if !row.version.is_empty() {
                meta_lines.push(format!("Version: {}", row.version));
            }
            if row.active {
                meta_lines.push(format!("Position: {}, {}", row.pos_x, row.pos_y));
            }
            let meta_text = if meta_lines.is_empty() {
                "Click Load on any skin to display it.".into()
            } else {
                meta_lines.join("\n")
            };
            let mut tf_meta = make_tf(8.5, 400, StringAlign::LeftTop);
            tf_meta.word_wrap = true;
            canvas.draw_text(
                &meta_text,
                &tf_meta,
                RectF::xywh(insp_x + 16.0, list_top + 96.0, insp_w - 32.0, 54.0),
                TEXT_SEC,
            );

            if row.active {
                draw_tinted_button(canvas, toggle_btn, "Unload Skin", DANGER_BG, DANGER_HOVER, DANGER, DANGER, contains(toggle_btn, hx, hy));
            } else {
                draw_primary_button(canvas, toggle_btn, "Load Skin", ACCENT, ACCENT_HOVER, TEXT_WHITE, contains(toggle_btn, hx, hy));
            }

            draw_light_button(canvas, ref_sel_btn, "Refresh", TEXT_PRI, contains(ref_sel_btn, hx, hy));
            draw_light_button(canvas, edit_sel_btn, "Edit .ini", TEXT_PRI, contains(edit_sel_btn, hx, hy));
            draw_light_button(canvas, open_sel_dir_btn, "Open Skin Folder", TEXT_SEC, contains(open_sel_dir_btn, hx, hy));

            draw_checkbox(canvas, chk_drag, "Draggable", row.draggable, contains(chk_drag, hx, hy));
            draw_checkbox(canvas, chk_click, "Click-through", row.click_through, contains(chk_click, hx, hy));
            draw_checkbox(canvas, chk_keep, "Keep on screen", row.keep_on_screen, contains(chk_keep, hx, hy));
        } else {
            let tf_empty = make_tf(10.0, 400, StringAlign::CenterCenter);
            canvas.draw_text("No skins found.\nClick '+ Open .ini / .rmskin' to add one.", &tf_empty, insp_rect, TEXT_SEC);
        }

        // Footer bar
        canvas.draw_line(18.0, hf - footer_h, wf - 18.0, hf - footer_h, BORDER, 1.0);
        draw_light_button(canvas, folder_btn, "Skins Folder", TEXT_PRI, contains(folder_btn, hx, hy));
        draw_light_button(canvas, settings_btn, "Edit Settings", TEXT_PRI, contains(settings_btn, hx, hy));
        draw_tinted_button(canvas, exit_btn, "Exit Rustymeter", BTN_BG, DANGER_BG, BORDER, DANGER, contains(exit_btn, hx, hy));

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

fn draw_primary_button(
    canvas: &mut Canvas,
    rect: RectF,
    label: &str,
    bg: ColorF,
    hover_bg: ColorF,
    fg: ColorF,
    hovered: bool,
) {
    canvas.fill_rounded_rect(rect, 6.0, 6.0, if hovered { hover_bg } else { bg });
    let tf = make_tf(9.5, 600, StringAlign::CenterCenter);
    canvas.draw_text(label, &tf, rect, fg);
}

fn draw_light_button(canvas: &mut Canvas, rect: RectF, label: &str, fg: ColorF, hovered: bool) {
    canvas.fill_rounded_rect(rect, 6.0, 6.0, if hovered { BTN_HOVER } else { BTN_BG });
    canvas.draw_rounded_rect(rect, 6.0, 6.0, BORDER, 1.0);
    let tf = make_tf(9.2, 600, StringAlign::CenterCenter);
    canvas.draw_text(label, &tf, rect, fg);
}

fn draw_tinted_button(
    canvas: &mut Canvas,
    rect: RectF,
    label: &str,
    bg: ColorF,
    hover_bg: ColorF,
    border: ColorF,
    fg: ColorF,
    hovered: bool,
) {
    canvas.fill_rounded_rect(rect, 6.0, 6.0, if hovered { hover_bg } else { bg });
    canvas.draw_rounded_rect(rect, 6.0, 6.0, border, 1.0);
    let tf = make_tf(9.2, 600, StringAlign::CenterCenter);
    canvas.draw_text(label, &tf, rect, fg);
}

fn draw_checkbox(canvas: &mut Canvas, rect: RectF, label: &str, checked: bool, hovered: bool) {
    if hovered {
        canvas.fill_rounded_rect(rect, 5.0, 5.0, BG_ROW_HOVER);
    }
    let box_r = RectF::xywh(rect.left + 4.0, rect.top + 5.0, 16.0, 16.0);
    if checked {
        canvas.fill_rounded_rect(box_r, 4.0, 4.0, ACCENT);
        canvas.draw_line(box_r.left + 4.0, box_r.top + 8.5, box_r.left + 7.0, box_r.top + 11.5, TEXT_WHITE, 1.8);
        canvas.draw_line(box_r.left + 7.0, box_r.top + 11.5, box_r.left + 12.5, box_r.top + 5.0, TEXT_WHITE, 1.8);
    } else {
        canvas.fill_rounded_rect(box_r, 4.0, 4.0, BG_PANEL);
        canvas.draw_rounded_rect(box_r, 4.0, 4.0, BORDER, 1.2);
    }
    let tf = make_tf(9.5, 400, StringAlign::LeftCenter);
    canvas.draw_text(
        label,
        &tf,
        RectF::xywh(rect.left + 28.0, rect.top, rect.width() - 32.0, rect.height()),
        TEXT_PRI,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_manage_ui_smoke() {
        let mut ui = ManageUiState::new();
        ui.set_rows(vec![
            ManageSkinRow {
                config: "Mond\\Clock".into(),
                ini_file: "Clock.ini".into(),
                path: PathBuf::from("Mond\\Clock\\Clock.ini"),
                active_idx: 1,
                active: true,
                author: "Connect-R".into(),
                version: "1.0".into(),
                info: String::new(),
                draggable: true,
                click_through: false,
                keep_on_screen: true,
                pos_x: 532,
                pos_y: 288,
            },
            ManageSkinRow {
                config: "Horizon\\Stats".into(),
                ini_file: "Stats.ini".into(),
                path: PathBuf::from("Horizon\\Stats\\Stats.ini"),
                active_idx: 1,
                active: false,
                author: "Rustymeter".into(),
                version: "1.0.0".into(),
                info: String::new(),
                draggable: true,
                click_through: false,
                keep_on_screen: true,
                pos_x: 0,
                pos_y: 0,
            },
        ]);
        let canvas = ui.render(WIN_W, WIN_H).expect("Manage UI should render");
        assert_eq!(canvas.width(), WIN_W);
        let preview = std::env::temp_dir().join("rustymeter_manage_preview.bmp");
        canvas.save_bmp(&preview, (243, 244, 246)).unwrap();
    }
}
