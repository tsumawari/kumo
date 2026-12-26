//! Lightweight RFC 6455 WebSocket client for Kumo live backend updates (`/ws/events`, `/ws/top-tasks`).
//! Works over plain HTTP (`ws://`) for LAN/Tailscale/WireGuard Go backend connections.

use base64::Engine as _;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const MAX_FRAME_BYTES: usize = 1024 * 1024;

pub struct WsHandle {
    stop: Arc<AtomicBool>,
}

impl WsHandle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for WsHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Spawns a reconnecting WebSocket listener thread for `ws_suffix` (e.g. `"/ws/events"`).
pub fn spawn_ws_stream<F, D>(
    base_http_url: impl Into<String>,
    ws_suffix: impl Into<String>,
    mut on_text: F,
    mut on_disconnect: D,
) -> WsHandle
where
    F: FnMut(String) + Send + 'static,
    D: FnMut(String) + Send + 'static,
{
    let base_http_url = base_http_url.into();
    let ws_suffix = ws_suffix.into();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            match connect_and_loop(&base_http_url, &ws_suffix, &stop_flag, &mut on_text) {
                Ok(()) => {}
                Err(err) => on_disconnect(err),
            }
            for _ in 0..30 {
                if stop_flag.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    });

    WsHandle { stop }
}

pub fn parse_ws_target(base_http_url: &str, ws_suffix: &str) -> Result<(String, String), String> {
    let stripped = base_http_url
        .trim()
        .trim_end_matches('/')
        .strip_prefix("http://")
        .or_else(|| base_http_url.trim().trim_end_matches('/').strip_prefix("ws://"))
        .or_else(|| base_http_url.trim().trim_end_matches('/').strip_prefix("https://"))
        .or_else(|| base_http_url.trim().trim_end_matches('/').strip_prefix("wss://"))
        .unwrap_or_else(|| base_http_url.trim().trim_end_matches('/'));

    let (host_port, base_path) = match stripped.find('/') {
        Some(idx) => (&stripped[..idx], &stripped[idx..]),
        None => (stripped, ""),
    };
    if host_port.is_empty() {
        return Err("empty backend host".into());
    }
    let addr = if host_port.contains(':') {
        host_port.to_string()
    } else {
        format!("{host_port}:80")
    };
    let suffix = if ws_suffix.starts_with('/') {
        ws_suffix.to_string()
    } else {
        format!("/{ws_suffix}")
    };
    Ok((addr, format!("{base_path}{suffix}")))
}

fn connect_and_loop<F: FnMut(String)>(
    base_http_url: &str,
    ws_suffix: &str,
    stop: &AtomicBool,
    on_text: &mut F,
) -> Result<(), String> {
    let (addr, path) = parse_ws_target(base_http_url, ws_suffix)?;
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("connect {addr}: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(90)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let nonce_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let key = base64::engine::general_purpose::STANDARD.encode(nonce_nanos.to_le_bytes());

    let req = format!(
        "GET {path} HTTP/1.1\r\n\
         Host: {addr}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: {key}\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("handshake write: {e}"))?;

    let mut reader = BufReader::new(stream.try_clone().map_err(|e| format!("clone: {e}"))?);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("handshake read: {e}"))?;
    if !status_line.contains("101") {
        return Err(format!("expected HTTP 101, got: {}", status_line.trim()));
    }
    loop {
        let mut hdr = String::new();
        reader
            .read_line(&mut hdr)
            .map_err(|e| format!("header read: {e}"))?;
        if hdr == "\r\n" || hdr.is_empty() {
            break;
        }
    }

    while !stop.load(Ordering::SeqCst) {
        let mut head = [0u8; 2];
        if let Err(e) = reader.read_exact(&mut head) {
            return Err(format!("frame read: {e}"));
        }
        let opcode = head[0] & 0x0F;
        let masked = (head[1] & 0x80) != 0;
        let mut len = (head[1] & 0x7F) as usize;
        if len == 126 {
            let mut ext = [0u8; 2];
            reader
                .read_exact(&mut ext)
                .map_err(|e| format!("len16 read: {e}"))?;
            len = u16::from_be_bytes(ext) as usize;
        } else if len == 127 {
            let mut ext = [0u8; 8];
            reader
                .read_exact(&mut ext)
                .map_err(|e| format!("len64 read: {e}"))?;
            len = u64::from_be_bytes(ext) as usize;
        }
        if len > MAX_FRAME_BYTES {
            return Err(format!("frame too large: {len} bytes"));
        }
        let mask_key = if masked {
            let mut k = [0u8; 4];
            reader
                .read_exact(&mut k)
                .map_err(|e| format!("mask read: {e}"))?;
            Some(k)
        } else {
            None
        };
        let mut payload = vec![0u8; len];
        reader
            .read_exact(&mut payload)
            .map_err(|e| format!("payload read: {e}"))?;
        if let Some(k) = mask_key {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= k[i % 4];
            }
        }
        match opcode {
            0x1 => {
                if let Ok(text) = String::from_utf8(payload) {
                    on_text(text);
                }
            }
            0x8 => return Ok(()),
            0x9 => {
                // Masked Pong (0xA)
                let mask = [0x13u8, 0x37, 0xCA, 0xFE];
                let mut frame = Vec::with_capacity(6 + payload.len());
                frame.push(0x8A);
                if payload.len() < 126 {
                    frame.push(0x80 | (payload.len() as u8));
                    frame.extend_from_slice(&mask);
                    for (i, b) in payload.iter().enumerate() {
                        frame.push(b ^ mask[i % 4]);
                    }
                    let _ = stream.write_all(&frame);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_http_base_to_ws_target() {
        let (addr, path) = parse_ws_target("http://192.168.1.50:47821/", "/ws/events").unwrap();
        assert_eq!(addr, "192.168.1.50:47821");
        assert_eq!(path, "/ws/events");
    }
}
