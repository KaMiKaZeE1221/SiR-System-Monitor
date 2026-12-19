//! Windows integration: single-instance handling, installer quit signal, and folders.

use std::path::PathBuf;

pub const WINDOW_TITLE: &str = "SiR System Monitor";
const INSTANCE_MUTEX: &str = "Local\\SiR.SystemMonitor.Native.Instance";
const QUIT_EVENT: &str = "Local\\SiR.SystemMonitor.Native.Quit";
const SHOW_EVENT: &str = "Local\\SiR.SystemMonitor.Native.Show";

pub fn config_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("com.sir.systemmonitor.native")
}

pub fn user_folder(name: &str) -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|profile| PathBuf::from(profile).join(name))
        .filter(|path| path.is_dir())
        .unwrap_or_else(config_dir)
}

/// One connected display, as listed in the overlay "Display" select.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// GDI device name, e.g. `\\.\DISPLAY1` (stable key saved in settings).
    pub device: String,
    /// "Display 1 (Primary)" style label, like Electron's `screen` labels.
    pub label: String,
    pub primary: bool,
    /// Work area in physical pixels: left, top, right, bottom.
    pub work_area: [i32; 4],
}

#[cfg(windows)]
pub fn monitors() -> Vec<Monitor> {
    use windows_sys::Win32::{
        Foundation::{LPARAM, RECT},
        Graphics::Gdi::{
            DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC,
            HMONITOR, MONITORINFOEXW,
        },
    };
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        let list = unsafe { &mut *(data as *mut Vec<Monitor>) };
        let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut _) } == 0 {
            return 1;
        }
        let length = info
            .szDevice
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(info.szDevice.len());
        let device = String::from_utf16_lossy(&info.szDevice[..length]);
        // Friendly monitor name from the adapter's first child device.
        let mut friendly = String::new();
        let mut display: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        display.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut display, 0) } != 0 {
            let end = display
                .DeviceString
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(display.DeviceString.len());
            friendly = String::from_utf16_lossy(&display.DeviceString[..end])
                .trim()
                .to_owned();
        }
        let primary = info.monitorInfo.dwFlags & 1 != 0;
        let work = info.monitorInfo.rcWork;
        let number = device.trim_start_matches(r"\\.\DISPLAY").to_owned();
        let base = if friendly.is_empty() || friendly.eq_ignore_ascii_case("Generic PnP Monitor") {
            format!("Display {number}")
        } else {
            format!("{friendly} ({number})")
        };
        let label = if primary {
            format!("{base} (Primary)")
        } else {
            base
        };
        list.push(Monitor {
            device,
            label,
            primary,
            work_area: [work.left, work.top, work.right, work.bottom],
        });
        1
    }
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut list as *mut Vec<Monitor> as LPARAM,
        );
    }
    list.sort_by_key(|monitor| !monitor.primary);
    list
}

#[cfg(not(windows))]
pub fn monitors() -> Vec<Monitor> {
    Vec::new()
}

