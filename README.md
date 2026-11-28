# Lừa Chill — Healthy Habits in a Digital World (UN SDG 3)

Ứng dụng game Cozy Life-Sim / Tycoon giúp người trẻ giảm Screen Time, ngủ đủ 8 tiếng đúng giờ, chống tâm lý FOMO và kết nối cộng đồng sống khỏe — hỗ trợ đầy đủ **6 nền tảng**:

- **Web / PWA** (Trình duyệt Điện thoại, iPad, Desktop)
- **Android APK (`android/`)** — Kotlin Native (đo thời gian dùng app thật `UsageStatsManager`, chặn app thật `AccessibilityService`, phủ màn hình khóa `Draw-Over-Apps`, nhắc hẹn `AlarmManager`)
- **iOS IPA (`ios/`)** — SwiftUI Native (iPhone & iPad, `WKWebView` cục bộ, `ASWebAuthenticationSession` OAuth Google/Discord, 5 mốc nhắc hẹn hệ thống `UNUserNotificationCenter`, safe-area chuẩn tai thỏ/Dynamic Island)
- **Desktop Windows / macOS / Linux (`desktop/`)** — Electron App (System Tray chạy nền, đo & chặn app thật 3 chế độ, tự khởi động cùng hệ điều hành, build `.exe`, `.dmg`/`.zip` Apple Silicon + Intel, `.AppImage` + `.deb`)
- **Chrome Extension (`manifest.json` + `background.js`)** — MV3 chặn web động theo danh sách người dùng chọn

## Tính năng chính (v2.3)

- **Đăng nhập Google & Discord + Đồng bộ đám mây**: Đăng nhập qua Supabase OAuth trên Web, Android, iOS, Windows, macOS và Linux; đồng bộ tiến trình nhiều thiết bị.
- **Cộng đồng, Kết bạn, Chat online & Bảng xếp hạng thật**:
  - Phòng chat cộng đồng (`global`), chat riêng 1-1 (`dm`), sticker doodle, báo cáo & chặn người dùng.
  - Gửi/đồng ý/từ chối lời mời kết bạn, xóa bạn, chặn/bỏ chặn, tìm qua mã 6 ký tự và ghé thăm phòng decor của bạn bè.
  - Bảng xếp hạng trực tuyến Toàn cầu & Bạn bè (`Top Gem`, `Ít Dùng Máy`, `Top Quest`, `Ngủ Ngon`).
- **3 chế độ khóa độc lập (chỉ bật 1 chế độ tại một thời điểm)**:
  - **Khóa toàn bộ hằng ngày**: Đặt tổng giới hạn phút/ngày cho toàn máy, chừa tối đa 3 app khẩn cấp.
  - **Khóa riêng từng app**: Đặt giới hạn phút riêng cho từng app/web.
  - **Khóa theo nhóm app**: Gom nhiều app vào nhóm chung quỹ giờ.
- **Nhiệm vụ (Quest) đổi mới ngẫu nhiên mỗi ngày**: Kho 24 Quest đời thực (Thể chất, Ngoài trời, Tinh thần, Kết nối, Chăm sóc), tự rút 6 Quest cân bằng mỗi sáng không trùng hôm qua + 2 lượt đổi Quest miễn phí/ngày.
- **Giờ ngủ 8 tiếng & Điểm danh trong khung 8 tiếng**: Chọn giờ đi ngủ (giờ dậy `+8h`), điểm danh nhận Gem với thưởng ngủ đủ 8h, chuỗi ngày và dậy sớm.
- **Khu Tycoon & Chống FOMO**: Nhiều phòng Isometric 2.5D kiểu *Decor Life*, đổi mẫu nhà & 6 bảng màu miễn phí; Minigame *Shopping Tỉnh Thức* và *Quái Vật Ăn Thịt FOMO*.

## Cấu trúc dự án

```
├─ index.html                     # Cổng chính (Khởi động + OAuth + Sảnh + Chú lừa Voxel)
├─ config.js                      # Cấu hình Supabase URL / Key (xem DEPLOY.md)
├─ pwa.webmanifest & sw.js        # Hỗ trợ cài PWA trên Điện thoại & iPad
├─ manifest.json & background.js  # Chrome Extension MV3 chặn web động
├─ backend/supabase.sql           # Schema Postgres, RLS bảo mật & Realtime
├─ android/                       # Ứng dụng Android Kotlin Native (.apk)
├─ ios/                           # Ứng dụng iOS SwiftUI Native (.ipa, XcodeGen)
├─ desktop/                       # Mã nguồn Electron Desktop chung cho Windows, macOS & Linux
├─ macos/                         # Bản dựng & hướng dẫn cài đặt macOS (.dmg & .zip — Apple Silicon + Intel)
├─ linux/                         # Bản dựng, launcher .desktop & hướng dẫn cài đặt Linux (.AppImage, .deb, .tar.gz)
├─ .github/workflows/             # Tự động build riêng biệt: Android, iOS, Windows, macOS, Linux
├─ DEPLOY.md                      # Hướng dẫn thiết lập Supabase, OAuth & Build
├─ assets/                        # CSS responsive & mobile-first, icon doodle SVG, chú lừa Voxel 3D, tranh nền
├─ core/                          # Engine, UI, Cloud (Supabase), Social online, Lobby, Settings, Boot
├─ module-suc-khoe/               # Mảng 1: health.html, timer.js, tasks.js, sleep-lock.js
└─ module-tycoon-tamly/           # Mảng 2: tycoon.html, room-decor.js, shop.js, fomo.html, game-trend.js, game-monster.js
```

Xem hướng dẫn chi tiết cho từng nền tảng tại **[DEPLOY.md](DEPLOY.md)**, **[desktop/README.md](desktop/README.md)** và **[ios/README.md](ios/README.md)**.
