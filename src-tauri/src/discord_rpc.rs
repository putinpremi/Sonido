use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::models::TrackInfo;

const DISCORD_APP_ID: &str = "1579850298862866564";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DiscordRpcConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub show_timestamps: bool,
    #[serde(default)]
    pub clear_on_pause: bool,
    #[serde(default = "default_true")]
    pub show_buttons: bool,
}

impl Default for DiscordRpcConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_timestamps: true,
            clear_on_pause: false,
            show_buttons: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordRpcStatus {
    pub config: DiscordRpcConfig,
    pub connected: bool,
    pub last_error: Option<String>,
}

enum RpcCmd {
    UpdateMetadata(TrackInfo),
    UpdatePlayback { is_playing: bool, position_ms: u64 },
    Stop,
    UpdateConfig(DiscordRpcConfig),
    Shutdown,
}

#[derive(Default)]
struct SharedRpcState {
    config: DiscordRpcConfig,
    connected: bool,
    last_error: Option<String>,
    current_track: Option<TrackInfo>,
    is_playing: bool,
    position_ms: u64,
}

pub struct DiscordRpcManager {
    config_path: PathBuf,
    shared: Arc<Mutex<SharedRpcState>>,
    tx: Mutex<Option<Sender<RpcCmd>>>,
}

impl DiscordRpcManager {
    pub fn new(config_path: PathBuf) -> Self {
        let saved_config = load_config(&config_path).unwrap_or_default();
        let shared = Arc::new(Mutex::new(SharedRpcState {
            config: saved_config,
            ..Default::default()
        }));

        let (tx, rx) = mpsc::channel::<RpcCmd>();
        let worker_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name(String::from("sonido-discord-rpc"))
            .spawn(move || rpc_worker_loop(rx, worker_shared))
            .ok();

        Self {
            config_path,
            shared,
            tx: Mutex::new(Some(tx)),
        }
    }

    pub fn status(&self) -> DiscordRpcStatus {
        if let Ok(guard) = self.shared.lock() {
            DiscordRpcStatus {
                config: guard.config.clone(),
                connected: guard.connected,
                last_error: guard.last_error.clone(),
            }
        } else {
            DiscordRpcStatus {
                config: DiscordRpcConfig::default(),
                connected: false,
                last_error: None,
            }
        }
    }

    pub fn set_config(&self, config: DiscordRpcConfig) -> DiscordRpcStatus {
        save_config(&self.config_path, &config);
        if let Ok(mut guard) = self.shared.lock() {
            guard.config = config.clone();
        }
        self.send_cmd(RpcCmd::UpdateConfig(config));
        self.status()
    }

    pub fn update_metadata(&self, track: &TrackInfo) {
        self.send_cmd(RpcCmd::UpdateMetadata(track.clone()));
    }

    pub fn update_playback(&self, is_playing: bool, position_ms: u64) {
        self.send_cmd(RpcCmd::UpdatePlayback {
            is_playing,
            position_ms,
        });
    }

    pub fn clear_presence(&self) {
        self.send_cmd(RpcCmd::Stop);
    }

    pub fn shutdown(&self) {
        self.send_cmd(RpcCmd::Shutdown);
    }

    fn send_cmd(&self, cmd: RpcCmd) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(ref sender) = *guard {
                let _ = sender.send(cmd);
            }
        }
    }
}

fn load_config(path: &PathBuf) -> Option<DiscordRpcConfig> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_config(path: &PathBuf, cfg: &DiscordRpcConfig) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

#[cfg(target_os = "windows")]
type IpcStream = File;

#[cfg(unix)]
type IpcStream = std::os::unix::net::UnixStream;

#[cfg(target_os = "windows")]
fn open_discord_ipc() -> Option<IpcStream> {
    for i in 0..=9 {
        let pipe_path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(&pipe_path) {
            return Some(file);
        }
    }
    None
}

#[cfg(unix)]
fn open_discord_ipc() -> Option<IpcStream> {
    let candidates = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"];
    for var in candidates {
        if let Ok(base) = std::env::var(var) {
            for i in 0..=9 {
                let path = PathBuf::from(&base).join(format!("discord-ipc-{i}"));
                if let Ok(stream) = std::os::unix::net::UnixStream::connect(path) {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                    return Some(stream);
                }
            }
        }
    }
    for i in 0..=9 {
        let path = PathBuf::from(format!("/tmp/discord-ipc-{i}"));
        if let Ok(stream) = std::os::unix::net::UnixStream::connect(path) {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
            return Some(stream);
        }
    }
    None
}

