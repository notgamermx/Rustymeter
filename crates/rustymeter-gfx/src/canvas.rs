//! Direct2D / DirectWrite / GDI DIB-section software & layered-window Canvas.

use crate::bitmap::Bitmap;
use crate::color::{ColorF, Matrix3x2, RectF};
use crate::shape::{ShapeDef, ShapeFill, ShapeKind};
use crate::text_format::{StringEffect, TextFormat};
use rustymeter_common::string_parser::{to_wide, RectI};
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_ITALIC, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_FAR,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
    HDC, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub struct Canvas {
    d2d_factory: ID2D1Factory,
    dwrite_factory: IDWriteFactory,
    rt: ID2D1DCRenderTarget,
    custom_fonts: Option<windows::Win32::Graphics::DirectWrite::IDWriteFontCollection>,
    loaded_font_dir: Option<std::path::PathBuf>,
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
    dpi_scale: f32,
    drawing: bool,
}

unsafe impl Send for Canvas {}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;
            let dwrite_factory: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                    .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = d2d_factory
                .CreateDCRenderTarget(&props)
                .map_err(|e| format!("CreateDCRenderTarget failed: {e}"))?;

            let mem_dc = CreateCompatibleDC(HDC::default());
            let (dib, old_obj, bits) = create_dib(mem_dc, w, h)?;

            let mut canvas = Self {
                d2d_factory,
                dwrite_factory,
                rt,
                custom_fonts: None,
                loaded_font_dir: None,
                mem_dc,
                dib,
                old_obj,
                bits,
                width: w,
                height: h,
                dpi_scale: 1.0,
                drawing: false,
            };
            canvas.bind_dc()?;
            Ok(canvas)
        }
    }

    pub fn width(&self) -> i32 { self.width }
    pub fn height(&self) -> i32 { self.height }
    pub fn hdc(&self) -> HDC { self.mem_dc }
    pub fn set_dpi_scale(&mut self, scale: f32) {
        self.dpi_scale = scale.max(0.25);
        let dpi = 96.0 * self.dpi_scale;
        unsafe { self.rt.SetDpi(dpi, dpi); }
    }

    pub fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return Ok(());
        }
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            let _ = DeleteObject(self.dib);
            let (dib, old_obj, bits) = create_dib(self.mem_dc, w, h)?;
            self.dib = dib;
            self.old_obj = old_obj;
            self.bits = bits;
            self.width = w;
            self.height = h;
            self.bind_dc()
        }
    }

    fn bind_dc(&mut self) -> Result<(), String> {
        let rect = RECT { left: 0, top: 0, right: self.width, bottom: self.height };
        unsafe {
            self.rt
                .BindDC(self.mem_dc, &rect)
                .map_err(|e| format!("BindDC failed: {e}"))
        }
    }

    pub fn begin_draw(&mut self) {
        if !self.drawing {
            unsafe {
                self.rt.BeginDraw();
            }
            self.drawing = true;
        }
    }

    pub fn end_draw(&mut self) -> Result<(), String> {
        if self.drawing {
            self.drawing = false;
            unsafe {
                self.rt
                    .EndDraw(None, None)
                    .map_err(|e| format!("EndDraw failed: {e}"))?;
            }
        }
        Ok(())
    }

    pub fn clear(&mut self, color: ColorF) {
        unsafe {
            self.rt.Clear(Some(&color.to_d2d()));
        }
    }

    pub fn set_antialiasing(&mut self, enabled: bool) {
        unsafe {
            self.rt.SetAntialiasMode(if enabled {
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE
            } else {
                D2D1_ANTIALIAS_MODE_ALIASED
            });
        }
    }

    pub fn set_transform(&mut self, matrix: Matrix3x2) {
        unsafe { self.rt.SetTransform(&matrix.to_d2d()); }
    }

    pub fn reset_transform(&mut self) {
        self.set_transform(Matrix3x2::IDENTITY);
    }

    pub fn push_clip(&mut self, rect: RectF) {
        unsafe {
            self.rt.PushAxisAlignedClip(&rect.to_d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&mut self) {
        unsafe { self.rt.PopAxisAlignedClip(); }
    }

    pub fn fill_rect(&mut self, rect: RectF, color: ColorF) {
        if color.a <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.FillRectangle(&rect.to_d2d(), &brush);
            }
        }
    }

    pub fn draw_rect(&mut self, rect: RectF, color: ColorF, stroke_width: f32) {
        if color.a <= 0.0 || stroke_width <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.DrawRectangle(&rect.to_d2d(), &brush, stroke_width, None);
            }
        }
    }

    pub fn fill_rounded_rect(&mut self, rect: RectF, rx: f32, ry: f32, color: ColorF) {
        if color.a <= 0.0 {
            return;
        }
        let r = D2D1_ROUNDED_RECT { rect: rect.to_d2d(), radiusX: rx, radiusY: ry };
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.FillRoundedRectangle(&r, &brush);
            }
        }
    }

    pub fn draw_rounded_rect(&mut self, rect: RectF, rx: f32, ry: f32, color: ColorF, stroke_width: f32) {
        if color.a <= 0.0 || stroke_width <= 0.0 {
            return;
        }
        let r = D2D1_ROUNDED_RECT { rect: rect.to_d2d(), radiusX: rx, radiusY: ry };
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.DrawRoundedRectangle(&r, &brush, stroke_width, None);
            }
        }
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: ColorF, width: f32) {
        if color.a <= 0.0 || width <= 0.0 {
            return;
        }
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &brush,
                    width,
                    None,
                );
            }
        }
    }

    pub fn fill_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: ColorF) {
        if color.a <= 0.0 { return; }
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                let e = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rx,
                    radiusY: ry,
                };
                self.rt.FillEllipse(&e, &brush);
            }
        }
    }

    pub fn draw_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: ColorF, width: f32) {
        if color.a <= 0.0 || width <= 0.0 { return; }
        unsafe {
            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                let e = D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: rx,
                    radiusY: ry,
                };
                self.rt.DrawEllipse(&e, &brush, width, None);
            }
        }
    }

    pub fn draw_bitmap(&mut self, bmp: &Bitmap, dst: RectF, src: Option<RectF>, opacity: f32) {
        if opacity <= 0.0 || bmp.width == 0 || bmp.height == 0 {
            return;
        }
        unsafe {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let rt_base: ID2D1RenderTarget = match windows::core::Interface::cast(&self.rt) {
                Ok(b) => b,
                Err(_) => return,
            };
            let d2d_bmp: ID2D1Bitmap = match rt_base.CreateBitmap(
                D2D_SIZE_U { width: bmp.width, height: bmp.height },
                Some(bmp.pixels.as_ptr() as *const c_void),
                bmp.width * 4,
                &props,
            ) {
                Ok(b) => b,
                Err(_) => return,
            };
            let src_d2d: Option<D2D_RECT_F> = src.map(|r| r.to_d2d());
            self.rt.DrawBitmap(
                &d2d_bmp,
                Some(&dst.to_d2d()),
                opacity.clamp(0.0, 1.0),
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                src_d2d.as_ref().map(|r| r as *const _),
            );
        }
    }

    /// Draws a bitmap using Rainmeter 9-slice `BackgroundMargins` (`L,T,R,B`).
    pub fn draw_bitmap_9slice(&mut self, bmp: &Bitmap, dst: RectF, margins: RectI, opacity: f32) {
        let bw = bmp.width as f32;
        let bh = bmp.height as f32;
        let l = (margins.left.max(0) as f32).min(bw / 2.0);
        let t = (margins.top.max(0) as f32).min(bh / 2.0);
        let r = (margins.right.max(0) as f32).min(bw / 2.0);
        let b = (margins.bottom.max(0) as f32).min(bh / 2.0);

        let sx = [0.0, l, bw - r, bw];
        let sy = [0.0, t, bh - b, bh];
        let dx = [dst.left, (dst.left + l).min(dst.right), (dst.right - r).max(dst.left), dst.right];
        let dy = [dst.top, (dst.top + t).min(dst.bottom), (dst.bottom - b).max(dst.top), dst.bottom];

        for row in 0..3 {
            for col in 0..3 {
                let s_rect = RectF::new(sx[col], sy[row], sx[col + 1], sy[row + 1]);
                let d_rect = RectF::new(dx[col], dy[row], dx[col + 1], dy[row + 1]);
                if s_rect.width() > 0.0 && s_rect.height() > 0.0 && d_rect.width() > 0.0 && d_rect.height() > 0.0 {
                    self.draw_bitmap(bmp, d_rect, Some(s_rect), opacity);
                }
            }
        }
    }

    pub fn draw_shape(&mut self, def: &ShapeDef, ox: f32, oy: f32) {
        let fill_color = match &def.fill {
            ShapeFill::Color(c) => Some(*c),
            ShapeFill::LinearGradient { stops, .. } | ShapeFill::RadialGradient { stops, .. } => {
                stops.first().map(|(_, c)| *c)
            }
            ShapeFill::None => None,
        };
        let dx = ox + def.offset.x;
        let dy = oy + def.offset.y;

        match &def.kind {
            ShapeKind::Rectangle { x, y, w, h, rx, ry } => {
                let r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: dx + *x,
                        top: dy + *y,
                        right: dx + *x + *w,
                        bottom: dy + *y + *h,
                    },
                    radiusX: *rx,
                    radiusY: *ry,
                };
                unsafe {
                    if let Some(fc) = fill_color {
                        if let Ok(b) = self.rt.CreateSolidColorBrush(&fc.to_d2d(), None) {
                            self.rt.FillRoundedRectangle(&r, &b);
                        }
                    }
                    if let Some(st) = &def.stroke {
                        if let Ok(b) = self.rt.CreateSolidColorBrush(&st.color.to_d2d(), None) {
                            self.rt.DrawRoundedRectangle(&r, &b, st.width, None);
                        }
                    }
                }
            }
            ShapeKind::Ellipse { x, y, rx, ry } => {
                if let Some(fc) = fill_color {
                    self.fill_ellipse(dx + *x, dy + *y, *rx, *ry, fc);
                }
                if let Some(st) = &def.stroke {
                    self.draw_ellipse(dx + *x, dy + *y, *rx, *ry, st.color, st.width);
                }
            }
            ShapeKind::Line { x1, y1, x2, y2 } => {
                if let Some(st) = &def.stroke {
                    self.draw_line(dx + *x1, dy + *y1, dx + *x2, dy + *y2, st.color, st.width);
                }
            }
            _ => {}
        }
    }

    /// Writes the surface composited over `bg` as a 24-bit BMP (for headless previews).
    pub fn save_bmp(&self, path: &std::path::Path, bg: (u8, u8, u8)) -> std::io::Result<()> {
        let (w, h) = (self.width as usize, self.height as usize);
        let row = (w * 3 + 3) & !3;
        let mut out = Vec::with_capacity(54 + row * h);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&((54 + row * h) as u32).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(w as i32).to_le_bytes());
        out.extend_from_slice(&(h as i32).to_le_bytes()); // bottom-up
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&[0; 24]);
        for y in (0..h).rev() {
            let mut n = 0;
            for x in 0..w {
                let p = unsafe { std::slice::from_raw_parts(self.bits.add((y * w + x) * 4), 4) };
                let inv = 255 - p[3] as u32;
                let c = |s: u8, b: u8| (s as u32 + b as u32 * inv / 255).min(255) as u8;
                out.extend_from_slice(&[c(p[0], bg.2), c(p[1], bg.1), c(p[2], bg.0)]);
                n += 3;
            }
            out.resize(out.len() + (row - n), 0);
        }
        std::fs::write(path, out)
    }

    fn draw_text_spaced(&mut self, text: &str, format: &TextFormat, rect: RectF, color: ColorF) {
        use windows::core::Interface;
        use windows::Win32::Graphics::DirectWrite::{IDWriteTextLayout1, DWRITE_TEXT_RANGE};
        unsafe {
            let Ok(tf) = self.create_dwrite_format(format) else { return; };
            let wide: Vec<u16> = text.encode_utf16().collect();
            let Ok(layout) = self.dwrite_factory.CreateTextLayout(
                &wide, &tf, rect.width().max(1.0), rect.height().max(1.0),
            ) else { return; };
            if let Ok(l1) = layout.cast::<IDWriteTextLayout1>() {
                let half = format.letter_spacing / 2.0;
                let _ = l1.SetCharacterSpacing(
                    half,
                    half,
                    0.0,
                    DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 },
                );
            }
            let options = if format.clip_string > 0 {
                D2D1_DRAW_TEXT_OPTIONS_CLIP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_NONE
            };
            let mut passes: Vec<(f32, f32, ColorF)> = Vec::new();
            match format.effect {
                StringEffect::Shadow => passes.push((1.0, 1.0, format.effect_color)),
                StringEffect::Border => {
                    for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                        passes.push((ox, oy, format.effect_color));
                    }
                }
                StringEffect::None => {}
            }
            passes.push((0.0, 0.0, color));
            for (ox, oy, c) in passes {
                if let Ok(brush) = self.rt.CreateSolidColorBrush(&c.to_d2d(), None) {
                    self.rt.DrawTextLayout(
                        D2D_POINT_2F { x: rect.left + ox, y: rect.top + oy },
                        &layout,
                        &brush,
                        options,
                    );
                }
            }
        }
    }

    pub fn draw_text(&mut self, text: &str, format: &TextFormat, rect: RectF, color: ColorF) {
        if text.is_empty() || color.a <= 0.0 {
            return;
        }
        if format.letter_spacing.abs() > f32::EPSILON {
            self.draw_text_spaced(text, format, rect, color);
            return;
        }
        unsafe {
            let Ok(tf) = self.create_dwrite_format(format) else { return; };
            let wide: Vec<u16> = text.encode_utf16().collect();
            let options = if format.clip_string > 0 {
                D2D1_DRAW_TEXT_OPTIONS_CLIP
            } else {
                D2D1_DRAW_TEXT_OPTIONS_NONE
            };

            match format.effect {
                StringEffect::Shadow => {
                    if let Ok(sb) = self.rt.CreateSolidColorBrush(&format.effect_color.to_d2d(), None) {
                        let sr = RectF::new(rect.left + 1.0, rect.top + 1.0, rect.right + 1.0, rect.bottom + 1.0);
                        self.rt.DrawText(&wide, &tf, &sr.to_d2d(), &sb, options, Default::default());
                    }
                }
                StringEffect::Border => {
                    if let Ok(sb) = self.rt.CreateSolidColorBrush(&format.effect_color.to_d2d(), None) {
                        for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                            let sr = RectF::new(rect.left + ox, rect.top + oy, rect.right + ox, rect.bottom + oy);
                            self.rt.DrawText(&wide, &tf, &sr.to_d2d(), &sb, options, Default::default());
                        }
                    }
                }
                StringEffect::None => {}
            }

            if let Ok(brush) = self.rt.CreateSolidColorBrush(&color.to_d2d(), None) {
                self.rt.DrawText(&wide, &tf, &rect.to_d2d(), &brush, options, Default::default());
            }
        }
    }

    pub fn measure_text(&self, text: &str, format: &TextFormat, max_w: f32, max_h: f32) -> (f32, f32) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        unsafe {
            let Ok(tf) = self.create_dwrite_format(format) else {
                return (text.len() as f32 * format.font_size * 0.6, format.font_size_dips());
            };
            let wide: Vec<u16> = text.encode_utf16().collect();
            let layout = match self.dwrite_factory.CreateTextLayout(
                &wide,
                &tf,
                max_w.max(1.0),
                max_h.max(1.0),
            ) {
                Ok(l) => l,
                Err(_) => return (0.0, 0.0),
            };
            let mut metrics = Default::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                (metrics.widthIncludingTrailingWhitespace, metrics.height)
            } else {
                (0.0, 0.0)
            }
        }
    }

    /// Loads all `.ttf` / `.otf` fonts from a skin's `@Resources\Fonts` folder into DirectWrite.
    pub fn load_fonts_from_dir(&mut self, dir: &std::path::Path) {
        if self.loaded_font_dir.as_deref() == Some(dir) {
            return;
        }
        self.loaded_font_dir = Some(dir.to_path_buf());
        self.custom_fonts = None;
        if !dir.is_dir() {
            return;
        }
        use windows::core::Interface;
        use windows::Win32::Graphics::DirectWrite::{IDWriteFactory5, IDWriteFontCollection};
        unsafe {
            let Ok(f5) = self.dwrite_factory.cast::<IDWriteFactory5>() else { return; };
            let Ok(builder) = f5.CreateFontSetBuilder() else { return; };
            let mut added = 0usize;
            if let Ok(rd) = std::fs::read_dir(dir) {
                for entry in rd.flatten() {
                    let p = entry.path();
                    let is_font = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf") || e.eq_ignore_ascii_case("ttc"))
                        .unwrap_or(false);
                    if !is_font {
                        continue;
                    }
                    let wide = to_wide(&p.to_string_lossy());
                    if let Ok(file) = f5.CreateFontFileReference(PCWSTR(wide.as_ptr()), None) {
                        if builder.AddFontFile(&file).is_ok() {
                            added += 1;
                        }
                    }
                }
            }
            if added > 0 {
                if let Ok(font_set) = builder.CreateFontSet() {
                    if let Ok(col1) = f5.CreateFontCollectionFromFontSet(&font_set) {
                        if let Ok(col) = col1.cast::<IDWriteFontCollection>() {
                            self.custom_fonts = Some(col);
                        }
                    }
                }
            }
        }
    }

    unsafe fn create_dwrite_format(
        &self,
        format: &TextFormat,
    ) -> windows::core::Result<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
        let family = to_wide(&format.font_face);
        let locale = to_wide("en-us");
        let style = if format.italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        let custom_col = self.custom_fonts.as_ref().filter(|col| {
            let mut idx = 0u32;
            let mut exists = windows::Win32::Foundation::BOOL(0);
            col.FindFamilyName(PCWSTR(family.as_ptr()), &mut idx, &mut exists).is_ok()
                && exists.as_bool()
        });
        let tf = self.dwrite_factory.CreateTextFormat(
            PCWSTR(family.as_ptr()),
            custom_col,
            DWRITE_FONT_WEIGHT(format.font_weight as i32),
            style,
            DWRITE_FONT_STRETCH_NORMAL,
            format.font_size_dips(),
            PCWSTR(locale.as_ptr()),
        )?;
        let halign = if format.align.is_center_x() {
            DWRITE_TEXT_ALIGNMENT_CENTER
        } else if format.align.is_right_x() {
            DWRITE_TEXT_ALIGNMENT_TRAILING
        } else {
            DWRITE_TEXT_ALIGNMENT_LEADING
        };
        let valign = if format.align.is_center_y() {
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER
        } else if format.align.is_bottom_y() {
            DWRITE_PARAGRAPH_ALIGNMENT_FAR
        } else {
            DWRITE_PARAGRAPH_ALIGNMENT_NEAR
        };
        let _ = tf.SetTextAlignment(halign);
        let _ = tf.SetParagraphAlignment(valign);
        let _ = tf.SetWordWrapping(if format.word_wrap || format.clip_string == 2 {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        });
        Ok(tf)
    }

    pub fn is_transparent_pixel(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || self.bits.is_null() {
            return true;
        }
        let offset = ((y * self.width + x) * 4 + 3) as usize;
        unsafe { *self.bits.add(offset) == 0 }
    }

    /// Presents the premultiplied DIB surface to a layered Win32 window via `UpdateLayeredWindow`.
    pub fn present_layered(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        x: i32,
        y: i32,
        alpha: u8,
    ) -> bool {
        let dst_pt = POINT { x, y };
        let src_pt = POINT { x: 0, y: 0 };
        let size = SIZE { cx: self.width, cy: self.height };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                HDC::default(),
                Some(&dst_pt),
                Some(&size),
                self.mem_dc,
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok()
        }
    }

    pub fn d2d_factory(&self) -> &ID2D1Factory {
        &self.d2d_factory
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_dc.is_invalid() {
                SelectObject(self.mem_dc, self.old_obj);
                let _ = DeleteObject(self.dib);
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

unsafe fn create_dib(mem_dc: HDC, w: i32, h: i32) -> Result<(HBITMAP, HGDIOBJ, *mut u8), String> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        .map_err(|e| format!("CreateDIBSection failed: {e}"))?;
    let old_obj = SelectObject(mem_dc, dib);
    Ok((dib, old_obj, bits as *mut u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_canvas_draw_and_hit_test() {
        let mut canvas = Canvas::new(100, 50).expect("Canvas should initialize on Windows");
        canvas.begin_draw();
        canvas.clear(ColorF::TRANSPARENT);
        canvas.fill_rect(RectF::xywh(10.0, 10.0, 20.0, 20.0), ColorF::new(1.0, 0.0, 0.0, 1.0));
        let tf = TextFormat::default();
        let (tw, th) = canvas.measure_text("Rustymeter", &tf, 200.0, 50.0);
        canvas.draw_text("Rustymeter", &tf, RectF::xywh(0.0, 0.0, 100.0, 50.0), ColorF::WHITE);
        canvas.end_draw().expect("end_draw should succeed");

        assert!(tw > 10.0 && th > 5.0);
        assert!(canvas.is_transparent_pixel(0, 0));
        assert!(!canvas.is_transparent_pixel(15, 15));
    }
}
