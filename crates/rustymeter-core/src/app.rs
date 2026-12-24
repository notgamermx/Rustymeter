//! Desktop application controller: single-instance control window, tray icon, context menu,
//! skin windows, update timer loop, and `WM_COPYDATA` bang forwarding.

use crate::command_handler::Bang;
use crate::config_parser::BuiltinVars;
use crate::manage_ui::{read_skin_metadata, ManageAction, ManageSkinRow, ManageUiState, WIN_H, WIN_W};
use crate::skin::{Skin, ZPosition};
use crate::skin_registry::SkinRegistry;
use parking_lot::Mutex;
use rustymeter_common::ini::{delete_section, read_value, write_key_value};
use rustymeter_common::logger::Logger;
use rustymeter_common::path_util::{appdata_settings_dir, exe_dir};
use rustymeter_common::string_parser::to_wide;
use rustymeter_common::win_util::shell_open;
use rustymeter_gfx::Canvas;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, GetStockObject, InvalidateRect, UpdateWindow, COLOR_WINDOW,
    DEFAULT_GUI_FONT, HBRUSH, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowW, GetClientRect, GetCursorPos, GetDlgItem, GetMessageW,
    GetWindowRect, GetWindowTextW, LoadCursorW, LoadIconW, MessageBoxW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
    ShowWindow, TrackPopupMenu, TranslateMessage, CREATESTRUCTW, CS_DBLCLKS, CW_USEDEFAULT,
    GWLP_USERDATA, HMENU, HTCAPTION, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW,
    IDI_APPLICATION, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO,
    MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_HIDE, SW_SHOW, SW_SHOWNA, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WINDOW_STYLE,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_COPYDATA, WM_CREATE, WM_DESTROY, WM_ERASEBKGND,
    WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCLBUTTONDOWN, WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSW, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

pub const CONTROL_CLASS_NAME: &str = "DummyRainWClass";
pub const CONTROL_WINDOW_NAME: &str = "Rainmeter control window";
pub const RUSTYMETER_INSTANCE_CLASS: &str = "RustymeterInstanceWClass";
pub const RUSTYMETER_INSTANCE_TITLE: &str = "Rustymeter instance window";
pub const SKIN_WINDOW_CLASS: &str = "RustymeterMeterWindow";
pub const MANAGE_WINDOW_CLASS: &str = "RustymeterManageWindow";
pub const WALLPAPER_DIALOG_CLASS: &str = "RustymeterWallpaperDialog";
const IDC_WP_EDIT: isize = 4001;
const IDC_WP_BROWSE: isize = 4002;
const IDC_WP_SET: isize = 4003;
const IDC_WP_STOP: isize = 4004;
const IDC_WP_CANCEL: isize = 4005;
const WM_TRAYICON: u32 = WM_APP + 50;
const TIMER_UPDATE_ID: usize = 1;
const IDM_OPEN_FILE: u32 = 1000;
const IDM_MANAGE: u32 = 1001;
const IDM_REFRESH_ALL: u32 = 1002;
const IDM_EDIT_SETTINGS: u32 = 1003;
const IDM_OPEN_SKINS: u32 = 1004;
const IDM_ABOUT: u32 = 1005;
const IDM_EXIT: u32 = 1006;
const IDM_SKIN_BASE: u32 = 2000;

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
    pub manage_hwnd: HWND,
    pub manage_ui: ManageUiState,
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

pub fn find_existing_rustymeter_window() -> Option<HWND> {
    let cls = to_wide(RUSTYMETER_INSTANCE_CLASS);
    let title = to_wide(RUSTYMETER_INSTANCE_TITLE);
    unsafe {
        let hwnd = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr())).ok()?;
        if hwnd.0.is_null() { None } else { Some(hwnd) }
    }
}

