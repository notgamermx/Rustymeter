//! Live YouTube / video desktop wallpaper engine.
//!
//! Embeds a YouTube video (or local video) in a borderless Edge app window pinned into the
//! Windows desktop `WorkerW` behind desktop icons and Rustymeter skins.

use parking_lot::Mutex;
use rustymeter_common::path_util::appdata_settings_dir;
use rustymeter_common::string_parser::to_wide;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, SendMessageTimeoutW, SetParent, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWL_EXSTYLE, GWL_STYLE, SMTO_NORMAL, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_THICKFRAME,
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

fn is_valid_youtube_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Extracts an 11-character YouTube video ID from any YouTube URL (`watch?v=`, `youtu.be/`, `shorts/`, `embed/`, `live/`)
/// or returns the input directly if it is a valid 11-character ID.
pub fn extract_youtube_id(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(idx) = s.find("v=") {
        let rest = &s[idx + 2..];
        let id: String = rest.chars().take_while(|&c| c != '&' && c != '#' && c != '?').collect();
        if is_valid_youtube_id(&id) {
            return Some(id);
        }
        return None;
    }
    for marker in ["youtu.be/", "/shorts/", "/embed/", "/live/"] {
        if let Some(idx) = s.find(marker) {
            let rest = &s[idx + marker.len()..];
            let id: String = rest.chars().take_while(|&c| c != '?' && c != '&' && c != '/' && c != '#').collect();
            if is_valid_youtube_id(&id) {
                return Some(id);
            }
            return None;
        }
    }
    if is_valid_youtube_id(s) {
        return Some(s.to_owned());
    }
    None
}

fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let mut encoded = String::with_capacity(trimmed.len() + 16);
    for (idx, b) in trimmed.bytes().enumerate() {
        let keep_colon = b == b':' && idx == 1 && trimmed.as_bytes().first().is_some_and(|c| c.is_ascii_alphabetic());
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') || keep_colon {
            encoded.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{b:02X}");
        }
    }
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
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
        let canon = std::fs::canonicalize(&p).unwrap_or(p);
        let file_url = path_to_file_url(&canon);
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
    let url = path_to_file_url(&html_path);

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
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(150));
            if let Some(hwnd) = find_window_by_pid_or_title(pid, "RustymeterLiveWallpaper") {
                unsafe {
                    let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
                    let new_style = (style
                        & !((WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0 | WS_POPUP.0) as isize))
                        | (WS_CHILD.0 as isize);
                    SetWindowLongPtrW(hwnd, GWL_STYLE, new_style);

                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    let new_ex = (ex & !(WS_EX_APPWINDOW.0 as isize))
                        | (WS_EX_TOOLWINDOW.0 as isize)
                        | (WS_EX_NOACTIVATE.0 as isize);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

                    let _ = SetParent(hwnd, workerw);
                    let _ = SetWindowPos(
                        hwnd,
                        HWND::default(),
                        0,
                        0,
                        sw,
                        sh,
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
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
        if workerw.0.is_null() {
            // Windows 11 24H2+ spawns WorkerW as a child of Progman rather than a top-level sibling.
            if let Ok(child_ww) = FindWindowExW(
                progman,
                HWND::default(),
                PCWSTR(to_wide("WorkerW").as_ptr()),
                PCWSTR::null(),
            ) {
                if !child_ww.0.is_null() {
                    workerw = child_ww;
                }
            }
        }
        if workerw.0.is_null() { Some(progman) } else { Some(workerw) }
    }
}

fn find_window_by_pid_or_title(pid: u32, title: &str) -> Option<HWND> {
    struct Search<'a> {
        pid: u32,
        title: &'a str,
        found: HWND,
    }
    if let Ok(h) = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(to_wide(title).as_ptr())) } {
        if !h.0.is_null() && unsafe { IsWindowVisible(h).as_bool() } {
            return Some(h);
        }
    }
    let mut s = Search { pid, title, found: HWND::default() };
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let s = &mut *(lparam.0 as *mut Search<'_>);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf) as usize;
        if len > 0 {
            let win_title = String::from_utf16_lossy(&buf[..len]);
            if win_title.contains(s.title) {
                s.found = hwnd;
                return BOOL(0);
            }
        }
        let mut wpid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut wpid));
        if wpid == s.pid && len > 0 {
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
        assert_eq!(extract_youtube_id("https://www.youtube.com/watch?v=short6"), None);
        assert_eq!(extract_youtube_id("https://www.youtube.com/watch?v=toolong12345"), None);
        assert_eq!(extract_youtube_id("https://www.youtube.com/watch?v=bad\"char<12"), None);
    }

    #[test]
    fn file_url_percent_encoding() {
        let p = PathBuf::from(r"C:\Users\Test User\my #video?.mp4");
        assert_eq!(
            path_to_file_url(&p),
            "file:///C:/Users/Test%20User/my%20%23video%3F.mp4"
        );
    }
}