/// Removes the thin Windows 11 border and rounded corners that DWM draws around
/// this process's borderless window titled `title`. Returns true once applied.
#[cfg(windows)]
pub fn remove_window_frame(title: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        Foundation::{LRESULT, WPARAM},
        Graphics::Dwm::{
            DWMNCRP_DISABLED, DWMWA_BORDER_COLOR, DWMWA_NCRENDERING_POLICY,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmExtendFrameIntoClientArea,
            DwmSetWindowAttribute,
        },
        UI::Controls::MARGINS,
        UI::Shell::{DefSubclassProc, SetWindowSubclass},
        UI::WindowsAndMessaging::{
            EnumWindows, GWL_STYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
            STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SetWindowLongPtrW, SetWindowPos, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCPAINT,
            WM_STYLECHANGING, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
            WS_THICKFRAME,
        },
    };
    const FRAME_STYLES: u32 =
        WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME;
    struct Search {
        title: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn full_client_area(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        match message {
            WM_NCCALCSIZE if wparam != 0 => return 0,
            // With DWM frame rendering off, Windows paints a classic title bar (minimize,
            // maximize, close) straight over the window when it is activated, dragged or
            // retitled. The overlay has no frame, so none of that may be painted.
            WM_NCPAINT => return 0,
            WM_NCACTIVATE => return 1,
            WM_STYLECHANGING if wparam as i32 == GWL_STYLE => {
                // winit re-applies its caption styles on some changes; keep them off.
                let change = unsafe { &mut *(lparam as *mut STYLESTRUCT) };
                change.styleNew &= !FRAME_STYLES;
            }
            _ => {}
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != std::process::id() {
            return 1;
        }
        let mut buffer = [0u16; 128];
        let length = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) }
            .max(0) as usize;
        if buffer[..length] == search.title[..] {
            search.found = hwnd;
            return 0;
        }
        1
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: std::ptr::null_mut(),
    };
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    if search.found.is_null() {
        return false;
    }
    // DWMWA_COLOR_NONE: no border at all.
    let color: u32 = 0xFFFF_FFFE;
    let corner = DWMWCP_DONOTROUND;
    unsafe {
        DwmSetWindowAttribute(
            search.found,
            DWMWA_BORDER_COLOR as u32,
            &color as *const u32 as *const _,
            4,
        );
        DwmSetWindowAttribute(
            search.found,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner as *const _ as *const _,
            4,
        );
        // No non-client rendering means no drop shadow behind the overlay either.
        let policy = DWMNCRP_DISABLED;
        DwmSetWindowAttribute(
            search.found,
            DWMWA_NCRENDERING_POLICY as u32,
            &policy as *const _ as *const _,
            4,
        );
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: 0,
            cyBottomHeight: 0,
        };
        DwmExtendFrameIntoClientArea(search.found, &margins);
        // winit keeps a 1 px strip at the top of borderless windows for its drop-shadow
        // hack, which shows as a grey line. Make the whole window client area instead.
        SetWindowSubclass(search.found, Some(full_client_area), 0x5152, 0);
        let style = GetWindowLongPtrW(search.found, GWL_STYLE);
        SetWindowLongPtrW(search.found, GWL_STYLE, style & !(FRAME_STYLES as isize));
        SetWindowPos(
            search.found,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    true
}

#[cfg(not(windows))]
pub fn remove_window_frame(_title: &str) -> bool {
    true
}

/// Puts this process's window titled `title` back at the top of the topmost band
/// without activating it. Fullscreen (borderless or flip-model) games often make
/// themselves topmost when they take focus, which pushes an "always on top" overlay
/// behind them until it is moved; calling this regularly keeps the overlay in front.
/// Exclusive fullscreen still hides every window, including this one.
#[cfg(windows)]
pub fn keep_window_on_top(title: &str) -> bool {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId, HWND_TOPMOST, IsWindow,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos,
        },
    };
    static CACHED: AtomicIsize = AtomicIsize::new(0);
    struct Search {
        title: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != std::process::id() {
            return 1;
        }
        let mut buffer = [0u16; 128];
        let length = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) }
            .max(0) as usize;
        if buffer[..length] == search.title[..] {
            search.found = hwnd;
            return 0;
        }
        1
    }
    // Never touch the z-order while a game holds exclusive (Direct3D) fullscreen:
    // putting any window above it makes Windows drop the game out of fullscreen, which
    // minimizes it. No ordinary window can show over exclusive fullscreen anyway.
    {
        use windows_sys::Win32::UI::Shell::{
            QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
        };
        let mut state = 0;
        if unsafe { SHQueryUserNotificationState(&mut state) } == 0
            && state == QUNS_RUNNING_D3D_FULL_SCREEN
        {
            return false;
        }
    }
    let mut hwnd = CACHED.load(Ordering::Relaxed) as HWND;
    if hwnd.is_null() || unsafe { IsWindow(hwnd) } == 0 {
        let mut search = Search {
            title: title.encode_utf16().collect(),
            found: std::ptr::null_mut(),
        };
        unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
        hwnd = search.found;
        CACHED.store(hwnd as isize, Ordering::Relaxed);
        if hwnd.is_null() {
            return false;
        }
    }
    unsafe {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        ) != 0
    }
}

#[cfg(not(windows))]
pub fn keep_window_on_top(_title: &str) -> bool {
    true
}