#[cfg(not(any(target_os = "windows", unix)))]
fn open_discord_ipc() -> Option<File> {
    None
}

pub fn encode_ipc_frame(opcode: u32, payload: &Value) -> Result<Vec<u8>, String> {
    let json_bytes = serde_json::to_vec(payload).map_err(|e| format!("JSON encode error: {e}"))?;
    let len = u32::try_from(json_bytes.len()).map_err(|_| String::from("IPC payload too large"))?;
    let mut buf = Vec::with_capacity(8 + json_bytes.len());
    buf.extend_from_slice(&opcode.to_le_bytes());
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&json_bytes);
    Ok(buf)
}

fn write_ipc_frame<W: Write>(stream: &mut W, opcode: u32, payload: &Value) -> std::io::Result<()> {
    let packet = encode_ipc_frame(opcode, payload)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    stream.write_all(&packet)?;
    stream.flush()
}

fn read_ipc_frame<R: Read>(stream: &mut R) -> std::io::Result<(u32, Value)> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 256 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Discord IPC frame exceeded 256KB",
        ));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    let value = serde_json::from_slice(&body)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok((opcode, value))
}

fn send_and_expect_reply<RW: Read + Write>(
    stream: &mut RW,
    opcode: u32,
    payload: &Value,
) -> std::io::Result<Value> {
    write_ipc_frame(stream, opcode, payload)?;
    loop {
        let (resp_op, resp_val) = read_ipc_frame(stream)?;
        match resp_op {
            OP_PING => {
                let _ = write_ipc_frame(stream, OP_PONG, &resp_val);
            }
            OP_CLOSE => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::ConnectionAborted,
                    "Discord closed IPC connection",
                ));
            }
            _ => return Ok(resp_val),
        }
    }
}

fn clamp_discord_str(raw: &str, fallback: &str, max_chars: usize) -> String {
    let clean = raw.trim();
    let base = if clean.is_empty() { fallback } else { clean };
    let count = base.chars().count();
    if count == 1 {
        return format!("{base} ");
    }
    if count <= max_chars {
        return base.to_string();
    }
    let truncated: String = base.chars().take(max_chars.saturating_sub(3)).collect();
    format!("{truncated}...")
}

pub fn resolve_large_image_key(cover_url: Option<&str>) -> String {
    if let Some(url) = cover_url.map(str::trim) {
        if (url.starts_with("https://") || url.starts_with("http://")) && url.len() <= 256 {
            return url.to_string();
        }
    }
    String::from("sonido_logo")
}

pub fn build_clear_activity_payload(nonce: u64) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": Value::Null
        },
        "nonce": format!("sonido-{nonce}")
    })
}

