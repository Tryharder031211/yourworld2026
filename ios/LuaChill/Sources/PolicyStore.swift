import Foundation

struct ReminderCfg: Codable {
    var enabled: Bool = true
    var quests: Bool = true
    var questTime: String = "10:00"
    var questTime2: String = "17:00"
    var checkin: Bool = true
    var bed: Bool = true
    var bedLead: Int = 15
    var wake: Bool = true
    var limitWarn: Bool = true
    var limitLead: Int = 10
}

struct BlockPolicy: Codable {
    var limit: Int = 120
    var extra: Int = 0
    var bed: String = "23:00"
    var wake: String = "07:00"
    var offset: Double = 0
    var blockMode: String = "apps"
    var reminders: ReminderCfg = ReminderCfg()
}

final class PolicyStore {
    static let shared = PolicyStore()

    private let policyKey = "luachill_ios_policy_json"
    private let usageDayKey = "luachill_ios_usage_day"
    private let usageSecKey = "luachill_ios_usage_sec"
    private var sessionStart: Date?

    private init() {}

    func save(rawJson: String) {
        UserDefaults.standard.set(rawJson, forKey: policyKey)
    }

    func load() -> BlockPolicy {
        guard let raw = UserDefaults.standard.string(forKey: policyKey),
              let data = raw.data(using: .utf8),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return BlockPolicy()
        }
        var p = BlockPolicy()
        if let v = obj["limit"] as? Int { p.limit = v }
        if let v = obj["extra"] as? Int { p.extra = v }
        if let v = obj["bed"] as? String { p.bed = v }
        if let v = obj["wake"] as? String { p.wake = v }
        if let v = obj["offset"] as? Double { p.offset = v }
        else if let v = obj["offset"] as? Int { p.offset = Double(v) }
        if let v = obj["blockMode"] as? String { p.blockMode = v }

        if let r = obj["reminders"] as? [String: Any] {
            var cfg = ReminderCfg()
            if let v = r["enabled"] as? Bool { cfg.enabled = v }
            if let v = r["quests"] as? Bool { cfg.quests = v }
            if let v = r["questTime"] as? String { cfg.questTime = v }
            if let v = r["questTime2"] as? String { cfg.questTime2 = v }
            if let v = r["checkin"] as? Bool { cfg.checkin = v }
            if let v = r["bed"] as? Bool { cfg.bed = v }
            if let v = r["bedLead"] as? Int { cfg.bedLead = v }
            if let v = r["wake"] as? Bool { cfg.wake = v }
            if let v = r["limitWarn"] as? Bool { cfg.limitWarn = v }
            if let v = r["limitLead"] as? Int { cfg.limitLead = v }
            p.reminders = cfg
        }
        return p
    }

    func hmToHours(_ hm: String) -> Double {
        let parts = hm.split(separator: ":")
        let h = Double(parts.first ?? "0") ?? 0
        let m = Double(parts.count > 1 ? parts[1] : "0") ?? 0
        return h + m / 60.0
    }

    func nowDate(policy: BlockPolicy? = nil) -> Date {
        let p = policy ?? load()
        return Date().addingTimeInterval(p.offset / 1000.0)
    }

    func dayKey(policy: BlockPolicy? = nil) -> String {
        let p = policy ?? load()
        let shifted = nowDate(policy: p).addingTimeInterval(-hmToHours(p.wake) * 3600.0)
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd"
        return f.string(from: shifted)
    }

    /* Theo dõi thời gian phiên sử dụng thật lưu bền vững theo ngày trên iOS */
    func markActive() {
        ensureUsageDay()
        if sessionStart == nil { sessionStart = Date() }
    }

    func flushSession() {
        ensureUsageDay()
        if let start = sessionStart {
            let delta = max(0, Date().timeIntervalSince(start))
            let cur = UserDefaults.standard.double(forKey: usageSecKey)
            UserDefaults.standard.set(cur + delta, forKey: usageSecKey)
            sessionStart = nil
        }
    }

    private func ensureUsageDay() {
        let dk = dayKey()
        let saved = UserDefaults.standard.string(forKey: usageDayKey) ?? ""
        if saved != dk {
            UserDefaults.standard.set(dk, forKey: usageDayKey)
            UserDefaults.standard.set(0.0, forKey: usageSecKey)
            sessionStart = sessionStart != nil ? Date() : nil
        }
    }

    func usageJson() -> String {
        ensureUsageDay()
        let dk = dayKey()
        var sec = UserDefaults.standard.double(forKey: usageSecKey)
        if let start = sessionStart {
            sec += max(0, Date().timeIntervalSince(start))
        }
        let mins = Int(sec / 60.0)
        let appsMap: [String: Int] = mins > 0 ? ["Lừa Chill (iOS)": mins] : [:]
        let payload: [String: Any] = [
            "day": dk,
            "totalMinutes": mins,
            "minutes": mins,
            "perPkgMinutes": [String: Int](),
            "apps": appsMap,
            "allApps": appsMap
        ]
        guard let data = try? JSONSerialization.data(withJSONObject: payload),
              let str = String(data: data, encoding: .utf8) else {
            return "{}"
        }
        return str
    }
}