/// Minimize-to-tray support. eframe stops running the app while its window is
/// minimized, so the app never sees the minimize in time to hide the window and it
/// stays on the taskbar. Instead the minimize command (title bar button, taskbar
/// click, Win+Down) is caught here, before Windows minimizes anything, and handed to
/// the app as a request to hide the window to the tray.
pub mod minimize_to_tray {
    use std::sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    };

    static ENABLED: AtomicBool = AtomicBool::new(false);
    static REQUESTED: AtomicBool = AtomicBool::new(false);
    static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

    /// Whether a minimize should go to the tray instead of the taskbar.
    pub fn set_enabled(enabled: bool) {
        ENABLED.store(enabled, Ordering::Relaxed);
    }

    /// True once after a minimize was turned into a hide-to-tray request.
    pub fn take_request() -> bool {
        REQUESTED.swap(false, Ordering::Relaxed)
    }

    /// Hooks this process's window titled `title`; `wake` asks the app for a frame.
    /// Returns true once the window was found.
    #[cfg(windows)]
    pub fn install(title: &str, wake: impl Fn() + Send + Sync + 'static) -> bool {
        use windows_sys::Win32::{
            Foundation::{HWND, LPARAM, LRESULT, WPARAM},
            UI::Shell::{DefSubclassProc, SetWindowSubclass},
            UI::WindowsAndMessaging::{SC_MINIMIZE, WM_SYSCOMMAND},
        };
        unsafe extern "system" fn intercept(
            hwnd: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            _: usize,
            _: usize,
        ) -> LRESULT {
            if message == super::remote_session::WM_WTSSESSION_CHANGE {
                super::remote_session::handle(wparam as u32);
                if let Some(wake) = WAKE.get() {
                    wake();
                }
            }
            if message == WM_SYSCOMMAND
                && (wparam & 0xFFF0) == SC_MINIMIZE as usize
                && ENABLED.load(Ordering::Relaxed)
            {
                REQUESTED.store(true, Ordering::Relaxed);
                if let Some(wake) = WAKE.get() {
                    wake();
                }
                return 0;
            }
            unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
        }
        let Some(hwnd) = super::find_own_window(title) else {
            return false;
        };
        let _ = WAKE.set(Box::new(wake));
        unsafe { SetWindowSubclass(hwnd, Some(intercept), 0x5153, 0) };
        super::remote_session::register(hwnd);
        true
    }

    #[cfg(not(windows))]
    pub fn install(_title: &str, _wake: impl Fn() + Send + Sync + 'static) -> bool {
        true
    }
}

/// Remote Desktop disconnects. When an RDP session is left (disconnected, not signed
/// out) the session loses its display, and OpenGL calls on our windows fail; eframe
/// unwraps those failures and the app ends. Nothing can be seen while disconnected
/// anyway, so our visible windows are hidden (eframe skips painting hidden windows)
/// and shown again, without taking focus, when a session connects.
pub mod remote_session {
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };

    pub const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const WTS_CONSOLE_CONNECT: u32 = 0x1;
    const WTS_CONSOLE_DISCONNECT: u32 = 0x2;
    const WTS_REMOTE_CONNECT: u32 = 0x3;
    const WTS_REMOTE_DISCONNECT: u32 = 0x4;

    static DISCONNECTED: AtomicBool = AtomicBool::new(false);
    static DISCONNECT_PENDING: AtomicBool = AtomicBool::new(false);
    /// Windows we hid, as raw handles, to show again on reconnect.
    static HIDDEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());
    /// Connect/disconnect events for the activity log, taken by the app.
    static EVENTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

    /// True once after a disconnect was seen; the app then hands over to a windowless copy.
    pub fn take_disconnect() -> bool {
        DISCONNECT_PENDING.swap(false, Ordering::Relaxed)
    }

    /// Whether this process's session currently has no client connected.
    #[cfg(windows)]
    pub fn is_disconnected_now() -> bool {
        #[cfg(debug_assertions)]
        if let Some(flag) = std::env::var_os("SIR_TEST_DISCONNECTED_FILE") {
            return std::path::Path::new(&flag).exists();
        }
        use windows_sys::Win32::System::RemoteDesktop::{
            WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSConnectState, WTSDisconnected,
            WTSFreeMemory, WTSQuerySessionInformationW,
        };
        let mut buffer: windows_sys::core::PWSTR = std::ptr::null_mut();
        let mut bytes = 0u32;
        let ok = unsafe {
            WTSQuerySessionInformationW(
                WTS_CURRENT_SERVER_HANDLE,
                WTS_CURRENT_SESSION,
                WTSConnectState,
                &mut buffer,
                &mut bytes,
            )
        };
        if ok == 0 || buffer.is_null() {
            return false;
        }
        let state = unsafe { *(buffer as *const i32) };
        unsafe { WTSFreeMemory(buffer as _) };
        state == WTSDisconnected
    }

    #[cfg(not(windows))]
    pub fn is_disconnected_now() -> bool {
        false
    }

    pub fn take_events() -> Vec<&'static str> {
        std::mem::take(&mut *EVENTS.lock().unwrap_or_else(|e| e.into_inner()))
    }

    #[cfg(windows)]
    pub fn register(hwnd: windows_sys::Win32::Foundation::HWND) {
        use windows_sys::Win32::System::RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
        };
        unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
    }

    #[cfg(windows)]
    pub fn handle(event: u32) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow,
        };
        // No lock may be held while windows are shown or hidden: ShowWindow runs the
        // window procedure, which can run the app, which takes these locks.
        let note = |text: &'static str| {
            EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push(text);
        };
        match event {
            WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => {
                if DISCONNECTED.swap(true, Ordering::Relaxed) {
                    return;
                }
                let visible = super::own_top_level_windows()
                    .into_iter()
                    .filter(|hwnd| unsafe { IsWindowVisible(*hwnd) } != 0)
                    .collect::<Vec<_>>();
                *HIDDEN.lock().unwrap_or_else(|e| e.into_inner()) =
                    visible.iter().map(|hwnd| *hwnd as isize).collect();
                DISCONNECT_PENDING.store(true, Ordering::Relaxed);
                note("Remote Desktop session disconnected; switching to running without a window.");
                for hwnd in visible {
                    unsafe { ShowWindow(hwnd, SW_HIDE) };
                }
            }
            WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => {
                if !DISCONNECTED.swap(false, Ordering::Relaxed) {
                    return;
                }
                let hidden = std::mem::take(&mut *HIDDEN.lock().unwrap_or_else(|e| e.into_inner()));
                note("Session connected; windows shown again.");
                for hwnd in hidden {
                    unsafe { ShowWindow(hwnd as _, SW_SHOWNOACTIVATE) };
                }
            }
            _ => {}
        }
    }

    #[cfg(not(windows))]
    pub fn handle(_event: u32) {}
}

