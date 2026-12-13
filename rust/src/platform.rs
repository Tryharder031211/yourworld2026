//! Native OS integration for Lừa Chill Rust Desktop:
//! - Windows: direct Win32 FFI (`windows-sys`) for foreground window, idle time,
//!   running apps, minimize, gentle close, and HKCU Run autostart (zero PowerShell polling).
//! - macOS: `ioreg` idle time, `osascript` app control, and LaunchAgent autostart.
//! - Linux: `xprintidle`, `xdotool`/`xprop`/`wmctrl` + `/proc`, and XDG autostart.

/// Returns the platform identifier expected by the Lừa Chill web frontend.
pub fn platform_js_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "win32"
    }
    #[cfg(target_os = "macos")]
    {
        "darwin"
    }
    #[cfg(target_os = "android")]
    {
        "android"
    }
    #[cfg(target_os = "ios")]
    {
        "ios"
    }
    #[cfg(all(
        not(target_os = "windows"),
        not(target_os = "macos"),
        not(target_os = "android"),
        not(target_os = "ios")
    ))]
    {
        "linux"
    }
}

/// Sanitize a process key before passing it to an external script/shell command.
#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
fn sanitize_ident(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ' '))
        .collect()
}

// =============================================================================
// WINDOWS IMPLEMENTATION (Direct Win32 FFI — zero PowerShell overhead)
// =============================================================================
#[cfg(target_os = "windows")]
mod imp {
    use std::collections::HashSet;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
        ShowWindowAsync, SW_MINIMIZE, WM_CLOSE,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "LuaChillRust";

    fn norm_key(name: &str) -> String {
        let s = name.trim().to_ascii_lowercase();
        s.strip_suffix(".exe").unwrap_or(&s).to_string()
    }

    fn process_name_from_pid(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = vec![0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 || len == 0 {
                return None;
            }
            let os = OsString::from_wide(&buf[..len as usize]);
            Path::new(&os)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
        }
    }

    pub fn get_idle_seconds() -> u64 {
        unsafe {
            let mut lii = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            if GetLastInputInfo(&mut lii) == 0 {
                return 0;
            }
            let elapsed_ms = GetTickCount().wrapping_sub(lii.dwTime);
            (elapsed_ms as u64) / 1000
        }
    }

