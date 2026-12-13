//! Pure-Rust Background Smart Reminders Engine for Lừa Chill.
//! Fires at most once per day per trigger for:
//! - Morning & afternoon real-life quests
//! - Wake-up greeting & 8h morning check-in window
//! - Bedtime lead warning & bedtime lock activation
//! - Near screen-limit warnings across all 3 lock modes (`lockdown`, `groups`, `apps`)

use std::collections::HashSet;

use chrono::{DateTime, Local, Timelike};

use crate::monitor::{display_name, hm_to_hours, norm_key, DesktopMonitor};

#[derive(Debug, Clone)]
pub struct ReminderEvent {
    pub title: String,
    pub body: String,
    pub tab: String,
}

#[derive(Default)]
pub struct DesktopReminders {
    fired: HashSet<String>,
}

impl DesktopReminders {
    pub fn new() -> Self {
        Self {
            fired: HashSet::new(),
        }
    }

    fn try_fire(
        &mut self,
        out: &mut Vec<ReminderEvent>,
        day: &str,
        key: &str,
        title: impl Into<String>,
        body: impl Into<String>,
        tab: &str,
    ) {
        let full = format!("{}|{}", day, key);
        if self.fired.contains(&full) {
            return;
        }
        let prefix = format!("{}|", day);
        self.fired.retain(|k| k.starts_with(&prefix));
        self.fired.insert(full);
        out.push(ReminderEvent {
            title: title.into(),
            body: body.into(),
            tab: tab.to_string(),
        });
    }

    pub fn tick(&mut self, monitor: &mut DesktopMonitor) -> Vec<ReminderEvent> {
        let now = monitor.now_local();
        self.tick_at(monitor, now)
    }