/// The ProductVersion text of a file (such as "0.9.7-pre795"), without any "+commit" suffix.
#[cfg(windows)]
pub fn file_product_version(path: &std::path::Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    let wide_path = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<u16>>();
    let wide = |text: &str| text.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let size = unsafe { GetFileVersionInfoSizeW(wide_path.as_ptr(), std::ptr::null_mut()) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(wide_path.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let mut pointer: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut length = 0u32;
    let translation = if unsafe {
        VerQueryValueW(
            data.as_ptr().cast(),
            wide("\\VarFileInfo\\Translation").as_ptr(),
            &mut pointer,
            &mut length,
        )
    } != 0
        && length >= 4
    {
        let pair = unsafe { std::slice::from_raw_parts(pointer as *const u16, 2) };
        format!("{:04x}{:04x}", pair[0], pair[1])
    } else {
        "040904b0".to_owned()
    };
    let key = wide(&format!("\\StringFileInfo\\{translation}\\ProductVersion"));
    if unsafe { VerQueryValueW(data.as_ptr().cast(), key.as_ptr(), &mut pointer, &mut length) } == 0
        || length == 0
    {
        return None;
    }
    let text = unsafe { std::slice::from_raw_parts(pointer as *const u16, length as usize) };
    let text = String::from_utf16_lossy(text);
    let text = text.trim_end_matches('\0');
    Some(text.split('+').next().unwrap_or(text).trim().to_owned()).filter(|v| !v.is_empty())
}

#[cfg(not(windows))]
pub fn file_product_version(_path: &std::path::Path) -> Option<String> {
    None
}

/// Records native crashes (access violations and other unhandled exceptions, which do
/// not go through the panic hook) in the readable log with the faulting module.
#[cfg(windows)]
pub fn install_crash_log(log_path: std::path::PathBuf) {
    use std::sync::OnceLock;
    use windows_sys::Win32::{
        Foundation::HMODULE,
        System::{
            Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter},
            LibraryLoader::{
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                GetModuleFileNameW, GetModuleHandleExW,
            },
        },
    };
    static PATH: OnceLock<std::path::PathBuf> = OnceLock::new();
    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        if let Some(path) = PATH.get()
            && !info.is_null()
        {
            let record = unsafe { (*info).ExceptionRecord };
            if !record.is_null() {
                let code = unsafe { (*record).ExceptionCode } as u32;
                let address = unsafe { (*record).ExceptionAddress } as usize;
                let mut module: HMODULE = std::ptr::null_mut();
                let mut name = String::from("unknown module");
                let found = unsafe {
                    GetModuleHandleExW(
                        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                            | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                        address as *const u16,
                        &mut module,
                    )
                };
                if found != 0 {
                    let mut buffer = [0u16; 260];
                    let n = unsafe { GetModuleFileNameW(module, buffer.as_mut_ptr(), 260) } as usize;
                    let full = String::from_utf16_lossy(&buffer[..n]);
                    name = full.rsplit(['\\', '/']).next().unwrap_or(&full).to_owned();
                    name = format!("{name}+0x{:x}", address - module as usize);
                }
                if let Ok(mut file) =
                    std::fs::OpenOptions::new().append(true).create(true).open(path)
                {
                    use std::io::Write as _;
                    let _ = writeln!(
                        file,
                        "[{}] [ERROR] [Main] SiR System Monitor crashed: exception 0x{code:08X} in {name}.",
                        crate::bridge::current_log_timestamp()
                    );
                }
            }
        }
        0 // EXCEPTION_CONTINUE_SEARCH
    }
    let _ = PATH.set(log_path);
    unsafe { SetUnhandledExceptionFilter(Some(filter)) };
}