pub fn forward_bang_to_running_instance(command: &str) -> bool {
    let Some(hwnd) = find_existing_rustymeter_window().or_else(find_existing_window) else {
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

pub fn forward_file_to_running_instance(path: &Path) -> bool {
    let Some(hwnd) = find_existing_rustymeter_window() else {
        return false;
    };
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let wide = to_wide(&abs.to_string_lossy());
    let cds = COPYDATASTRUCT {
        dwData: 2,
        cbData: (wide.len() * std::mem::size_of::<u16>()) as u32,
        lpData: wide.as_ptr() as *mut c_void,
    };
    unsafe {
        let _ = SendMessageW(hwnd, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize));
    }
    true
}

pub fn focus_running_instance() -> bool {
    let Some(hwnd) = find_existing_rustymeter_window() else {
        return false;
    };
    let wide = to_wide("manage");
    let cds = COPYDATASTRUCT {
        dwData: 3,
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
    run_main_with_file(None)
}

pub fn run_main_with_file(initial_file: Option<PathBuf>) -> i32 {
    let mutex_name = to_wide("Rustymeter_SingleInstance_Mutex");
    let _mutex = unsafe { CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) };

    let settings_dir = appdata_settings_dir();
    let skins_dir = settings_dir.join("Skins");
    let ini_path = settings_dir.join("Rustymeter.ini");
    let _ = std::fs::create_dir_all(&skins_dir);

    // Seed default skins if missing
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
    Logger::global().notice("Rustymeter", format!("Starting Rustymeter v{}", env!("CARGO_PKG_VERSION")));

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    register_window_classes(hinstance.into());

    let inst_cls = to_wide(RUSTYMETER_INSTANCE_CLASS);
    let inst_title = to_wide(RUSTYMETER_INSTANCE_TITLE);
    let control_hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(inst_cls.as_ptr()),
            PCWSTR(inst_title.as_ptr()),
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

    // Also create a Rainmeter-compatible DummyRainWClass window for external !Bang forwarding
    let cls = to_wide(CONTROL_CLASS_NAME);
    let title = to_wide(CONTROL_WINDOW_NAME);
    let compat_hwnd = unsafe {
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
    let _ = compat_hwnd;

    let _ = GLOBAL_APP.set(Mutex::new(AppState {
        settings_dir,
        skins_dir,
        ini_path,
        builtins,
        registry,
        skins: Vec::new(),
        control_hwnd,
        manage_hwnd: HWND::default(),
        manage_ui: ManageUiState::new(),
    }));

    // Add tray icon
    add_tray_icon(control_hwnd);

    // Load saved/default skins
    load_initial_skins();

    // If launched with a .ini or .rmskin path, open it immediately; otherwise open Manager window
    if let Some(path) = initial_file {
        if let Some(app_m) = GLOBAL_APP.get() {
            let mut app = app_m.lock();
            if let Err(e) = open_skin_file(&mut app, &path) {
                let text = to_wide(&format!("Could not open {}:\n{e}", path.display()));
                let cap = to_wide("Rustymeter");
                unsafe {
                    let _ = MessageBoxW(control_hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
                }
            }
        }
    } else {
        show_manage_window();
    }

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

/// Clamps a skin's top-left corner into the virtual desktop so it never loads invisibly off-screen.
fn clamp_to_virtual_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let vs = rustymeter_common::win_util::virtual_screen_rect();
    if vs.width() <= 0 || vs.height() <= 0 {
        return (x, y);
    }
    let max_x = (vs.right - w.min(vs.width())).max(vs.left);
    let max_y = (vs.bottom - h.min(vs.height())).max(vs.top);
    (x.clamp(vs.left, max_x), y.clamp(vs.top, max_y))
}

fn load_initial_skins() {
    let Some(app_mutex) = GLOBAL_APP.get() else { return; };
    let mut app = app_mutex.lock();

    // Only seed default active skins on first run (when Rustymeter.ini has no sections yet).
    // If the user explicitly turned all skins OFF, respect that on subsequent launches.
    let is_first_run = !app.ini_path.exists()
        || rustymeter_common::ini::read_section_names(&app.ini_path).is_empty();
    if is_first_run {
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
        let raw_x = resolve_window_pos(&sx, work.left, work.width(), w);
        let raw_y = resolve_window_pos(&sy, work.top, work.height(), h);
        let (cx, cy) = if skin.keep_on_screen {
            clamp_to_virtual_screen(raw_x, raw_y, w, h)
        } else {
            (raw_x, raw_y)
        };
        skin.window_x = cx;
        skin.window_y = cy;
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

fn load_app_icon() -> windows::Win32::UI::WindowsAndMessaging::HICON {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        LoadIconW(hinst, PCWSTR(1 as *const u16))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

fn register_window_classes(hinstance: windows::Win32::Foundation::HINSTANCE) {
    let ctrl_cls = to_wide(CONTROL_CLASS_NAME);
    let inst_cls = to_wide(RUSTYMETER_INSTANCE_CLASS);
    let skin_cls = to_wide(SKIN_WINDOW_CLASS);
    let manage_cls = to_wide(MANAGE_WINDOW_CLASS);
    let icon = load_app_icon();
    unsafe {
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        let wc_ctrl = WNDCLASSW {
            lpfnWndProc: Some(control_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hIcon: icon,
            lpszClassName: PCWSTR(ctrl_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_ctrl);

        let wc_inst = WNDCLASSW {
            lpfnWndProc: Some(control_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hIcon: icon,
            lpszClassName: PCWSTR(inst_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_inst);

        let wc_skin = WNDCLASSW {
            lpfnWndProc: Some(skin_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            lpszClassName: PCWSTR(skin_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_skin);

        let wc_manage = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(manage_wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hIcon: icon,
            lpszClassName: PCWSTR(manage_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_manage);

        let wp_cls = to_wide(WALLPAPER_DIALOG_CLASS);
        let wc_wp = WNDCLASSW {
            lpfnWndProc: Some(wallpaper_dlg_proc),
            hInstance: hinstance,
            hCursor: cursor,
            hIcon: icon,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut c_void),
            lpszClassName: PCWSTR(wp_cls.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc_wp);
    }
}

fn add_tray_icon(hwnd: HWND) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAYICON,
        hIcon: load_app_icon(),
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

fn activate_skin_ini(app: &mut AppState, ini_path: &Path, config: &str, file: &str) -> Result<(), String> {
    // Unload any existing skin for the same config first
    if let Some(pos) = app
        .skins
        .iter()
        .position(|s| s.config.eq_ignore_ascii_case(config))
    {
        let old = app.skins.remove(pos);
        unsafe {
            let _ = ShowWindow(old.hwnd, SW_HIDE);
            let _ = DestroyWindow(old.hwnd);
        }
    }

    let skins_root = if ini_path.starts_with(&app.skins_dir) {
        app.skins_dir.clone()
    } else {
        ini_path
            .parent()
            .and_then(|p| p.parent())
            .unwrap_or_else(|| ini_path.parent().unwrap_or(Path::new(".")))
            .to_path_buf()
    };

    let mut skin = Skin::load_from_file(ini_path, &skins_root, &app.builtins)
        .map_err(|e| format!("Failed to load skin: {e}"))?;
    let (w, h) = skin.bounds();

    let work = rustymeter_common::win_util::enumerate_monitors()
        .into_iter()
        .find(|m| m.is_primary)
        .map(|m| m.work)
        .unwrap_or_default();
    let sx = read_value(&app.ini_path, config, "WindowX", "100");
    let sy = read_value(&app.ini_path, config, "WindowY", "100");
    let raw_x = resolve_window_pos(&sx, work.left, work.width(), w);
    let raw_y = resolve_window_pos(&sy, work.top, work.height(), h);
    let (cx, cy) = if skin.keep_on_screen {
        clamp_to_virtual_screen(raw_x, raw_y, w, h)
    } else {
        (raw_x, raw_y)
    };
    skin.window_x = cx;
    skin.window_y = cy;

    let mut canvas = Canvas::new(w, h)?;
    let hwnd = create_skin_window(&skin);
    skin.render_to_canvas(&mut canvas)?;
    canvas.present_layered(hwnd, skin.window_x, skin.window_y, skin.alpha);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        let _ = UpdateWindow(hwnd);
    }
    apply_zpos(hwnd, skin.z_pos);

    app.skins.push(LiveSkin {
        skin,
        canvas,
        hwnd,
        config: config.to_owned(),
        ini_file: file.to_owned(),
    });
    Ok(())
}

fn open_skin_file(app: &mut AppState, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "rmskin" {
        let before: std::collections::HashSet<String> = app
            .registry
            .entries
            .iter()
            .map(|e| e.config.to_ascii_lowercase())
            .collect();
        let info = crate::skin_installer::install_rmskin(path, &app.skins_dir, &app.settings_dir)?;
        app.registry = SkinRegistry::scan(&app.skins_dir);

        // Handle LoadType=Layout (e.g. Layouts\Mond\Rainmeter.ini) or LoadType=Skin
        let mut loaded = false;
        if info.load_type.eq_ignore_ascii_case("Layout") && !info.load.is_empty() {
            let layout_ini = app.settings_dir.join("Layouts").join(&info.load).join("Rainmeter.ini");
            if layout_ini.exists() {
                let sections = rustymeter_common::ini::read_section_names(&layout_ini);
                let entries = app.registry.entries.clone();
                for sec in sections {
                    if sec.eq_ignore_ascii_case("Rainmeter") {
                        continue;
                    }
                    let active: usize = read_value(&layout_ini, &sec, "Active", "0")
                        .trim()
                        .parse()
                        .unwrap_or(0);
                    if active == 0 {
                        continue;
                    }
                    if let Some(entry) = entries.iter().find(|e| e.config.eq_ignore_ascii_case(&sec)) {
                        if let Some(file) = entry.ini_files.get(active - 1).or_else(|| entry.ini_files.first()) {
                            let wx = read_value(&layout_ini, &sec, "WindowX", "100");
                            let wy = read_value(&layout_ini, &sec, "WindowY", "100");
                            let _ = write_key_value(&app.ini_path, &entry.config, "Active", &active.to_string());
                            let _ = write_key_value(&app.ini_path, &entry.config, "WindowX", &wx);
                            let _ = write_key_value(&app.ini_path, &entry.config, "WindowY", &wy);
                            let ini = entry.folder_path.join(file);
                            if activate_skin_ini(app, &ini, &entry.config, file).is_ok() {
                                loaded = true;
                            }
                        }
                    }
                }
            }
        } else if !info.load.is_empty() {
            let load_norm = info.load.replace('/', "\\");
            let trimmed_load = load_norm
                .trim_start_matches('\\')
                .strip_prefix("Skins\\")
                .or_else(|| load_norm.trim_start_matches('\\').strip_prefix("skins\\"))
                .unwrap_or(load_norm.trim_start_matches('\\'));
            let mut candidate = app.skins_dir.join(trimmed_load);
            if candidate.is_dir() {
                let cand_str = candidate.to_string_lossy();
                if let Some(entry) = app
                    .registry
                    .entries
                    .iter()
                    .find(|e| e.folder_path.to_string_lossy().eq_ignore_ascii_case(&cand_str))
                {
                    if let Some(first_ini) = entry.ini_files.first() {
                        candidate = entry.folder_path.join(first_ini);
                    }
                }
            }
            if candidate.exists() && candidate.is_file() {
                let rel_cfg = candidate
                    .strip_prefix(&app.skins_dir)
                    .ok()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_string_lossy().replace('/', "\\"))
                    .unwrap_or_else(|| info.name.clone());
                let file = candidate
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Skin.ini".into());
                let active_idx = app
                    .registry
                    .entries
                    .iter()
                    .find(|e| e.config.eq_ignore_ascii_case(&rel_cfg))
                    .and_then(|e| e.ini_files.iter().position(|f| f.eq_ignore_ascii_case(&file)))
                    .map(|i| i + 1)
                    .unwrap_or(1);
                activate_skin_ini(app, &candidate, &rel_cfg, &file)?;
                let _ = write_key_value(&app.ini_path, &rel_cfg, "Active", &active_idx.to_string());
                loaded = true;
            }
        }
        if !loaded {
            let entries = app.registry.entries.clone();
            let fallback = entries
                .iter()
                .find(|e| !before.contains(&e.config.to_ascii_lowercase()))
                .or_else(|| {
                    let pkg = info.name.trim().to_ascii_lowercase();
                    if pkg.is_empty() {
                        None
                    } else {
                        entries.iter().find(|e| {
                            let cfg = e.config.to_ascii_lowercase();
                            cfg == pkg || cfg.starts_with(&format!("{pkg}\\"))
                        })
                    }
                });
            if let Some(entry) = fallback {
                if let Some(file) = entry.ini_files.first() {
                    let ini = entry.folder_path.join(file);
                    activate_skin_ini(app, &ini, &entry.config, file)?;
                    let _ = write_key_value(&app.ini_path, &entry.config, "Active", "1");
                }
            }
        }
        return Ok(());
    }

    if ext == "ini" {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Skin.ini".into());
        let config = path
            .strip_prefix(&app.skins_dir)
            .ok()
            .and_then(|p| p.parent())
            .map(|p| p.to_string_lossy().replace('/', "\\"))
            .unwrap_or_else(|| {
                path.parent()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "External".into())
            });
        activate_skin_ini(app, path, &config, &file)?;
        if path.starts_with(&app.skins_dir) {
            app.registry = SkinRegistry::scan(&app.skins_dir);
            if let Some(entry) = app
                .registry
                .entries
                .iter()
                .find(|e| e.config.eq_ignore_ascii_case(&config))
            {
                if let Some(idx) = entry
                    .ini_files
                    .iter()
                    .position(|f| f.eq_ignore_ascii_case(&file))
                {
                    let _ = write_key_value(&app.ini_path, &entry.config, "Active", &(idx + 1).to_string());
                }
            }
        }
        return Ok(());
    }

    Err(format!("Unsupported file type '.{ext}'. Select a .ini or .rmskin file."))
}

fn pick_skin_file_dialog(owner: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let filter: Vec<u16> = "Rainmeter Skins (*.ini;*.rmskin)\0*.ini;*.rmskin\0Skin INI (*.ini)\0*.ini\0Skin Package (*.rmskin)\0*.rmskin\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide("Open Skin (.ini or .rmskin)");
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let s = String::from_utf16_lossy(&file_buf[..len]);
    if s.is_empty() { None } else { Some(PathBuf::from(s)) }
}

fn show_tray_menu(hwnd: HWND) {
    // Rescan skins and build a flat list of (config, file, active) for the Skins submenu
    let mut skin_items: Vec<(String, String, PathBuf, usize, bool)> = Vec::new();
    if let Some(app_m) = GLOBAL_APP.get() {
        let mut app = app_m.lock();
        app.registry = SkinRegistry::scan(&app.skins_dir);
        for entry in &app.registry.entries {
            for (idx, file) in entry.ini_files.iter().enumerate() {
                let is_active = app.skins.iter().any(|s| {
                    s.config.eq_ignore_ascii_case(&entry.config)
                        && s.ini_file.eq_ignore_ascii_case(file)
                });
                skin_items.push((
                    entry.config.clone(),
                    file.clone(),
                    entry.folder_path.join(file),
                    idx + 1,
                    is_active,
                ));
            }
        }
    }

    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return; };
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_MANAGE as usize,
            PCWSTR(to_wide("Manage Rustymeter...").as_ptr()),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_OPEN_FILE as usize,
            PCWSTR(to_wide("Open skin (.ini / .rmskin)...").as_ptr()),
        );

        if let Ok(skins_menu) = CreatePopupMenu() {
            for (i, (cfg, file, _, _, active)) in skin_items.iter().enumerate() {
                let label = format!("{cfg}\\{file}");
                let flags = if *active { MF_STRING | MF_CHECKED } else { MF_STRING };
                let _ = AppendMenuW(
                    skins_menu,
                    flags,
                    (IDM_SKIN_BASE + i as u32) as usize,
                    PCWSTR(to_wide(&label).as_ptr()),
                );
            }
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                skins_menu.0 as usize,
                PCWSTR(to_wide("Skins").as_ptr()),
            );
        }

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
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

        let id = cmd.0 as u32;
        if id >= IDM_SKIN_BASE && ((id - IDM_SKIN_BASE) as usize) < skin_items.len() {
            let (cfg, file, path, active_idx, was_active) = &skin_items[(id - IDM_SKIN_BASE) as usize];
            if let Some(app_m) = GLOBAL_APP.get() {
                let mut app = app_m.lock();
                if *was_active {
                    if let Some(pos) = app
                        .skins
                        .iter()
                        .position(|s| s.config.eq_ignore_ascii_case(cfg) && s.ini_file.eq_ignore_ascii_case(file))
                    {
                        let old = app.skins.remove(pos);
                        let _ = ShowWindow(old.hwnd, SW_HIDE);
                        let _ = DestroyWindow(old.hwnd);
                        let _ = write_key_value(&app.ini_path, cfg, "Active", "0");
                    }
                } else {
                    if let Err(e) = activate_skin_ini(&mut app, path, cfg, file) {
                        let text = to_wide(&format!("Could not load {cfg}\\{file}:\n{e}"));
                        let cap = to_wide("Rustymeter");
                        let _ = MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
                    } else {
                        let _ = write_key_value(&app.ini_path, cfg, "Active", &active_idx.to_string());
                    }
                }
            }
            return;
        }

        match id {
            IDM_OPEN_FILE => {
                if let Some(picked) = pick_skin_file_dialog(hwnd) {
                    if let Some(app_m) = GLOBAL_APP.get() {
                        let mut app = app_m.lock();
                        if let Err(e) = open_skin_file(&mut app, &picked) {
                            let text = to_wide(&format!("Could not open {}:\n{e}", picked.display()));
                            let cap = to_wide("Rustymeter");
                            let _ = MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
                        }
                    }
                }
            }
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
            IDM_MANAGE => {
                show_manage_window();
            }
            IDM_ABOUT => {
                let text = to_wide(&format!(
                    "Rustymeter v{}\nPure-Rust desktop customization engine.\nhttps://github.com/notgamermx/Rustymeter",
                    env!("CARGO_PKG_VERSION")
                ));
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
                let text = rustymeter_common::string_parser::from_wide_ptr(cds.lpData as *const u16);
                if cds.dwData == 3 {
                    show_manage_window();
                } else if let Some(app_m) = GLOBAL_APP.get() {
                    let mut app = app_m.lock();
                    if cds.dwData == 2 {
                        let _ = open_skin_file(&mut app, Path::new(&text));
                        drop(app);
                        refresh_manage_list();
                    } else {
                        for ls in &mut app.skins {
                            ls.skin.execute_command(&text);
                        }
                    }
                }
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            crate::wallpaper::stop_live_wallpaper();
            if let Some(app_m) = GLOBAL_APP.get() {
                let mut app = app_m.lock();
                for ls in app.skins.drain(..) {
                    let _ = ShowWindow(ls.hwnd, SW_HIDE);
                    let _ = DestroyWindow(ls.hwnd);
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

type PickAction = fn(&crate::meters::MouseActions) -> &str;

fn mouse_point(lparam: LPARAM) -> (i32, i32) {
    let v = lparam.0 as u32;
    ((v & 0xFFFF) as i16 as i32, (v >> 16) as i16 as i32)
}

fn has_mouse_action(hwnd: HWND, lparam: LPARAM, pick: PickAction) -> bool {
    let (x, y) = mouse_point(lparam);
    GLOBAL_APP.get().is_some_and(|m| {
        m.lock()
            .skins
            .iter()
            .any(|s| s.hwnd == hwnd && s.skin.mouse_action_at(x, y, pick).is_some())
    })
}

/// Runs the clicked meter's action and redraws. Returns false if there was none.
fn run_mouse_action(hwnd: HWND, lparam: LPARAM, pick: PickAction) -> bool {
    let (x, y) = mouse_point(lparam);
    let Some(app_m) = GLOBAL_APP.get() else { return false; };
    let mut app = app_m.lock();
    let Some(ls) = app.skins.iter_mut().find(|s| s.hwnd == hwnd) else { return false; };
    let Some(action) = ls.skin.mouse_action_at(x, y, pick) else { return false; };
    ls.skin.execute_command(&action);
    let _ = ls.skin.render_to_canvas(&mut ls.canvas);
    ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
    true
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
        WM_LBUTTONDOWN => {
            let down = run_mouse_action(hwnd, lparam, |m| &m.left_down);
            // Dragging swallows the button-up message, so don't drag on clickable meters.
            let clickable = has_mouse_action(hwnd, lparam, |m| &m.left_up);
            if down || clickable {
                return LRESULT(0);
            }
            let draggable = GLOBAL_APP
                .get()
                .map(|m| {
                    m.lock()
                        .skins
                        .iter()
                        .find(|s| s.hwnd == hwnd)
                        .map(|s| s.skin.draggable)
                        .unwrap_or(true)
                })
                .unwrap_or(true);
            if draggable {
                let _ = ReleaseCapture();
                let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                if let Some(app_m) = GLOBAL_APP.get() {
                    let mut app = app_m.lock();
                    let ini_path = app.ini_path.clone();
                    if let Some(ls) = app.skins.iter_mut().find(|s| s.hwnd == hwnd) {
                        ls.skin.window_x = rect.left;
                        ls.skin.window_y = rect.top;
                        let _ = write_key_value(&ini_path, &ls.config, "WindowX", &rect.left.to_string());
                        let _ = write_key_value(&ini_path, &ls.config, "WindowY", &rect.top.to_string());
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            run_mouse_action(hwnd, lparam, |m| &m.left_up);
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            run_mouse_action(hwnd, lparam, |m| &m.right_down);
            LRESULT(0)
        }
        WM_MBUTTONDOWN => {
            run_mouse_action(hwnd, lparam, |m| &m.middle_down);
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            run_mouse_action(hwnd, lparam, |m| &m.middle_up);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if run_mouse_action(hwnd, lparam, |m| &m.right_up) {
                return LRESULT(0);
            }
            if let Some(app_m) = GLOBAL_APP.get() {
                let ctrl = app_m.lock().control_hwnd;
                show_tray_menu(ctrl);
            }
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn show_manage_window() {
    let Some(app_m) = GLOBAL_APP.get() else { return; };
    let existing = app_m.lock().manage_hwnd;
    if !existing.0.is_null() {
        refresh_manage_list();
        unsafe {
            let _ = ShowWindow(existing, SW_SHOW);
            let _ = SetForegroundWindow(existing);
            let _ = InvalidateRect(existing, None, false);
        }
        return;
    }

    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = to_wide(MANAGE_WINDOW_CLASS);
    let title = to_wide("Rustymeter — Manage Skins");
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            WIN_W,
            WIN_H,
            HWND::default(),
            None,
            hinst,
            None,
        )
        .unwrap_or_default()
    };
    if hwnd.0.is_null() {
        return;
    }

    app_m.lock().manage_hwnd = hwnd;
    refresh_manage_list();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn refresh_manage_list() {
    let Some(app_m) = GLOBAL_APP.get() else { return; };
    let hwnd = {
        let mut app = app_m.lock();
        if app.manage_hwnd.0.is_null() {
            return;
        }
        app.registry = SkinRegistry::scan(&app.skins_dir);
        let entries = app.registry.entries.clone();
        let mut rows = Vec::new();
        for entry in entries {
            for (idx, file) in entry.ini_files.iter().enumerate() {
                let path = entry.folder_path.join(file);
                let live = app.skins.iter().find(|s| {
                    s.config.eq_ignore_ascii_case(&entry.config)
                        && s.ini_file.eq_ignore_ascii_case(file)
                });
                let (author, version, info) = read_skin_metadata(&path);
                rows.push(ManageSkinRow {
                    config: entry.config.clone(),
                    ini_file: file.clone(),
                    path,
                    active_idx: idx + 1,
                    active: live.is_some(),
                    author,
                    version,
                    info,
                    draggable: live.map(|l| l.skin.draggable).unwrap_or(true),
                    click_through: live.map(|l| l.skin.click_through).unwrap_or(false),
                    keep_on_screen: live.map(|l| l.skin.keep_on_screen).unwrap_or(true),
                    pos_x: live.map(|l| l.skin.window_x).unwrap_or(0),
                    pos_y: live.map(|l| l.skin.window_y).unwrap_or(0),
                });
            }
        }
        // Also include any active skins not present in Skins\ (e.g. opened externally or folder deleted)
        // so they can always be turned OFF from Manage Skins.
        for ls in &app.skins {
            let already = rows.iter().any(|r| {
                r.config.eq_ignore_ascii_case(&ls.config)
                    && r.ini_file.eq_ignore_ascii_case(&ls.ini_file)
            });
            if !already {
                rows.push(ManageSkinRow {
                    config: ls.config.clone(),
                    ini_file: ls.ini_file.clone(),
                    path: ls.skin.parser.file_path.clone(),
                    active_idx: 1,
                    active: true,
                    author: ls.skin.metadata_author.clone(),
                    version: String::new(),
                    info: String::new(),
                    draggable: ls.skin.draggable,
                    click_through: ls.skin.click_through,
                    keep_on_screen: ls.skin.keep_on_screen,
                    pos_x: ls.skin.window_x,
                    pos_y: ls.skin.window_y,
                });
            }
        }
        app.manage_ui.set_rows(rows);
        app.manage_hwnd
    };
    unsafe {
        let _ = InvalidateRect(hwnd, None, false);
    }
}

fn toggle_selected_manage_skin(owner: HWND) {
    let Some(app_m) = GLOBAL_APP.get() else { return; };
    let err = {
        let mut app = app_m.lock();
        let sel = app.manage_ui.selected;
        let Some(row) = app.manage_ui.rows.get(sel).cloned() else {
            return;
        };
        if let Some(pos) = app.skins.iter().position(|s| {
            s.config.eq_ignore_ascii_case(&row.config)
                && s.ini_file.eq_ignore_ascii_case(&row.ini_file)
        }) {
            let old = app.skins.remove(pos);
            unsafe {
                let _ = ShowWindow(old.hwnd, SW_HIDE);
                let _ = DestroyWindow(old.hwnd);
            }
            let _ = write_key_value(&app.ini_path, &row.config, "Active", "0");
            None
        } else {
            match activate_skin_ini(&mut app, &row.path, &row.config, &row.ini_file) {
                Ok(()) => {
                    let _ = write_key_value(
                        &app.ini_path,
                        &row.config,
                        "Active",
                        &row.active_idx.to_string(),
                    );
                    None
                }
                Err(e) => Some(format!("Could not load {}\\{}:\n{e}", row.config, row.ini_file)),
            }
        }
    };
    refresh_manage_list();
    if let Some(msg) = err {
        let text = to_wide(&msg);
        let cap = to_wide("Rustymeter");
        unsafe {
            let _ = MessageBoxW(owner, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
        }
    }
}

fn handle_manage_action(hwnd: HWND, action: ManageAction) {
    let Some(app_m) = GLOBAL_APP.get() else { return; };
    match action {
        ManageAction::None => {}
        ManageAction::SelectRow(idx) => {
            app_m.lock().manage_ui.selected = idx;
            unsafe { let _ = InvalidateRect(hwnd, None, false); }
        }
        ManageAction::ToggleSelected => toggle_selected_manage_skin(hwnd),
        ManageAction::ToggleRow(idx) => {
            app_m.lock().manage_ui.selected = idx;
            toggle_selected_manage_skin(hwnd);
        }
        ManageAction::OpenFile => {
            if let Some(picked) = pick_skin_file_dialog(hwnd) {
                let res = {
                    let mut app = app_m.lock();
                    open_skin_file(&mut app, &picked)
                };
                refresh_manage_list();
                if let Err(e) = res {
                    let text = to_wide(&format!("Could not open {}:\n{e}", picked.display()));
                    let cap = to_wide("Rustymeter");
                    unsafe {
                        let _ = MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
                    }
                }
            }
        }
        ManageAction::RefreshAll => {
            {
                let mut app = app_m.lock();
                for ls in &mut app.skins {
                    ls.skin.execute_bang(Bang::Refresh, &[]);
                    let _ = ls.skin.render_to_canvas(&mut ls.canvas);
                    ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
                }
            }
            refresh_manage_list();
        }
        ManageAction::RefreshSelected => {
            {
                let mut app = app_m.lock();
                let sel = app.manage_ui.selected;
                if let Some(row) = app.manage_ui.rows.get(sel).cloned() {
                    if let Some(ls) = app.skins.iter_mut().find(|s| {
                        s.config.eq_ignore_ascii_case(&row.config)
                            && s.ini_file.eq_ignore_ascii_case(&row.ini_file)
                    }) {
                        ls.skin.execute_bang(Bang::Refresh, &[]);
                        let _ = ls.skin.render_to_canvas(&mut ls.canvas);
                        ls.canvas.present_layered(ls.hwnd, ls.skin.window_x, ls.skin.window_y, ls.skin.alpha);
                    }
                }
            }
            refresh_manage_list();
        }
        ManageAction::EditSelected => {
            let info = {
                let app = app_m.lock();
                app.manage_ui
                    .rows
                    .get(app.manage_ui.selected)
                    .map(|r| (app.builtins.config_editor.clone(), r.path.to_string_lossy().into_owned()))
            };
            if let Some((editor, path)) = info {
                shell_open(&editor, &path, None);
            }
        }
        ManageAction::OpenSelectedFolder => {
            let dir = {
                let app = app_m.lock();
                app.manage_ui
                    .rows
                    .get(app.manage_ui.selected)
                    .and_then(|r| r.path.parent().map(|p| p.to_string_lossy().into_owned()))
            };
            if let Some(d) = dir {
                shell_open(&d, "", None);
            }
        }
        ManageAction::ToggleDraggable | ManageAction::ToggleClickThrough | ManageAction::ToggleKeepOnScreen => {
            {
                let mut app = app_m.lock();
                let sel = app.manage_ui.selected;
                if let Some(row) = app.manage_ui.rows.get(sel).cloned() {
                    if let Some(ls) = app.skins.iter_mut().find(|s| {
                        s.config.eq_ignore_ascii_case(&row.config)
                            && s.ini_file.eq_ignore_ascii_case(&row.ini_file)
                    }) {
                        match action {
                            ManageAction::ToggleDraggable => ls.skin.draggable = !ls.skin.draggable,
                            ManageAction::ToggleClickThrough => ls.skin.click_through = !ls.skin.click_through,
                            ManageAction::ToggleKeepOnScreen => ls.skin.keep_on_screen = !ls.skin.keep_on_screen,
                            _ => {}
                        }
                    }
                }
            }
            refresh_manage_list();
        }
        ManageAction::OpenSkinsFolder => {
            let dir = app_m.lock().skins_dir.to_string_lossy().into_owned();
            shell_open(&dir, "", None);
        }
        ManageAction::RemoveSelected => {
            remove_selected_manage_skin(hwnd);
        }
        ManageAction::LiveWallpaper => {
            prompt_live_wallpaper(hwnd);
        }
        ManageAction::EditSettings => {
            let (editor, ini) = {
                let app = app_m.lock();
                (app.builtins.config_editor.clone(), app.ini_path.to_string_lossy().into_owned())
            };
            shell_open(&editor, &ini, None);
        }
        ManageAction::ExitApp => {
            crate::wallpaper::stop_live_wallpaper();
            let ctrl = app_m.lock().control_hwnd;
            unsafe { let _ = DestroyWindow(ctrl); }
        }
    }
}

fn lparam_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x, y)
}

fn remove_selected_manage_skin(owner: HWND) {
    let Some(app_m) = GLOBAL_APP.get() else { return; };
    let target = {
        let app = app_m.lock();
        let sel = app.manage_ui.selected;
        app.manage_ui.rows.get(sel).cloned().map(|row| (row, app.skins_dir.clone()))
    };
    let Some((row, skins_dir)) = target else { return; };
    let Some(skin_folder) = row.path.parent().map(|p| p.to_path_buf()) else { return; };
    if !skin_folder.starts_with(&skins_dir) || skin_folder == skins_dir {
        return;
    }

    let prompt = to_wide(&format!(
        "Remove skin '{}'?\n\nThis will unload it and delete:\n{}",
        row.config,
        skin_folder.display()
    ));
    let cap = to_wide("Remove Skin — Rustymeter");
    let ans = unsafe {
        MessageBoxW(
            owner,
            PCWSTR(prompt.as_ptr()),
            PCWSTR(cap.as_ptr()),
            MB_YESNO | MB_ICONWARNING,
        )
    };
    if ans != IDYES {
        return;
    }

    let err = {
        let mut app = app_m.lock();
        // Unload all active skins in that folder
        let mut i = 0;
        while i < app.skins.len() {
            if app.skins[i].config.eq_ignore_ascii_case(&row.config) {
                let old = app.skins.remove(i);
                unsafe {
                    let _ = DestroyWindow(old.hwnd);
                }
            } else {
                i += 1;
            }
        }
        let _ = delete_section(&app.ini_path, &row.config);
        std::fs::remove_dir_all(&skin_folder).err().map(|e| e.to_string())
    };

    refresh_manage_list();
    if let Some(e) = err {
        let text = to_wide(&format!("Could not remove {}:\n{e}", skin_folder.display()));
        let cap = to_wide("Rustymeter");
        unsafe {
            let _ = MessageBoxW(owner, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
        }
    }
}

fn pick_video_file_dialog(owner: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let filter: Vec<u16> = "Video Files (*.mp4;*.webm;*.mkv;*.mov)\0*.mp4;*.webm;*.mkv;*.mov\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide("Select Video File for Live Wallpaper");
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let s = String::from_utf16_lossy(&file_buf[..len]);
    if s.is_empty() { None } else { Some(PathBuf::from(s)) }
}

fn prompt_live_wallpaper(owner: HWND) {
    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cls = to_wide(WALLPAPER_DIALOG_CLASS);
    let title = to_wide("Rustymeter — Live Wallpaper");
    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            480,
            175,
            owner,
            None,
            hinst,
            None,
        )
        .unwrap_or_default()
    };
    if hwnd.0.is_null() {
        return;
    }

    let font = unsafe { GetStockObject(DEFAULT_GUI_FONT) };
    let set_font = |h: HWND| unsafe {
        let _ = SendMessageW(h, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    };

    unsafe {
        if let Ok(lbl) = CreateWindowExW(
            Default::default(),
            PCWSTR(to_wide("STATIC").as_ptr()),
            PCWSTR(to_wide("Paste a YouTube link (anime, car, etc.) or browse for a local video:").as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            14,
            434,
            20,
            hwnd,
            None,
            hinst,
            None,
        ) {
            set_font(lbl);
        }

        if let Ok(edit) = CreateWindowExW(
            Default::default(),
            PCWSTR(to_wide("EDIT").as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | WINDOW_STYLE(0x0080),
            16,
            40,
            344,
            26,
            hwnd,
            HMENU(IDC_WP_EDIT as *mut c_void),
            hinst,
            None,
        ) {
            set_font(edit);
        }

        let buttons = [
            (IDC_WP_BROWSE, "Browse...", 368, 39, 82, 28),
            (IDC_WP_SET, "Set Wallpaper", 16, 86, 130, 32),
            (IDC_WP_STOP, "Stop Wallpaper", 156, 86, 130, 32),
            (IDC_WP_CANCEL, "Cancel", 360, 86, 90, 32),
        ];
        for (id, text, x, y, w, h) in buttons {
            if let Ok(btn) = CreateWindowExW(
                Default::default(),
                PCWSTR(to_wide("BUTTON").as_ptr()),
                PCWSTR(to_wide(text).as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                x,
                y,
                w,
                h,
                hwnd,
                HMENU(id as *mut c_void),
                hinst,
                None,
            ) {
                set_font(btn);
            }
        }

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn wallpaper_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as isize;
            match id {
                IDC_WP_BROWSE => {
                    if let Some(p) = pick_video_file_dialog(hwnd) {
                        if let Ok(edit) = GetDlgItem(hwnd, IDC_WP_EDIT as i32) {
                            let w = to_wide(&p.to_string_lossy());
                            let _ = SetWindowTextW(edit, PCWSTR(w.as_ptr()));
                        }
                    }
                }
                IDC_WP_SET => {
                    if let Ok(edit) = GetDlgItem(hwnd, IDC_WP_EDIT as i32) {
                        let mut buf = vec![0u16; 1024];
                        let len = GetWindowTextW(edit, &mut buf) as usize;
                        let input = String::from_utf16_lossy(&buf[..len]).trim().to_owned();
                        if !input.is_empty() {
                            match crate::wallpaper::start_youtube_wallpaper(&input) {
                                Ok(()) => {
                                    let _ = DestroyWindow(hwnd);
                                }
                                Err(e) => {
                                    let text = to_wide(&e);
                                    let cap = to_wide("Rustymeter — Live Wallpaper");
                                    let _ = MessageBoxW(hwnd, PCWSTR(text.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONERROR);
                                }
                            }
                        }
                    }
                }
                IDC_WP_STOP => {
                    crate::wallpaper::stop_live_wallpaper();
                    let _ = DestroyWindow(hwnd);
                }
                IDC_WP_CANCEL => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn manage_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => {
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let pt = lparam_xy(lparam);
            if let Some(app_m) = GLOBAL_APP.get() {
                app_m.lock().manage_ui.hover_pt = pt;
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(app_m) = GLOBAL_APP.get() {
                app_m.lock().manage_ui.scroll_by(delta / 3);
            }
            let _ = InvalidateRect(hwnd, None, false);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_xy(lparam);
            let action = GLOBAL_APP
                .get()
                .map(|m| m.lock().manage_ui.hit_test(x, y))
                .unwrap_or(ManageAction::None);
            handle_manage_action(hwnd, action);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = lparam_xy(lparam);
            let row = GLOBAL_APP
                .get()
                .and_then(|m| m.lock().manage_ui.hit_test_row(x, y));
            if let Some(idx) = row {
                if let Some(app_m) = GLOBAL_APP.get() {
                    app_m.lock().manage_ui.selected = idx;
                }
                toggle_selected_manage_skin(hwnd);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc).is_ok() {
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                if let Some(app_m) = GLOBAL_APP.get() {
                    let mut app = app_m.lock();
                    if let Ok(canvas) = app.manage_ui.render(w, h) {
                        let _ = BitBlt(hdc, 0, 0, w, h, canvas.hdc(), 0, 0, SRCCOPY);
                    }
                }
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, SW_HIDE);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
