# Lừa Chill — Ứng dụng iOS Native (SwiftUI + WKWebView)

Ứng dụng iOS viết bằng **Swift / SwiftUI** (iOS 16+, hỗ trợ cả **iPhone** và **iPad**):

- **Giao diện toàn màn hình hỗ trợ tai thỏ / Dynamic Island (`safe-area`)** không thanh địa chỉ trình duyệt.
- **Đăng nhập Google & Discord chuẩn Apple (`ASWebAuthenticationSession`)**: dùng URL scheme `luachill://auth`, tự động quay về app và đồng bộ tài khoản đám mây.
- **Nhắc hẹn hệ thống native (`UNUserNotificationCenter`)**: tự lên lịch 5 mốc nhắc (Nhiệm vụ sáng/chiều, Điểm danh 8h, Sắp tới giờ ngủ, Đúng giờ ngủ, Giờ thức dậy) chạy ngay cả khi đóng ứng dụng.
- **Đo thời gian phiên sử dụng lưu cục bộ (`UserDefaults`)** & hỗ trợ Camera / Thư viện ảnh / GPS múi giờ.
- *(Lưu ý về chặn app ngoài trên iOS)*: Apple chỉ mở API `FamilyControls` (Screen Time chặn ứng dụng khác) cho tài khoản Apple Developer trả phí đã được Apple duyệt entitlement riêng; bản build tự động miễn phí tích hợp sẵn khóa giờ ngủ, nhắc hẹn hệ thống và nút mở nhanh **Cài đặt → Thời gian sử dụng (Screen Time)** của iOS.

## Cách build & cài lên iPhone / iPad

### Cách 1: Tự động trên GitHub Actions (không cần máy Mac)
1. Push mã nguồn lên GitHub → mở tab **Actions → Build iOS App (SwiftUI IPA)**.
2. Tải artifact **`lua-chill-ios-ipa`** → giải nén lấy file `LuaChill-iOS-2.3.0-unsigned.ipa`.
3. Cài lên iPhone/iPad bằng **[AltStore](https://altstore.io/)**, **[SideStore](https://sidestore.io/)**, hoặc **[Sideloadly](https://sideloadly.io/)** (miễn phí bằng Apple ID cá nhân).

### Cách 2: Mở & chạy trực tiếp bằng Xcode trên máy Mac
```bash
brew install xcodegen
cd ios
bash sync-web.sh
xcodegen generate
open LuaChill.xcodeproj
```
Chọn Apple ID trong **Signing & Capabilities** rồi bấm **Run (▶)** lên iPhone/iPad thật hoặc Simulator.
