import Foundation
import UserNotifications

final class ReminderManager: NSObject, UNUserNotificationCenterDelegate {
    static let shared = ReminderManager()

    var onOpenTab: ((String) -> Void)?
    private(set) var isAuthorized: Bool = false

    private let ids = ["lc_quest1", "lc_quest2", "lc_wake", "lc_checkin", "lc_bed_lead", "lc_bed_now"]

    private override init() {
        super.init()
    }

    func configure() {
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        refreshStatus { _ in }
    }

    func refreshStatus(completion: @escaping (Bool) -> Void) {
        UNUserNotificationCenter.current().getNotificationSettings { settings in
            let ok = settings.authorizationStatus == .authorized || settings.authorizationStatus == .provisional
            DispatchQueue.main.async {
                self.isAuthorized = ok
                completion(ok)
            }
        }
    }

    func requestPermission(completion: @escaping (Bool) -> Void) {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { granted, _ in
            DispatchQueue.main.async {
                self.isAuthorized = granted
                if granted { self.scheduleAll() }
                completion(granted)
            }
        }
    }

    func showImmediate(title: String, body: String, tab: String = "timer") {
        let content = UNMutableNotificationContent()
        content.title = title
        content.body = body
        content.sound = .default
        content.userInfo = ["tab": tab]

        let req = UNNotificationRequest(
            identifier: "lc_now_\(Int(Date().timeIntervalSince1970))",
            content: content,
            trigger: UNTimeIntervalNotificationTrigger(timeInterval: 1, repeats: false)
        )
        UNUserNotificationCenter.current().add(req, withCompletionHandler: nil)
    }

    func scheduleAll() {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: ids)

        let p = PolicyStore.shared.load()
        let r = p.reminders
        guard r.enabled else { return }

        func addDaily(id: String, hm: String, shiftMin: Int, title: String, body: String, tab: String) {
            let parts = hm.split(separator: ":")
            guard let h = Int(parts.first ?? ""), let m = Int(parts.count > 1 ? parts[1] : "0") else { return }
            let offsetMin = Int(round(p.offset / 60000.0))
            var totalMin = (h * 60 + m + shiftMin - offsetMin) % 1440
            if totalMin < 0 { totalMin += 1440 }

            var dc = DateComponents()
            dc.hour = totalMin / 60
            dc.minute = totalMin % 60

            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            content.sound = .default
            content.userInfo = ["tab": tab]

            let trigger = UNCalendarNotificationTrigger(dateMatching: dc, repeats: true)
            let req = UNNotificationRequest(identifier: id, content: content, trigger: trigger)
            center.add(req, withCompletionHandler: nil)
        }

        if r.quests {
            addDaily(
                id: "lc_quest1", hm: r.questTime, shiftMin: 0,
                title: "Nhắc nhiệm vụ đời thực ✅",
                body: "Mở Lừa Chill xem 6 Quest ngẫu nhiên hôm nay và nhận Gem nhé!",
                tab: "tasks"
            )
            if !r.questTime2.isEmpty {
                addDaily(
                    id: "lc_quest2", hm: r.questTime2, shiftMin: 0,
                    title: "Nhắc nhiệm vụ buổi chiều 🌿",
                    body: "Hoàn thành nốt các Quest hôm nay để chăm chú Lừa nhé!",
                    tab: "tasks"
                )
            }
        }

        if r.wake {
            addDaily(
                id: "lc_wake", hm: p.wake, shiftMin: 0,
                title: "Chào buổi sáng! ☀️",
                body: "Đã \(p.wake) — dậy uống nước và chào ngày mới nào!",
                tab: "sleep"
            )
        }

        if r.checkin {
            addDaily(
                id: "lc_checkin", hm: p.wake, shiftMin: 15,
                title: "Nhớ điểm danh buổi sáng 📅",
                body: "Cửa sổ điểm danh 8 tiếng đã mở — vào trong 60 phút đầu nhận thêm +15 Gem!",
                tab: "sleep"
            )
        }

        if r.bed {
            addDaily(
                id: "lc_bed_lead", hm: p.bed, shiftMin: -r.bedLead,
                title: "Sắp đến giờ ngủ 🌙",
                body: "Còn \(r.bedLead) phút nữa tới \(p.bed). Chuẩn bị cất máy ngủ đủ 8 tiếng nhé!",
                tab: "sleep"
            )
            addDaily(
                id: "lc_bed_now", hm: p.bed, shiftMin: 0,
                title: "Đến giờ đi ngủ rồi 🌙",
                body: "Đã \(p.bed)! Nghỉ ngơi đủ 8 tiếng đến \(p.wake) để sáng mai nhận +20% Gem nhé.",
                tab: "sleep"
            )
        }
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .sound, .list])
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        if let tab = response.notification.request.content.userInfo["tab"] as? String {
            DispatchQueue.main.async { self.onOpenTab?(tab) }
        }
        completionHandler()
    }
}
