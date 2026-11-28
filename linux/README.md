# Lừa Chill cho Linux (AppImage • DEB • TAR.GZ)

Phiên bản Desktop cho **Linux x64** hỗ trợ Ubuntu, Debian, Linux Mint, Pop!_OS, Fedora, Arch Linux và các bản phân phối phổ biến.

## Tính năng trên Linux
- **3 định dạng sẵn sàng sử dụng**:
  - **`.deb`** (Ubuntu / Debian / Mint / Pop!_OS): tự cài kèm `xdotool` và `wmctrl` + tạo shortcut trong menu ứng dụng.
  - **`.AppImage`** (mọi distro Linux): chạy trực tiếp không cần cài đặt.
  - **`.tar.gz`**: bản giải nén gọn nhẹ cho Arch / Fedora / tùy chỉnh thủ công.
- **Đo & chặn ứng dụng thật 3 chế độ (X11)**: Đọc cửa sổ đang mở (`xdotool`/`xprop`), quét ứng dụng GUI đang chạy (`wmctrl`/`xdotool`), thu nhỏ/đóng cửa sổ chạm giới hạn.
- **XDG Autostart**: Tự khởi động cùng Linux qua `~/.config/autostart/luachill.desktop`.
- **Tự động thích nghi khay hệ thống**: Dùng System Tray nếu desktop hỗ trợ; tự thu nhỏ xuống thanh tác vụ nếu chạy trên GNOME/Wayland tối giản không có Tray.

## Tải bản cài đặt từ GitHub Actions
1. Mở tab **Actions** trên GitHub → chọn **Build Linux App (.AppImage, .deb, .tar.gz)**.
2. Tải artifact **`lua-chill-linux`**.
3. Cài đặt theo distro:
   - **Ubuntu / Debian / Mint**:
     ```bash
     sudo apt install ./LuaChill-Linux-2.3.0-x64.deb
     ```
   - **AppImage (mọi distro)**:
     ```bash
     chmod +x LuaChill-Linux-2.3.0-x64.AppImage
     ./LuaChill-Linux-2.3.0-x64.AppImage
     ```
     *(Để đo/khóa cửa sổ ngoài ứng dụng trên X11, cài thêm `sudo apt install xdotool wmctrl` hoặc `sudo dnf install xdotool wmctrl` / `sudo pacman -S xdotool wmctrl`.)*

## Tự build trên máy Linux
```bash
bash linux/build-linux.sh
```
Các file `.AppImage`, `.deb`, `.tar.gz` sẽ nằm trong `desktop/dist/`.
