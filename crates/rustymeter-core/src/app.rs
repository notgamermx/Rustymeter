//! Desktop application controller: single-instance control window, tray icon, context menu,
//! skin windows, update timer loop, and `WM_COPYDATA` bang forwarding.

use crate::command_handler::Bang;
use crate::config_parser::BuiltinVars;
use crate::skin::{Skin, ZPosition};
use crate::skin_registry::SkinRegistry;
use parking_lot::Mutex;
use rustymeter_common::ini::{read_value, write_key_value};
use rustymeter_common::logger::Logger;
use rustymeter_common::path_util::{appdata_settings_dir, exe_dir};
use rustymeter_common::string_parser::to_wide;
use rustymeter_common::win_util::shell_open;
use rustymeter_gfx::Canvas;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, LoadCursorW, LoadIconW,
    MessageBoxW, PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer,
    SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, CREATESTRUCTW, CW_USEDEFAULT,
    GWLP_USERDATA, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION,
    MB_ICONINFORMATION, MB_OK, MF_SEPARATOR, MF_STRING, MSG, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_SHOWNA, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP, WM_CLOSE,
    WM_COPYDATA, WM_CREATE, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

pub const CONTROL_CLASS_NAME: &str = "DummyRainWClass";
pub const CONTROL_WINDOW_NAME: &str = "Rainmeter control window";
pub const SKIN_WINDOW_CLASS: &str = "RustymeterMeterWindow";
const WM_TRAYICON: u32 = WM_APP + 50;
const TIMER_UPDATE_ID: usize = 1;
const IDM_MANAGE: u32 = 1001;
const IDM_REFRESH_ALL: u32 = 1002;
const IDM_EDIT_SETTINGS: u32 = 1003;
const IDM_OPEN_SKINS: u32 = 1004;
const IDM_ABOUT: u32 = 1005;
const IDM_EXIT: u32 = 1006;

static GLOBAL_APP: OnceLock<Mutex<AppState>> = OnceLock::new();

pub struct LiveSkin {
    pub skin: Skin,
    pub canvas: Canvas,
    pub hwnd: HWND,
    pub config: String,
    pub ini_file: String,
}

unsafe impl Send for LiveSkin {}

pub struct AppState {
    pub settings_dir: PathBuf,
    pub skins_dir: PathBuf,
    pub ini_path: PathBuf,
    pub builtins: BuiltinVars,
    pub registry: SkinRegistry,
    pub skins: Vec<LiveSkin>,
    pub control_hwnd: HWND,
}

unsafe impl Send for AppState {}

pub fn find_existing_window() -> Option<HWND> {
    let cls = to_wide(CONTROL_CLASS_NAME);
    let title = to_wide(CONTROL_WINDOW_NAME);
    unsafe {
        let hwnd = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr())).ok()?;
        if hwnd.0.is_null() { None } else { Some(hwnd) }
    }
}

pub fn forward_bang_to_running_instance(command: &str) -> bool {
    let Some(hwnd) = find_existing_window() else {
        return false;
    };
    let wide = to_wide(command);
    let cds = COPYDATASTRUCT {
        dwData: 1,
        cbData: (wide.len() * std::mem::size_of::<u16>()) as u32,
        lpData: wide.as_ptr() as *mut c_void,
    };
    unsafe {
        let _ = SendMessageW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize));
    }
    true
}

pub fn validate_skins_dir(dir: impl AsRef<Path>) -> Result<Vec<(PathBuf, usize, usize, (i32, i32))>, String> {
    let root = dir.as_ref();
    if !root.exists() {
        return Err(format!("Path does not exist: {}", root.display()));
    }
    let reg = SkinRegistry::scan(root);
    let builtins = BuiltinVars {
        skins_path: root.to_path_buf(),
        ..Default::default()
    };
    let mut results = Vec::new();
    let mut canvas = Canvas::new(200, 100)?;
    for entry in &reg.entries {
        for ini in &entry.ini_files {
            let path = entry.folder_path.join(ini);
            let skin = Skin::load_from_file(&path, root, &builtins)
                .map_err(|e| format!("Failed loading {}: {e}", path.display()))?;
            skin.render_to_canvas(&mut canvas)
                .map_err(|e| format!("Failed rendering {}: {e}", path.display()))?;
            results.push((path, skin.measures.len(), skin.meters.len(), skin.bounds()));
        }
    }
    Ok(results)
}