#[cfg(not(windows))]
pub fn install_crash_log(_log_path: std::path::PathBuf) {}

/// Visible-or-not top-level windows owned by this process that have a title (the main
/// window and the overlay; not IME or helper windows).
#[cfg(windows)]
fn own_top_level_windows() -> Vec<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId},
    };
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        let found = unsafe { &mut *(data as *mut Vec<HWND>) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == std::process::id()
            && unsafe { GetWindowTextLengthW(hwnd) } > 0
        {
            let mut title = [0u16; 32];
            let n = unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, title.as_mut_ptr(), 32)
            }
            .max(0) as usize;
            let text = String::from_utf16_lossy(&title[..n]);
            if text.starts_with("SiR") {
                found.push(hwnd);
            }
        }
        1
    }
    let mut found: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(visit), &mut found as *mut _ as LPARAM) };
    found
}

/// Finds this process's top-level window with exactly the given title.
#[cfg(windows)]
fn find_own_window(title: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, GetWindowThreadProcessId},
    };
    struct Search {
        title: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid != std::process::id() {
            return 1;
        }
        let mut buffer = [0u16; 128];
        let length = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) }
            .max(0) as usize;
        if buffer[..length] == search.title[..] {
            search.found = hwnd;
            return 0;
        }
        1
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: std::ptr::null_mut(),
    };
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}
pub fn executable_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
        System::Threading::{
            CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent,
            WaitForSingleObject,
        },
    };

    fn wide(text: &str) -> Vec<u16> {
        // Debug builds use their own names so they can run beside an installed copy.
        let text = if cfg!(debug_assertions) {
            format!("{text}.Dev")
        } else {
            text.to_owned()
        };
        OsStr::new(&text).encode_wide().chain(Some(0)).collect()
    }

    pub struct InstanceGuard {
        mutex: HANDLE,
        quit: HANDLE,
        show: HANDLE,
    }

    // The handles are kernel objects that may be waited on from any thread.
    unsafe impl Send for InstanceGuard {}
    unsafe impl Sync for InstanceGuard {}

    impl InstanceGuard {
        /// Returns `None` when another instance already owns the application.
        pub fn acquire() -> Option<Self> {
            unsafe {
                let mutex = CreateMutexW(std::ptr::null(), 0, wide(INSTANCE_MUTEX).as_ptr());
                if mutex.is_null() {
                    return None;
                }
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    CloseHandle(mutex);
                    return None;
                }
                let quit = CreateEventW(std::ptr::null(), 1, 0, wide(QUIT_EVENT).as_ptr());
                let show = CreateEventW(std::ptr::null(), 0, 0, wide(SHOW_EVENT).as_ptr());
                Some(Self { mutex, quit, show })
            }
        }

        pub fn quit_requested(&self) -> bool {
            !self.quit.is_null() && unsafe { WaitForSingleObject(self.quit, 0) } == WAIT_OBJECT_0
        }

        pub fn show_requested(&self) -> bool {
            !self.show.is_null() && unsafe { WaitForSingleObject(self.show, 0) } == WAIT_OBJECT_0
        }
    }

    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            unsafe {
                for handle in [self.show, self.quit, self.mutex] {
                    if !handle.is_null() {
                        CloseHandle(handle);
                    }
                }
            }
        }
    }

    fn signal(name: &str) -> bool {
        unsafe {
            let handle = OpenEventW(EVENT_MODIFY_STATE, 0, wide(name).as_ptr());
            if handle.is_null() {
                return false;
            }
            let ok = SetEvent(handle) != 0;
            CloseHandle(handle);
            ok
        }
    }

    pub fn signal_existing_show() -> bool {
        signal(SHOW_EVENT)
    }

    pub fn signal_existing_quit() -> bool {
        signal(QUIT_EVENT)
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct InstanceGuard;
    impl InstanceGuard {
        pub fn acquire() -> Option<Self> {
            Some(Self)
        }
        pub fn quit_requested(&self) -> bool {
            false
        }
        pub fn show_requested(&self) -> bool {
            false
        }
    }
    pub fn signal_existing_show() -> bool {
        false
    }
    pub fn signal_existing_quit() -> bool {
        false
    }
}

