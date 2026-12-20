//! WIC-backed bitmap loader & image cache for Rainmeter meters and skin backgrounds.

use parking_lot::Mutex;
use rustymeter_common::string_parser::{to_wide, RectI};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::IMAGE_BITMAP;

#[derive(Debug, Clone, Default)]
pub struct ImageOptions {
    pub crop: Option<RectI>,
    pub greyscale: bool,
    pub tint: Option<[f32; 4]>,
    pub alpha: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    pub rotate_deg: f32,
    pub preserve_aspect_ratio: u32,
    pub tile: bool,
    pub scale_margins: RectI,
}

#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA pixels (`width * height * 4` bytes).
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub fn from_file(path: &Path) -> Option<Arc<Bitmap>> {
        let _ = IMAGE_BITMAP;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let wide = to_wide(&path.to_string_lossy());
            let decoder = factory
                .CreateDecoderFromFilename(
                    PCWSTR(wide.as_ptr()),
                    None,
                    windows::Win32::Foundation::GENERIC_READ,
                    WICDecodeMetadataCacheOnLoad,
                )
                .ok()?;
            let frame = decoder.GetFrame(0).ok()?;
            let converter = factory.CreateFormatConverter().ok()?;
            converter
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat32bppPBGRA,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .ok()?;
            let mut w = 0u32;
            let mut h = 0u32;
            converter.GetSize(&mut w, &mut h).ok()?;
            let stride = w.checked_mul(4)?;
            let buf_len = stride.checked_mul(h)? as usize;
            let mut pixels = vec![0u8; buf_len];
            converter.CopyPixels(std::ptr::null(), stride, &mut pixels).ok()?;
            Some(Arc::new(Bitmap { width: w, height: h, pixels }))
        }
    }
}

#[derive(Default)]
pub struct ImageCache {
    entries: Mutex<HashMap<PathBuf, Arc<Bitmap>>>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(&self, path: impl AsRef<Path>) -> Option<Arc<Bitmap>> {
        let key = path.as_ref().to_path_buf();
        if let Some(bmp) = self.entries.lock().get(&key).cloned() {
            return Some(bmp);
        }
        let bmp = Bitmap::from_file(&key)?;
        self.entries.lock().insert(key, bmp.clone());
        Some(bmp)
    }

    pub fn clear(&self) {
        self.entries.lock().clear();
    }
}
