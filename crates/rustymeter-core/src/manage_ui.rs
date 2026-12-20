//! Modern Direct2D/DirectWrite dark-mode "Rustymeter — Manage Skins" window.

use rustymeter_common::ini::read_value;
use rustymeter_gfx::{Canvas, ColorF, RectF, StringAlign, TextFormat};
use std::path::PathBuf;

pub const WIN_W: i32 = 780;
pub const WIN_H: i32 = 540;

const BG_MAIN: ColorF = ColorF::new(0.094, 0.102, 0.125, 1.0);      // #181A20
const BG_PANEL: ColorF = ColorF::new(0.129, 0.145, 0.184, 1.0);     // #21252F
const BG_ROW_HOVER: ColorF = ColorF::new(0.173, 0.196, 0.251, 1.0); // #2C3240
const BG_ROW_SEL: ColorF = ColorF::new(0.184, 0.247, 0.369, 1.0);   // #2F3F5E
const BORDER: ColorF = ColorF::new(0.220, 0.251, 0.318, 1.0);       // #384051
const ACCENT: ColorF = ColorF::new(0.231, 0.510, 0.965, 1.0);       // #3B82F6
const ACCENT_HOVER: ColorF = ColorF::new(0.329, 0.588, 0.988, 1.0); // #5496FC
const GREEN: ColorF = ColorF::new(0.133, 0.773, 0.369, 1.0);        // #22C55E
const GREEN_BG: ColorF = ColorF::new(0.133, 0.773, 0.369, 0.18);
const DANGER: ColorF = ColorF::new(0.863, 0.251, 0.275, 1.0);       // #DC4046
const DANGER_HOVER: ColorF = ColorF::new(0.937, 0.333, 0.357, 1.0);
const BTN_BG: ColorF = ColorF::new(0.169, 0.192, 0.243, 1.0);       // #2B313E
const BTN_HOVER: ColorF = ColorF::new(0.224, 0.255, 0.322, 1.0);
const TEXT_PRI: ColorF = ColorF::new(0.953, 0.961, 0.976, 1.0);     // #F3F5F9
const TEXT_SEC: ColorF = ColorF::new(0.612, 0.651, 0.722, 1.0);     // #9CA6B8
const TEXT_DIM: ColorF = ColorF::new(0.435, 0.475, 0.549, 1.0);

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
            list_rect: RectF::xywh(20.0, 74.0, 405.0, 400.0),
            row_h: 46.0,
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
        let w = width.max(400);
        let h = height.max(320);
        if self.canvas.is_none() {
            self.canvas = Some(Canvas::new(w, h)?);
        }
        let wf = w as f32;
        let hf = h as f32;

        let list_w = (wf * 0.52).clamp(260.0, 430.0);
        let list_top = 74.0;
        let footer_h = 52.0;
        let list_h = (hf - list_top - footer_h - 14.0).max(120.0);
        self.list_rect = RectF::xywh(20.0, list_top, list_w, list_h);
        self.clamp_scroll();

        let insp_x = 20.0 + list_w + 16.0;
        let insp_w = (wf - insp_x - 20.0).max(200.0);
        let insp_rect = RectF::xywh(insp_x, list_top, insp_w, list_h);

        self.buttons.clear();
        let (hx, hy) = self.hover_pt;

        let open_btn = RectF::xywh(wf - 292.0, 18.0, 164.0, 36.0);
        let ref_all_btn = RectF::xywh(wf - 118.0, 18.0, 98.0, 36.0);
        self.buttons.push(ButtonHit { rect: open_btn, action: ManageAction::OpenFile });
        self.buttons.push(ButtonHit { rect: ref_all_btn, action: ManageAction::RefreshAll });

        let footer_y = hf - footer_h + 10.0;
        let folder_btn = RectF::xywh(20.0, footer_y, 114.0, 32.0);
        let settings_btn = RectF::xywh(144.0, footer_y, 112.0, 32.0);
        let exit_btn = RectF::xywh(wf - 148.0, footer_y, 128.0, 32.0);
        self.buttons.push(ButtonHit { rect: folder_btn, action: ManageAction::OpenSkinsFolder });
        self.buttons.push(ButtonHit { rect: settings_btn, action: ManageAction::EditSettings });
        self.buttons.push(ButtonHit { rect: exit_btn, action: ManageAction::ExitApp });

        let selected_row = self.rows.get(self.selected).cloned();
        let active_count = self.rows.iter().filter(|r| r.active).count();

        let toggle_btn = RectF::xywh(insp_x + 18.0, list_top + 154.0, insp_w - 36.0, 38.0);
        let half_w = (insp_w - 44.0) / 2.0;
        let ref_sel_btn = RectF::xywh(insp_x + 18.0, list_top + 202.0, half_w, 32.0);
        let edit_sel_btn = RectF::xywh(insp_x + 26.0 + half_w, list_top + 202.0, half_w, 32.0);
        let open_sel_dir_btn = RectF::xywh(insp_x + 18.0, list_top + 242.0, insp_w - 36.0, 30.0);

        let chk_drag = RectF::xywh(insp_x + 18.0, list_top + 292.0, insp_w - 36.0, 26.0);
        let chk_click = RectF::xywh(insp_x + 18.0, list_top + 322.0, insp_w - 36.0, 26.0);
        let chk_keep = RectF::xywh(insp_x + 18.0, list_top + 352.0, insp_w - 36.0, 26.0);

        if selected_row.is_some() {
            self.buttons.push(ButtonHit { rect: toggle_btn, action: ManageAction::ToggleSelected });
            self.buttons.push(ButtonHit { rect: ref_sel_btn, action: ManageAction::RefreshSelected });
            self.buttons.push(ButtonHit { rect: edit_sel_btn, action: ManageAction::EditSelected });
            self.buttons.push(ButtonHit { rect: open_sel_dir_btn, action: ManageAction::OpenSelectedFolder });
            self.buttons.push(ButtonHit { rect: chk_drag, action: ManageAction::ToggleDraggable });
            self.buttons.push(ButtonHit { rect: chk_click, action: ManageAction::ToggleClickThrough });
            self.buttons.push(ButtonHit { rect: chk_keep, action: ManageAction::ToggleKeepOnScreen });
        }

        let canvas = self.canvas.as_mut().unwrap();
        canvas.resize(w, h)?;
        canvas.begin_draw();
        canvas.clear(BG_MAIN);

        // Header
        let tf_title = make_tf(15.0, 600, StringAlign::LeftTop);
        let tf_sub = make_tf(9.0, 400, StringAlign::LeftTop);
        canvas.draw_text("Rustymeter", &tf_title, RectF::xywh(22.0, 14.0, 220.0, 26.0), TEXT_PRI);
        let sub = format!("{} skins installed  •  {} active", self.rows.len(), active_count);
        canvas.draw_text(&sub, &tf_sub, RectF::xywh(22.0, 41.0, 340.0, 18.0), TEXT_SEC);

        draw_button(canvas, open_btn, "+ Open .ini / .rmskin", ACCENT, ACCENT_HOVER, TEXT_PRI, contains(open_btn, hx, hy));
        draw_button(canvas, ref_all_btn, "Refresh All", BTN_BG, BTN_HOVER, TEXT_PRI, contains(ref_all_btn, hx, hy));

        // Left list panel
        canvas.fill_rounded_rect(self.list_rect, 10.0, 10.0, BG_PANEL);
        canvas.draw_rounded_rect(self.list_rect, 10.0, 10.0, BORDER, 1.0);

        canvas.push_clip(RectF::new(
            self.list_rect.left + 2.0,
            self.list_rect.top + 4.0,
            self.list_rect.right - 2.0,
            self.list_rect.bottom - 4.0,
        ));

        let tf_row_title = make_tf(10.0, 600, StringAlign::LeftTop);
        let tf_row_sub = make_tf(8.5, 400, StringAlign::LeftTop);
        let tf_badge = make_tf(8.0, 600, StringAlign::CenterCenter);

        for (i, row) in self.rows.iter().enumerate() {
            let ry = self.list_rect.top + 6.0 + i as f32 * self.row_h - self.scroll as f32;
            if ry + self.row_h < self.list_rect.top || ry > self.list_rect.bottom {
                continue;
            }
            let rrect = RectF::xywh(self.list_rect.left + 6.0, ry, self.list_rect.width() - 12.0, self.row_h - 4.0);
            let is_sel = i == self.selected;
            let is_hov = contains(rrect, hx, hy);
            if is_sel {
                canvas.fill_rounded_rect(rrect, 7.0, 7.0, BG_ROW_SEL);
                canvas.draw_rounded_rect(rrect, 7.0, 7.0, ACCENT, 1.0);
            } else if is_hov {
                canvas.fill_rounded_rect(rrect, 7.0, 7.0, BG_ROW_HOVER);
            }

            // Status dot
            let dot_color = if row.active { GREEN } else { TEXT_DIM };
            canvas.fill_ellipse(rrect.left + 16.0, rrect.top + rrect.height() / 2.0, 4.0, 4.0, dot_color);

            // Skin name + folder
            let title = row.ini_file.trim_end_matches(".ini").trim_end_matches(".INI");
            canvas.draw_text(
                title,
                &tf_row_title,
                RectF::xywh(rrect.left + 30.0, rrect.top + 5.0, rrect.width() - 108.0, 18.0),
                TEXT_PRI,
            );
            canvas.draw_text(
                &row.config,
                &tf_row_sub,
                RectF::xywh(rrect.left + 30.0, rrect.top + 23.0, rrect.width() - 108.0, 16.0),
                TEXT_SEC,
            );

            if row.active {
                let pill = RectF::xywh(rrect.right - 66.0, rrect.top + 11.0, 56.0, 20.0);
                canvas.fill_rounded_rect(pill, 10.0, 10.0, GREEN_BG);
                canvas.draw_text("ACTIVE", &tf_badge, pill, GREEN);
            }
        }
        canvas.pop_clip();

        // Right inspector panel
        canvas.fill_rounded_rect(insp_rect, 10.0, 10.0, BG_PANEL);
        canvas.draw_rounded_rect(insp_rect, 10.0, 10.0, BORDER, 1.0);

        if let Some(row) = &selected_row {
            let tf_h2 = make_tf(13.0, 600, StringAlign::LeftTop);
            let title = row.ini_file.trim_end_matches(".ini").trim_end_matches(".INI");
            canvas.draw_text(title, &tf_h2, RectF::xywh(insp_x + 18.0, list_top + 16.0, insp_w - 36.0, 24.0), TEXT_PRI);
            canvas.draw_text(&row.config, &tf_sub, RectF::xywh(insp_x + 18.0, list_top + 42.0, insp_w - 36.0, 18.0), TEXT_SEC);

            // Status pill
            let status_pill = RectF::xywh(insp_x + 18.0, list_top + 68.0, 74.0, 22.0);
            if row.active {
                canvas.fill_rounded_rect(status_pill, 11.0, 11.0, GREEN_BG);
                canvas.draw_text("ACTIVE", &tf_badge, status_pill, GREEN);
            } else {
                canvas.fill_rounded_rect(status_pill, 11.0, 11.0, BTN_BG);
                canvas.draw_text("UNLOADED", &tf_badge, status_pill, TEXT_SEC);
            }

            // Metadata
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
                "Double-click any skin to load or unload.".into()
            } else {
                meta_lines.join("\n")
            };
            let mut tf_meta = make_tf(8.5, 400, StringAlign::LeftTop);
            tf_meta.word_wrap = true;
            canvas.draw_text(
                &meta_text,
                &tf_meta,
                RectF::xywh(insp_x + 18.0, list_top + 96.0, insp_w - 36.0, 52.0),
                TEXT_SEC,
            );

            // Load / Unload primary button
            if row.active {
                draw_button(canvas, toggle_btn, "Unload Skin", DANGER, DANGER_HOVER, TEXT_PRI, contains(toggle_btn, hx, hy));
            } else {
                draw_button(canvas, toggle_btn, "Load Skin", ACCENT, ACCENT_HOVER, TEXT_PRI, contains(toggle_btn, hx, hy));
            }

            draw_button(canvas, ref_sel_btn, "Refresh", BTN_BG, BTN_HOVER, TEXT_PRI, contains(ref_sel_btn, hx, hy));
            draw_button(canvas, edit_sel_btn, "Edit .ini", BTN_BG, BTN_HOVER, TEXT_PRI, contains(edit_sel_btn, hx, hy));
            draw_button(canvas, open_sel_dir_btn, "Open Skin Folder", BTN_BG, BTN_HOVER, TEXT_SEC, contains(open_sel_dir_btn, hx, hy));

            // Toggles
            draw_checkbox(canvas, chk_drag, "Draggable", row.draggable, contains(chk_drag, hx, hy));
            draw_checkbox(canvas, chk_click, "Click-through", row.click_through, contains(chk_click, hx, hy));
            draw_checkbox(canvas, chk_keep, "Keep on screen", row.keep_on_screen, contains(chk_keep, hx, hy));
        } else {
            let tf_empty = make_tf(10.0, 400, StringAlign::CenterCenter);
            canvas.draw_text("No skins found.\nClick '+ Open .ini / .rmskin' to add one.", &tf_empty, insp_rect, TEXT_SEC);
        }

        // Footer bar
        canvas.draw_line(20.0, hf - footer_h, wf - 20.0, hf - footer_h, BORDER, 1.0);
        draw_button(canvas, folder_btn, "Skins Folder", BTN_BG, BTN_HOVER, TEXT_PRI, contains(folder_btn, hx, hy));
        draw_button(canvas, settings_btn, "Edit Settings", BTN_BG, BTN_HOVER, TEXT_PRI, contains(settings_btn, hx, hy));
        draw_button(canvas, exit_btn, "Exit Rustymeter", BTN_BG, DANGER, TEXT_PRI, contains(exit_btn, hx, hy));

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

