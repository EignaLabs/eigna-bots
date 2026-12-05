use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Registered loopback callback address for `Eigna Bots` desktop sign-in handoff.
pub const DEFAULT_CALLBACK_ADDR: &str = "127.0.0.1:4950";
/// Plan A waits up to 10 seconds for the instant loopback callback with zero polling.
pub const PLAN_A_WEBHOOK_WAIT_MS: u64 = 10_000;
/// Plan B fallback polls every 3 seconds (max 20 req/min, under the 30 req/min gateway cap).
pub const PLAN_B_POLL_INTERVAL_MS: u64 = 3_000;
/// Listener and wait loop slice interval.
pub const CALLBACK_SLICE_MS: u64 = 100;

const SUCCESS_HTML: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<title>Eigna Bots</title>\
<style>body{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;\
background:#f2f3f5;color:#0d0e10;font-family:-apple-system,BlinkMacSystemFont,sans-serif;}\
.card{max-width:360px;padding:28px 32px;border-radius:16px;background:#fff;\
border:1px solid rgba(13,14,16,.12);text-align:center;}\
h1{margin:0 0 8px;font-size:18px;font-weight:600;}\
p{margin:0;font-size:14px;line-height:1.5;color:#525760;}</style></head>\
<body><div class=\"card\"><h1>Eigna Bots</h1>\
<p>Signed in to Eigna Bots \u{2014} you can close this tab.</p></div></body></html>";

const BAD_REQUEST_RESPONSE: &str = "HTTP/1.1 400 Bad Request\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
Cache-Control: no-store\r\n\
Content-Length: 11\r\n\
Connection: close\r\n\r\n\
Bad Request";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallbackWaitOutcome {
    CallbackReceived,
    TimedOut,
    Cancelled,
}

/// Returns how long Plan A waits before falling back to Plan B polling.
pub fn plan_a_initial_wait_ms(listener_bound: bool) -> u64 {
    if listener_bound {
        PLAN_A_WEBHOOK_WAIT_MS
    } else {
        0
    }
}

/// Parses an HTTP request line (`GET <path>?...handoff_id=<id> HTTP/1.1`) and validates
/// that the method is `GET` and the `handoff_id` query parameter matches `expected_handoff_id`.
pub fn parse_handoff_callback_request(request_line: &str, expected_handoff_id: &str) -> bool {
    let expected = expected_handoff_id.trim();
    if expected.is_empty() {
        return false;
    }
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return false;
    };
    let Some(target) = parts.next() else {
        return false;
    };
    if method != "GET" || !target.starts_with('/') {
        return false;
    }
    let Some((_, query)) = target.split_once('?') else {
        return false;
    };
    query.split('&').any(|pair| {
        pair.split_once('=')
            .is_some_and(|(k, v)| k == "handoff_id" && v == expected)
    })
}

/// Sleeps up to `duration_ms` in 100 ms slices while watching `cancel` and `callback_rx`.
pub fn wait_for_callback_or_cancel(
    cancel: &Arc<AtomicBool>,
    callback_rx: Option<&Receiver<()>>,
    duration_ms: u64,
) -> CallbackWaitOutcome {
    if cancel.load(Ordering::Relaxed) {
        return CallbackWaitOutcome::Cancelled;
    }
    if callback_rx.is_some_and(|rx| rx.try_recv().is_ok()) {
        return CallbackWaitOutcome::CallbackReceived;
    }
    let slices = duration_ms.div_ceil(CALLBACK_SLICE_MS);
    for _ in 0..slices {
        thread::sleep(Duration::from_millis(CALLBACK_SLICE_MS));
        if cancel.load(Ordering::Relaxed) {
            return CallbackWaitOutcome::Cancelled;
        }
        if callback_rx.is_some_and(|rx| rx.try_recv().is_ok()) {
            return CallbackWaitOutcome::CallbackReceived;
        }
    }
    CallbackWaitOutcome::TimedOut
}

/// Lightweight stdlib loopback HTTP listener for instant browser sign-in callbacks.
pub struct LoopbackCallbackListener;

