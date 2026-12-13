//! Pure-Rust Screen-Time Tracker & Exclusive 3-Mode App Blocker Engine for Lừa Chill.
//!
//! Supports:
//! 1. `lockdown` — Daily total screen-time limit (allows up to 3 emergency apps).
//! 2. `apps`     — Per-app independent minute limits (no daily total cap).
//! 3. `groups`   — App-group shared minute pools (no daily total cap).
//! Plus 8-hour Bedtime Lock (`bed` → `wake`) respecting user timezone/manual clock offset.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Local, Timelike};
use serde::{Deserialize, Serialize};

/// System processes that must never be tracked or blocked.
const SYSTEM_EXEMPT: &[&str] = &[
    "lua chill",
    "luachill",
    "lua-chill-rust",
    "lua_chill_rust",
    "electron",
    "explorer",
    "searchhost",
    "searchapp",
    "shellexperiencehost",
    "startmenuexperiencehost",
    "lockapp",
    "logonui",
    "taskmgr",
    "systemsettings",
    "applicationframehost",
    "dwm",
    "ctfmon",
    "textinputhost",
    "csrss",
    "winlogon",
    "svchost",
    "idle",
    "sihost",
    "runtimebroker",
    "smartscreen",
    "consent",
    "powershell",
    "cmd",
    "finder",
    "dock",
    "systemuiserver",
    "loginwindow",
    "windowserver",
    "controlcenter",
    "spotlight",
    "notificationcenter",
    "universalcontrol",
    "gnome-shell",
    "plasmashell",
    "kwin_x11",
    "kwin_wayland",
    "mutter",
    "xfwm4",
    "xfce4-panel",
    "cinnamon",
    "mate-panel",
    "sway",
    "hyprland",
    "i3",
    "openbox",
    "waybar",
    "rofi",
    "wofi",
    "gnome-screensaver",
    "xscreensaver",
    "xorg",
    "xwayland",
];

/// Popular desktop applications (Windows / macOS / Linux) with friendly labels.
const KNOWN_APPS: &[(&str, &str)] = &[
    ("chrome", "Google Chrome"),
    ("google chrome", "Google Chrome"),
    ("chromium", "Chromium"),
    ("chromium-browser", "Chromium"),
    ("msedge", "Microsoft Edge"),
    ("safari", "Safari"),
    ("firefox", "Mozilla Firefox"),
    ("firefox-esr", "Mozilla Firefox"),
    ("brave", "Brave Browser"),
    ("brave browser", "Brave Browser"),
    ("opera", "Opera"),
    ("coccoc", "Cốc Cốc"),
    ("discord", "Discord"),
    ("zalo", "Zalo PC"),
    ("telegram", "Telegram"),
    ("telegram-desktop", "Telegram"),
    ("messenger", "Messenger"),
    ("messages", "Messages (Tin nhắn)"),
    ("facetime", "FaceTime"),
    ("spotify", "Spotify"),
    ("music", "Apple Music"),
    ("tv", "Apple TV"),
    ("steam", "Steam"),
    ("steamwebhelper", "Steam"),
    ("epicgameslauncher", "Epic Games"),
    ("lutris", "Lutris"),
    ("heroic", "Heroic Games"),
    ("bottles", "Bottles"),
    ("leagueclientux", "Liên Minh Huyền Thoại"),
    ("league of legends", "Liên Minh Huyền Thoại"),
    ("valorant-win64-shipping", "VALORANT"),
    ("riotclientux", "Riot Client"),
    ("robloxplayerbeta", "Roblox"),
    ("genshinimpact", "Genshin Impact"),
    ("minecraft", "Minecraft"),
    ("javaw", "Minecraft / Java"),
    ("cs2", "Counter-Strike 2"),
    ("dota2", "Dota 2"),
    ("code", "Visual Studio Code"),
    ("xcode", "Xcode"),
    ("notion", "Notion"),
    ("obsidian", "Obsidian"),
    ("notes", "Notes (Ghi chú)"),
    ("mail", "Mail"),
    ("winword", "Microsoft Word"),
    ("excel", "Microsoft Excel"),
    ("powerpnt", "PowerPoint"),
    ("teams", "Microsoft Teams"),
    ("zoom", "Zoom"),
    ("vlc", "VLC Media Player"),
    ("obs64", "OBS Studio"),
    ("obs", "OBS Studio"),
    ("capcut", "CapCut"),
    ("photoshop", "Adobe Photoshop"),
    ("gimp", "GIMP"),
    ("blender", "Blender"),
];