fn draw_button(
    canvas: &mut Canvas,
    rect: RectF,
    label: &str,
    bg: ColorF,
    hover_bg: ColorF,
    fg: ColorF,
    hovered: bool,
) {
    canvas.fill_rounded_rect(rect, 7.0, 7.0, if hovered { hover_bg } else { bg });
    let tf = make_tf(9.5, 600, StringAlign::CenterCenter);
    canvas.draw_text(label, &tf, rect, fg);
}

fn draw_checkbox(canvas: &mut Canvas, rect: RectF, label: &str, checked: bool, hovered: bool) {
    if hovered {
        canvas.fill_rounded_rect(rect, 5.0, 5.0, BG_ROW_HOVER);
    }
    let box_r = RectF::xywh(rect.left + 4.0, rect.top + 5.0, 16.0, 16.0);
    if checked {
        canvas.fill_rounded_rect(box_r, 4.0, 4.0, ACCENT);
        canvas.draw_line(box_r.left + 4.0, box_r.top + 8.5, box_r.left + 7.0, box_r.top + 11.5, TEXT_PRI, 1.8);
        canvas.draw_line(box_r.left + 7.0, box_r.top + 11.5, box_r.left + 12.5, box_r.top + 5.0, TEXT_PRI, 1.8);
    } else {
        canvas.draw_rounded_rect(box_r, 4.0, 4.0, TEXT_DIM, 1.2);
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
        canvas.save_bmp(&preview, (24, 26, 32)).unwrap();
    }
}
