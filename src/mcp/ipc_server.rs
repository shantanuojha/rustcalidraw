use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use crate::mcp::{JsonRpcRequest, JsonRpcResponse, SERVER_NAME, SERVER_VERSION};

pub struct McpPendingCall {
    pub request: JsonRpcRequest,
    pub reply_tx: mpsc::Sender<Option<JsonRpcResponse>>,
}

pub struct McpIpcServer {
    pub port: u16,
    pub rx: mpsc::Receiver<McpPendingCall>,
    shutdown: Arc<AtomicBool>,
}

impl McpIpcServer {
    /// Starts a localhost-only (`127.0.0.1`) HTTP/JSON-RPC MCP server on `port`
    /// (`0` selects an OS-assigned ephemeral port, ideal for integration tests).
    pub fn start(port: u16, wake_gui: Arc<dyn Fn() + Send + Sync>) -> Result<Self, String> {
        let listener = TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("Failed to bind 127.0.0.1:{port}: {e}"))?;
        let actual_port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();
        listener
            .set_nonblocking(false)
            .map_err(|e| e.to_string())?;

        let (tx, rx) = mpsc::channel::<McpPendingCall>();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_bg = Arc::clone(&shutdown);

        thread::Builder::new()
            .name("rustcalidraw-mcp-ipc".to_string())
            .spawn(move || {
                for incoming in listener.incoming() {
                    if shutdown_bg.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = incoming else {
                        continue;
                    };
                    let tx_clone = tx.clone();
                    let wake_clone = Arc::clone(&wake_gui);
                    thread::spawn(move || {
                        handle_http_connection(stream, actual_port, tx_clone, wake_clone);
                    });
                }
            })
            .map_err(|e| format!("Failed to spawn MCP IPC thread: {e}"))?;

        Ok(Self {
            port: actual_port,
            rx,
            shutdown,
        })
    }

    pub fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        let addr: SocketAddr = ([127, 0, 0, 1], self.port).into();
        let _ = TcpStream::connect_timeout(&addr, Duration::from_millis(50));
    }
}

impl Drop for McpIpcServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_http_connection(
    mut stream: TcpStream,
    port: u16,
    tx: mpsc::Sender<McpPendingCall>,
    wake_gui: Arc<dyn Fn() + Send + Sync>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let Some((method, path, body)) = read_http_request(&mut stream) else {
        return;
    };

    if method == "OPTIONS" {
        let _ = write_http_response(&mut stream, 204, "text/plain", "");
        return;
    }

    if method == "GET" && path == "/health" {
        let payload = serde_json::json!({
            "status": "ok",
            "server": SERVER_NAME,
            "version": SERVER_VERSION,
            "port": port,
        })
        .to_string();
        let _ = write_http_response(&mut stream, 200, "application/json", &payload);
        return;
    }

    if method != "POST" {
        let _ = write_http_response(
            &mut stream,
            405,
            "application/json",
            r#"{"error":"Use POST /mcp with MCP JSON-RPC 2.0 body or GET /health"}"#,
        );
        return;
    }

    let req: JsonRpcRequest = match serde_json::from_slice(&body) {
        Ok(r) => r,
        Err(err) => {
            let resp = JsonRpcResponse::err(None, -32700, format!("Parse error: {err}"));
            let s = serde_json::to_string(&resp).unwrap_or_default();
            let _ = write_http_response(&mut stream, 400, "application/json", &s);
            return;
        }
    };

    let (reply_tx, reply_rx) = mpsc::channel();
    if tx.send(McpPendingCall { request: req, reply_tx }).is_err() {
        let resp = JsonRpcResponse::err(None, -32603, "GUI channel closed");
        let s = serde_json::to_string(&resp).unwrap_or_default();
        let _ = write_http_response(&mut stream, 503, "application/json", &s);
        return;
    }

    // Wake the GUI immediately even when unfocused
    wake_gui();

    match reply_rx.recv_timeout(Duration::from_secs(15)) {
        Ok(Some(resp)) => {
            let s = serde_json::to_string(&resp).unwrap_or_default();
            let _ = write_http_response(&mut stream, 200, "application/json", &s);
        }
        Ok(None) => {
            let _ = write_http_response(&mut stream, 202, "application/json", "");
        }
        Err(_) => {
            let resp = JsonRpcResponse::err(None, -32603, "Timed out waiting for GUI thread");
            let s = serde_json::to_string(&resp).unwrap_or_default();
            let _ = write_http_response(&mut stream, 504, "application/json", &s);
        }
    }
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).ok()? == 0 {
        return None;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    // Cap body size to 16 MB for safety
    if content_length > 16 * 1024 * 1024 {
        return None;
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).ok()?;
    }
    Some((method, path, body))
}

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        405 => "Method Not Allowed",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    };
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, Accept, Mcp-Session-Id\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !body.is_empty() {
        stream.write_all(body.as_bytes())?;
    }
    stream.flush()
}

/// Checks if a live Rustcalidraw GUI MCP server is responding on `127.0.0.1:port`.
pub fn check_live_gui_health(port: u16) -> bool {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(200)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    let req = format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    resp.starts_with("HTTP/1.1 200")
}

/// Sends a JSON-RPC 2.0 MCP request to a live GUI instance on `127.0.0.1:port`.
pub fn send_to_live_gui(
    port: u16,
    request: &JsonRpcRequest,
) -> Result<Option<JsonRpcResponse>, String> {
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))
        .map_err(|e| format!("GUI not reachable on 127.0.0.1:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let body = serde_json::to_string(request).map_err(|e| e.to_string())?;
    let http_req = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: 127.0.0.1:{port}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {body}",
        body.len()
    );
    stream
        .write_all(http_req.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw);
    let Some((headers, resp_body)) = text.split_once("\r\n\r\n") else {
        return Err("Malformed HTTP response from GUI".to_string());
    };
    if headers.starts_with("HTTP/1.1 202") || resp_body.trim().is_empty() {
        return Ok(None);
    }
    let parsed: JsonRpcResponse = serde_json::from_str(resp_body.trim())
        .map_err(|e| format!("Invalid JSON-RPC response from GUI: {e}"))?;
    Ok(Some(parsed))
}