/// Renders one skin headlessly to a BMP (dark backdrop) for previews and debugging.
pub fn render_skin_preview(
    skins_root: impl AsRef<Path>,
    ini: impl AsRef<Path>,
    out: impl AsRef<Path>,
) -> Result<(), String> {
    let root = skins_root.as_ref();
    let builtins = BuiltinVars { skins_path: root.to_path_buf(), ..Default::default() };
    let skin = Skin::load_from_file(ini.as_ref(), root, &builtins).map_err(|e| e.to_string())?;
    let (w, h) = skin.bounds();
    let mut canvas = Canvas::new(w, h)?;
    skin.render_to_canvas(&mut canvas)?;
    canvas.save_bmp(out.as_ref(), (38, 52, 82)).map_err(|e| e.to_string())
}

pub fn run_main() -> i32 {
    let mutex_name = to_wide("Rustymeter_SingleInstance_Mutex");
    let _mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) };

    let settings_dir = appdata_settings_dir();
    let skins_dir = settings_dir.join("Skins");
    let ini_path = settings_dir.join("Rustymeter.ini");
    let _ = std::fs::create_dir_all(&skins_dir);

    // Seed default illustro skins if user skins folder is empty
    bootstrap_default_skins(&skins_dir);

    let builtins = BuiltinVars {
        program_path: exe_dir(),
        settings_path: settings_dir.clone(),
        skins_path: skins_dir.clone(),
        plugins_path: exe_dir().join("Plugins"),
        addons_path: settings_dir.join("Addons"),
        config_editor: read_value(&ini_path, "Rainmeter", "ConfigEditor", "notepad.exe"),
    };
    let registry = SkinRegistry::scan(&skins_dir);

    Logger::global().set_log_file(Some(settings_dir.join("Rustymeter.log")), true);
    Logger::global().notice("Rustymeter", "Starting Rustymeter v0.1.0");

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    register_window_classes(hinstance.into());

    let cls = to_wide(CONTROL_CLASS_NAME);
    let title = to_wide(CONTROL_WINDOW_NAME);
    let control_hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            0,
            0,
            0,
            0,
            HWND::default(),
            None,
            hinstance,
            None,
        )
        .unwrap_or_default()
    };

    let _ = GLOBAL_APP.set(Mutex::new(AppState {
        settings_dir,
        skins_dir,
        ini_path,
        builtins,
        registry,
        skins: Vec::new(),
        control_hwnd,
    }));

    // Add tray icon
    add_tray_icon(control_hwnd);

    // Load default welcome/clock/system skins if present
    load_initial_skins();

    unsafe {
        let _ = SetTimer(control_hwnd, TIMER_UPDATE_ID, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    remove_tray_icon(control_hwnd);
    0
}

fn bootstrap_default_skins(skins_dir: &Path) {
    let candidates = [
        exe_dir().join("Defaults").join("Skins"),
        exe_dir().join("Skins"),
        PathBuf::from("Build\\Skins"),
    ];
    let Some(src) = candidates.iter().find(|p| p.exists()) else { return; };
    // Copy every bundled skin folder the user doesn't have yet (never overwrite).
    let Ok(rd) = std::fs::read_dir(src) else { return; };
    for entry in rd.flatten() {
        let target = skins_dir.join(entry.file_name());
        if entry.path().is_dir() && !target.exists() {
            copy_dir_all(&entry.path(), &target);
        }
    }
}

fn copy_dir_all(src: &Path, dst: &Path) {
    let _ = std::fs::create_dir_all(dst);
    let Ok(rd) = std::fs::read_dir(src) else { return; };
    for entry in rd.flatten() {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_dir_all(&p, &target);
        } else {
            let _ = std::fs::copy(&p, &target);
        }
    }
}

