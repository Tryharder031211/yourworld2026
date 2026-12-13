//! Lừa Chill — Native Rust Desktop Runtime (Tauri v2).
//!
//! Replaces Electron with a ~10 MB native Rust application while preserving 100%
//! feature parity across Windows, macOS, and Linux:
//! - Pure-Rust HTTP + Google/Discord OAuth callback server (`127.0.0.1:45821`)
//! - Native foreground process tracking & 3-mode blocking (`lockdown` / `apps` / `groups`)
//! - Always-on-top fullscreen Lock Overlay window
//! - System Tray icon + live status menu + close-to-tray background mode
//! - Native OS smart reminders + Start-at-Login toggle

pub mod monitor;
pub mod platform;
pub mod reminders;
pub mod server;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::image::Image;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::monitor::{
    display_name, is_exempt_key, norm_key, ActiveProcess, BlockDecision, DesktopMonitor,
    InstalledApp, Policy, UsageSnapshot,
};
use crate::reminders::DesktopReminders;
use crate::server::{ServerCallbacks, PORT};

const SAMPLE_SEC: u64 = 10;
const TRAY_ID: &str = "com.luachill.rust.tray";
const TRAY_PNG_BYTES: &[u8] = include_bytes!("../icons/tray.png");
const APP_PNG_BYTES: &[u8] = include_bytes!("../icons/icon.png");

pub struct AppState {
    pub monitor: Mutex<DesktopMonitor>,
    pub reminders: Mutex<DesktopReminders>,
    pub pending_auth: Mutex<Option<String>>,
    pub current_lock: Mutex<Option<BlockDecision>>,
    pub is_quitting: AtomicBool,
    pub notified_tray_once: AtomicBool,
    pub last_lock_trigger_ms: AtomicU64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopSettings {
    pub auto_launch: bool,
    pub platform: &'static str,
    pub runtime: &'static str,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyPayload {
    pub title: Option<String>,
    pub body: Option<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn build_bridge_init_script() -> String {
    let plat = platform::platform_js_name();
    format!(
        r#"(function(){{
  if (window.location.origin !== 'http://127.0.0.1:{port}') return;
  if (window.LuaChillDesktop) return;
  let pendingAuthHash = null;
  let authListener = null;

  function invokeCmd(cmd, args) {{
    const t = window.__TAURI__;
    if (t && t.core && typeof t.core.invoke === 'function') {{
      return t.core.invoke(cmd, args || {{}});
    }}
    return Promise.resolve(null);
  }}

  function hookAuthEvent() {{
    const t = window.__TAURI__;
    if (t && t.event && typeof t.event.listen === 'function') {{
      t.event.listen('lc:authCallback', function(ev) {{
        const hash = ev && ev.payload;
        if (!hash) return;
        if (typeof authListener === 'function') {{
          try {{ authListener(hash); }} catch (_) {{}}
        }} else {{
          pendingAuthHash = hash;
        }}
      }}).catch(function(){{}});
    }}
  }}
  hookAuthEvent();

  window.LuaChillDesktop = {{
    runtime: 'rust',
    platform: '{plat}',
    setPolicy: function(policy) {{
      invokeCmd('lc_set_policy', {{ policy: policy || {{}} }}).catch(function(){{}});
    }},
    getUsage: function() {{
      return invokeCmd('lc_get_usage');
    }},
    getInstalledApps: function() {{
      return invokeCmd('lc_get_installed_apps').then(function(list) {{
        return Array.isArray(list) ? list : [];
      }});
    }},
    getSettings: function() {{
      return invokeCmd('lc_get_settings');
    }},
    setAutoLaunch: function(enabled) {{
      return invokeCmd('lc_set_auto_launch', {{ enabled: !!enabled }});
    }},
    openAuth: function(url) {{
      invokeCmd('lc_open_auth', {{ url: String(url || '') }}).catch(function(){{}});
    }},
    consumeAuth: function() {{
      return invokeCmd('lc_consume_auth').then(function(h) {{ return h || ''; }});
    }},
    onAuthCallback: function(cb) {{
      authListener = typeof cb === 'function' ? cb : null;
      if (authListener && pendingAuthHash) {{
        const h = pendingAuthHash;
        pendingAuthHash = null;
        try {{ authListener(h); }} catch (_) {{}}
      }}
    }},
    notify: function(payload) {{
      invokeCmd('lc_notify', {{ payload: payload || {{}} }}).catch(function(){{}});
    }}
  }};
}})();"#,
        port = PORT,
        plat = plat
    )
}

