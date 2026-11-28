# Lừa Chill cho macOS (Apple Silicon & Intel)

Phiên bản Desktop cho **macOS 12+** hỗ trợ cả chip **Apple Silicon (M1/M2/M3/M4 — `arm64`)** và **Intel (`x64`)**.

## Tính năng trên macOS
- **Menu bar & Dock tích hợp**: Thanh menu macOS đầy đủ phím tắt (`Cmd+C/V/Q/H`), biểu tượng khay menu bar chạy nền.
- **Đo & chặn ứng dụng thật 3 chế độ**: Khóa toàn bộ hằng ngày (chừa tối đa 3 app khẩn cấp), Khóa riêng từng app, Khóa theo nhóm app + Khóa giờ ngủ 8 tiếng.
- **Đăng nhập Google / Discord** qua trình duyệt mặc định (`http://127.0.0.1:45821/auth-callback`) và đồng bộ đám mây.
- **Nhắc hẹn hệ thống macOS** (5 mốc/ngày) + tự khởi động cùng macOS (`Login Items`).

## Tải bản cài đặt từ GitHub Actions
1. Mở tab **Actions** trên GitHub → chọn **Build macOS App (.dmg & .zip)**.
2. Tải artifact **`lua-chill-macos`**:
   - Chip M1/M2/M3/M4: `LuaChill-macOS-2.3.0-arm64.dmg` (hoặc `.zip`)
   - Chip Intel: `LuaChill-macOS-2.3.0-x64.dmg` (hoặc `.zip`)
3. Kéo **Lua Chill.app** vào thư mục **Applications**.
4. Do bản build chưa ký Apple Developer Certificate, lần mở đầu tiên bấm **chuột phải → Open**, hoặc chạy trong Terminal:
   ```bash
   xattr -dr com.apple.quarantine "/Applications/Lua Chill.app"
   ```
5. Cấp quyền **System Settings → Privacy & Security → Accessibility** cho **Lua Chill** để đo & ẩn ứng dụng khi chạm giới hạn.

## Tự build trên máy Mac
```bash
bash macos/build-macos.sh
```
File `.dmg` và `.zip` sẽ nằm trong `desktop/dist/`.