/// Parses a window position: `100`, `24R` (margin from the right/bottom edge) or `50%`.
fn resolve_window_pos(spec: &str, start: i32, len: i32, size: i32) -> i32 {
    let t = spec.trim();
    if let Some(n) = t.strip_suffix(['R', 'r', 'B', 'b']) {
        let m = n.trim().parse::<i32>().unwrap_or(0);
        return start + len - size - m;
    }
    if let Some(n) = t.strip_suffix('%') {
        let pct = n.trim().parse::<f32>().unwrap_or(0.0) / 100.0;
        return start + ((len - size) as f32 * pct) as i32;
    }
    start + t.parse::<i32>().unwrap_or(0)
}

/// Default layout written to `Rustymeter.ini` the first time the app runs.
const DEFAULT_ACTIVE: [(&str, &str, &str); 2] = [
    ("Horizon\\Clock", "50%", "40"),
    ("Horizon\\Stats", "24R", "40"),
];

fn load_initial_skins() {
    let Some(app_mutex) = GLOBAL_APP.get() else { return; };
    let mut app = app_mutex.lock();

    let has_active = app.registry.entries.iter().any(|e| {
        read_value(&app.ini_path, &e.config, "Active", "0") != "0"
    });
    if !has_active {
        for (cfg, x, y) in DEFAULT_ACTIVE {
            if app.registry.entries.iter().any(|e| e.config == cfg) {
                let _ = write_key_value(&app.ini_path, cfg, "Active", "1");
                let _ = write_key_value(&app.ini_path, cfg, "WindowX", x);
                let _ = write_key_value(&app.ini_path, cfg, "WindowY", y);
            }
        }
    }

    let work = rustymeter_common::win_util::enumerate_monitors()
        .into_iter()
        .find(|m| m.is_primary)
        .map(|m| m.work)
        .unwrap_or_default();

    let entries = app.registry.entries.clone();
    for e in entries {
        let active: usize = read_value(&app.ini_path, &e.config, "Active", "0")
            .trim()
            .parse()
            .unwrap_or(0);
        if active == 0 || active > e.ini_files.len() {
            continue;
        }
        let file = e.ini_files[active - 1].clone();
        let ini_path = e.folder_path.join(&file);
        let Ok(mut skin) = Skin::load_from_file(&ini_path, &app.skins_dir, &app.builtins) else {
            Logger::global().error("Rustymeter", format!("Failed to load {}", ini_path.display()));
            continue;
        };
        let (w, h) = skin.bounds();
        let sx = read_value(&app.ini_path, &e.config, "WindowX", "0");
        let sy = read_value(&app.ini_path, &e.config, "WindowY", "0");
        skin.window_x = resolve_window_pos(&sx, work.left, work.width(), w);
        skin.window_y = resolve_window_pos(&sy, work.top, work.height(), h);
        if let Ok(canvas) = Canvas::new(w, h) {
            let hwnd = create_skin_window(&skin);
            app.skins.push(LiveSkin {
                skin,
                canvas,
                hwnd,
                config: e.config.clone(),
                ini_file: file,
            });
        }
    }
    for ls in &mut app.skins {
        let _ = ls.skin.render_to_canvas(&mut ls.canvas);
        ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
        unsafe {
            let _ = ShowWindow(ls.hwnd, SW_SHOWNA);
            let _ = UpdateWindow(ls.hwnd);
        }
        apply_zpos(ls.hwnd, ls.skin.z_pos);
    }
}

fn create_skin_window(skin: &Skin) -> HWND {
    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = to_wide(SKIN_WINDOW_CLASS);
    let title = to_wide(&skin.parser.config_name);
    let (w, h) = skin.bounds();
    let ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
    unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP,
            skin.window_x,
            skin.window_y,
            w,
            h,
            HWND::default(),
            None,
            hinstance,
            None,
        )
        .unwrap_or_default()
    }
}

