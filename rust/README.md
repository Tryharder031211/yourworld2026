# Lừa Chill — Native Rust Edition (Tauri v2 • Desktop + Mobile)

Phiên bản **Rust thuần** của **Lừa Chill** trên **5 nền tảng** từ 1 thư mục `rust/` duy nhất:
- **Desktop:** Windows (`.exe`/`.msi`), macOS (`.dmg`), Linux (`.AppImage`/`.deb`) — ~8–15 MB thay vì ~180 MB của Electron
- **Mobile:** Android (`.apk`) & iOS (`.ipa` unsigned) qua Tauri v2 Mobile

## So sánh nhanh giữa bản Rust và bản Native Mobile riêng

| Nền tảng | Bản Rust (`rust/`) | Bản Native riêng |
| :--- | :--- | :--- |
| **Windows / macOS / Linux** | Đo & chặn app thật 3 chế độ (Win32 FFI / osascript / xdotool), System Tray, Lock Overlay toàn màn hình, nhắc hẹn, OAuth | `desktop/` (Electron ~180 MB) |
| **Android** | Full app + Rust policy/reminders + thông báo gốc + OAuth trình duyệt (`build-rust-mobile.yml`) | `android/` (Kotlin) — **khuyên dùng nếu cần khóa cứng app hệ thống** (`UsageStats` + `AccessibilityService` + `Draw Over Other Apps`) |
| **iOS** | Full app + Rust policy/reminders + thông báo gốc + OAuth trình duyệt (`build-rust-mobile.yml`) | `ios/` (SwiftUI) — tính năng tương đương (do sandbox Apple) |

## Kiến trúc Rust (`rust/src/`)

| File | Chức năng |
| :--- | :--- |
| `src/main.rs` | Điểm khởi chạy nhị phân desktop (`windows_subsystem = "windows"`) |
| `src/lib.rs` | Runtime Tauri v2 đa nền tảng (`#[cfg(desktop)]` cho Tray/Overlay/HTTP server + `#[cfg(mobile)]` cho Android/iOS WebView), 10 lệnh IPC |
| `src/platform.rs` | Win32 FFI gốc (`windows-sys`), macOS (`ioreg`/`osascript`/LaunchAgent), Linux (`xprintidle`/`xdotool`/`wmctrl`/`/proc`/XDG) và mobile stub an toàn |
| `src/monitor.rs` | Bộ đếm thời gian màn hình & 3 chế độ chặn (`lockdown`, `apps`, `groups`) + khóa ngủ 8h + unit test |
| `src/reminders.rs` | Bộ nhắc hẹn thông minh 5 mốc chạy nền + unit test |
| `src/server.rs` | Máy chủ HTTP thuần Rust (`127.0.0.1:45821`, desktop) phục vụ app, OAuth callback, Lock Overlay và khóa phiên duy nhất |

## Chạy thử & Build trên máy cá nhân

```bash
cd rust

# 1. Chạy unit test Rust
cargo test

# 2. Chạy Desktop chế độ phát triển
cargo run

# 3. Đóng gói Desktop (Windows: .\sync-web.ps1 | macOS/Linux: ./sync-web.sh)
npx --yes @tauri-apps/cli@2 build

# 4. Build Mobile Android (cần Android SDK + NDK_HOME + target aarch64-linux-android)
./sync-web.sh
npx --yes @tauri-apps/cli@2 android init --ci
npx --yes @tauri-apps/cli@2 android build --apk --debug

# 5. Build Mobile iOS (trên macOS + Xcode + target aarch64-apple-ios)
./sync-web.sh
npx --yes @tauri-apps/cli@2 ios init --ci
npx --yes @tauri-apps/cli@2 ios build
```

## Build tự động trên GitHub Actions

Upload cả 2 file workflow vào `.github/workflows/` trên GitHub:
- `.github/workflows/build-rust.yml` → **Windows (`.exe`/`.msi`), macOS (`.dmg`), Linux (`.AppImage`/`.deb`)**
- `.github/workflows/build-rust-mobile.yml` → **Android (`.apk`) & iOS (`.ipa`)**
