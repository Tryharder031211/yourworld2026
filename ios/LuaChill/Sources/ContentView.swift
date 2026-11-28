import SwiftUI

struct ContentView: View {
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ZStack {
            Color(red: 10.0/255.0, green: 51.0/255.0, blue: 35.0/255.0)
                .ignoresSafeArea()
            LuaChillWebView()
                .ignoresSafeArea()
        }
        .preferredColorScheme(.dark)
        .onChange(of: scenePhase) { newPhase in
            switch newPhase {
            case .active:
                PolicyStore.shared.markActive()
                WebViewController.shared.notifyAppResume()
            case .inactive, .background:
                PolicyStore.shared.flushSession()
            @unknown default:
                break
            }
        }
    }
}
