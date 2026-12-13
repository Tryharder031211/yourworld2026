//! Pure-Rust Embedded Local HTTP + OAuth Callback Server (`127.0.0.1:45821`).
//!
//! Serves:
//! - Static Lừa Chill web app files with strict canonical path-traversal guard
//! - `/auth-callback` & `POST /auth-done` — Google / Discord OAuth redirect bridge
//! - `/__lock-overlay` — Fullscreen always-on-top Lock Overlay HTML
//! - `POST /__focus` — Single-instance wakeup from a second launched process

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const PORT: u16 = 45821;
const MAX_BODY_BYTES: usize = 65_536;

pub struct ServerCallbacks {
    pub on_auth: Box<dyn Fn(String) + Send + Sync>,
    pub on_focus: Box<dyn Fn() + Send + Sync>,
    pub get_asset: Box<dyn Fn(&str) -> Option<(Vec<u8>, String)> + Send + Sync>,
}

const AUTH_CALLBACK_HTML: &str = r##"<!doctype html>
<html lang="vi"><head><meta charset="utf-8"><title>Lừa Chill — Đăng nhập thành công</title>
<style>body{margin:0;height:100vh;display:flex;align-items:center;justify-content:center;background:#0A3323;color:#F7F4D5;font-family:"Segoe UI",system-ui,sans-serif;text-align:center}
.box{background:#F7F4D5;color:#0A3323;border:3px solid #0A3323;border-radius:20px;padding:26px 30px;max-width:420px;box-shadow:0 10px 30px rgba(0,0,0,.35)}
h2{margin:0 0 8px}p{margin:0;color:#105666;font-weight:600}</style></head>
<body><div class="box"><h2 id="t">Đang hoàn tất đăng nhập...</h2><p id="d">Bạn sẽ được đưa về ứng dụng Lừa Chill ngay lập tức.</p></div>
<script>
(function(){
  var payload = location.hash || location.search || '';
  fetch('/auth-done', { method: 'POST', headers: { 'Content-Type': 'text/plain' }, body: payload })
    .then(function(){
      document.getElementById('t').textContent = 'Đăng nhập Lừa Chill thành công! ✓';
      document.getElementById('d').textContent = 'Bạn có thể đóng tab này và quay lại ứng dụng Lừa Chill (Rust).';
      setTimeout(function(){ window.close(); }, 900);
    })
    .catch(function(){
      document.getElementById('t').textContent = 'Không kết nối được ứng dụng Lừa Chill';
      document.getElementById('d').textContent = 'Hãy mở ứng dụng Lừa Chill trên PC và thử đăng nhập lại.';
    });
})();
</script></body></html>"##;

const LOCK_OVERLAY_HTML: &str = r##"<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Lừa Chill — Đã chạm giới hạn</title>
<style>
  *{box-sizing:border-box;margin:0;padding:0}
  html,body{height:100%;font-family:"Nunito","Segoe UI",system-ui,sans-serif;background:rgba(10,51,35,.96);color:#0A3323;user-select:none;overflow:hidden}
  body{display:flex;align-items:center;justify-content:center;padding:24px}
  .card{width:min(460px,94vw);background:#F7F4D5;border:3.5px solid #0A3323;border-radius:26px;padding:30px 26px 24px;text-align:center;box-shadow:0 18px 50px rgba(0,0,0,.45),0 6px 0 #0A3323}
  .badge{display:inline-block;background:#105666;color:#F7F4D5;font-weight:800;font-size:12px;letter-spacing:.5px;padding:6px 14px;border-radius:999px;border:2px solid #0A3323}
  .ico{margin:16px auto 10px;width:78px;height:78px;display:flex;align-items:center;justify-content:center;background:#839958;border:3px solid #0A3323;border-radius:22px;box-shadow:0 4px 0 #0A3323}
  h1{font-size:24px;line-height:1.25;margin-top:8px;color:#0A3323;font-weight:900}
  p{margin:10px 0 22px;font-size:15px;line-height:1.5;color:#105666;font-weight:700}
  .btn{display:block;width:100%;padding:14px 18px;border:2.5px solid #0A3323;border-radius:16px;font:900 16px/1.2 inherit;color:#0A3323;cursor:pointer;box-shadow:0 4px 0 #0A3323;transition:transform .08s}
  .btn:active{transform:translateY(3px);box-shadow:0 1px 0 #0A3323}
  .btn.moss{background:#839958;margin-bottom:12px}
  .btn.rose{background:#D3968C}
  .foot{margin-top:14px;font-size:12.5px;color:#105666;opacity:.85;font-weight:700}
</style>
</head>
<body>
  <div class="card">
    <span class="badge">LỪA CHILL (RUST) • ĐÃ CHẠM GIỚI HẠN</span>
    <div class="ico" aria-hidden="true">
      <svg width="56" height="56" viewBox="0 0 108 108">
        <path fill="#B8B0A6" stroke="#0A3323" stroke-width="3.2" d="M34,42 L28,18 L44,34 Z M74,42 L80,18 L64,34 Z"/>
        <rect x="22" y="34" width="64" height="46" rx="12" fill="#B8B0A6" stroke="#0A3323" stroke-width="3.2"/>
        <rect x="27" y="58" width="54" height="30" rx="10" fill="#F7F4D5" stroke="#0A3323" stroke-width="3.2"/>
        <circle cx="42" cy="49" r="4" fill="#0A3323"/>
        <circle cx="66" cy="49" r="4" fill="#0A3323"/>
        <path d="M44,72 Q54,78 64,72" fill="none" stroke="#0A3323" stroke-width="3.2" stroke-linecap="round"/>
      </svg>
    </div>
    <h1 id="lkTitle">Đã chạm giới hạn màn hình!</h1>
    <p id="lkDetail">Hãy tạm dừng ứng dụng giải trí để cho đôi mắt nghỉ ngơi một chút nhé.</p>
    <button class="btn moss" id="btnReturn">Quay về app Lừa Chill</button>
    <button class="btn rose" id="btnHome">Tắt ứng dụng này &amp; Về màn hình chính</button>
    <div class="foot">Chọn một trong 2 cách trên để tiếp tục — Lừa Chill đang giữ nhịp sống lành mạnh cho bạn.</div>
  </div>
  <script>
  (function(){
    function applyData(data){
      if(!data) return;
      var t = document.getElementById('lkTitle');
      var d = document.getElementById('lkDetail');
      if(t && data.title) t.textContent = data.title;
      if(d && data.detail) d.textContent = data.detail;
    }
    if(window.LuaChillLock){
      window.LuaChillLock.onPayload(applyData);
      if(window.LuaChillLock.getInitial){
        Promise.resolve(window.LuaChillLock.getInitial()).then(applyData).catch(function(){});
      }
      document.getElementById('btnReturn').addEventListener('click', function(){ window.LuaChillLock.returnToApp(); });
      document.getElementById('btnHome').addEventListener('click', function(){ window.LuaChillLock.closeAndHome(); });
    }
  })();
  </script>
</body>
</html>"##;

/// If another Lừa Chill Rust instance is already listening on `127.0.0.1:45821`,
/// asks it to focus its main window and returns `true`.
pub fn notify_running_instance() -> bool {
    let addr = format!("127.0.0.1:{}", PORT);
    let Ok(mut stream) = TcpStream::connect(&addr) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let req = format!(
        "POST /__focus HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        PORT
    );
    let _ = stream.write_all(req.as_bytes());
    let mut buf = [0u8; 64];
    let _ = stream.read(&mut buf);
    true
}

pub fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("json") => "application/json; charset=utf-8",
        Some("webmanifest") => "application/manifest+json; charset=utf-8",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn sanitize_asset_rel_path(url_path: &str) -> Option<String> {
    let decoded = percent_decode(url_path);
    let rel = decoded.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    if rel.contains('\\') || rel.split('/').any(|seg| seg == "..") {
        return None;
    }
    Some(rel.to_string())
}

pub fn resolve_safe_path(root_canon: &Path, url_path: &str) -> Option<PathBuf> {
    let decoded = percent_decode(url_path);
    let rel = decoded.trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let candidate = root_canon.join(rel);
    let canon = fs::canonicalize(&candidate).ok()?;
    if canon.starts_with(root_canon) && canon.is_file() {
        Some(canon)
    } else {
        None
    }
}

pub fn start(www_root: Option<PathBuf>, callbacks: ServerCallbacks) -> std::io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", PORT))?;
    let root_canon = Arc::new(www_root.map(|r| fs::canonicalize(&r).unwrap_or(r)));
    let cb = Arc::new(callbacks);

    thread::spawn(move || {
        for stream_res in listener.incoming() {
            let Ok(stream) = stream_res else { continue };
            let root = Arc::clone(&root_canon);
            let cb = Arc::clone(&cb);
            thread::spawn(move || {
                handle_connection(stream, root.as_ref().map(|p| p.as_path()), &cb);
            });
        }
    });

    Ok(())
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &str,
    body: &[u8],
) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        status,
        content_type,
        body.len(),
        extra_headers
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_connection(mut stream: TcpStream, root_canon: Option<&Path>, cb: &ServerCallbacks) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    let url_path = raw_target.split('?').next().unwrap_or("/");

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if line == "\r\n" || line == "\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        content_length = v.trim().parse::<usize>().unwrap_or(0).min(MAX_BODY_BYTES);
                    }
                }
            }
        }
    }

    if url_path == "/__focus" && method == "POST" {
        (cb.on_focus)();
        write_response(
            &mut stream,
            "200 OK",
            "text/plain; charset=utf-8",
            "Cache-Control: no-store\r\n",
            b"ok",
        );
        return;
    }

    if url_path == "/__lock-overlay" {
        write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            "Cache-Control: no-store\r\n",
            LOCK_OVERLAY_HTML.as_bytes(),
        );
        return;
    }

    if url_path == "/auth-callback" {
        write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            "Cache-Control: no-store\r\n",
            AUTH_CALLBACK_HTML.as_bytes(),
        );
        return;
    }

    if url_path == "/auth-done" && method == "POST" {
        let mut body_bytes = vec![0u8; content_length];
        if content_length > 0 {
            let _ = reader.read_exact(&mut body_bytes);
        }
        let raw = String::from_utf8_lossy(&body_bytes).trim().to_string();
        write_response(
            &mut stream,
            "200 OK",
            "text/plain; charset=utf-8",
            "Cache-Control: no-store\r\n",
            b"ok",
        );
        if !raw.is_empty() {
            let hash = if raw.starts_with('#') {
                raw
            } else if let Some(stripped) = raw.strip_prefix('?') {
                format!("#{}", stripped)
            } else {
                format!("#{}", raw)
            };
            (cb.on_auth)(hash);
        }
        return;
    }

    if let Some(root) = root_canon {
        if let Some(full_path) = resolve_safe_path(root, url_path) {
            if let Ok(bytes) = fs::read(&full_path) {
                write_response(
                    &mut stream,
                    "200 OK",
                    mime_for_path(&full_path),
                    "Cache-Control: no-cache\r\n",
                    &bytes,
                );
                return;
            }
        }
    }

    if let Some(rel) = sanitize_asset_rel_path(url_path) {
        if let Some((bytes, fallback_mime)) = (cb.get_asset)(&rel) {
            let guessed = mime_for_path(Path::new(&rel));
            let content_type = if guessed != "application/octet-stream" || fallback_mime.is_empty()
            {
                guessed
            } else {
                fallback_mime.as_str()
            };
            write_response(
                &mut stream,
                "200 OK",
                content_type,
                "Cache-Control: no-cache\r\n",
                &bytes,
            );
            return;
        }
    }

    write_response(
        &mut stream,
        "404 Not Found",
        "text/plain; charset=utf-8",
        "",
        b"Not found",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_encoded_paths() {
        assert_eq!(percent_decode("/my%20world/index.html"), "/my world/index.html");
        assert_eq!(percent_decode("/core/i18n.js"), "/core/i18n.js");
    }

    #[test]
    fn resolves_mime_types_correctly() {
        assert!(mime_for_path(Path::new("index.html")).starts_with("text/html"));
        assert!(mime_for_path(Path::new("core/engine.js")).starts_with("application/javascript"));
        assert_eq!(mime_for_path(Path::new("icon.svg")), "image/svg+xml");
        assert_eq!(mime_for_path(Path::new("icon.png")), "image/png");
    }

    #[test]
    fn blocks_path_traversal() {
        let dir = std::env::temp_dir().join(format!("luachill_srv_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let ok_file = dir.join("index.html");
        let _ = fs::write(&ok_file, "<h1>hi</h1>");
        let root_canon = fs::canonicalize(&dir).unwrap();

        assert!(resolve_safe_path(&root_canon, "/").is_some());
        assert!(resolve_safe_path(&root_canon, "/index.html").is_some());
        assert!(resolve_safe_path(&root_canon, "/../../etc/passwd").is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitizes_embedded_asset_paths() {
        assert_eq!(sanitize_asset_rel_path("/"), Some("index.html".to_string()));
        assert_eq!(
            sanitize_asset_rel_path("/module-suc-khoe/health.html"),
            Some("module-suc-khoe/health.html".to_string())
        );
        assert_eq!(sanitize_asset_rel_path("/../secret"), None);
        assert_eq!(sanitize_asset_rel_path("/%2e%2e/secret"), None);
        assert_eq!(sanitize_asset_rel_path("/a\\b"), None);
    }
}