pub fn build_set_activity_payload(
    track: Option<&TrackInfo>,
    is_playing: bool,
    position_ms: u64,
    config: &DiscordRpcConfig,
    now_secs: u64,
    nonce: u64,
) -> Value {
    let activity = match track {
        Some(t) if is_playing || !config.clear_on_pause => {
            let details = clamp_discord_str(&t.title, "Unknown Track", 128);
            let artist_line = if t.artist.trim().is_empty()
                || t.artist.trim().eq_ignore_ascii_case("YouTube Music")
            {
                String::from("Sonido")
            } else {
                format!("by {}", t.artist.trim())
            };
            let state = clamp_discord_str(&artist_line, "Sonido", 128);

            let large_image = resolve_large_image_key(t.cover_url.as_deref());
            let assets = json!({
                "large_image": large_image,
                "large_text": "Sonido",
                "small_image": "sonido_logo",
                "small_text": if is_playing { "Playing on Sonido" } else { "Paused on Sonido" }
            });

            let mut obj = serde_json::Map::new();
            obj.insert(String::from("type"), json!(2)); // Listening
            obj.insert(String::from("details"), json!(details));
            obj.insert(String::from("state"), json!(state));
            obj.insert(String::from("assets"), assets);

            if is_playing && config.show_timestamps {
                let pos_secs = position_ms / 1000;
                let start_secs = now_secs.saturating_sub(pos_secs);
                if t.duration_ms > 0 {
                    let end_secs = start_secs.saturating_add((t.duration_ms / 1000).max(1));
                    obj.insert(
                        String::from("timestamps"),
                        json!({ "start": start_secs, "end": end_secs }),
                    );
                } else {
                    obj.insert(String::from("timestamps"), json!({ "start": start_secs }));
                }
            }

            if config.show_buttons && !t.is_demo {
                if let Some(ref sid) = t.source_id {
                    let id = sid.trim();
                    if !id.is_empty() {
                        let btn = match t.source.as_str() {
                            "ytm" | "youtube" => Some((
                                "Listen on YouTube Music",
                                format!("https://music.youtube.com/watch?v={id}"),
                            )),
                            "spotify" => Some((
                                "Listen on Spotify",
                                format!("https://open.spotify.com/track/{id}"),
                            )),
                            _ => None,
                        };
                        if let Some((label, url)) = btn {
                            obj.insert(
                                String::from("buttons"),
                                json!([{ "label": label, "url": url }]),
                            );
                        }
                    }
                }
            }

            Value::Object(obj)
        }
        // Idling presence while Sonido is open (or when paused with Hide When Paused enabled)
        _ => json!({
            "type": 2,
            "details": "Idling",
            "state": "Sonido",
            "assets": {
                "large_image": "sonido_logo",
                "large_text": "Sonido",
                "small_image": "sonido_logo",
                "small_text": "Idle"
            }
        }),
    };

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": activity
        },
        "nonce": format!("sonido-{nonce}")
    })
}

fn connect_with_handshake(app_id: &str) -> Result<IpcStream, String> {
    let mut stream =
        open_discord_ipc().ok_or_else(|| String::from("Discord desktop client not detected"))?;
    let handshake = json!({
        "v": 1,
        "client_id": app_id,
    });
    let reply = send_and_expect_reply(&mut stream, OP_HANDSHAKE, &handshake)
        .map_err(|e| format!("Discord IPC handshake failed: {e}"))?;
    if reply.get("evt").and_then(|v| v.as_str()) == Some("ERROR") {
        let msg = reply
            .pointer("/data/message")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown handshake error");
        return Err(format!("Discord rejected client ID: {msg}"));
    }
    Ok(stream)
}

fn set_status(shared: &Arc<Mutex<SharedRpcState>>, connected: bool, last_error: Option<String>) {
    if let Ok(mut guard) = shared.lock() {
        guard.connected = connected;
        guard.last_error = last_error;
    }
}

