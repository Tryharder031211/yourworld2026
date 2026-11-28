# Lừa Chill — Ứng dụng Desktop (Windows • macOS • Linux)

Ứng dụng máy tính viết bằng **Electron** hỗ trợ đầy đủ 3 hệ điều hành **Windows (`.exe`)**, **macOS Apple Silicon & Intel (`.dmg`, `.zip`)** và **Linux (`.AppImage`, `.deb`, `.tar.gz`)**:

- **Quét thời gian sử dụng thật (`monitor.js`)**: đọc tiến trình cửa sổ đang mở mỗi 10 giây (tự dừng khi máy nhàn rỗi ≥ 60s), hỗ trợ Windows (Win32), macOS (`osascript`) và Linux (`xdotool` / `xprop` / `wmctrl`).
- **Chặn thật đủ 3 chế độ độc lập + Khóa giờ ngủ 8 tiếng**: Khóa toàn bộ hằng ngày (chừa 3 app khẩn cấp) • Khóa riêng từng app • Khóa theo nhóm app.
- **Màn hình khóa toàn màn hình (`lock-overlay.html`)** kèm 2 lựa chọn: **Quay về app Lừa Chill** hoặc **Tắt ứng dụng này & Về màn hình chính**.
- **Chạy nền khay hệ thống (System Tray) & Khởi động cùng máy tính** (hỗ trợ cả XDG autostart trên Linux!).
- **Đăng nhập Google & Discord mượt mà** qua trình duyệt mặc định (`http://127.0.0.1:45821/auth-callback`).

## Thiết lập cho từng hệ điều hành

### Windows
- Chạy ngay `LuaChill-Portable-2.3.0.exe` hoặc cài bằng `LuaChill-Setup-2.3.0.exe`.

### macOS (Apple Silicon M1/M2/M3/M4 & Intel)
- Mở `LuaChill-macOS-2.3.0-arm64.dmg` (máy chip M) hoặc `LuaChill-macOS-2.3.0-x64.dmg` (máy Intel) → kéo **Lua Chill** vào **Applications**.
- Vì bản build tự động chưa ký Apple Developer Certificate, lần đầu mở bạn **chuột phải → Open** (hoặc chạy `xattr -cr "/Applications/Lua Chill.app"` trong Terminal).
- Cấp quyền **Accessibility** & **Automation (System Events)** trong *System Settings → Privacy & Security* để đo và ẩn app đang mở.

### Linux (Ubuntu / Debian / Mint / Fedora / Arch...)
- **Cách 1 (AppImage — mọi distro)**: `chmod +x LuaChill-Linux-2.3.0-x64.AppImage && ./LuaChill-Linux-2.3.0-x64.AppImage`
- **Cách 2 (Debian / Ubuntu / Mint)**: `sudo apt install ./LuaChill-Linux-2.3.0-x64.deb`
- Để đo & khóa cửa sổ trên X11, cài thêm 2 gói nhẹ: `sudo apt install xdotool wmctrl` *(đã tự cài sẵn nếu dùng file `.deb`)*.

## Build thủ công (nếu có Node.js 20+)
```bash
cd desktop
npm install
npm run build:win    # Windows Portable + Setup .exe
npm run build:mac    # macOS arm64 + x64 .dmg & .zip
npm run build:linux  # Linux .AppImage, .deb & .tar.gz
```