const LOCK_INIT_SCRIPT: &str = r#"(function(){
  if (window.location.origin !== 'http://127.0.0.1:45821') return;
  if (window.LuaChillLock) return;
  let payloadCb = null;

  function invokeCmd(cmd, args) {
    const t = window.__TAURI__;
    if (t && t.core && typeof t.core.invoke === 'function') {
      return t.core.invoke(cmd, args || {});
    }
    return Promise.resolve(null);
  }

  const t = window.__TAURI__;
  if (t && t.event && typeof t.event.listen === 'function') {
    t.event.listen('lc:lockPayload', function(ev) {
      if (typeof payloadCb === 'function' && ev && ev.payload) {
        try { payloadCb(ev.payload); } catch (_) {}
      }
    }).catch(function(){});
  }

  window.addEventListener('keydown', function(e) {
    if (e.key === 'Escape' || (e.altKey && e.key === 'F4') || ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'w')) {
      e.preventDefault();
      e.stopPropagation();
    }
  }, true);

  window.LuaChillLock = {
    onPayload: function(cb) { payloadCb = typeof cb === 'function' ? cb : null; },
    getInitial: function() { return invokeCmd('lc_get_lock_info'); },
    returnToApp: function() { invokeCmd('lc_lock_action', { action: 'return' }).catch(function(){}); },
    closeAndHome: function() { invokeCmd('lc_lock_action', { action: 'home' }).catch(function(){}); }
  };
})();"#;