fn apply_zpos(hwnd: HWND, z: ZPosition) {
    let insert_after = match z {
        ZPosition::OnDesktop | ZPosition::OnBottom => HWND_BOTTOM,
        ZPosition::OnTop | ZPosition::StayTopmost => HWND_TOPMOST,
        ZPosition::Normal => HWND_NOTOPMOST,
    };
    unsafe {
        let _ = SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

fn register_window_classes(hinstance: windows::Win32::Foundation::HINSTANCE) {
    let ctrl_cls = to_wide(CONTROL_CLASS_NAME);
    let skin_cls = to_wide(SKIN_WINDOW_CLASS);
    unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc_ctrl = WNDCLASSW {
            lpfnWndProc: Some(control_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            lpszClassName: PCWSTR(ctrl_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_ctrl);

        let wc_skin = WNDCLASSW {
            lpfnWndProc: Some(skin_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            lpszClassName: PCWSTR(skin_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_skin);
    }
}

fn add_tray_icon(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
        ..Default::default()
    };
    let tip = "Rustymeter";
    for (i, u) in tip.encode_utf16().enumerate().take(nid.szTip.len() - 1) {
        nid.szTip[i] = u;
    }
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return; };
        let _ = AppendMenuW(menu, MF_STRING, IDM_MANAGE as usize, PCWSTR(to_wide("Manage").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, IDM_REFRESH_ALL as usize, PCWSTR(to_wide("Refresh all").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, IDM_EDIT_SETTINGS as usize, PCWSTR(to_wide("Edit settings").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN_SKINS as usize, PCWSTR(to_wide("Skins folder").as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, IDM_ABOUT as usize, PCWSTR(to_wide("About Rustymeter").as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT as usize, PCWSTR(to_wide("Exit").as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
        let _ = DestroyMenu(menu);

        match cmd.0 as u32 {
            IDM_REFRESH_ALL => {
                if let Some(app_m) = GLOBAL_APP.get() {
                    let mut app = app_m.lock();
                    for ls in &mut app.skins {
                        ls.skin.execute_bang(Bang::Refresh, &[]);
                        let _ = ls.skin.render_to_canvas(&mut ls.canvas);
                        ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
                    }
                }
            }
            IDM_EDIT_SETTINGS => {
                if let Some(app_m) = GLOBAL_APP.get() {
                    let app = app_m.lock();
                    let _ = write_key_value(&app.ini_path, "Rainmeter", "ConfigEditor", &app.builtins.config_editor);
                    shell_open(&app.builtins.config_editor, &app.ini_path.to_string_lossy(), None);
                }
            }
            IDM_OPEN_SKINS => {
                if let Some(app_m) = GLOBAL_APP.get() {
                    let app = app_m.lock();
                    shell_open(&app.skins_dir.to_string_lossy(), "", None);
                }
            }
            IDM_ABOUT | IDM_MANAGE => {
                let text = to_wide("Rustymeter v0.1.0\nPure-Rust desktop customization engine.\nhttps://github.com/notgamermx/Rustymeter");
                let cap = to_wide("Rustymeter");
                let _ = MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONINFORMATION);
            }
            IDM_EXIT => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

unsafe extern "system" fn control_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_UPDATE_ID => {
            if let Some(app_m) = GLOBAL_APP.get() {
                let mut app = app_m.lock();
                for ls in &mut app.skins {
                    ls.skin.update();
                    let _ = ls.skin.render_to_canvas(&mut ls.canvas);
                    ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
                }
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                show_tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COPYDATA => {
            let cds = &*(lparam.0 as *const COPYDATASTRUCT);
            if !cds.lpData.is_null() && cds.cbData > 0 {
                let cmd = rustymeter_common::string_parser::from_wide_ptr(cds.lpData as *const u16);
                if let Some(app_m) = GLOBAL_APP.get() {
                    let mut app = app_m.lock();
                    for ls in &mut app.skins {
                        ls.skin.execute_command(&cmd);
                    }
                }
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn skin_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let _ = CW_USEDEFAULT;
            let _ = GWLP_USERDATA;
            let _ = CREATESTRUCTW::default();
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