pub fn norm_key(name: &str) -> String {
    let s = name.trim().to_ascii_lowercase();
    s.strip_suffix(".exe").unwrap_or(&s).to_string()
}

pub fn display_name(proc_key: &str) -> String {
    let k = norm_key(proc_key);
    for (known_k, label) in KNOWN_APPS {
        if *known_k == k {
            return (*label).to_string();
        }
    }
    let trimmed = proc_key.trim();
    if trimmed.is_empty() {
        k
    } else {
        trimmed.to_string()
    }
}

pub fn hm_to_hours(hm: &str) -> f64 {
    let mut parts = hm.split(':');
    let h: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(7.0);
    let m: f64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    h + m / 60.0
}

pub fn is_exempt_key(proc_key: &str) -> bool {
    let k = norm_key(proc_key);
    if k.is_empty() {
        return true;
    }
    if k.contains("luachill") || k.contains("lua chill") || k.contains("lua-chill") {
        return true;
    }
    SYSTEM_EXEMPT.contains(&k.as_str())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppGroup {
    pub id: String,
    pub name: String,
    pub limit: u64,
    pub pkgs: Vec<String>,
}

impl Default for AppGroup {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            limit: 30,
            pkgs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RemindersConfig {
    pub enabled: bool,
    pub quests: bool,
    pub quest_time: String,
    pub quest_time2: String,
    pub checkin: bool,
    pub bed: bool,
    pub bed_lead: u64,
    pub wake: bool,
    pub limit_warn: bool,
    pub limit_lead: u64,
}

impl Default for RemindersConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            quests: true,
            quest_time: "10:00".to_string(),
            quest_time2: "17:00".to_string(),
            checkin: true,
            bed: true,
            bed_lead: 15,
            wake: true,
            limit_warn: true,
            limit_lead: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Policy {
    pub limit: u64,
    pub extra: u64,
    pub used_floor: u64,
    pub screen_locked: bool,
    pub bed: String,
    pub wake: String,
    pub broken_night: Option<String>,
    pub day: Option<String>,
    pub offset: i64,
    pub block_mode: String,
    pub blocked_pkgs: Vec<String>,
    pub app_limits: HashMap<String, u64>,
    pub emergency_pkgs: Vec<String>,
    pub groups: Vec<AppGroup>,
    pub reminders: RemindersConfig,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            limit: 120,
            extra: 0,
            used_floor: 0,
            screen_locked: false,
            bed: "23:00".to_string(),
            wake: "07:00".to_string(),
            broken_night: None,
            day: None,
            offset: 0,
            block_mode: "apps".to_string(),
            blocked_pkgs: Vec::new(),
            app_limits: HashMap::new(),
            emergency_pkgs: Vec::new(),
            groups: Vec::new(),
            reminders: RemindersConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageState {
    pub day: String,
    pub total_sec: u64,
    pub sec_map: HashMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    pub day: String,
    pub total_minutes: u64,
    pub minutes: u64,
    pub per_pkg_minutes: BTreeMap<String, u64>,
    pub apps: BTreeMap<String, u64>,
    pub all_apps: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    pub pkg: String,
    pub name: String,
    pub running: bool,
}

#[derive(Debug, Clone)]
pub struct ActiveProcess {
    pub key: String,
    pub label: String,
    pub pid: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDecision {
    pub blocked: bool,
    pub reason: String,
    pub app_name: String,
    pub proc_key: String,
    pub pid: u32,
    pub title: String,
    pub detail: String,
}

impl BlockDecision {
    pub fn allow() -> Self {
        Self {
            blocked: false,
            reason: String::new(),
            app_name: String::new(),
            proc_key: String::new(),
            pid: 0,
            title: String::new(),
            detail: String::new(),
        }
    }
}

pub struct DesktopMonitor {
    data_dir: PathBuf,
    usage_path: PathBuf,
    policy_path: PathBuf,
    pub policy: Policy,
    pub state: UsageState,
    save_tick: u32,
}

impl DesktopMonitor {
    pub fn new(data_dir: PathBuf) -> Self {
        let usage_path = data_dir.join("usage-v2.json");
        let policy_path = data_dir.join("policy-v2.json");
        let policy: Policy = Self::load_json(&policy_path).unwrap_or_default();
        let state: UsageState = Self::load_json(&usage_path).unwrap_or_default();
        Self {
            data_dir,
            usage_path,
            policy_path,
            policy,
            state,
            save_tick: 0,
        }
    }

    fn load_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
        let content = fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    fn save_json<T: Serialize>(&self, path: &Path, val: &T) {
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(json) = serde_json::to_string_pretty(val) {
            let _ = fs::write(path, json);
        }
    }

    pub fn set_policy(&mut self, next: Policy) {
        self.policy = next;
        self.save_json(&self.policy_path, &self.policy);
    }

    pub fn now_local(&self) -> DateTime<Local> {
        Local::now() + Duration::milliseconds(self.policy.offset)
    }

    pub fn day_key(&self) -> String {
        self.day_key_at(self.now_local())
    }

    pub fn day_key_at(&self, now: DateTime<Local>) -> String {
        let wake_ms = (hm_to_hours(&self.policy.wake) * 3_600_000.0).round() as i64;
        let shifted = now - Duration::milliseconds(wake_ms);
        shifted.format("%Y-%m-%d").to_string()
    }

    pub fn is_bedtime(&self) -> bool {
        self.is_bedtime_at(self.now_local())
    }

    pub fn is_bedtime_at(&self, now: DateTime<Local>) -> bool {
        let h = now.hour() as f64 + now.minute() as f64 / 60.0;
        let b = hm_to_hours(&self.policy.bed);
        let w = hm_to_hours(&self.policy.wake);
        if b > w {
            h >= b || h < w
        } else {
            h >= b && h < w
        }
    }

    fn ensure_day(&mut self, now: DateTime<Local>) {
        let dk = self.day_key_at(now);
        if self.state.day != dk {
            self.state = UsageState {
                day: dk,
                total_sec: 0,
                sec_map: HashMap::new(),
            };
            self.save_json(&self.usage_path, &self.state);
        }
    }

    pub fn is_exempt(&self, proc_key: &str, pid: u32) -> bool {
        if pid != 0 && pid == std::process::id() {
            return true;
        }
        is_exempt_key(proc_key)
    }

    pub fn record_sample(&mut self, proc_info: &ActiveProcess, interval_sec: u64) {
        let now = self.now_local();
        self.ensure_day(now);
        if self.is_exempt(&proc_info.key, proc_info.pid) {
            return;
        }
        self.state.total_sec = self.state.total_sec.saturating_add(interval_sec);
        let entry = self.state.sec_map.entry(proc_info.key.clone()).or_insert(0);
        *entry = entry.saturating_add(interval_sec);
        self.save_tick = self.save_tick.wrapping_add(1);
        if self.save_tick % 3 == 0 {
            self.save_json(&self.usage_path, &self.state);
        }
    }

    pub fn flush(&self) {
        self.save_json(&self.usage_path, &self.state);
    }

    pub fn get_installed_apps(&self, running_raw: Vec<String>) -> Vec<InstalledApp> {
        let mut map: HashMap<String, InstalledApp> = HashMap::new();
        for raw in running_raw {
            let k = norm_key(&raw);
            if k.is_empty() || is_exempt_key(&k) {
                continue;
            }
            map.insert(
                k.clone(),
                InstalledApp {
                    name: display_name(&k),
                    pkg: k,
                    running: true,
                },
            );
        }
        for (known_k, label) in KNOWN_APPS {
            if is_exempt_key(known_k) {
                continue;
            }
            map.entry((*known_k).to_string()).or_insert_with(|| InstalledApp {
                pkg: (*known_k).to_string(),
                name: (*label).to_string(),
                running: false,
            });
        }
        let mut list: Vec<InstalledApp> = map.into_values().collect();
        list.sort_by(|a, b| {
            b.running
                .cmp(&a.running)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list
    }

    pub fn get_usage_snapshot(&mut self) -> UsageSnapshot {
        let now = self.now_local();
        self.get_usage_snapshot_at(now)
    }

    pub fn get_usage_snapshot_at(&mut self, now: DateTime<Local>) -> UsageSnapshot {
        self.ensure_day(now);
        let mode = if self.policy.block_mode.is_empty() {
            "apps"
        } else {
            self.policy.block_mode.as_str()
        };

        let tracked: HashSet<String> = if mode == "groups" {
            self.policy
                .groups
                .iter()
                .flat_map(|g| g.pkgs.iter().map(|p| norm_key(p)))
                .collect()
        } else {
            self.policy
                .blocked_pkgs
                .iter()
                .map(|p| norm_key(p))
                .collect()
        };

        let mut per_pkg_minutes = BTreeMap::new();
        let mut all_apps = BTreeMap::new();
        let mut apps = BTreeMap::new();
        let mut tracked_sec: u64 = 0;

        for (k, sec) in &self.state.sec_map {
            let mins = sec / 60;
            if tracked.contains(k) {
                tracked_sec = tracked_sec.saturating_add(*sec);
            }
            if mins > 0 {
                per_pkg_minutes.insert(k.clone(), mins);
                let lbl = display_name(k);
                *all_apps.entry(lbl.clone()).or_insert(0) += mins;
                if tracked.contains(k) {
                    *apps.entry(lbl).or_insert(0) += mins;
                }
            }
        }

        let total_minutes = self.state.total_sec / 60;
        let tracked_minutes = if mode == "lockdown" {
            total_minutes
        } else {
            tracked_sec / 60
        };

        UsageSnapshot {
            day: self.state.day.clone(),
            total_minutes,
            minutes: tracked_minutes,
            per_pkg_minutes,
            apps: if mode == "lockdown" {
                all_apps.clone()
            } else {
                apps
            },
            all_apps,
        }
    }

    /// Evaluates whether an active process must be blocked under the currently active 1-of-3 mode.
    pub fn check_process(&mut self, proc_info: &ActiveProcess) -> BlockDecision {
        self.check_process_at(proc_info, self.now_local())
    }

    pub fn check_process_at(
        &mut self,
        proc_info: &ActiveProcess,
        now: DateTime<Local>,
    ) -> BlockDecision {
        if self.is_exempt(&proc_info.key, proc_info.pid) {
            return BlockDecision::allow();
        }
        self.ensure_day(now);
        let u = self.get_usage_snapshot_at(now);
        let p = &self.policy;
        let day = self.day_key_at(now);
        let bed = self.is_bedtime_at(now) && p.broken_night.as_deref() != Some(day.as_str());
        let extra = p.extra;
        let mode = if p.block_mode.is_empty() {
            "apps"
        } else {
            p.block_mode.as_str()
        };
        let label = if proc_info.label.is_empty() {
            display_name(&proc_info.key)
        } else {
            proc_info.label.clone()
        };
        let pkg_mins = *u.per_pkg_minutes.get(&proc_info.key).unwrap_or(&0);

        if mode == "lockdown" {
            let em: HashSet<String> = p
                .emergency_pkgs
                .iter()
                .take(3)
                .map(|s| norm_key(s))
                .collect();
            if em.contains(&proc_info.key) {
                return BlockDecision::allow();
            }
            let base_lim = if p.limit == 0 { 120 } else { p.limit };
            let lim = base_lim + extra;
            let floor = if p.day.as_deref() == Some(day.as_str()) {
                p.used_floor
            } else {
                0
            };
            let used_total = u.total_minutes.max(floor);
            let daily_out =
                (p.screen_locked && p.day.as_deref() == Some(day.as_str())) || used_total >= lim;

            if bed {
                return BlockDecision {
                    blocked: true,
                    reason: "bed".to_string(),
                    app_name: label.clone(),
                    proc_key: proc_info.key.clone(),
                    pid: proc_info.pid,
                    title: format!("{} đang bị khóa giờ ngủ", label),
                    detail: format!(
                        "Đang trong 8 tiếng giờ ngủ ({} → {}). Chế độ Khóa toàn bộ hằng ngày chỉ mở tối đa 3 app khẩn cấp.",
                        p.bed, p.wake
                    ),
                };
            }
            if daily_out {
                return BlockDecision {
                    blocked: true,
                    reason: "screen".to_string(),
                    app_name: label,
                    proc_key: proc_info.key.clone(),
                    pid: proc_info.pid,
                    title: "Đã chạm giới hạn hằng ngày!".to_string(),
                    detail: format!(
                        "Bạn đã dùng {}/{} phút hôm nay. Chế độ Khóa toàn bộ hằng ngày chỉ cho phép 3 ứng dụng khẩn cấp.",
                        used_total, lim
                    ),
                };
            }
            return BlockDecision::allow();
        }

        if mode == "groups" {
            let grp = p.groups.iter().find(|g| {
                g.pkgs
                    .iter()
                    .any(|pk| norm_key(pk) == proc_info.key)
            });
            let Some(grp) = grp else {
                return BlockDecision::allow();
            };
            let g_lim = (if grp.limit == 0 { 30 } else { grp.limit }) + extra;
            let g_mins: u64 = grp
                .pkgs
                .iter()
                .map(|pk| *u.per_pkg_minutes.get(&norm_key(pk)).unwrap_or(&0))
                .sum();
            if bed {
                return BlockDecision {
                    blocked: true,
                    reason: "bed".to_string(),
                    app_name: label.clone(),
                    proc_key: proc_info.key.clone(),
                    pid: proc_info.pid,
                    title: format!("{} bị khóa giờ ngủ", label),
                    detail: format!(
                        "Đang trong giờ ngủ ({} → {}). Hãy tắt máy nghỉ ngơi nhé!",
                        p.bed, p.wake
                    ),
                };
            }
            if g_mins >= g_lim {
                return BlockDecision {
                    blocked: true,
                    reason: "screen".to_string(),
                    app_name: label,
                    proc_key: proc_info.key.clone(),
                    pid: proc_info.pid,
                    title: format!("Nhóm \"{}\" đã hết giờ!", grp.name),
                    detail: format!(
                        "Nhóm \"{}\" đã dùng {}/{} phút hôm nay.",
                        grp.name, g_mins, g_lim
                    ),
                };
            }
            return BlockDecision::allow();
        }

        // Default mode: "apps" — independent per-app minute cap
        let is_tracked = p
            .blocked_pkgs
            .iter()
            .any(|pk| norm_key(pk) == proc_info.key);
        if !is_tracked {
            return BlockDecision::allow();
        }
        let base_lim = p
            .app_limits
            .get(&proc_info.key)
            .copied()
            .filter(|&v| v > 0)
            .unwrap_or(30);
        let app_lim = base_lim + extra;
        if bed {
            return BlockDecision {
                blocked: true,
                reason: "bed".to_string(),
                app_name: label.clone(),
                proc_key: proc_info.key.clone(),
                pid: proc_info.pid,
                title: format!("{} bị khóa giờ ngủ", label),
                detail: format!("Đang trong 8 tiếng giờ ngủ ({} → {}).", p.bed, p.wake),
            };
        }
        if pkg_mins >= app_lim {
            return BlockDecision {
                blocked: true,
                reason: "screen".to_string(),
                app_name: label.clone(),
                proc_key: proc_info.key.clone(),
                pid: proc_info.pid,
                title: format!("{} đã hết giới hạn riêng!", label),
                detail: format!(
                    "Bạn đã dùng {} {}/{} phút hôm nay.",
                    label, pkg_mins, app_lim
                ),
            };
        }
        BlockDecision::allow()
    }

    pub fn tray_status_line(&mut self) -> String {
        let u = self.get_usage_snapshot();
        let mode = self.policy.block_mode.as_str();
        let lim = self.policy.limit + self.policy.extra;
        match mode {
            "lockdown" => format!("Khóa hằng ngày: {}p / {}p", u.total_minutes, lim),
            "groups" => format!(
                "Theo nhóm ({} nhóm) • Toàn máy {}p",
                self.policy.groups.len(),
                u.total_minutes
            ),
            _ => format!(
                "Từng app ({} app) • Toàn máy {}p",
                self.policy.blocked_pkgs.len(),
                u.total_minutes
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "luachill_rust_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn daytime() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 6, 15, 14, 0, 0).unwrap()
    }

    fn nighttime() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 6, 15, 23, 30, 0).unwrap()
    }

    #[test]
    fn normalizes_keys_and_known_names() {
        assert_eq!(norm_key("  Chrome.EXE "), "chrome");
        assert_eq!(display_name("discord.exe"), "Discord");
        assert!(is_exempt_key("explorer.exe"));
        assert!(is_exempt_key("lua-chill-rust"));
        assert!(!is_exempt_key("steam"));
    }

    #[test]
    fn lockdown_blocks_non_emergency_and_allows_emergency() {
        let dir = temp_dir("lockdown");
        let mut mon = DesktopMonitor::new(dir.clone());
        let mut p = Policy::default();
        p.block_mode = "lockdown".to_string();
        p.limit = 60;
        p.emergency_pkgs = vec!["zalo".to_string()];
        mon.set_policy(p);

        let now = daytime();
        mon.ensure_day(now);
        mon.state.total_sec = 60 * 60;

        let steam = ActiveProcess {
            key: "steam".into(),
            label: "Steam".into(),
            pid: 0,
        };
        let zalo = ActiveProcess {
            key: "zalo".into(),
            label: "Zalo PC".into(),
            pid: 0,
        };

        assert!(mon.check_process_at(&steam, now).blocked);
        assert!(!mon.check_process_at(&zalo, now).blocked);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apps_mode_enforces_independent_per_app_cap() {
        let dir = temp_dir("apps");
        let mut mon = DesktopMonitor::new(dir.clone());
        let mut p = Policy::default();
        p.block_mode = "apps".to_string();
        p.limit = 10; // Ignored in apps mode!
        p.blocked_pkgs = vec!["discord".into(), "steam".into()];
        p.app_limits.insert("discord".into(), 20);
        p.app_limits.insert("steam".into(), 45);
        mon.set_policy(p);

        let now = daytime();
        mon.ensure_day(now);
        mon.state.total_sec = 100 * 60;
        mon.state.sec_map.insert("discord".into(), 25 * 60);
        mon.state.sec_map.insert("steam".into(), 15 * 60);

        let discord = ActiveProcess {
            key: "discord".into(),
            label: "Discord".into(),
            pid: 0,
        };
        let steam = ActiveProcess {
            key: "steam".into(),
            label: "Steam".into(),
            pid: 0,
        };

        assert!(mon.check_process_at(&discord, now).blocked);
        assert!(!mon.check_process_at(&steam, now).blocked);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn groups_mode_pools_minutes_and_bedtime_locks_tracked_apps() {
        let dir = temp_dir("groups");
        let mut mon = DesktopMonitor::new(dir.clone());
        let mut p = Policy::default();
        p.block_mode = "groups".to_string();
        p.bed = "23:00".into();
        p.wake = "07:00".into();
        p.groups = vec![AppGroup {
            id: "g1".into(),
            name: "Games".into(),
            limit: 30,
            pkgs: vec!["steam".into(), "cs2".into()],
        }];
        mon.set_policy(p);

        let now = daytime();
        mon.ensure_day(now);
        mon.state.sec_map.insert("steam".into(), 18 * 60);
        mon.state.sec_map.insert("cs2".into(), 12 * 60);

        let cs2 = ActiveProcess {
            key: "cs2".into(),
            label: "Counter-Strike 2".into(),
            pid: 0,
        };
        let code = ActiveProcess {
            key: "code".into(),
            label: "VS Code".into(),
            pid: 0,
        };

        assert!(mon.check_process_at(&cs2, now).blocked);
        assert!(!mon.check_process_at(&code, now).blocked);

        // Bedtime lock triggers with reason "bed" even if usage is 0
        mon.state.sec_map.clear();
        let night_dec = mon.check_process_at(&cs2, nighttime());
        assert!(night_dec.blocked);
        assert_eq!(night_dec.reason, "bed");
        let _ = fs::remove_dir_all(&dir);
    }
}