fn rpc_worker_loop(rx: mpsc::Receiver<RpcCmd>, shared: Arc<Mutex<SharedRpcState>>) {
    let mut pipe: Option<IpcStream> = None;
    let mut nonce: u64 = 1;
    let mut dirty = false;

    loop {
        let enabled = shared
            .lock()
            .map(|g| g.config.enabled)
            .unwrap_or(false);

        if !enabled {
            if let Some(mut s) = pipe.take() {
                let clear_payload = build_clear_activity_payload(nonce);
                nonce = nonce.wrapping_add(1);
                let _ = send_and_expect_reply(&mut s, OP_FRAME, &clear_payload);
                set_status(&shared, false, None);
            } else {
                set_status(&shared, false, None);
            }
        } else {
            if pipe.is_none() {
                match connect_with_handshake(DISCORD_APP_ID) {
                    Ok(s) => {
                        pipe = Some(s);
                        set_status(&shared, true, None);
                        dirty = true;
                    }
                    Err(err) => {
                        set_status(&shared, false, Some(err));
                    }
                }
            }

            if dirty {
                if let Some(ref mut s) = pipe {
                    let payload = if let Ok(guard) = shared.lock() {
                        build_set_activity_payload(
                            guard.current_track.as_ref(),
                            guard.is_playing,
                            guard.position_ms,
                            &guard.config,
                            now_secs(),
                            nonce,
                        )
                    } else {
                        Value::Null
                    };
                    nonce = nonce.wrapping_add(1);
                    if let Err(err) = send_and_expect_reply(s, OP_FRAME, &payload) {
                        pipe = None;
                        set_status(&shared, false, Some(format!("Discord IPC disconnected: {err}")));
                    } else {
                        dirty = false;
                    }
                }
            }
        }

        let first_cmd = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(cmd) => cmd,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };

        // Coalesce burst updates cleanly before sending IPC frame
        let mut cmds = vec![first_cmd];
        while let Ok(more) = rx.try_recv() {
            cmds.push(more);
        }

        for cmd in cmds {
            match cmd {
                RpcCmd::UpdateMetadata(track) => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.current_track = Some(track);
                    }
                    dirty = true;
                }
                RpcCmd::UpdatePlayback {
                    is_playing,
                    position_ms,
                } => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.is_playing = is_playing;
                        guard.position_ms = position_ms;
                    }
                    dirty = true;
                }
                RpcCmd::Stop => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.current_track = None;
                        guard.is_playing = false;
                        guard.position_ms = 0;
                    }
                    dirty = true;
                }
                RpcCmd::UpdateConfig(cfg) => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.config = cfg;
                    }
                    dirty = true;
                }
                RpcCmd::Shutdown => {
                    if let Some(mut s) = pipe.take() {
                        let clear_payload = build_clear_activity_payload(nonce);
                        let _ = send_and_expect_reply(&mut s, OP_FRAME, &clear_payload);
                    }
                    set_status(&shared, false, None);
                    return;
                }
            }
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_track(source: &str, cover_url: Option<&str>) -> TrackInfo {
        TrackInfo {
            id: String::from("t1"),
            path: String::new(),
            title: String::from("golden hour"),
            artist: String::from("JVKE"),
            album: String::from("this is what ____ feels like"),
            duration_ms: 210_000,
            cover_data_url: None,
            cover_url: cover_url.map(str::to_string),
            source: source.to_string(),
            source_id: Some(String::from("PEM0Vs8jf1w")),
            is_demo: false,
            cached: false,
        }
    }

    #[test]
    fn encodes_ipc_frame_with_little_endian_header() {
        let payload = json!({ "v": 1, "client_id": "1579850298862866564" });
        let bytes = encode_ipc_frame(0, &payload).unwrap();
        let op = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        assert_eq!(op, 0);
        assert_eq!(len, bytes.len() - 8);
        let decoded: Value = serde_json::from_slice(&bytes[8..]).unwrap();
        assert_eq!(decoded["client_id"], "1579850298862866564");
    }

    #[test]
    fn builds_listening_activity_with_timestamps_and_artwork() {
        let track = test_track("ytm", Some("https://lh3.googleusercontent.com/art.jpg"));
        let cfg = DiscordRpcConfig::default();
        let payload = build_set_activity_payload(Some(&track), true, 30_000, &cfg, 1_000, 42);
        assert_eq!(payload["cmd"], "SET_ACTIVITY");
        let act = &payload["args"]["activity"];
        assert_eq!(act["type"], 2);
        assert_eq!(act["details"], "golden hour");
        assert_eq!(act["state"], "by JVKE");
        assert_eq!(act["assets"]["large_image"], "https://lh3.googleusercontent.com/art.jpg");
        assert_eq!(act["assets"]["large_text"], "Sonido");
        assert_eq!(act["timestamps"]["start"], 970);
        assert_eq!(act["timestamps"]["end"], 1180);
        assert_eq!(
            act["buttons"][0]["url"],
            "https://music.youtube.com/watch?v=PEM0Vs8jf1w"
        );
    }

    #[test]
    fn shows_idle_presence_on_startup_pause_and_clears_on_shutdown() {
        let track = test_track("local", Some("data:image/png;base64,AAAA"));
        let mut cfg = DiscordRpcConfig::default();
        cfg.clear_on_pause = true;
        assert_eq!(resolve_large_image_key(track.cover_url.as_deref()), "sonido_logo");
        let idle = build_set_activity_payload(None, false, 0, &cfg, 1_000, 1);
        assert_eq!(idle["args"]["activity"]["details"], "Idling");
        assert_eq!(idle["args"]["activity"]["assets"]["large_text"], "Sonido");
        let paused = build_set_activity_payload(Some(&track), false, 15_000, &cfg, 1_000, 2);
        assert_eq!(paused["args"]["activity"]["details"], "Idling");
        let cleared = build_clear_activity_payload(3);
        assert!(cleared["args"]["activity"].is_null());
    }
}
