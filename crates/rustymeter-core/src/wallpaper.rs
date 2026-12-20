//! Live YouTube / video desktop wallpaper engine.
//!
//! Embeds a YouTube video (or local video) in a borderless Edge app window pinned into the
//! Windows desktop `WorkerW` behind desktop icons and Rustymeter skins.

use parking_lot::Mutex;
use rustymeter_common::path_util::appdata_settings_dir;
use rustymeter_common::string_parser::to_wide;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, GetWindowThreadProcessId,
    MoveWindow, SendMessageTimeoutW, SetParent, SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, SMTO_NORMAL, SW_SHOW, WS_BORDER, WS_CAPTION, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_THICKFRAME,
};

struct WallpaperProcess {
    child: Option<Child>,
    hwnd: HWND,
}

unsafe impl Send for WallpaperProcess {}

static WALLPAPER: OnceLock<Mutex<WallpaperProcess>> = OnceLock::new();

fn state() -> &'static Mutex<WallpaperProcess> {
    WALLPAPER.get_or_init(|| Mutex::new(WallpaperProcess { child: None, hwnd: HWND::default() }))
}

/// Extracts a 11-character YouTube video ID from any YouTube URL (`watch?v=`, `youtu.be/`, `shorts/`, `embed/`)
/// or returns the input directly if it already looks like an ID.
pub fn extract_youtube_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(idx) = s.find("v=") {
        let rest = &s[idx + 2..];
        let id: String = rest.chars().take_while(|&c| c != '&' && c != '#' && c != '?').collect();
        if id.len() >= 6 {
            return Some(id);
        }
    }
    for marker in ["youtu.be/", "/shorts/", "/embed/", "/live/"] {
        if let Some(idx) = s.find(marker) {
            let rest = &s[idx + marker.len()..];
            let id: String = rest.chars().take_while(|&c| c != '?' && c != '&' && c != '/' && c != '#').collect();
            if id.len() >= 6 {
                return Some(id);
            }
        }
    }
    if s.len() == 11 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Some(s.to_owned());
    }
    None
}

pub fn stop_live_wallpaper() {
    let mut g = state().lock();
    if let Some(mut child) = g.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    g.hwnd = HWND::default();
}

pub fn is_running() -> bool {
    state().lock().child.is_some()
}

/// Launches a YouTube video (or local `.mp4`/`.webm`) as a muted looping desktop wallpaper behind icons.
pub fn start_youtube_wallpaper(url_or_path: &str) -> Result<(), String> {
    stop_live_wallpaper();

    let html_path = appdata_settings_dir().join("live_wallpaper.html");
    let _ = std::fs::create_dir_all(appdata_settings_dir());

    let html = if let Some(vid) = extract_youtube_id(url_or_path) {
        format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><title>RustymeterLiveWallpaper</title>
<style>html,body{{margin:0;padding:0;width:100vw;height:100vh;overflow:hidden;background:#000;}}
iframe{{position:fixed;top:50%;left:50%;width:118vw;height:118vh;transform:translate(-50%,-50%);border:0;pointer-events:none;}}</style></head>
<body><iframe src="https://www.youtube.com/embed/{vid}?autoplay=1&mute=1&loop=1&playlist={vid}&controls=0&showinfo=0&rel=0&modestbranding=1&iv_load_policy=3&playsinline=1" allow="autoplay; encrypted-media"></iframe></body></html>"#
        )
    } else {
        let p = PathBuf::from(url_or_path.trim().trim_matches('"'));
        if !p.exists() {
            return Err("Enter a valid YouTube link (e.g. https://youtu.be/...) or a local .mp4/.webm file.".into());
        }
        let file_url = format!("file:///{}", p.to_string_lossy().replace('\\', "/"));
        format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><title>RustymeterLiveWallpaper</title>
<style>html,body{{margin:0;padding:0;width:100vw;height:100vh;overflow:hidden;background:#000;}}
video{{width:100vw;height:100vh;object-fit:cover;}}</style></head>
<body><video src="{file_url}" autoplay muted loop playsinline></video></body></html>"#
        )
    };
    std::fs::write(&html_path, html).map_err(|e| format!("Failed writing wallpaper HTML: {e}"))?;

    let edge = find_edge_exe().ok_or_else(|| "Microsoft Edge (msedge.exe) was not found.".to_owned())?;
    let profile = appdata_settings_dir().join("WallpaperProfile");
    let _ = std::fs::create_dir_all(&profile);
    let url = format!("file:///{}", html_path.to_string_lossy().replace('\\', "/"));

    let child = Command::new(edge)
        .args([
            &format!("--app={url}"),
            &format!("--user-data-dir={}", profile.to_string_lossy()),
            "--autoplay-policy=no-user-gesture-required",
            "--disable-features=TranslateUI",
            "--no-first-run",
            "--no-default-browser-check",
            "--window-position=0,0",
        ])
        .spawn()
        .map_err(|e| format!("Failed to launch Edge wallpaper host: {e}"))?;

    let pid = child.id();
    state().lock().child = Some(child);

    // Attach Edge app window behind desktop icons on a background thread once it appears
    std::thread::spawn(move || {
        let Some(workerw) = find_desktop_workerw() else { return; };
        let (sw, sh) = rustymeter_common::win_util::primary_screen_size();
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if let Some(hwnd) = find_window_by_pid_or_title(pid, "RustymeterLiveWallpaper") {
                unsafe {
                    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                    let new_style = (style & !((WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0) as isize))
                        | (WS_POPUP.0 as isize);
                    SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);
                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | (WS_EX_TOOLWINDOW.0 as isize));
                    let _ = SetParent(hwnd, workerw);
                    let _ = MoveWindow(hwnd, 0, 0, sw, sh, true);
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                state().lock().hwnd = hwnd;
                break;
            }
        }
    });

    Ok(())
}

