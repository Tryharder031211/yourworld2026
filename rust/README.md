# Lừa Chill — Native Rust Edition (Tauri v2)

Phiên bản **Rust thuần** của ứng dụng Desktop **Lừa Chill** (Windows • macOS • Linux), thay thế hoàn toàn Node.js/Electron bằng bộ máy hệ thống viết bằng Rust + Tauri v2 (~8–15 MB thay vì ~180 MB của Electron, tiêu thụ RAM thấp hơn ~5×).

## Kiến trúc Rust (`rust/src/`)

| File | Chức năng |
| :--- | :--- |
| `src/main.rs` | Điểm khởi chạy nhị phân (`windows_subsystem = "windows"` ở bản release) |
| `src/lib.rs` | Runtime Tauri v2, System Tray động, cửa sổ chính + Lock Overlay toàn màn hình, cầu nối `window.LuaChillDesktop` & `window.LuaChillLock`, 10 lệnh IPC |
| `src/platform.rs` | Tích hợp OS gốc: **Windows Win32 FFI (`windows-sys`)** đo cửa sổ foreground, idle time, danh sách app đang mở, thu nhỏ/đóng cửa sổ & Registry Autostart (không cần gọi PowerShell mỗi 10s); **macOS** (`ioreg` / `osascript` / LaunchAgent); **Linux** (`xprintidle` / `xdotool` / `wmctrl` / `/proc` / XDG Autostart) |
| `src/monitor.rs` | Bộ đếm thời gian màn hình thật & đánh giá 3 chế độ chặn độc lập (`lockdown` chừa 3 app khẩn cấp, `apps` giới hạn riêng từng app, `groups` giới hạn theo nhóm) + khóa giờ ngủ 8 tiếng + unit test `cargo test` |
| `src/reminders.rs` | Bộ nhắc hẹn chạy nền 5 mốc thông minh (Nhiệm vụ sáng/chiều, Giờ dậy, Điểm danh 8h, Sắp/đến giờ ngủ, Gần chạm giới hạn) |
| `src/server.rs` | Máy chủ HTTP thuần Rust (`std::net::TcpListener`, `127.0.0.1:45821`) phục vụ giao diện Lừa Chill, cầu nối OAuth Google/Discord (`/auth-callback`, `/auth-done`), màn hình khóa (`/__lock-overlay`) và khóa phiên duy nhất (`/__focus`) |

## Yêu cầu cài đặt (build trên máy cá nhân)

- **Rust toolchain** (1.77+): cài qua [rustup.rs](https://rustup.rs)
- **Windows**: WebView2 Runtime (có sẵn trên Windows 10/11) + Visual Studio Build Tools (C++)
- **macOS**: Xcode Command Line Tools (`xcode-select --install`)
- **Linux (Ubuntu/Debian)**:
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf xdotool wmctrl
  ```

## Chạy thử & Unit Tests

```bash
cd rust

# Chạy toàn bộ unit test Rust (monitor, 3 chế độ khóa, reminders, HTTP server)
cargo test

# Chạy ứng dụng chế độ phát triển (tự đọc thẳng mã nguồn web từ thư mục cha)
cargo run
```

## Đóng gói file cài đặt (Windows / macOS / Linux)

### Windows (PowerShell)
```powershell
cd rust
.\sync-web.ps1
npx --yes @tauri-apps/cli@2 build
```
Output: `rust/target/release/bundle/nsis/*.exe` và `rust/target/release/bundle/msi/*.msi`.

### macOS / Linux
```bash
cd rust
chmod +x sync-web.sh && ./sync-web.sh
npx --yes @tauri-apps/cli@2 build
```
Output:
- **macOS:** `rust/target/release/bundle/dmg/*.dmg`
- **Linux:** `rust/target/release/bundle/appimage/*.AppImage` và `rust/target/release/bundle/deb/*.deb`

## Build tự động trên GitHub Actions

Workflow `.github/workflows/build-rust.yml` tự động chạy `cargo test` và build bộ cài native Rust cho cả **Windows, macOS và Linux** — chỉ cần push lên GitHub hoặc bấm **Run workflow** trong tab **Actions**.