    pub fn get_active_process() -> Option<(String, u32)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            let name = process_name_from_pid(pid)?;
            if name.trim().is_empty() {
                None
            } else {
                Some((name, pid))
            }
        }
    }

    pub fn scan_running_apps() -> Vec<String> {
        struct CollectCtx {
            seen: HashSet<String>,
            out: Vec<String>,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let ctx = &mut *(lparam as *mut CollectCtx);
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if let Some(name) = process_name_from_pid(pid) {
                let k = norm_key(&name);
                if !k.is_empty() && ctx.seen.insert(k) {
                    ctx.out.push(name);
                }
            }
            1
        }

        let mut ctx = CollectCtx {
            seen: HashSet::new(),
            out: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(enum_cb), (&mut ctx as *mut CollectCtx) as LPARAM);
        }
        ctx.out
    }

    pub fn minimize_process(target_key: &str) {
        struct MinCtx {
            target: String,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let ctx = &*(lparam as *const MinCtx);
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if let Some(name) = process_name_from_pid(pid) {
                if norm_key(&name) == ctx.target {
                    ShowWindowAsync(hwnd, SW_MINIMIZE);
                }
            }
            1
        }

        let ctx = MinCtx {
            target: norm_key(target_key),
        };
        if ctx.target.is_empty() {
            return;
        }
        unsafe {
            EnumWindows(Some(enum_cb), (&ctx as *const MinCtx) as LPARAM);
        }
    }

    pub fn close_process_and_show_desktop(target_key: &str, is_exempt: fn(&str) -> bool) {
        struct CloseCtx {
            target: String,
            self_pid: u32,
            is_exempt: fn(&str) -> bool,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let ctx = &*(lparam as *const CloseCtx);
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 || pid == ctx.self_pid {
                return 1;
            }
            if let Some(name) = process_name_from_pid(pid) {
                let k = norm_key(&name);
                if (ctx.is_exempt)(&k) {
                    return 1;
                }
                if !ctx.target.is_empty() && k == ctx.target {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                } else {
                    ShowWindowAsync(hwnd, SW_MINIMIZE);
                }
            }
            1
        }

        let ctx = CloseCtx {
            target: norm_key(target_key),
            self_pid: std::process::id(),
            is_exempt,
        };
        unsafe {
            EnumWindows(Some(enum_cb), (&ctx as *const CloseCtx) as LPARAM);
        }
    }

    pub fn get_auto_launch() -> bool {
        Command::new("reg")
            .args(["query", RUN_KEY, "/v", RUN_VALUE])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn set_auto_launch(enabled: bool) -> bool {
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let cmd_val = format!("\"{}\"", exe.display());
                let _ = Command::new("reg")
                    .args([
                        "add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &cmd_val, "/f",
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
            }
        } else {
            let _ = Command::new("reg")
                .args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        get_auto_launch()
    }
}

// =============================================================================
// MACOS IMPLEMENTATION
// =============================================================================
#[cfg(target_os = "macos")]
mod imp {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    use super::sanitize_ident;

    fn plist_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("LaunchAgents")
                .join("com.luachill.rust.plist"),
        )
    }

    pub fn get_idle_seconds() -> u64 {
        let out = match Command::new("ioreg")
            .args(["-c", "IOHIDSystem"])
            .output()
        {
            Ok(o) => o,
            Err(_) => return 0,
        };
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains("HIDIdleTime") {
                if let Some(rhs) = line.split('=').nth(1) {
                    if let Ok(ns) = rhs.trim().parse::<u64>() {
                        return ns / 1_000_000_000;
                    }
                }
            }
        }
        0
    }

    pub fn get_active_process() -> Option<(String, u32)> {
        let out = Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to get name of first application process whose frontmost is true",
            ])
            .output()
            .ok()?;
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if name.is_empty() {
            None
        } else {
            Some((name, 0))
        }
    }

    pub fn scan_running_apps() -> Vec<String> {
        let out = match Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to get name of (application processes whose background only is false)",
            ])
            .output()
        {
            Ok(o) => o,
            Err(_) => return Vec::new(),
        };
        String::from_utf8_lossy(&out.stdout)
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn minimize_process(target_key: &str) {
        let safe = sanitize_ident(target_key);
        if safe.is_empty() {
            return;
        }
        let script = format!(
            "tell application \"System Events\" to set visible of every process whose name is \"{}\" to false",
            safe
        );
        let _ = Command::new("osascript").args(["-e", &script]).output();
    }

    pub fn close_process_and_show_desktop(target_key: &str, is_exempt: fn(&str) -> bool) {
        let safe = sanitize_ident(target_key);
        let script = if !safe.is_empty() && !is_exempt(&safe.to_ascii_lowercase()) {
            format!(
                "tell application \"System Events\" to set visible of every process whose name is \"{}\" to false\ntell application \"Finder\" to activate",
                safe
            )
        } else {
            "tell application \"Finder\" to activate".to_string()
        };
        let _ = Command::new("osascript").args(["-e", &script]).output();
    }

    pub fn get_auto_launch() -> bool {
        plist_path().map(|p| p.exists()).unwrap_or(false)
    }

    pub fn set_auto_launch(enabled: bool) -> bool {
        if let Some(path) = plist_path() {
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let plist = format!(
                        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.luachill.rust</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
"#,
                        exe.display()
                    );
                    let _ = fs::write(&path, plist);
                }
            } else if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
        get_auto_launch()
    }
}