pub use imp::{InstanceGuard, signal_existing_quit, signal_existing_show};

/// Resource use of SiR itself: this process plus every process it started
/// (sensor host, PresentMon, watchdog). Feeds the APP card.
pub mod app_usage {
    #[derive(Clone, Copy, Debug, Default)]
    pub struct AppUsage {
        pub cpu_percent: f64,
        /// What Task Manager shows as "Memory" (private working set).
        pub memory_bytes: u64,
        pub private_bytes: u64,
        pub working_set_bytes: u64,
        pub peak_working_set_bytes: u64,
        pub process_count: u32,
    }

    #[cfg(windows)]
    pub struct Sampler {
        last: Option<(std::time::Instant, u64)>,
    }

    #[cfg(windows)]
    impl Sampler {
        pub fn new() -> Self {
            Self { last: None }
        }

        pub fn sample(&mut self) -> AppUsage {
            use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
            use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
            use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

            let tree = process_tree();
            let mut usage = AppUsage::default();
            let mut cpu_time = 0u64;
            for pid in tree {
                unsafe {
                    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if handle.is_null() {
                        continue;
                    }
                    let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
                    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
                    if GetProcessMemoryInfo(handle, &mut counters as *mut _ as *mut PROCESS_MEMORY_COUNTERS, counters.cb) != 0 {
                        usage.memory_bytes += counters.PrivateWorkingSetSize as u64;
                        usage.private_bytes += counters.PrivateUsage as u64;
                        usage.working_set_bytes += counters.WorkingSetSize as u64;
                        usage.peak_working_set_bytes += counters.PeakWorkingSetSize as u64;
                    }
                    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
                    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
                    if GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
                        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                        cpu_time += ticks(kernel) + ticks(user);
                    }
                    CloseHandle(handle);
                    usage.process_count += 1;
                }
            }

            let now = std::time::Instant::now();
            if let Some((then, previous)) = self.last {
                let elapsed = now.duration_since(then).as_secs_f64();
                let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
                if elapsed > 0.0 {
                    // FILETIME ticks are 100 ns.
                    let busy = cpu_time.saturating_sub(previous) as f64 / 10_000_000.0;
                    usage.cpu_percent = (busy / elapsed / cores * 100.0).clamp(0.0, 100.0);
                }
            }
            self.last = Some((now, cpu_time));
            usage
        }
    }

    /// This process and every process it started, directly or indirectly.
    #[cfg(windows)]
    fn process_tree() -> Vec<u32> {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;

        let mut tree = vec![unsafe { GetCurrentProcessId() }];
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return tree;
            }
            let mut pairs = Vec::new();
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
            let mut index = 0;
            while index < tree.len() {
                let parent = tree[index];
                for &(pid, ppid) in &pairs {
                    if ppid == parent && pid != parent && !tree.contains(&pid) {
                        tree.push(pid);
                    }
                }
                index += 1;
            }
        }
        tree
    }

    /// Asks Windows to page out memory SiR and its helpers loaded but are not
    /// using (mostly graphics-driver and .NET start-up data). Pages that are
    /// still in use come straight back, so nothing stops working; Task Manager
    /// just stops counting memory that sits idle.
    #[cfg(windows)]
    pub fn trim_tree() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA};

        for pid in process_tree() {
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid);
                if !handle.is_null() {
                    EmptyWorkingSet(handle);
                    CloseHandle(handle);
                }
            }
        }
    }

    #[cfg(not(windows))]
    pub fn trim_tree() {}

    #[cfg(not(windows))]
    pub struct Sampler;

    #[cfg(not(windows))]
    impl Sampler {
        pub fn new() -> Self {
            Self
        }
        pub fn sample(&mut self) -> AppUsage {
            AppUsage::default()
        }
    }
}