fn resolve_www_root(app: &AppHandle) -> PathBuf {
    if let Ok(res_dir) = app.path().resource_dir() {
        let bundled = res_dir.join("www");
        if bundled.join("core").is_dir() && bundled.join("index.html").is_file() {
            return bundled;
        }
    }
    let manifest_parent = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(PathBuf::from);
    if let Some(parent) = manifest_parent {
        if parent.join("core").is_dir() && parent.join("index.html").is_file() {
            return parent;
        }
    }
    let local_www = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("www");
    if local_www.is_dir() {
        return local_www;
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn send_notification(app: &AppHandle, title: &str, body: &str) {
    let _ = app
        .notification()
        .builder()
        .title(if title.is_empty() { "Lừa Chill" } else { title })
        .body(body)
        .show();
}

fn build_tray_menu(app: &AppHandle, status_line: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let status_item = MenuItem::with_id(
        app,
        "status",
        format!("Lừa Chill (Rust) • {}", status_line),
        false,
        None::<&str>,
    )?;
    let open_item = MenuItem::with_id(app, "open", "Mở Lừa Chill", true, None::<&str>)?;
    let timer_item = MenuItem::with_id(
        app,
        "timer",
        "Mở Đồng hồ & Chặn app",
        true,
        None::<&str>,
    )?;
    let remind_item = MenuItem::with_id(app, "remind", "Mở Nhắc hẹn", true, None::<&str>)?;
    let auto_item = CheckMenuItemBuilder::with_id("auto_launch", "Khởi động cùng máy tính")
        .checked(platform::get_auto_launch())
        .build(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Thoát hoàn toàn", true, None::<&str>)?;

    MenuBuilder::new(app)
        .item(&status_item)
        .separator()
        .item(&open_item)
        .item(&timer_item)
        .item(&remind_item)
        .separator()
        .item(&auto_item)
        .separator()
        .item(&quit_item)
        .build()
}

fn refresh_tray(app: &AppHandle) {
    let status_line = {
        let state = app.state::<AppState>();
        let Ok(mut mon) = state.monitor.lock() else {
            return;
        };
        mon.tray_status_line()
    };
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(format!("Lừa Chill — {}", status_line)));
        if let Ok(menu) = build_tray_menu(app, &status_line) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn create_or_show_main_window(app: &AppHandle, relative_url: Option<&str>) {
    if let Some(win) = app.get_webview_window("main") {
        if let Some(rel) = relative_url {
            let target = format!("http://127.0.0.1:{}/{}", PORT, rel.trim_start_matches('/'));
            if let Ok(url) = Url::parse(&target) {
                let _ = win.navigate(url);
            }
        }
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    let url_str = match relative_url {
        Some(rel) => format!("http://127.0.0.1:{}/{}", PORT, rel.trim_start_matches('/')),
        None => format!("http://127.0.0.1:{}/index.html", PORT),
    };
    let Ok(url) = Url::parse(&url_str) else {
        return;
    };

    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
        .title("Lừa Chill — Healthy Habits in a Digital World (Rust)")
        .inner_size(1120.0, 820.0)
        .min_inner_size(400.0, 680.0)
        .initialization_script(&build_bridge_init_script());

    if let Ok(win) = builder.build() {
        if let Ok(icon) = Image::from_bytes(APP_PNG_BYTES) {
            let _ = win.set_icon(icon);
        }
    }
}

fn show_lock_overlay(app: &AppHandle, decision: BlockDecision) {
    {
        let state = app.state::<AppState>();
        if let Ok(mut guard) = state.current_lock.lock() {
            *guard = Some(decision.clone());
        }
    }

    if let Some(win) = app.get_webview_window("lock-overlay") {
        let _ = win.emit("lc:lockPayload", &decision);
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }

    let Ok(url) = Url::parse(&format!("http://127.0.0.1:{}/__lock-overlay", PORT)) else {
        return;
    };

    let _ = WebviewWindowBuilder::new(app, "lock-overlay", WebviewUrl::External(url))
        .title("Lừa Chill — Đã chạm giới hạn")
        .fullscreen(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .initialization_script(LOCK_INIT_SCRIPT)
        .build();
}

fn dismiss_lock_overlay(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        if let Ok(mut guard) = state.current_lock.lock() {
            *guard = None;
        }
    }
    if let Some(win) = app.get_webview_window("lock-overlay") {
        let _ = win.destroy();
    }
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

// =============================================================================
// TAURI IPC COMMANDS
// =============================================================================
#[tauri::command]
async fn lc_set_policy(
    app: AppHandle,
    state: State<'_, AppState>,
    policy: Policy,
) -> Result<(), String> {
    let should_dismiss = {
        let Ok(mut mon) = state.monitor.lock() else {
            return Ok(());
        };
        mon.set_policy(policy);
        if let Ok(lock_guard) = state.current_lock.lock() {
            if let Some(info) = lock_guard.as_ref() {
                let probe = ActiveProcess {
                    key: info.proc_key.clone(),
                    label: info.app_name.clone(),
                    pid: info.pid,
                };
                !mon.check_process(&probe).blocked
            } else {
                false
            }
        } else {
            false
        }
    };

    if should_dismiss {
        dismiss_lock_overlay(&app);
    }
    refresh_tray(&app);
    Ok(())
}

#[tauri::command]
fn lc_get_usage(state: State<'_, AppState>) -> Option<UsageSnapshot> {
    state
        .monitor
        .lock()
        .ok()
        .map(|mut mon| mon.get_usage_snapshot())
}

#[tauri::command]
async fn lc_get_installed_apps(state: State<'_, AppState>) -> Result<Vec<InstalledApp>, String> {
    let running = platform::scan_running_apps();
    let apps = state
        .monitor
        .lock()
        .map(|mon| mon.get_installed_apps(running))
        .unwrap_or_default();
    Ok(apps)
}

#[tauri::command]
fn lc_get_settings(app: AppHandle) -> DesktopSettings {
    DesktopSettings {
        auto_launch: platform::get_auto_launch(),
        platform: platform::platform_js_name(),
        runtime: "rust",
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
fn lc_set_auto_launch(app: AppHandle, enabled: bool) -> bool {
    let ok = platform::set_auto_launch(enabled);
    refresh_tray(&app);
    ok
}

#[tauri::command]
fn lc_open_auth(url: String) {
    platform::open_external_url(&url);
}

#[tauri::command]
fn lc_consume_auth(state: State<'_, AppState>) -> String {
    state
        .pending_auth
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_default()
}

#[tauri::command]
fn lc_notify(app: AppHandle, payload: NotifyPayload) {
    let title = payload.title.as_deref().unwrap_or("Lừa Chill");
    let body = payload.body.as_deref().unwrap_or("");
    send_notification(&app, title, body);
}

#[tauri::command]
fn lc_get_lock_info(state: State<'_, AppState>) -> Option<BlockDecision> {
    state.current_lock.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
async fn lc_lock_action(
    app: AppHandle,
    state: State<'_, AppState>,
    action: String,
) -> Result<(), String> {
    let info = state.current_lock.lock().ok().and_then(|mut g| g.take());
    dismiss_lock_overlay(&app);
    state
        .last_lock_trigger_ms
        .store(now_ms().saturating_add(2500), Ordering::Relaxed);

    let Some(info) = info else {
        return Ok(());
    };
    if action == "return" {
        platform::minimize_process(&info.proc_key);
        let app_label = if info.app_name.is_empty() {
            info.proc_key.as_str()
        } else {
            info.app_name.as_str()
        };
        let enc = url_encode_component(app_label);
        let reason = if info.reason.is_empty() {
            "screen"
        } else {
            info.reason.as_str()
        };
        let tab = if reason == "bed" { "sleep" } else { "tasks" };
        let rel = format!(
            "module-suc-khoe/health.html?blocked={}&reason={}#{}",
            enc, reason, tab
        );
        create_or_show_main_window(&app, Some(&rel));
    } else {
        platform::close_process_and_show_desktop(&info.proc_key, is_exempt_key);
    }
    Ok(())
}

// =============================================================================
// BACKGROUND MONITOR & REMINDER LOOPS
// =============================================================================
fn spawn_background_loops(app: AppHandle) {
    let monitor_app = app.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(SAMPLE_SEC));
        let state = monitor_app.state::<AppState>();
        if state.is_quitting.load(Ordering::Relaxed) {
            break;
        }
        if platform::get_idle_seconds() >= 60 {
            continue;
        }
        let Some((raw_name, pid)) = platform::get_active_process() else {
            continue;
        };
        let key = norm_key(&raw_name);
        if key.is_empty() {
            continue;
        }
        let proc_info = ActiveProcess {
            label: display_name(&key),
            key,
            pid,
        };

        let decision = {
            let Ok(mut mon) = state.monitor.lock() else {
                continue;
            };
            mon.record_sample(&proc_info, SAMPLE_SEC);
            mon.check_process(&proc_info)
        };

        refresh_tray(&monitor_app);

        if !decision.blocked {
            continue;
        }
        if monitor_app.get_webview_window("lock-overlay").is_some() {
            continue;
        }
        if let Some(main_win) = monitor_app.get_webview_window("main") {
            if main_win.is_focused().unwrap_or(false) {
                continue;
            }
        }
        let now = now_ms();
        let last = state.last_lock_trigger_ms.load(Ordering::Relaxed);
        if now < last.saturating_add(2000) {
            continue;
        }
        state.last_lock_trigger_ms.store(now, Ordering::Relaxed);
        show_lock_overlay(&monitor_app, decision);
    });

    let remind_app = app;
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(30));
        let state = remind_app.state::<AppState>();
        if state.is_quitting.load(Ordering::Relaxed) {
            break;
        }
        let events = {
            let Ok(mut mon) = state.monitor.lock() else {
                continue;
            };
            let Ok(mut rem) = state.reminders.lock() else {
                continue;
            };
            rem.tick(&mut mon)
        };
        for ev in events {
            send_notification(&remind_app, &ev.title, &ev.body);
        }
    });
}

// =============================================================================
// APPLICATION ENTRYPOINT
// =============================================================================
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Single-instance check via localhost server port: if already running, focus existing window & exit.
    if server::notify_running_instance() {
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            lc_set_policy,
            lc_get_usage,
            lc_get_installed_apps,
            lc_get_settings,
            lc_set_auto_launch,
            lc_open_auth,
            lc_consume_auth,
            lc_notify,
            lc_get_lock_info,
            lc_lock_action,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("lua-chill-rust"));

            let state = AppState {
                monitor: Mutex::new(DesktopMonitor::new(data_dir)),
                reminders: Mutex::new(DesktopReminders::new()),
                pending_auth: Mutex::new(None),
                current_lock: Mutex::new(None),
                is_quitting: AtomicBool::new(false),
                notified_tray_once: AtomicBool::new(false),
                last_lock_trigger_ms: AtomicU64::new(0),
            };
            app.manage(state);

            // Start embedded pure-Rust HTTP + OAuth server on 127.0.0.1:45821
            let www_root = resolve_www_root(&handle);
            let auth_handle = handle.clone();
            let focus_handle = handle.clone();
            server::start(
                www_root,
                ServerCallbacks {
                    on_auth: Box::new(move |hash| {
                        let st = auth_handle.state::<AppState>();
                        if let Ok(mut g) = st.pending_auth.lock() {
                            *g = Some(hash.clone());
                        }
                        create_or_show_main_window(&auth_handle, None);
                        if let Some(win) = auth_handle.get_webview_window("main") {
                            let _ = win.emit("lc:authCallback", hash);
                        }
                    }),
                    on_focus: Box::new(move || {
                        create_or_show_main_window(&focus_handle, None);
                    }),
                },
            )
            .expect("failed to start Lừa Chill local HTTP server on 127.0.0.1:45821");

            // Create System Tray
            let init_status = {
                let st = app.state::<AppState>();
                let mut mon = st.monitor.lock().unwrap();
                mon.tray_status_line()
            };
            let tray_menu = build_tray_menu(&handle, &init_status)?;
            let tray_icon = Image::from_bytes(TRAY_PNG_BYTES)
                .or_else(|_| Image::from_bytes(APP_PNG_BYTES))?;

            TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_icon)
                .menu(&tray_menu)
                .tooltip(format!("Lừa Chill — {}", init_status))
                .show_menu_on_left_click(false)
                .on_menu_event(|app_handle, event| match event.id().as_ref() {
                    "open" => create_or_show_main_window(app_handle, None),
                    "timer" => create_or_show_main_window(
                        app_handle,
                        Some("module-suc-khoe/health.html#timer"),
                    ),
                    "remind" => create_or_show_main_window(
                        app_handle,
                        Some("module-suc-khoe/health.html#remind"),
                    ),
                    "auto_launch" => {
                        let next = !platform::get_auto_launch();
                        let _ = platform::set_auto_launch(next);
                        refresh_tray(app_handle);
                    }
                    "quit" => {
                        let st = app_handle.state::<AppState>();
                        st.is_quitting.store(true, Ordering::Relaxed);
                        dismiss_lock_overlay(app_handle);
                        if let Ok(mon) = st.monitor.lock() {
                            mon.flush();
                        }
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        }
                    ) {
                        create_or_show_main_window(tray.app_handle(), None);
                    }
                })
                .build(app)?;

            // Open main Lừa Chill window
            create_or_show_main_window(&handle, None);

            // Start 10s monitor & 30s reminders threads
            spawn_background_loops(handle);

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<AppState>();
                if window.label() == "lock-overlay" {
                    let locked = state
                        .current_lock
                        .lock()
                        .map(|g| g.is_some())
                        .unwrap_or(false);
                    if locked && !state.is_quitting.load(Ordering::Relaxed) {
                        api.prevent_close();
                    }
                } else if window.label() == "main" && !state.is_quitting.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = window.hide();
                    if !state.notified_tray_once.swap(true, Ordering::Relaxed) {
                        send_notification(
                            app,
                            "Lừa Chill đang chạy nền 🌿",
                            "Ứng dụng thu nhỏ vào khay hệ thống để tiếp tục đo màn hình & nhắc hẹn.",
                        );
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Lừa Chill Rust desktop app");
}
