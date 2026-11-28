import AuthenticationServices
import UIKit

final class AuthSessionManager: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = AuthSessionManager()

    private var activeSession: ASWebAuthenticationSession?
    private var pendingHash: String?
    var onAuthReceived: ((String) -> Void)?

    private override init() {
        super.init()
    }

    func consumePendingHash() -> String {
        let h = pendingHash ?? ""
        pendingHash = nil
        return h
    }

    func handleIncomingURL(_ url: URL) {
        guard url.scheme?.lowercased() == "luachill",
              url.host?.lowercased() == "auth" else { return }
        let raw: String
        if let frag = url.fragment, !frag.isEmpty {
            raw = frag
        } else if let query = url.query, !query.isEmpty {
            raw = query
        } else {
            return
        }
        let hash = "#\(raw)"
        pendingHash = hash
        DispatchQueue.main.async {
            self.onAuthReceived?(hash)
        }
    }

    func start(urlString: String) {
        guard let url = URL(string: urlString) else { return }
        DispatchQueue.main.async {
            self.activeSession?.cancel()
            let session = ASWebAuthenticationSession(url: url, callbackURLScheme: "luachill") { [weak self] callbackURL, _ in
                self?.activeSession = nil
                if let cb = callbackURL {
                    self?.handleIncomingURL(cb)
                }
            }
            session.presentationContextProvider = self
            session.prefersEphemeralWebBrowserSession = false
            self.activeSession = session
            session.start()
        }
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        for scene in scenes {
            if let keyWin = scene.windows.first(where: { $0.isKeyWindow }) {
                return keyWin
            }
        }
        if let firstScene = scenes.first, let firstWin = firstScene.windows.first {
            return firstWin
        }
        return ASPresentationAnchor()
    }
}
