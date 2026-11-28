import Foundation
import SwiftUI
import UIKit
import WebKit

private let kAppScheme = "luachill-app"
private let kAppBaseURL = "\(kAppScheme)://local/"

/* Phục vụ toàn bộ file web đóng gói trong bundle www/ dưới origin riêng luachill-app://local */
final class LocalWebSchemeHandler: NSObject, WKURLSchemeHandler {
    private let mimeTypes: [String: String] = [
        "html": "text/html; charset=utf-8",
        "js": "application/javascript; charset=utf-8",
        "css": "text/css; charset=utf-8",
        "svg": "image/svg+xml",
        "png": "image/png",
        "jpg": "image/jpeg",
        "jpeg": "image/jpeg",
        "ico": "image/x-icon",
        "json": "application/json; charset=utf-8",
        "webmanifest": "application/manifest+json; charset=utf-8"
    ]

    func webView(_ webView: WKWebView, start urlSchemeTask: WKURLSchemeTask) {
        guard let url = urlSchemeTask.request.url,
              let wwwRoot = Bundle.main.resourceURL?.appendingPathComponent("www").standardizedFileURL else {
            urlSchemeTask.didFailWithError(NSError(domain: "LuaChill", code: 404))
            return
        }

        var relPath = url.path.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        if relPath.isEmpty { relPath = "index.html" }

        let targetURL = wwwRoot.appendingPathComponent(relPath).standardizedFileURL
        guard targetURL.path.hasPrefix(wwwRoot.path),
              FileManager.default.fileExists(atPath: targetURL.path),
              let data = try? Data(contentsOf: targetURL) else {
            let resp = HTTPURLResponse(url: url, statusCode: 404, httpVersion: "HTTP/1.1", headerFields: nil)!
            urlSchemeTask.didReceive(resp)
            urlSchemeTask.didFinish()
            return
        }

        let ext = targetURL.pathExtension.lowercased()
        let mime = mimeTypes[ext] ?? "application/octet-stream"
        let headers = [
            "Content-Type": mime,
            "Content-Length": "\(data.count)",
            "Cache-Control": "no-cache"
        ]
        let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: headers)!
        urlSchemeTask.didReceive(response)
        urlSchemeTask.didReceive(data)
        urlSchemeTask.didFinish()
    }

    func webView(_ webView: WKWebView, stop urlSchemeTask: WKURLSchemeTask) {}
}

/* Bộ điều khiển trung tâm quản lý WKWebView và cầu nối window.LuaChillIOS */
final class WebViewController: NSObject, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler {
    static let shared = WebViewController()
    weak var webView: WKWebView?
    private var pageLoaded = false

    private override init() {
        super.init()
        AuthSessionManager.shared.onAuthReceived = { [weak self] hash in
            self?.deliverAuth(hash)
        }
        ReminderManager.shared.onOpenTab = { [weak self] tab in
            self?.openHealthTab(tab)
        }
    }

    static var bridgeUserScript: WKUserScript {
        let js = """
        (function(){
          if (window.LuaChillIOS) return;
          var post = function(obj){
            try { window.webkit.messageHandlers.luaChill.postMessage(obj); } catch(e){}
          };
          window.LuaChillIOS = {
            _notify: false,
            _usage: '{}',
            _pendingAuth: '',
            version: '2.3.0',
            setPolicy: function(json){ post({ cmd: 'setPolicy', json: String(json || '{}') }); },
            openAuth: function(url){ post({ cmd: 'openAuth', url: String(url || '') }); },
            consumePendingAuth: function(){
              var h = this._pendingAuth || '';
              this._pendingAuth = '';
              post({ cmd: 'consumeAuth' });
              return h;
            },
            getUsage: function(){ return this._usage || '{}'; },
            getPermissions: function(){ return JSON.stringify({ notify: !!this._notify }); },
            requestNotifications: function(){ post({ cmd: 'requestNotify' }); },
            openSystemSettings: function(){ post({ cmd: 'openSettings' }); },
            showNotification: function(title, body, tab){
              post({ cmd: 'showNotification', title: String(title || 'Lừa Chill'), body: String(body || ''), tab: String(tab || 'timer') });
            }
          };
        })();
        """
        return WKUserScript(source: js, injectionTime: .atDocumentStart, forMainFrameOnly: true)
    }

