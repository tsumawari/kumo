//! Lightweight RFC 6455 WebSocket daemon (`kumo-front bar-daemon`) bridging
//! Kumo's Go backend `/ws/top-tasks` socket to Waybar's 3 live task pills.
//!
//! Runs before GTK initialization (zero GUI overhead):
//! 1. Connects to `ws://<KUMO_API_URL>/ws/top-tasks` (default `127.0.0.1:47821`)
//! 2. Atomically writes each pushed JSON snapshot to `$XDG_RUNTIME_DIR/kumo-top-tasks.json`
//! 3. Signals Waybar (`pkill -RTMIN+11 waybar`) for instant pill updates
//! 4. Automatically reconnects every 3 seconds if the backend restarts

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

const DEFAULT_API_URL: &str = "http://127.0.0.1:47821";
const RECONNECT_DELAY: Duration = Duration::from_secs(3);

pub fn state_file_path() -> PathBuf {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(dir).join("kumo-top-tasks.json")
}

/// Entrypoint for `kumo-front bar-daemon`. Runs indefinitely until Waybar exits.
pub fn run_bar_daemon() -> ! {
    // Keep Waybar's invisible sync module clean.
    println!("{{\"text\":\"\"}}");
    let _ = std::io::stdout().flush();

    listen_loop(
        "/ws/top-tasks",
        |text| write_state_and_signal(&text),
        || write_state_and_signal(r#"{"user_id":0,"tasks":[]}"#),
    )
}

/// Spawns a background reconnecting WebSocket listener for `ws_suffix`
/// (e.g. `"/ws/events"`), invoking `on_text` on every incoming text frame.
pub fn spawn_ws_stream<F, D>(ws_suffix: &'static str, on_text: F, on_disconnect: D)
where
    F: Fn(String) + Send + 'static,
    D: Fn() + Send + 'static,
{
    thread::spawn(move || {
        listen_loop(ws_suffix, on_text, on_disconnect);
    });
}

fn listen_loop<F, D>(ws_suffix: &str, on_text: F, on_disconnect: D) -> !
where
    F: Fn(String),
    D: Fn(),
{
    let (host_port, base_path) = parse_ws_target();
    let ws_path = format!("{base_path}{ws_suffix}");

    loop {
        if let Err(_err) = listen_once(&host_port, &ws_path, &on_text) {
            on_disconnect();
        }
        thread::sleep(RECONNECT_DELAY);
    }
}

fn parse_ws_target() -> (String, String) {
    let raw = std::env::var("KUMO_API_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_API_URL.to_string());
    let stripped = raw
        .trim()
        .trim_end_matches('/')
        .strip_prefix("http://")
        .or_else(|| raw.trim().trim_end_matches('/').strip_prefix("ws://"))
        .or_else(|| raw.trim().trim_end_matches('/').strip_prefix("https://"))
        .or_else(|| raw.trim().trim_end_matches('/').strip_prefix("wss://"))
        .unwrap_or(raw.trim().trim_end_matches('/'));

    match stripped.split_once('/') {
        Some((hp, path)) => (hp.to_string(), format!("/{path}")),
        None => (stripped.to_string(), String::new()),
    }
}

fn listen_once<F: Fn(String)>(host_port: &str, ws_path: &str, on_text: &F) -> Result<(), String> {
    let mut stream = TcpStream::connect(host_port).map_err(|e| format!("connect {host_port}: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(90)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;

    let handshake = format!(
        "GET {ws_path} HTTP/1.1\r\n\
         Host: {host_port}\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Key: a3Vtby13YXliYXItc3luYw==\r\n\
         Sec-WebSocket-Version: 13\r\n\r\n"
    );
    stream
        .write_all(handshake.as_bytes())
        .map_err(|e| format!("handshake write: {e}"))?;

    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|e| format!("handshake status: {e}"))?;
    if !status_line.contains("101") {
        return Err(format!("unexpected handshake response: {}", status_line.trim()));
    }
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }

    loop {
        let (opcode, payload) = read_ws_frame(&mut reader)?;
        match opcode {
            0x1 => {
                if let Ok(text) = String::from_utf8(payload) {
                    on_text(text);
                }
            }
            0x9 => {
                // Ping -> masked Pong (RFC 6455 requires client->server frames to be masked)
                let _ = write_masked_frame(&mut stream, 0xA, &payload);
            }
            0x8 => return Ok(()), // Close
            _ => {}
        }
    }
}

fn read_ws_frame<R: Read>(r: &mut R) -> Result<(u8, Vec<u8>), String> {
    let mut hdr = [0u8; 2];
    r.read_exact(&mut hdr).map_err(|e| e.to_string())?;
    let opcode = hdr[0] & 0x0F;
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as u64;

    if len == 126 {
        let mut ext = [0u8; 2];
        r.read_exact(&mut ext).map_err(|e| e.to_string())?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        r.read_exact(&mut ext).map_err(|e| e.to_string())?;
        len = u64::from_be_bytes(ext);
    }

    if len > 1 << 20 {
        return Err("ws frame too large".into());
    }

    let mut mask = [0u8; 4];
    if masked {
        r.read_exact(&mut mask).map_err(|e| e.to_string())?;
    }

    let mut payload = vec![0u8; len as usize];
    if len > 0 {
        r.read_exact(&mut payload).map_err(|e| e.to_string())?;
    }
    if masked {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
    }
    Ok((opcode, payload))
}

fn write_masked_frame<W: Write>(w: &mut W, opcode: u8, payload: &[u8]) -> Result<(), String> {
    let mask = [0x4B, 0x55, 0x4D, 0x4F]; // "KUMO"
    let mut header = Vec::with_capacity(14);
    header.push(0x80 | (opcode & 0x0F));
    let len = payload.len();
    if len <= 125 {
        header.push(0x80 | (len as u8));
    } else if len <= 65535 {
        header.push(0x80 | 126);
        header.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        header.push(0x80 | 127);
        header.extend_from_slice(&(len as u64).to_be_bytes());
    }
    header.extend_from_slice(&mask);
    w.write_all(&header).map_err(|e| e.to_string())?;
    if !payload.is_empty() {
        let masked: Vec<u8> = payload
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ mask[i % 4])
            .collect();
        w.write_all(&masked).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

fn write_state_and_signal(json_text: &str) {
    let path = state_file_path();
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, json_text).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
    let _ = Command::new("pkill").args(["-RTMIN+11", "waybar"]).status();
}
