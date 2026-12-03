use anyhow::Result;
use foxen_core::{AccountManager, AccountProfile, EventBus};
use foxen_secrets::SecretStore;
use funpay_client::FunPayClient;
use secrecy::SecretString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

static IS_AUTH_SERVER_RUNNING: AtomicBool = AtomicBool::new(false);
static CANCEL_AUTH_FLAG: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BrowserAuthSessionInfo {
    pub port: u16,
    pub session_id: String,
    pub url: String,
}

fn generate_session_token() -> String {
    use std::time::SystemTime;
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{:x}{:08x}", now, pid)
}

fn render_auth_page(port: u16, session_id: &str) -> String {
    let bookmarklet = format!(
        "javascript:(function(){{\
            try{{\
                var m=document.cookie.match(/(?:^|;\\s*)golden_key=([^;]+)/);\
                if(!m||!m[1]){{\
                    alert('⚠️ Cookie golden_key не найден на этой странице!\\n\\nУбедитесь, что вы авторизованы на funpay.com в этой вкладке.');\
                    return;\
                }}\
                var k=m[1];\
                var u='http://127.0.0.1:{}/auth';\
                fetch(u,{{method:'POST',mode:'cors',headers:{{'Content-Type':'application/json'}},body:JSON.stringify({{session:'{}',key:k}})}})\
                    .then(function(r){{return r.json();}})\
                    .then(function(d){{\
                        if(d.ok){{\
                            alert('🎉 Успешно! Аккаунт '+d.username+' подключен к Noctilun.');\
                        }}else{{\
                            alert('❌ Ошибка: '+(d.error||'Не удалось подтвердить ключ'));\
                        }}\
                    }})\
                    .catch(function(e){{\
                        alert('❌ Ошибка связи с Noctilun: '+e.message);\
                    }});\
            }}catch(e){{\
                alert('Ошибка: '+e.message);\
            }}\
        }})();",
        port, session_id
    );

    format!(
        r#"<!DOCTYPE html>
<html lang="ru">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Noctilun • Авторизация FunPay</title>
  <style>
    *, *::before, *::after {{ box-sizing: border-box; margin: 0; padding: 0; }}
    body {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: #0f1117;
      color: #e2e8f0;
      min-height: 100vh;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 24px;
      line-height: 1.5;
    }}
    .auth-card {{
      background: rgba(22, 26, 38, 0.85);
      border: 1px solid rgba(255, 255, 255, 0.18);
      border-radius: 20px;
      padding: 36px 32px;
      max-width: 520px;
      width: 100%;
      box-shadow: 0 20px 50px rgba(0, 0, 0, 0.6), inset 0 1px 1px rgba(255, 255, 255, 0.25);
      backdrop-filter: blur(20px);
    }}
    .brand-row {{
      display: flex;
      align-items: center;
      gap: 12px;
      margin-bottom: 24px;
    }}
    .brand-logo {{
      width: 42px;
      height: 42px;
      background: linear-gradient(135deg, #6366f1 0%, #4338ca 100%);
      border-radius: 12px;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 22px;
      box-shadow: 0 4px 14px rgba(99, 102, 241, 0.4);
    }}
    .brand-title {{
      font-size: 20px;
      font-weight: 700;
      color: #f8fafc;
      letter-spacing: -0.01em;
    }}
    .brand-sub {{
      font-size: 13px;
      color: #94a3b8;
    }}
    .section-box {{
      background: rgba(15, 17, 26, 0.6);
      border: 1px solid rgba(255, 255, 255, 0.1);
      border-radius: 14px;
      padding: 18px;
      margin-bottom: 20px;
    }}
    .section-title {{
      font-size: 14px;
      font-weight: 600;
      color: #f1f5f9;
      margin-bottom: 8px;
      display: flex;
      align-items: center;
      gap: 8px;
    }}
    .section-desc {{
      font-size: 12.5px;
      color: #94a3b8;
      margin-bottom: 14px;
      line-height: 1.45;
    }}
    .bookmarklet-btn {{
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 8px;
      width: 100%;
      padding: 12px 18px;
      background: linear-gradient(135deg, #4f46e5 0%, #3730a3 100%);
      color: #ffffff;
      text-decoration: none;
      font-weight: 600;
      font-size: 13.5px;
      border-radius: 10px;
      border: 1px solid rgba(255, 255, 255, 0.3);
      box-shadow: 0 4px 16px rgba(79, 70, 229, 0.35);
      cursor: grab;
      user-select: none;
    }}
    .bookmarklet-btn:active {{
      cursor: grabbing;
    }}
    .hint-step {{
      display: flex;
      align-items: flex-start;
      gap: 10px;
      font-size: 12px;
      color: #cbd5e1;
      margin-top: 10px;
    }}
    .step-num {{
      width: 18px;
      height: 18px;
      border-radius: 50%;
      background: rgba(99, 102, 241, 0.25);
      color: #a5b4fc;
      font-weight: 600;
      display: flex;
      align-items: center;
      justify-content: center;
      flex-shrink: 0;
      font-size: 11px;
    }}
    .divider {{
      text-align: center;
      font-size: 12px;
      color: #64748b;
      margin: 18px 0;
      position: relative;
    }}
    .divider::before, .divider::after {{
      content: '';
      position: absolute;
      top: 50%;
      width: 42%;
      height: 1px;
      background: rgba(255, 255, 255, 0.1);
    }}
    .divider::before {{ left: 0; }}
    .divider::after {{ right: 0; }}
    .input-row {{
      display: flex;
      gap: 8px;
    }}
    .key-field {{
      flex: 1;
      background: rgba(10, 12, 18, 0.7);
      border: 1px solid rgba(255, 255, 255, 0.15);
      border-radius: 10px;
      padding: 10px 14px;
      color: #f8fafc;
      font-size: 13px;
      outline: none;
      font-family: monospace;
    }}
    .key-field:focus {{
      border-color: #6366f1;
      box-shadow: 0 0 0 2px rgba(99, 102, 241, 0.25);
    }}
    .submit-btn {{
      background: #2563eb;
      color: #ffffff;
      border: none;
      border-radius: 10px;
      padding: 0 18px;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
      transition: background 0.15s;
      white-space: nowrap;
    }}
    .submit-btn:hover {{
      background: #1d4ed8;
    }}
    .status-msg {{
      margin-top: 12px;
      font-size: 12.5px;
      border-radius: 8px;
      padding: 10px 12px;
      display: none;
    }}
    .status-msg.success {{
      display: block;
      background: rgba(16, 185, 129, 0.15);
      border: 1px solid rgba(16, 185, 129, 0.35);
      color: #34d399;
    }}
    .status-msg.error {{
      display: block;
      background: rgba(239, 68, 68, 0.15);
      border: 1px solid rgba(239, 68, 68, 0.35);
      color: #f87171;
    }}
    .funpay-link {{
      display: block;
      text-align: center;
      margin-top: 18px;
      color: #818cf8;
      font-size: 13px;
      text-decoration: none;
    }}
    .funpay-link:hover {{
      text-decoration: underline;
    }}
  </style>
</head>
<body>
  <div class="auth-card">
    <div class="brand-row">
      <div class="brand-logo">🌙</div>
      <div>
        <h1 class="brand-title">Noctilun</h1>
        <p class="brand-sub">Авторизация через браузер</p>
      </div>
    </div>

    <!-- Quick Bookmarklet Method -->
    <div class="section-box">
      <div class="section-title">
        <span>⚡ Способ 1: Экспресс-вход в 1 клик</span>
      </div>
      <p class="section-desc">
        Перетащите кнопку ниже на панель закладок вашего браузера. Затем откройте FunPay и нажмите на созданную закладку:
      </p>

      <a href="{}" class="bookmarklet-btn" title="Перетащите на панель закладок браузера">
        🔗 Авторизовать Noctilun
      </a>

      <div class="hint-step">
        <span class="step-num">1</span>
        <span>Перетащите кнопку выше на панель закладок (Ctrl+Shift+B, если панель скрыта).</span>
      </div>
      <div class="hint-step">
        <span class="step-num">2</span>
        <span>Откройте <a href="https://funpay.com" target="_blank" style="color:#a5b4fc">funpay.com</a> и убедитесь, что вы вошли в профиль.</span>
      </div>
      <div class="hint-step">
        <span class="step-num">3</span>
        <span>Нажмите на закладку — ключ моментально и безопасно передастся в Noctilun!</span>
      </div>
    </div>

    <div class="divider">ИЛИ</div>

    <!-- Manual Field Method -->
    <div class="section-box" style="margin-bottom: 0;">
      <div class="section-title">
        <span>🔑 Способ 2: Вставка golden_key</span>
      </div>
      <p class="section-desc">
        Вставьте значение cookie <code>golden_key</code> из FunPay:
      </p>

      <form id="key-form" onsubmit="submitKey(event)">
        <div class="input-row">
          <input
            id="key-input"
            type="password"
            placeholder="Вставьте golden_key..."
            class="key-field"
            required
            autocomplete="off"
          />
          <button type="submit" id="submit-btn" class="submit-btn">Войти</button>
        </div>
      </form>

      <div id="status-box" class="status-msg"></div>
    </div>

    <a href="https://funpay.com" target="_blank" class="funpay-link">
      Открыть сайт FunPay в новой вкладке ↗
    </a>
  </div>

  <script>
    const port = {};
    const sessionId = '{}';

    async function submitKey(e) {{
      e.preventDefault();
      const input = document.getElementById('key-input');
      const btn = document.getElementById('submit-btn');
      const box = document.getElementById('status-box');
      const key = input.value.trim();

      if (!key) return;

      btn.disabled = true;
      btn.innerText = 'Проверка...';
      box.className = 'status-msg';
      box.style.display = 'none';

      try {{
        const res = await fetch('/auth', {{
          method: 'POST',
          headers: {{ 'Content-Type': 'application/json' }},
          body: JSON.stringify({{ session: sessionId, key }})
        }});
        const data = await res.json();

        if (data.ok) {{
          box.className = 'status-msg success';
          box.innerHTML = '🎉 <b>Успешно!</b> Аккаунт <b>' + data.username + '</b> подключен. Можете закрыть эту вкладку и вернуться в Noctilun.';
          box.style.display = 'block';
          input.value = '';
          setTimeout(() => {{
            window.close();
          }}, 3500);
        }} else {{
          box.className = 'status-msg error';
          box.innerText = '❌ ' + (data.error || 'Неверный ключ golden_key');
          box.style.display = 'block';
        }}
      }} catch (err) {{
        box.className = 'status-msg error';
        box.innerText = '❌ Ошибка связи с приложением: ' + err.message;
        box.style.display = 'block';
      }} finally {{
        btn.disabled = false;
        btn.innerText = 'Войти';
      }}
    }}
  </script>
</body>
</html>"#,
        bookmarklet, port, session_id
    )
}

pub async fn start_browser_login_server(
    app: AppHandle,
    account_mgr: AccountManager,
    secret_store: Arc<dyn SecretStore>,
    event_bus: EventBus,
) -> Result<BrowserAuthSessionInfo, String> {
    CANCEL_AUTH_FLAG.store(false, Ordering::SeqCst);

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Не удалось привязать локальный порт: {}", e))?;

    let port = listener
        .local_addr()
        .map_err(|e| format!("Не удалось получить локальный адрес: {}", e))?
        .port();

    let session_id = generate_session_token();
    let url = format!("http://127.0.0.1:{}/?session={}", port, session_id);

    IS_AUTH_SERVER_RUNNING.store(true, Ordering::SeqCst);

    let server_app = app.clone();
    let expected_session = session_id.clone();

    tokio::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(300);

        while !CANCEL_AUTH_FLAG.load(Ordering::SeqCst) && Instant::now() < deadline {
            let accept_future = listener.accept();
            tokio::pin!(accept_future);

            let timeout_future = tokio::time::sleep(Duration::from_millis(500));
            tokio::pin!(timeout_future);

            tokio::select! {
                res = &mut accept_future => {
                    if let Ok((mut stream, _)) = res {
                        let mut buf = [0u8; 8192];
                        let n = match stream.read(&mut buf).await {
                            Ok(n) if n > 0 => n,
                            _ => continue,
                        };

                        let request_str = String::from_utf8_lossy(&buf[..n]);
                        let (head_part, body_part) = request_str
                            .split_once("\r\n\r\n")
                            .unwrap_or((request_str.as_ref(), ""));
                        let first_line = head_part.lines().next().unwrap_or_default();
                        let parts: Vec<&str> = first_line.split_whitespace().collect();

                        if parts.len() < 2 {
                            continue;
                        }

                        let method = parts[0];
                        let uri = parts[1];

                        let mut host_ok = false;
                        let mut origin_header: Option<String> = None;
                        for line in head_part.lines().skip(1) {
                            if let Some((hname, hval)) = line.split_once(':') {
                                let name_l = hname.trim().to_ascii_lowercase();
                                let val_t = hval.trim();
                                if name_l == "host" {
                                    host_ok = val_t == format!("127.0.0.1:{}", port)
                                        || val_t == format!("localhost:{}", port);
                                } else if name_l == "origin" {
                                    origin_header = Some(val_t.to_string());
                                }
                            }
                        }

                        if !host_ok {
                            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = stream.write_all(resp.as_bytes()).await;
                            continue;
                        }

                        let allowed_origin = origin_header.as_deref().and_then(|orig| {
                            if orig == format!("http://127.0.0.1:{}", port)
                                || orig == format!("http://localhost:{}", port)
                                || orig == "https://funpay.com"
                            {
                                Some(orig.to_string())
                            } else {
                                None
                            }
                        });

                        if origin_header.is_some() && allowed_origin.is_none() {
                            let resp = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = stream.write_all(resp.as_bytes()).await;
                            continue;
                        }

                        let cors_origin_line = allowed_origin
                            .as_deref()
                            .map(|o| format!("Access-Control-Allow-Origin: {}\r\nVary: Origin\r\n", o))
                            .unwrap_or_default();

                        // 1. CORS Preflight (only for allowed origins on /auth)
                        if method == "OPTIONS" {
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\n\
                                 {}\
                                 Access-Control-Allow-Methods: POST, OPTIONS\r\n\
                                 Access-Control-Allow-Headers: Content-Type\r\n\
                                 Access-Control-Max-Age: 300\r\n\
                                 Content-Length: 0\r\n\
                                 Connection: close\r\n\r\n",
                                cors_origin_line
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                            continue;
                        }

                        let (path, _query) = match uri.split_once('?') {
                            Some((p, q)) => (p, q),
                            None => (uri, ""),
                        };

                        // 2. Serve Web UI (never expose CORS on /)
                        if method == "GET" && (path == "/" || path == "/index.html") {
                            let html = render_auth_page(port, &expected_session);
                            let resp = format!(
                                "HTTP/1.1 200 OK\r\n\
                                 Content-Type: text/html; charset=utf-8\r\n\
                                 Content-Length: {}\r\n\
                                 Connection: close\r\n\r\n{}",
                                html.len(),
                                html
                            );
                            let _ = stream.write_all(resp.as_bytes()).await;
                            continue;
                        }

                        // 3. Handle /auth or /callback (POST JSON body only)
                        if path == "/auth" || path == "/callback" {
                            if method != "POST" {
                                let err_body = r#"{"ok":false,"error":"Method Not Allowed: use POST"}"#;
                                let resp = format!(
                                    "HTTP/1.1 405 Method Not Allowed\r\n\
                                     Content-Type: application/json; charset=utf-8\r\n\
                                     Content-Length: {}\r\n\
                                     {}Connection: close\r\n\r\n{}",
                                    err_body.len(),
                                    cors_origin_line,
                                    err_body
                                );
                                let _ = stream.write_all(resp.as_bytes()).await;
                                continue;
                            }

                            let parsed_body = serde_json::from_str::<serde_json::Value>(body_part.trim()).ok();
                            let req_session = parsed_body
                                .as_ref()
                                .and_then(|v| v.get("session").and_then(|s| s.as_str()))
                                .unwrap_or_default()
                                .to_string();
                            let req_key = parsed_body
                                .as_ref()
                                .and_then(|v| v.get("key").and_then(|s| s.as_str()))
                                .unwrap_or_default()
                                .to_string();

                            if req_session != expected_session {
                                let err_body = r#"{"ok":false,"error":"Недействительная сессия авторизации"}"#;
                                let resp = format!(
                                    "HTTP/1.1 403 Forbidden\r\n\
                                     Content-Type: application/json; charset=utf-8\r\n\
                                     Content-Length: {}\r\n\
                                     {}Connection: close\r\n\r\n{}",
                                    err_body.len(),
                                    cors_origin_line,
                                    err_body
                                );
                                let _ = stream.write_all(resp.as_bytes()).await;
                                continue;
                            }

                            if req_key.trim().is_empty() {
                                let err_body = r#"{"ok":false,"error":"Ключ golden_key не может быть пустым"}"#;
                                let resp = format!(
                                    "HTTP/1.1 400 Bad Request\r\n\
                                     Content-Type: application/json; charset=utf-8\r\n\
                                     Content-Length: {}\r\n\
                                     {}Connection: close\r\n\r\n{}",
                                    err_body.len(),
                                    cors_origin_line,
                                    err_body
                                );
                                let _ = stream.write_all(resp.as_bytes()).await;
                                continue;
                            }

                            // Authenticate key against FunPay
                            let client = FunPayClient::new();
                            match client.authenticate(&req_key).await {
                                Ok(parsed) => {
                                    let profile = AccountProfile {
                                        id: parsed.id,
                                        username: parsed.username,
                                        avatar_url: parsed.avatar_url,
                                        balance_rub: parsed.balance_rub,
                                        currency: parsed.currency,
                                        active_orders_count: parsed.active_orders_count,
                                        unread_chats_count: parsed.unread_chats_count,
                                        is_online: parsed.is_online,
                                    };

                                    // Store secret safely in Windows Credential Manager
                                    let secret_key = format!("account_{}", profile.id);
                                    let _ = secret_store
                                        .set_secret(&secret_key, SecretString::new(req_key.into()))
                                        .await;

                                    let _ = account_mgr.add_or_update_account(profile.clone());

                                    event_bus.emit(
                                        "account://updated",
                                        serde_json::to_value(&profile).unwrap_or_default(),
                                    );
                                    let _ = server_app.emit("account://updated", &profile);
                                    let _ = server_app.emit("account://active_changed", &profile.id);
                                    let _ = server_app.emit("auth://browser_login_success", &profile);

                                    let success_json = serde_json::json!({
                                        "ok": true,
                                        "username": profile.username,
                                        "id": profile.id
                                    }).to_string();

                                    let resp = format!(
                                        "HTTP/1.1 200 OK\r\n\
                                         Content-Type: application/json; charset=utf-8\r\n\
                                         Content-Length: {}\r\n\
                                         {}Connection: close\r\n\r\n{}",
                                        success_json.len(),
                                        cors_origin_line,
                                        success_json
                                    );
                                    let _ = stream.write_all(resp.as_bytes()).await;

                                    // Complete and close server
                                    IS_AUTH_SERVER_RUNNING.store(false, Ordering::SeqCst);
                                    break;
                                }
                                Err(e) => {
                                    let err_body = serde_json::json!({
                                        "ok": false,
                                        "error": format!("Ошибка FunPay: {}", e)
                                    }).to_string();

                                    let resp = format!(
                                        "HTTP/1.1 400 Bad Request\r\n\
                                         Content-Type: application/json; charset=utf-8\r\n\
                                         Content-Length: {}\r\n\
                                         {}Connection: close\r\n\r\n{}",
                                        err_body.len(),
                                        cors_origin_line,
                                        err_body
                                    );
                                    let _ = stream.write_all(resp.as_bytes()).await;
                                }
                            }
                        }
                    }
                }
                _ = &mut timeout_future => {
                    // Loop check for cancellation
                }
            }
        }

        IS_AUTH_SERVER_RUNNING.store(false, Ordering::SeqCst);
    });

    // Automatically open external browser on Windows
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(&url)
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn();
    }

    Ok(BrowserAuthSessionInfo {
        port,
        session_id,
        url,
    })
}

pub fn cancel_browser_login() {
    CANCEL_AUTH_FLAG.store(true, Ordering::SeqCst);
    IS_AUTH_SERVER_RUNNING.store(false, Ordering::SeqCst);
}
