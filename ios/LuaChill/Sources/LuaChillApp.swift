import SwiftUI

@main
struct LuaChillApp: App {
    init() {
        ReminderManager.shared.configure()
        PolicyStore.shared.markActive()
    }

    var body: some Scene {
        WindowGroup {
            ContentView()
                .onOpenURL { url in
                    AuthSessionManager.shared.handleIncomingURL(url)
                }
        }
    }
}