impl LoopbackCallbackListener {
    /// Binds a non-blocking loopback listener on `addr` and spawns a background thread that
    /// fires the returned channel the instant a matching `GET ...?handoff_id=<expected>` arrives.
    /// Returns `None` if the port is already in use so Plan B polling takes over cleanly.
    pub fn bind(
        addr: &str,
        expected_handoff_id: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> Option<Receiver<()>> {
        Self::bind_with_handle(addr, expected_handoff_id, cancel).map(|(_, rx, _)| rx)
    }

    /// Same as [`Self::bind`], also returning the bound [`SocketAddr`] and worker [`JoinHandle`].
    pub fn bind_with_handle(
        addr: &str,
        expected_handoff_id: impl Into<String>,
        cancel: Arc<AtomicBool>,
    ) -> Option<(SocketAddr, Receiver<()>, JoinHandle<()>)> {
        let listener = TcpListener::bind(addr).ok()?;
        let local_addr = listener.local_addr().ok()?;
        listener.set_nonblocking(true).ok()?;

        let expected = expected_handoff_id.into();
        let (tx, rx) = mpsc::channel::<()>();

        let handle = thread::Builder::new()
            .name("eigna-handoff-callback".into())
            .spawn(move || {
                let success_response = format!(
                    "HTTP/1.1 200 OK\r\n\
                     Content-Type: text/html; charset=utf-8\r\n\
                     Cache-Control: no-store\r\n\
                     Content-Length: {}\r\n\
                     Connection: close\r\n\r\n{}",
                    SUCCESS_HTML.len(),
                    SUCCESS_HTML
                );

                while !cancel.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

                            let mut buf = [0u8; 4096];
                            let n = stream.read(&mut buf).unwrap_or(0);
                            let raw = String::from_utf8_lossy(&buf[..n]);
                            let request_line = raw.lines().next().unwrap_or("");

                            if parse_handoff_callback_request(request_line, &expected) {
                                let _ = stream.write_all(success_response.as_bytes());
                                let _ = stream.flush();
                                let _ = tx.send(());
                                break;
                            } else {
                                let _ = stream.write_all(BAD_REQUEST_RESPONSE.as_bytes());
                                let _ = stream.flush();
                            }
                        }
                        Err(err) if err.kind() == ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(CALLBACK_SLICE_MS));
                        }
                        Err(_) => break,
                    }
                }
            })
            .ok()?;

        Some((local_addr, rx, handle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    fn send_raw_http(addr: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(addr).expect("connect to loopback listener");
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream.flush().unwrap();
        let mut resp = String::new();
        let _ = stream.read_to_string(&mut resp);
        resp
    }

    #[test]
    fn parses_valid_and_rejects_invalid_callback_request_lines() {
        let id = "fa9fec78-6529-4762-afa3-708481f3c6fa";
        assert!(parse_handoff_callback_request(
            &format!("GET /auth/return?handoff_id={id} HTTP/1.1"),
            id
        ));
        assert!(parse_handoff_callback_request(
            &format!("GET /sign?foo=1&handoff_id={id}&bar=2 HTTP/1.1"),
            id
        ));
        assert!(!parse_handoff_callback_request(
            &format!("POST /auth/return?handoff_id={id} HTTP/1.1"),
            id
        ));
        assert!(!parse_handoff_callback_request(
            "GET /auth/return?handoff_id=wrong-id HTTP/1.1",
            id
        ));
        assert!(!parse_handoff_callback_request(
            "GET /favicon.ico HTTP/1.1",
            id
        ));
        assert!(!parse_handoff_callback_request(
            &format!("GET /auth/return?handoff_id={id} HTTP/1.1"),
            ""
        ));
    }

    #[test]
    fn loopback_listener_rejects_wrong_id_and_fires_immediately_on_match() {
        for path in ["/auth/return", "/sign"] {
            let expected = "handoff-uuid-1234";
            let cancel = Arc::new(AtomicBool::new(false));
            let (addr, rx, handle) = LoopbackCallbackListener::bind_with_handle(
                "127.0.0.1:0",
                expected,
                Arc::clone(&cancel),
            )
            .expect("bind ephemeral loopback listener");

            // Wrong handoff_id returns 400 and does NOT fire signal.
            let bad_resp = send_raw_http(
                addr,
                &format!("GET {path}?handoff_id=wrong-uuid HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"),
            );
            assert!(
                bad_resp.starts_with("HTTP/1.1 400 Bad Request"),
                "expected 400, got: {bad_resp}"
            );
            assert!(rx.try_recv().is_err());

            // Matching handoff_id returns 200 OK HTML and immediately fires signal.
            let ok_resp = send_raw_http(
                addr,
                &format!("GET {path}?handoff_id={expected} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"),
            );
            assert!(
                ok_resp.starts_with("HTTP/1.1 200 OK"),
                "expected 200 OK, got: {ok_resp}"
            );
            assert!(ok_resp.contains("Cache-Control: no-store"));
            assert!(ok_resp.contains("Signed in to Eigna Bots"));
            assert!(ok_resp.contains("you can close this tab."));
            assert!(!ok_resp.contains("--"));

            rx.recv_timeout(Duration::from_secs(1))
                .expect("signal must fire immediately");
            handle.join().expect("listener thread exits cleanly");
        }
    }

    #[test]
    fn cancel_flag_shuts_down_listener_cleanly_and_plan_a_transitions_to_plan_b() {
        let cancel = Arc::new(AtomicBool::new(false));
        let (_addr, rx, handle) = LoopbackCallbackListener::bind_with_handle(
            "127.0.0.1:0",
            "handoff-cancel-test",
            Arc::clone(&cancel),
        )
        .expect("bind ephemeral loopback listener");

        cancel.store(true, Ordering::Relaxed);
        handle
            .join()
            .expect("listener thread shuts down cleanly on cancel");
        assert!(rx.try_recv().is_err());

        // Plan A waits 10s when loopback listener is bound, 0ms when falling straight to Plan B.
        assert_eq!(plan_a_initial_wait_ms(true), 10_000);
        assert_eq!(plan_a_initial_wait_ms(false), 0);
        assert_eq!(PLAN_B_POLL_INTERVAL_MS, 3_000);
        assert_eq!(
            wait_for_callback_or_cancel(&cancel, Some(&rx), 10_000),
            CallbackWaitOutcome::Cancelled
        );

        let active = Arc::new(AtomicBool::new(false));
        let (tx2, rx2) = mpsc::channel();
        tx2.send(()).unwrap();
        assert_eq!(
            wait_for_callback_or_cancel(&active, Some(&rx2), 10_000),
            CallbackWaitOutcome::CallbackReceived
        );
    }
}