// =============================================================================
// LINUX IMPLEMENTATION (X11 / xdotool / wmctrl / /proc + XDG autostart)
// =============================================================================
#[cfg(all(
    not(target_os = "windows"),
    not(target_os = "macos"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
mod imp {
    use std::collections::HashSet;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    use super::sanitize_ident;

    fn autostart_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join(".config")
                .join("autostart")
                .join("luachill-rust.desktop"),
        )
    }

    fn comm_for_pid(pid: u32) -> Option<String> {
        let raw = fs::read_to_string(format!("/proc/{}/comm", pid)).ok()?;
        let name = raw.trim().to_string();
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }

    pub fn get_idle_seconds() -> u64 {
        Command::new("xprintidle")
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok())
            .map(|ms| ms / 1000)
            .unwrap_or(0)
    }

    pub fn get_active_process() -> Option<(String, u32)> {
        let pid_opt = Command::new("xdotool")
            .args(["getactivewindow", "getwindowpid"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u32>().ok());

        let pid = pid_opt.or_else(|| {
            let out = Command::new("sh")
                .args([
                    "-c",
                    "wid=$(xprop -root _NET_ACTIVE_WINDOW 2>/dev/null | awk '{print $5}'); [ -n \"$wid\" ] && xprop -id \"$wid\" _NET_WM_PID 2>/dev/null | awk '{print $3}'",
                ])
                .output()
                .ok()?;
            String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok()
        })?;

        let name = comm_for_pid(pid)?;
        Some((name, pid))
    }

    pub fn scan_running_apps() -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        if let Ok(res) = Command::new("wmctrl").args(["-lp"]).output() {
            for line in String::from_utf8_lossy(&res.stdout).lines() {
                if let Some(pid_str) = line.split_whitespace().nth(2) {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        if pid > 0 {
                            if let Some(name) = comm_for_pid(pid) {
                                let k = name.to_ascii_lowercase();
                                if seen.insert(k) {
                                    out.push(name);
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    pub fn minimize_process(target_key: &str) {
        let safe = sanitize_ident(target_key);
        if safe.is_empty() {
            return;
        }
        let cmd = format!(
            "xdotool search --onlyvisible --classname \"{}\" windowminimize %@ 2>/dev/null || true",
            safe
        );
        let _ = Command::new("sh").args(["-c", &cmd]).output();
    }

    pub fn close_process_and_show_desktop(target_key: &str, is_exempt: fn(&str) -> bool) {
        let safe = sanitize_ident(target_key);
        let mut parts = Vec::new();
        if !safe.is_empty() && !is_exempt(&safe.to_ascii_lowercase()) {
            parts.push(format!(
                "xdotool search --onlyvisible --classname \"{}\" windowclose %@ 2>/dev/null || true",
                safe
            ));
        }
        parts.push("wmctrl -k on 2>/dev/null || true".to_string());
        let _ = Command::new("sh").args(["-c", &parts.join("; ")]).output();
    }

    pub fn get_auto_launch() -> bool {
        autostart_path().map(|p| p.exists()).unwrap_or(false)
    }

    pub fn set_auto_launch(enabled: bool) -> bool {
        if let Some(path) = autostart_path() {
            if enabled {
                let exec_path = std::env::var("APPIMAGE").ok().or_else(|| {
                    std::env::current_exe()
                        .ok()
                        .map(|p| p.display().to_string())
                });
                if let Some(exe) = exec_path {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let desktop = format!(
                        "[Desktop Entry]\nType=Application\nName=Lừa Chill\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
                        exe
                    );
                    let _ = fs::write(&path, desktop);
                }
            } else if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
        get_auto_launch()
    }
}

// =============================================================================
// MOBILE STUB (Android / iOS — OS sandboxing restricts cross-app process access)
// =============================================================================
#[cfg(any(target_os = "android", target_os = "ios"))]
mod imp {
    pub fn get_idle_seconds() -> u64 {
        0
    }
    pub fn get_active_process() -> Option<(String, u32)> {
        None
    }
    pub fn scan_running_apps() -> Vec<String> {
        Vec::new()
    }
    pub fn minimize_process(_target_key: &str) {}
    pub fn close_process_and_show_desktop(_target_key: &str, _is_exempt: fn(&str) -> bool) {}
    pub fn get_auto_launch() -> bool {
        false
    }
    pub fn set_auto_launch(_enabled: bool) -> bool {
        false
    }
}

pub fn get_idle_seconds() -> u64 {
    imp::get_idle_seconds()
}

pub fn get_active_process() -> Option<(String, u32)> {
    imp::get_active_process()
}

pub fn scan_running_apps() -> Vec<String> {
    imp::scan_running_apps()
}

pub fn minimize_process(target_key: &str) {
    imp::minimize_process(target_key);
}

pub fn close_process_and_show_desktop(target_key: &str, is_exempt: fn(&str) -> bool) {
    imp::close_process_and_show_desktop(target_key, is_exempt);
}

pub fn get_auto_launch() -> bool {
    imp::get_auto_launch()
}

pub fn set_auto_launch(enabled: bool) -> bool {
    imp::set_auto_launch(enabled)
}