    func syncNativeState() {
        ReminderManager.shared.refreshStatus { [weak self] granted in
            guard let self = self, let wv = self.webView else { return }
            let usage = PolicyStore.shared.usageJson()
            let usageQuoted = Self.jsQuote(usage)
            let js = "if(window.LuaChillIOS){ window.LuaChillIOS._notify=\(granted ? "true" : "false"); window.LuaChillIOS._usage=\(usageQuoted); }"
            wv.evaluateJavaScript(js, completionHandler: nil)
        }
    }

    func notifyAppResume() {
        syncNativeState()
        let pending = AuthSessionManager.shared.consumePendingHash()
        if !pending.isEmpty {
            deliverAuth(pending)
        }
        DispatchQueue.main.async {
            self.webView?.evaluateJavaScript("window.__onAppResume && window.__onAppResume();", completionHandler: nil)
        }
    }

    func deliverAuth(_ hash: String) {
        let quoted = Self.jsQuote(hash)
        DispatchQueue.main.async {
            guard let wv = self.webView else { return }
            let js = "if(window.LuaChillIOS){ window.LuaChillIOS._pendingAuth=\(quoted); } if(window.__onAuthCallback){ window.__onAuthCallback(\(quoted)); }"
            if self.pageLoaded {
                wv.evaluateJavaScript(js, completionHandler: nil)
            }
        }
    }

    func openHealthTab(_ tab: String) {
        DispatchQueue.main.async {
            guard let url = URL(string: "\(kAppBaseURL)module-suc-khoe/health.html#\(tab)") else { return }
            self.webView?.load(URLRequest(url: url))
        }
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let body = message.body as? [String: Any],
              let cmd = body["cmd"] as? String else { return }
        switch cmd {
        case "setPolicy":
            if let json = body["json"] as? String {
                PolicyStore.shared.save(rawJson: json)
                ReminderManager.shared.scheduleAll()
            }
        case "openAuth":
            if let url = body["url"] as? String {
                AuthSessionManager.shared.start(urlString: url)
            }
        case "consumeAuth":
            _ = AuthSessionManager.shared.consumePendingHash()
        case "requestNotify":
            ReminderManager.shared.requestPermission { [weak self] _ in
                self?.notifyAppResume()
            }
        case "openSettings":
            DispatchQueue.main.async {
                if let url = URL(string: UIApplication.openSettingsURLString) {
                    UIApplication.shared.open(url)
                }
            }
        case "showNotification":
            let title = body["title"] as? String ?? "Lừa Chill"
            let text = body["body"] as? String ?? ""
            let tab = body["tab"] as? String ?? "timer"
            ReminderManager.shared.showImmediate(title: title, body: text, tab: tab)
        default:
            break
        }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        pageLoaded = true
        syncNativeState()
        let pending = AuthSessionManager.shared.consumePendingHash()
        if !pending.isEmpty {
            deliverAuth(pending)
        }
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.allow)
            return
        }
        let scheme = (url.scheme ?? "").lowercased()
        if scheme == "tel" {
            UIApplication.shared.open(url)
            decisionHandler(.cancel)
            return
        }
        if scheme == kAppScheme || scheme == "about" || scheme == "data" || scheme == "blob" {
            decisionHandler(.allow)
            return
        }
        if navigationAction.targetFrame?.isMainFrame == true && (scheme == "http" || scheme == "https") {
            UIApplication.shared.open(url)
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    private static func jsQuote(_ str: String) -> String {
        guard let data = try? JSONSerialization.data(withJSONObject: [str]),
              let arr = String(data: data, encoding: .utf8),
              arr.count >= 2 else { return "\"\"" }
        return String(arr.dropFirst().dropLast())
    }
}

struct LuaChillWebView: UIViewRepresentable {
    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []
        config.setURLSchemeHandler(LocalWebSchemeHandler(), forURLScheme: kAppScheme)
        config.userContentController.addUserScript(WebViewController.bridgeUserScript)
        config.userContentController.add(WebViewController.shared, name: "luaChill")

        let wv = WKWebView(frame: .zero, configuration: config)
        wv.isOpaque = false
        wv.backgroundColor = UIColor(red: 10.0/255.0, green: 51.0/255.0, blue: 35.0/255.0, alpha: 1.0)
        wv.scrollView.backgroundColor = wv.backgroundColor
        wv.scrollView.bounces = false
        wv.scrollView.contentInsetAdjustmentBehavior = .never
        wv.navigationDelegate = WebViewController.shared
        wv.uiDelegate = WebViewController.shared
        WebViewController.shared.webView = wv

        if let startURL = URL(string: "\(kAppBaseURL)index.html") {
            wv.load(URLRequest(url: startURL))
        }
        return wv
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {}
}