    pub fn tick_at(
        &mut self,
        monitor: &mut DesktopMonitor,
        now: DateTime<Local>,
    ) -> Vec<ReminderEvent> {
        let mut out = Vec::new();
        if !monitor.policy.reminders.enabled {
            return out;
        }

        let day = monitor.day_key_at(now);
        let bed_now = monitor.is_bedtime_at(now);
        let usage = monitor.get_usage_snapshot_at(now);
        let p = monitor.policy.clone();
        let r = &p.reminders;

        let h = now.hour() as f64 + now.minute() as f64 / 60.0;
        let hm_now = format!("{:02}:{:02}", now.hour(), now.minute());
        let bed_h = hm_to_hours(&p.bed);
        let wake_h = hm_to_hours(&p.wake);
        let to_bed_min = ((((bed_h - h) + 24.0) % 24.0) * 60.0).round() as i64;
        let since_wake_h = ((h - wake_h) + 24.0) % 24.0;

        if r.quests {
            if !r.quest_time.is_empty() && hm_now == r.quest_time {
                self.try_fire(
                    &mut out,
                    &day,
                    "quest1",
                    "Nhắc nhiệm vụ đời thực ✅",
                    "Uống nước, vận động, chạm cỏ để nhận Gem trên Lừa Chill nhé!",
                    "tasks",
                );
            }
            if !r.quest_time2.is_empty() && hm_now == r.quest_time2 {
                self.try_fire(
                    &mut out,
                    &day,
                    "quest2",
                    "Nhắc nhiệm vụ buổi chiều 🌿",
                    "Hoàn thành nốt các Quest đời thực hôm nay nhé!",
                    "tasks",
                );
            }
        }

        if r.wake && !bed_now && since_wake_h <= 0.2 {
            self.try_fire(
                &mut out,
                &day,
                "wake",
                "Chào buổi sáng! ☀️",
                format!("Đã {} — dậy uống nước và chào ngày mới nào!", p.wake),
                "sleep",
            );
        }

        if r.checkin && !bed_now && (0.2..=0.6).contains(&since_wake_h) {
            self.try_fire(
                &mut out,
                &day,
                "checkin",
                "Nhớ điểm danh buổi sáng 📅",
                "Cửa sổ điểm danh 8 tiếng đã mở — vào trong 60 phút đầu nhận thêm +15 Gem!",
                "sleep",
            );
        }

        if r.bed {
            let lead = if r.bed_lead == 0 { 15 } else { r.bed_lead } as i64;
            if to_bed_min > 0 && to_bed_min <= lead {
                self.try_fire(
                    &mut out,
                    &day,
                    "bedLead",
                    "Sắp đến giờ ngủ 🌙",
                    format!(
                        "Còn {} phút nữa tới {}. Chuẩn bị cất máy ngủ đủ 8 tiếng nhé!",
                        to_bed_min, p.bed
                    ),
                    "sleep",
                );
            }
            if bed_now && p.broken_night.as_deref() != Some(day.as_str()) {
                self.try_fire(
                    &mut out,
                    &day,
                    "bedNow",
                    "Đến giờ đi ngủ rồi 🌙",
                    format!(
                        "Đã {}! Khóa giờ ngủ 8 tiếng đã kích hoạt đến {}.",
                        p.bed, p.wake
                    ),
                    "sleep",
                );
            }
        }

        if r.limit_warn {
            let lead = if r.limit_lead == 0 { 10 } else { r.limit_lead };
            let extra = p.extra;
            match p.block_mode.as_str() {
                "lockdown" => {
                    let lim = (if p.limit == 0 { 120 } else { p.limit }) + extra;
                    if lim > usage.total_minutes {
                        let left = lim - usage.total_minutes;
                        if left >= 1 && left <= lead {
                            self.try_fire(
                                &mut out,
                                &day,
                                "limitWarn",
                                "Sắp chạm giới hạn hằng ngày ⏳",
                                format!("Chỉ còn {} phút trước khi bật Khóa toàn bộ trên PC!", left),
                                "timer",
                            );
                        }
                    }
                }
                "groups" => {
                    for g in &p.groups {
                        let g_used: u64 = g
                            .pkgs
                            .iter()
                            .map(|pk| *usage.per_pkg_minutes.get(&norm_key(pk)).unwrap_or(&0))
                            .sum();
                        let g_lim = (if g.limit == 0 { 30 } else { g.limit }) + extra;
                        if g_lim > g_used {
                            let left = g_lim - g_used;
                            if left >= 1 && left <= lead {
                                self.try_fire(
                                    &mut out,
                                    &day,
                                    &format!("grp_{}", g.id),
                                    format!("Nhóm \"{}\" sắp hết giờ ⏳", g.name),
                                    format!("Chỉ còn {} phút cho nhóm {} hôm nay.", left, g.name),
                                    "timer",
                                );
                            }
                        }
                    }
                }
                _ => {
                    for raw_pkg in &p.blocked_pkgs {
                        let k = norm_key(raw_pkg);
                        let a_lim = p
                            .app_limits
                            .get(&k)
                            .copied()
                            .filter(|&v| v > 0)
                            .unwrap_or(30)
                            + extra;
                        let used = *usage.per_pkg_minutes.get(&k).unwrap_or(&0);
                        if a_lim > used {
                            let left = a_lim - used;
                            if left >= 1 && left <= lead {
                                let nm = display_name(&k);
                                self.try_fire(
                                    &mut out,
                                    &day,
                                    &format!("app_{}", k),
                                    format!("{} sắp hết giờ riêng ⏳", nm),
                                    format!("Chỉ còn {} phút cho {} hôm nay.", left, nm),
                                    "timer",
                                );
                            }
                        }
                    }
                }
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::Policy;
    use chrono::TimeZone;

    #[test]
    fn fires_quest_and_deduplicates_same_day() {
        let dir = std::env::temp_dir().join(format!("luachill_rem_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut mon = DesktopMonitor::new(dir.clone());
        let mut p = Policy::default();
        p.reminders.quest_time = "10:00".into();
        mon.set_policy(p);

        let mut rem = DesktopReminders::new();
        let t = Local.with_ymd_and_hms(2026, 6, 15, 10, 0, 0).unwrap();

        let first = rem.tick_at(&mut mon, t);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].tab, "tasks");

        // Second tick on same day does not duplicate
        let second = rem.tick_at(&mut mon, t);
        assert!(second.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