fn find_edge_exe() -> Option<PathBuf> {
    let candidates = [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

fn find_desktop_workerw() -> Option<HWND> {
    unsafe {
        let progman = FindWindowW(PCWSTR(to_wide("Progman").as_ptr()), PCWSTR::null()).ok()?;
        let mut _res = 0usize;
        let _ = SendMessageTimeoutW(
            progman,
            0x052C,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            Some(&mut _res),
        );

        let mut workerw = HWND::default();
        unsafe extern "system" fn enum_cb(top: HWND, lparam: LPARAM) -> BOOL {
            let defview = FindWindowExW(
                top,
                HWND::default(),
                PCWSTR(to_wide("SHELLDLL_DefView").as_ptr()),
                PCWSTR::null(),
            );
            if let Ok(dv) = defview {
                if !dv.0.is_null() {
                    if let Ok(ww) = FindWindowExW(
                        HWND::default(),
                        top,
                        PCWSTR(to_wide("WorkerW").as_ptr()),
                        PCWSTR::null(),
                    ) {
                        if !ww.0.is_null() {
                            *(lparam.0 as *mut HWND) = ww;
                            return BOOL(0);
                        }
                    }
                }
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut workerw as *mut _ as isize));
        if workerw.0.is_null() { Some(progman) } else { Some(workerw) }
    }
}

fn find_window_by_pid_or_title(pid: u32, title: &str) -> Option<HWND> {
    struct Search {
        pid: u32,
        found: HWND,
    }
    if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(to_wide(title).as_ptr())) } {
        if !h.0.is_null() {
            return Some(h);
        }
    }
    let mut s = Search { pid, found: HWND::default() };
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let s = &mut *(lparam.0 as *mut Search);
        let mut wpid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut wpid));
        if wpid == s.pid {
            s.found = hwnd;
            return BOOL(0);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut s as *mut _ as isize));
    }
    if s.found.0.is_null() { None } else { Some(s.found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_id_extraction() {
        assert_eq!(extract_youtube_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10s"), Some("dQw4w9WgXcQ".into()));
        assert_eq!(extract_youtube_id("https://youtu.be/jfKfPfyJRdk"), Some("jfKfPfyJRdk".into()));
        assert_eq!(extract_youtube_id("https://www.youtube.com/shorts/abc123XYZ90"), Some("abc123XYZ90".into()));
    }
}
