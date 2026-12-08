use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use symphonia::core::io::MediaSource;

use crate::models::{DownloadedTrackItem, TrackInfo};
use crate::sources::puller::{
    invalidate_visitor_data, resolve_audio_stream_for_video, ResolvedStream,
};

const DEFAULT_CACHE_LIMIT_BYTES: u64 = 1_610_612_736; // 1.50 GB (1536 MiB)
const DEFAULT_AUTO_CACHE_PLAYS: u32 = 3;
const INITIAL_CHUNK_BYTES: u64 = 131_072; // 128 KB (fast ~80ms start + full moov/sidx)
const STREAM_CHUNK_BYTES: u64 = 524_288; // 512 KB sequential Range fetches over a single keep-alive socket
const MAX_STREAM_REFRESHES: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheEntry {
    key: String,
    file_name: String,
    size_bytes: u64,
    last_accessed: u64,
    #[serde(default)]
    track: Option<TrackInfo>,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ListenStats {
    #[serde(default)]
    play_count: u32,
    #[serde(default)]
    total_listened_ms: u64,
    #[serde(default)]
    last_played: u64,
    #[serde(default)]
    aliases: Vec<String>,
}

fn default_max_bytes() -> u64 {
    DEFAULT_CACHE_LIMIT_BYTES
}

fn default_auto_cache_plays() -> u32 {
    DEFAULT_AUTO_CACHE_PLAYS
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheManifest {
    #[serde(default)]
    entries: HashMap<String, CacheEntry>,
    #[serde(default)]
    listen_history: HashMap<String, ListenStats>,
    #[serde(default = "default_max_bytes")]
    max_bytes: u64,
    #[serde(default = "default_auto_cache_plays")]
    auto_cache_plays: u32,
}

impl Default for CacheManifest {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            listen_history: HashMap::new(),
            max_bytes: DEFAULT_CACHE_LIMIT_BYTES,
            auto_cache_plays: DEFAULT_AUTO_CACHE_PLAYS,
        }
    }
}

pub enum StreamPlayTarget {
    CachedFile(PathBuf),
    Progressive(ProgressiveMediaSource),
}

struct DownloadState {
    part_path: PathBuf,
    final_path: PathBuf,
    downloaded: AtomicU64,
    total_len: Mutex<Option<u64>>,
    finished: AtomicBool,
    cancelled: AtomicBool,
    finalized: AtomicBool,
    promote_on_complete: AtomicBool,
    pinned: AtomicBool,
    track: Mutex<Option<TrackInfo>>,
    aliases: Mutex<Vec<String>>,
    error: Mutex<Option<String>>,
    notify: Condvar,
    wait_lock: Mutex<()>,
}

fn build_track_aliases(track: &TrackInfo, key: &str) -> Vec<String> {
    let mut aliases = Vec::new();
    let k = key.trim();
    if !k.is_empty() {
        aliases.push(format!("vid:{k}"));
    }
    if track.source == "spotify" {
        if let Some(ref sid) = track.source_id {
            let clean = sid.trim();
            if !clean.is_empty() {
                aliases.push(format!("sp:{clean}"));
            }
        }
    }
    let clean_title = track
        .title
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect::<String>();
    let clean_artist = track
        .artist
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect::<String>();
    if !clean_title.is_empty() && !clean_artist.is_empty() {
        aliases.push(format!(
            "nt:{}::{}",
            clean_artist.split_whitespace().collect::<Vec<_>>().join(" "),
            clean_title.split_whitespace().collect::<Vec<_>>().join(" ")
        ));
    }
    aliases
}

fn merge_aliases(existing: &mut Vec<String>, extra: &[String]) {
    for a in extra {
        if !a.is_empty() && !existing.contains(a) {
            existing.push(a.clone());
        }
    }
}

impl DownloadState {
    fn total_len(&self) -> Option<u64> {
        self.total_len.lock().ok().and_then(|g| *g)
    }
}

pub struct ProgressiveMediaSource {
    dl: Arc<DownloadState>,
    reader: File,
    opened_final: bool,
    pos: u64,
}

impl ProgressiveMediaSource {
    pub fn final_path(&self) -> PathBuf {
        if self.dl.finalized.load(Ordering::Acquire) && self.dl.final_path.is_file() {
            self.dl.final_path.clone()
        } else {
            self.dl.part_path.clone()
        }
    }

    fn new(dl: Arc<DownloadState>) -> Result<Self, String> {
        let open_path = if dl.finalized.load(Ordering::Acquire) && dl.final_path.exists() {
            &dl.final_path
        } else {
            &dl.part_path
        };
        let reader = File::open(open_path)
            .map_err(|e| format!("Failed opening progressive stream file: {e}"))?;
        let opened_final = open_path == &dl.final_path;
        Ok(Self {
            dl,
            reader,
            opened_final,
            pos: 0,
        })
    }

    fn ensure_available(&mut self, needed_end: u64) -> std::io::Result<()> {
        let mut guard = self
            .dl
            .wait_lock
            .lock()
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::Other, "lock poisoned"))?;

        loop {
            if self.dl.cancelled.load(Ordering::Relaxed) {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::Interrupted,
                    "stream cancelled",
                ));
            }
            if let Ok(err_guard) = self.dl.error.lock() {
                if let Some(err) = err_guard.as_ref() {
                    return Err(std::io::Error::new(std::io::ErrorKind::Other, err.clone()));
                }
            }
            let downloaded = self.dl.downloaded.load(Ordering::Acquire);
            let finished = self.dl.finished.load(Ordering::Acquire);
            if downloaded >= needed_end || finished {
                break;
            }
            let (new_guard, timeout_res) = self
                .dl
                .notify
                .wait_timeout(guard, Duration::from_secs(20))
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::Other, "condvar poisoned"))?;
            guard = new_guard;
            if timeout_res.timed_out()
                && self.dl.downloaded.load(Ordering::Acquire) < needed_end
                && !self.dl.finished.load(Ordering::Acquire)
            {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "timed out waiting for audio stream chunk",
                ));
            }
        }

        if !self.opened_final && self.dl.finalized.load(Ordering::Acquire) && self.dl.final_path.exists() {
            if let Ok(mut f) = File::open(&self.dl.final_path) {
                let _ = f.seek(SeekFrom::Start(self.pos));
                self.reader = f;
                self.opened_final = true;
            }
        }

        Ok(())
    }
}

impl Read for ProgressiveMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            self.ensure_available(self.pos + 1)?;
            let n = self.reader.read(buf)?;
            if n > 0 {
                self.pos += n as u64;
                return Ok(n);
            }
            if self.dl.finished.load(Ordering::Acquire) {
                return Ok(0);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Seek for ProgressiveMediaSource {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        let target: i64 = match pos {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::Current(delta) => self.pos as i64 + delta,
            SeekFrom::End(delta) => {
                if self.dl.total_len().is_none() {
                    let _ = self.ensure_available(u64::MAX);
                }
                let total = self
                    .dl
                    .total_len()
                    .unwrap_or_else(|| self.dl.downloaded.load(Ordering::Acquire));
                total as i64 + delta
            }
        };

        if target < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "seek before start",
            ));
        }

        let target_u64 = target as u64;
        if target_u64 > 0 {
            self.ensure_available(target_u64)?;
        }
        let new_pos = self.reader.seek(SeekFrom::Start(target_u64))?;
        self.pos = new_pos;
        Ok(new_pos)
    }
}

impl MediaSource for ProgressiveMediaSource {
    // Report unseekable while streaming so symphonia isomp4 plays immediately from byte 0
    // without seeking to EOF during probe. Once cached, SeekMs switches to the disk file.
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

fn parse_content_range_total(header_val: &str) -> Option<u64> {
    // e.g. "bytes 0-262143/2687663"
    let slash = header_val.rfind('/')?;
    let total_str = header_val[slash + 1..].trim();
    if total_str == "*" {
        None
    } else {
        total_str.parse::<u64>().ok()
    }
}

struct ChunkFetchError {
    message: String,
    is_forbidden: bool,
}

async fn fetch_range_chunk(
    client: &reqwest::Client,
    url: &str,
    headers: &HashMap<String, String>,
    start: u64,
    end_inclusive: u64,
) -> Result<(Vec<u8>, Option<u64>), ChunkFetchError> {
    let mut req = client
        .get(url)
        .timeout(Duration::from_secs(20))
        .header("Range", format!("bytes={start}-{end_inclusive}"));

    for (k, v) in headers {
        req = req.header(k.as_str(), v.as_str());
    }
    if !headers.contains_key("User-Agent") {
        req = req.header(
            "User-Agent",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15",
        );
    }

    let resp = req.send().await.map_err(|e| ChunkFetchError {
        message: format!("Audio chunk request failed: {e}"),
        is_forbidden: false,
    })?;

    let status = resp.status();
    if !status.is_success() {
        let is_forbidden = matches!(
            status,
            reqwest::StatusCode::FORBIDDEN
                | reqwest::StatusCode::GONE
                | reqwest::StatusCode::UNAUTHORIZED
        );
        return Err(ChunkFetchError {
            message: format!("Audio CDN returned HTTP {status}"),
            is_forbidden,
        });
    }

    let total_from_range = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_range_total);

    let full_len = if total_from_range.is_some() {
        total_from_range
    } else if start == 0 && status == reqwest::StatusCode::OK {
        resp.content_length()
    } else {
        None
    };

    let bytes = resp.bytes().await.map_err(|e| ChunkFetchError {
        message: format!("Audio chunk read error: {e}"),
        is_forbidden: false,
    })?;

    Ok((bytes.to_vec(), full_len))
}

async fn fetch_range_with_retry(
    client: &reqwest::Client,
    url: &str,
    headers: &HashMap<String, String>,
    start: u64,
    end_inclusive: u64,
) -> Result<(Vec<u8>, Option<u64>), ChunkFetchError> {
    let mut last_err = ChunkFetchError {
        message: String::from("Unknown range fetch failure"),
        is_forbidden: false,
    };
    for (attempt, delay_ms) in [0u64, 150, 400, 900].into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        match fetch_range_chunk(client, url, headers, start, end_inclusive).await {
            Ok(res) => return Ok(res),
            Err(e) => {
                let forbidden = e.is_forbidden;
                last_err = e;
                // Do not burn ~1.5s retrying a hard 403/410; trigger immediate stream URL refresh
                if forbidden && attempt >= 1 {
                    break;
                }
            }
        }
    }
    Err(last_err)
}

pub struct AudioCacheManager {
    cache_dir: PathBuf,
    manifest_path: PathBuf,
    manifest: Mutex<CacheManifest>,
    in_flight: Mutex<HashMap<String, Arc<DownloadState>>>,
}

impl AudioCacheManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&cache_dir);
        let manifest_path = cache_dir.join("index.json");
        let manifest = Self::load_manifest(&manifest_path, &cache_dir);
        // Clean up any leftover temporary staging files from previous sessions
        if let Ok(read_dir) = fs::read_dir(&cache_dir) {
            for ent in read_dir.flatten() {
                let path = ent.path();
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.ends_with(".part"))
                    .unwrap_or(false)
                {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Self {
            cache_dir,
            manifest_path,
            manifest: Mutex::new(manifest),
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    fn now_epoch() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn sanitize_key(key: &str) -> String {
        key.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    fn load_manifest(manifest_path: &Path, cache_dir: &Path) -> CacheManifest {
        if let Ok(data) = fs::read(manifest_path) {
            if let Ok(mut parsed) = serde_json::from_slice::<CacheManifest>(&data) {
                parsed
                    .entries
                    .retain(|_, entry| cache_dir.join(&entry.file_name).is_file());
                if parsed.max_bytes == 0 {
                    parsed.max_bytes = DEFAULT_CACHE_LIMIT_BYTES;
                }
                if parsed.auto_cache_plays == 0 {
                    parsed.auto_cache_plays = DEFAULT_AUTO_CACHE_PLAYS;
                }
                return parsed;
            }
        }
        CacheManifest::default()
    }

    fn save_manifest_locked(&self, manifest: &CacheManifest) {
        if let Ok(json) = serde_json::to_vec_pretty(manifest) {
            let tmp = self.manifest_path.with_extension("tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &self.manifest_path);
            }
        }
    }

    fn find_entry_key_locked(manifest: &CacheManifest, track: &TrackInfo) -> Option<String> {
        if let Some(ref sid) = track.source_id {
            if !sid.is_empty() && manifest.entries.contains_key(sid) {
                return Some(sid.clone());
            }
        }
        if manifest.entries.contains_key(&track.id) {
            return Some(track.id.clone());
        }
        let needles = build_track_aliases(track, "");
        if needles.is_empty() {
            return None;
        }
        for (k, entry) in &manifest.entries {
            if entry.aliases.iter().any(|a| needles.contains(a)) {
                return Some(k.clone());
            }
            if let Some(ref saved) = entry.track {
                let saved_aliases = build_track_aliases(saved, k);
                if saved_aliases.iter().any(|a| needles.contains(a)) {
                    return Some(k.clone());
                }
            }
        }
        None
    }

    pub fn get_cached_path(&self, key: &str) -> Option<PathBuf> {
        let mut guard = self.manifest.lock().ok()?;
        let path = {
            let entry = guard.entries.get_mut(key)?;
            let candidate = self.cache_dir.join(&entry.file_name);
            if !candidate.is_file() {
                None
            } else {
                entry.last_accessed = Self::now_epoch();
                Some(candidate)
            }
        };
        if path.is_none() {
            guard.entries.remove(key);
        }
        self.save_manifest_locked(&guard);
        path
    }

    pub fn is_track_downloaded(&self, track: &TrackInfo) -> bool {
        let Ok(guard) = self.manifest.lock() else {
            return false;
        };
        let Some(k) = Self::find_entry_key_locked(&guard, track) else {
            return false;
        };
        guard
            .entries
            .get(&k)
            .map(|e| self.cache_dir.join(&e.file_name).is_file())
            .unwrap_or(false)
    }

    pub fn find_downloaded_track(&self, track: &TrackInfo) -> Option<(String, PathBuf, Option<TrackInfo>)> {
        let mut guard = self.manifest.lock().ok()?;
        let k = Self::find_entry_key_locked(&guard, track)?;
        let (file_name, saved_track) = {
            let entry = guard.entries.get_mut(&k)?;
            let candidate = self.cache_dir.join(&entry.file_name);
            if !candidate.is_file() {
                (None, None)
            } else {
                entry.last_accessed = Self::now_epoch();
                let mut tr = entry.track.clone();
                if let Some(ref mut t) = tr {
                    t.cached = true;
                }
                (Some(candidate), tr)
            }
        };
        if let Some(path) = file_name {
            self.save_manifest_locked(&guard);
            Some((k, path, saved_track))
        } else {
            guard.entries.remove(&k);
            self.save_manifest_locked(&guard);
            None
        }
    }

    pub fn list_downloaded_tracks(&self) -> Vec<DownloadedTrackItem> {
        let Ok(guard) = self.manifest.lock() else {
            return Vec::new();
        };
        let mut items: Vec<DownloadedTrackItem> = guard
            .entries
            .values()
            .filter_map(|entry| {
                let path = self.cache_dir.join(&entry.file_name);
                if !path.is_file() {
                    return None;
                }
                let mut track = entry.track.clone().unwrap_or_else(|| TrackInfo {
                    id: format!("dl:{}", entry.key),
                    path: path.to_string_lossy().to_string(),
                    title: entry.key.clone(),
                    artist: String::from("Downloaded Audio"),
                    album: String::from("Offline Library"),
                    duration_ms: 0,
                    cover_data_url: None,
                    cover_url: None,
                    source: String::from("ytm"),
                    source_id: Some(entry.key.clone()),
                    is_demo: false,
                    cached: true,
                });
                track.cached = true;
                if track.source_id.as_deref().unwrap_or("").is_empty() {
                    track.source_id = Some(entry.key.clone());
                }
                let stats = guard.listen_history.get(&entry.key);
                Some(DownloadedTrackItem {
                    key: entry.key.clone(),
                    track,
                    size_bytes: entry.size_bytes,
                    play_count: stats.map(|s| s.play_count).unwrap_or(0),
                    total_listened_ms: stats.map(|s| s.total_listened_ms).unwrap_or(0),
                    last_accessed: entry.last_accessed,
                    pinned: entry.pinned,
                })
            })
            .collect();
        items.sort_by(|a, b| b.last_accessed.cmp(&a.last_accessed));
        items
    }

    pub fn stats(&self) -> (u64, usize, u64, u32) {
        if let Ok(guard) = self.manifest.lock() {
            let bytes: u64 = guard.entries.values().map(|e| e.size_bytes).sum();
            let count = guard.entries.len();
            return (bytes, count, guard.max_bytes, guard.auto_cache_plays);
        }
        (0, 0, DEFAULT_CACHE_LIMIT_BYTES, DEFAULT_AUTO_CACHE_PLAYS)
    }

    pub fn set_config(&self, max_bytes: Option<u64>, auto_cache_plays: Option<u32>, active_key: Option<&str>) {
        if let Ok(mut guard) = self.manifest.lock() {
            if let Some(mb) = max_bytes {
                guard.max_bytes = mb.max(50 * 1024 * 1024); // minimum 50 MB
            }
            if let Some(plays) = auto_cache_plays {
                guard.auto_cache_plays = plays.clamp(1, 100);
            }
            self.evict_over_limit_locked(&mut guard, active_key);
            self.save_manifest_locked(&guard);
        }
    }

    pub fn remove_entry(&self, key: &str) -> Result<(), String> {
        if let Ok(mut guard) = self.manifest.lock() {
            if let Some(entry) = guard.entries.remove(key) {
                let _ = fs::remove_file(self.cache_dir.join(&entry.file_name));
            }
            if let Some(st) = guard.listen_history.get_mut(key) {
                st.play_count = 0;
            }
            self.save_manifest_locked(&guard);
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        self.cancel_all_inflight();
        if let Ok(mut guard) = self.manifest.lock() {
            for entry in guard.entries.values() {
                let _ = fs::remove_file(self.cache_dir.join(&entry.file_name));
            }
            guard.entries.clear();
            for st in guard.listen_history.values_mut() {
                st.play_count = 0;
            }
            self.save_manifest_locked(&guard);
        }
        Ok(())
    }

    pub fn cancel_all_inflight(&self) {
        if let Ok(mut inflight) = self.in_flight.lock() {
            for (_, dl) in inflight.drain() {
                dl.cancelled.store(true, Ordering::Relaxed);
                dl.notify.notify_all();
                if !dl.finalized.load(Ordering::Acquire) {
                    let _ = fs::remove_file(&dl.part_path);
                }
            }
        }
    }

    pub fn cancel_inflight_except(&self, keep_key: Option<&str>) {
        if let Ok(mut inflight) = self.in_flight.lock() {
            let keys_to_cancel: Vec<String> = inflight
                .iter()
                .filter(|(k, dl)| {
                    Some(k.as_str()) != keep_key && !dl.pinned.load(Ordering::Acquire)
                })
                .map(|(k, _)| k.clone())
                .collect();
            for k in keys_to_cancel {
                if let Some(dl) = inflight.remove(&k) {
                    dl.cancelled.store(true, Ordering::Relaxed);
                    dl.notify.notify_all();
                    // Delete staging .part file if this stream was not promoted to Downloads
                    if !dl.finalized.load(Ordering::Acquire) {
                        let _ = fs::remove_file(&dl.part_path);
                    }
                }
            }
        }
    }

    fn evict_over_limit_locked(&self, guard: &mut CacheManifest, protected_key: Option<&str>) {
        let mut total: u64 = guard.entries.values().map(|e| e.size_bytes).sum();
        if total <= guard.max_bytes {
            return;
        }
        // Sort least-heard first:
        // 1) non-pinned stream auto-saves before pinned explicit downloads
        // 2) lowest play_count
        // 3) lowest total_listened_ms
        // 4) oldest last_accessed
        let mut ordered: Vec<(String, bool, u32, u64, u64, String, u64)> = guard
            .entries
            .values()
            .map(|e| {
                let stats = guard.listen_history.get(&e.key);
                let plays = stats.map(|s| s.play_count).unwrap_or(0);
                let listened = stats.map(|s| s.total_listened_ms).unwrap_or(0);
                (
                    e.key.clone(),
                    e.pinned,
                    plays,
                    listened,
                    e.last_accessed,
                    e.file_name.clone(),
                    e.size_bytes,
                )
            })
            .collect();
        ordered.sort_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
                .then_with(|| a.4.cmp(&b.4))
        });

        for (evict_key, _, _, _, _, fname, sz) in ordered {
            if total <= guard.max_bytes {
                break;
            }
            if Some(evict_key.as_str()) == protected_key {
                continue;
            }
            let _ = fs::remove_file(self.cache_dir.join(&fname));
            guard.entries.remove(&evict_key);
            // Reset play count so an auto-uncached song requires fresh plays to re-save
            if let Some(st) = guard.listen_history.get_mut(&evict_key) {
                st.play_count = 0;
            }
            total = total.saturating_sub(sz);
        }
    }

    fn register_completed_with_meta(
        &self,
        key: &str,
        file_name: &str,
        size_bytes: u64,
        track: Option<TrackInfo>,
        aliases: Vec<String>,
        pinned: bool,
    ) {
        if let Ok(mut guard) = self.manifest.lock() {
            let mut merged_aliases = guard
                .entries
                .get(key)
                .map(|e| e.aliases.clone())
                .unwrap_or_default();
            merge_aliases(&mut merged_aliases, &aliases);
            if let Some(ref tr) = track {
                merge_aliases(&mut merged_aliases, &build_track_aliases(tr, key));
            }
            let keep_pinned = pinned
                || guard.entries.get(key).map(|e| e.pinned).unwrap_or(false);
            let saved_track = track.map(|mut t| {
                t.cached = true;
                t
            });

            guard.entries.insert(
                key.to_string(),
                CacheEntry {
                    key: key.to_string(),
                    file_name: file_name.to_string(),
                    size_bytes,
                    last_accessed: Self::now_epoch(),
                    track: saved_track,
                    aliases: merged_aliases,
                    pinned: keep_pinned,
                },
            );

            self.evict_over_limit_locked(&mut guard, Some(key));
            self.save_manifest_locked(&guard);
        }
    }

    #[cfg(test)]
    fn register_completed(&self, key: &str, file_name: &str, size_bytes: u64) {
        self.register_completed_with_meta(key, file_name, size_bytes, None, Vec::new(), false);
    }

    /// Records a qualified listen (>= 30s or >= 35% on short tracks).
    /// Returns true if the track was newly promoted to Downloads on this call.
    pub fn record_qualified_listen(
        &self,
        key: &str,
        track: Option<&TrackInfo>,
        listened_ms: u64,
    ) -> bool {
        let mut newly_promoted = false;
        let threshold = if let Ok(mut guard) = self.manifest.lock() {
            let extra_aliases = track
                .map(|t| build_track_aliases(t, key))
                .unwrap_or_else(|| vec![format!("vid:{key}")]);
            let entry_stats = guard.listen_history.entry(key.to_string()).or_default();
            entry_stats.play_count = entry_stats.play_count.saturating_add(1);
            entry_stats.total_listened_ms = entry_stats.total_listened_ms.saturating_add(listened_ms);
            entry_stats.last_played = Self::now_epoch();
            merge_aliases(&mut entry_stats.aliases, &extra_aliases);
            let plays = entry_stats.play_count;
            let auto_plays = guard.auto_cache_plays.max(1);

            if let Some(existing) = guard.entries.get_mut(key) {
                existing.last_accessed = Self::now_epoch();
                merge_aliases(&mut existing.aliases, &extra_aliases);
                if existing.track.is_none() {
                    if let Some(t) = track {
                        let mut saved = t.clone();
                        saved.cached = true;
                        existing.track = Some(saved);
                    }
                }
            }
            self.save_manifest_locked(&guard);
            (plays, auto_plays)
        } else {
            return false;
        };

        let (plays, auto_plays) = threshold;
        if plays >= auto_plays {
            let active_dl = self
                .in_flight
                .lock()
                .ok()
                .and_then(|g| g.get(key).cloned());
            if let Some(dl) = active_dl {
                dl.promote_on_complete.store(true, Ordering::Release);
                if let Some(t) = track {
                    if let Ok(mut tg) = dl.track.lock() {
                        *tg = Some(t.clone());
                    }
                    if let Ok(mut ag) = dl.aliases.lock() {
                        merge_aliases(&mut ag, &build_track_aliases(t, key));
                    }
                }
                // If download already finished streaming into .part while playing, promote it right now!
                if dl.finished.load(Ordering::Acquire) && !dl.finalized.load(Ordering::Acquire) {
                    if self.promote_part_to_final(key, &dl) {
                        newly_promoted = true;
                    }
                }
            }
        }
        newly_promoted
    }

    fn promote_part_to_final(&self, key: &str, dl: &DownloadState) -> bool {
        if dl.finalized.swap(true, Ordering::AcqRel) {
            return false;
        }
        if !dl.part_path.is_file() {
            dl.finalized.store(false, Ordering::Release);
            return false;
        }
        // Copy instead of removing part_path so active playback/seek continues cleanly until track switch
        let copied = fs::copy(&dl.part_path, &dl.final_path).is_ok();
        if !copied {
            dl.finalized.store(false, Ordering::Release);
            return false;
        }
        let size_bytes = fs::metadata(&dl.final_path).map(|m| m.len()).unwrap_or(0);
        let final_name = dl
            .final_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let track = dl.track.lock().ok().and_then(|g| g.clone());
        let aliases = dl.aliases.lock().ok().map(|g| g.clone()).unwrap_or_default();
        let pinned = dl.pinned.load(Ordering::Acquire);
        self.register_completed_with_meta(key, &final_name, size_bytes, track, aliases, pinned);
        true
    }

    fn should_promote_for_key(&self, key: &str, force_save: bool) -> bool {
        if force_save {
            return true;
        }
        if let Ok(guard) = self.manifest.lock() {
            if guard.entries.contains_key(key) {
                return true;
            }
            let plays = guard
                .listen_history
                .get(key)
                .map(|s| s.play_count)
                .unwrap_or(0);
            plays >= guard.auto_cache_plays.max(1)
        } else {
            false
        }
    }

    pub async fn start_or_attach(
        self: &Arc<Self>,
        client: &reqwest::Client,
        key: &str,
        resolved: &ResolvedStream,
    ) -> Result<StreamPlayTarget, String> {
        self.start_or_attach_with_options(client, key, resolved, None, false)
            .await
    }

    pub async fn start_or_attach_with_options(
        self: &Arc<Self>,
        client: &reqwest::Client,
        key: &str,
        resolved: &ResolvedStream,
        track: Option<TrackInfo>,
        force_save: bool,
    ) -> Result<StreamPlayTarget, String> {
        if let Some(cached) = self.get_cached_path(key) {
            return Ok(StreamPlayTarget::CachedFile(cached));
        }

        if let Ok(guard) = self.in_flight.lock() {
            if let Some(existing) = guard.get(key) {
                if force_save {
                    existing.pinned.store(true, Ordering::Release);
                    existing.promote_on_complete.store(true, Ordering::Release);
                }
                if let Some(ref tr) = track {
                    if let Ok(mut tg) = existing.track.lock() {
                        *tg = Some(tr.clone());
                    }
                    if let Ok(mut ag) = existing.aliases.lock() {
                        merge_aliases(&mut ag, &build_track_aliases(tr, key));
                    }
                }
                return Ok(StreamPlayTarget::Progressive(ProgressiveMediaSource::new(
                    Arc::clone(existing),
                )?));
            }
        }

        let safe = Self::sanitize_key(key);
        let is_native_symphonia = matches!(
            resolved.ext.to_ascii_lowercase().as_str(),
            "m4a" | "mp4" | "aac" | "mp3" | "flac" | "ogg" | "wav"
        );

        if !is_native_symphonia {
            return Err(format!(
                "Unsupported stream container '{}'; expected audio/mp4 (m4a)",
                resolved.ext
            ));
        }

        let final_name = format!("{safe}.{}", resolved.ext);
        let final_path = self.cache_dir.join(&final_name);
        let part_path = self.cache_dir.join(format!("{safe}.{}.part", resolved.ext));

        let mut active_url = resolved.url.clone();
        let mut active_headers = resolved.headers.clone();
        let mut active_content_len = resolved.content_length;
        let video_id_owned = resolved.video_id.clone();

        // Pre-fetch the first chunk synchronously before returning so we verify HTTP 200/206
        // and guarantee MP4 header atoms are on disk before Symphonia probes the stream.
        let first_end = active_content_len
            .map(|len| len.saturating_sub(1).min(INITIAL_CHUNK_BYTES - 1))
            .unwrap_or(INITIAL_CHUNK_BYTES - 1);

        let (first_bytes, range_total) = match fetch_range_chunk(
            client,
            &active_url,
            &active_headers,
            0,
            first_end,
        )
        .await
        {
            Ok(res) => res,
            Err(err) if err.is_forbidden => {
                invalidate_visitor_data();
                let refreshed = resolve_audio_stream_for_video(client, &video_id_owned).await?;
                active_url = refreshed.url;
                active_headers = refreshed.headers;
                active_content_len = refreshed.content_length;
                let end = active_content_len
                    .map(|len| len.saturating_sub(1).min(INITIAL_CHUNK_BYTES - 1))
                    .unwrap_or(INITIAL_CHUNK_BYTES - 1);
                fetch_range_chunk(client, &active_url, &active_headers, 0, end)
                    .await
                    .map_err(|e| e.message)?
            }
            Err(err) => return Err(err.message),
        };

        let known_total = range_total.or(active_content_len);
        let first_len = first_bytes.len() as u64;

        let mut writer = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .map_err(|e| format!("Failed creating stream cache file: {e}"))?;

        writer
            .write_all(&first_bytes)
            .map_err(|e| format!("Failed writing initial audio chunk: {e}"))?;
        writer
            .flush()
            .map_err(|e| format!("Failed flushing initial audio chunk: {e}"))?;

        // If the entire file fit inside the first chunk, finalize or hold in staging until 3rd listen
        let initial_aliases = track
            .as_ref()
            .map(|t| build_track_aliases(t, key))
            .unwrap_or_else(|| vec![format!("vid:{key}")]);
        let initial_promote = self.should_promote_for_key(key, force_save);

        if let Some(total) = known_total {
            if first_len >= total && initial_promote {
                drop(writer);
                fs::rename(&part_path, &final_path)
                    .map_err(|e| format!("Failed finalizing audio cache file: {e}"))?;
                self.register_completed_with_meta(
                    key,
                    &final_name,
                    first_len,
                    track,
                    initial_aliases,
                    force_save,
                );
                return Ok(StreamPlayTarget::CachedFile(final_path));
            }
        }

        let dl = Arc::new(DownloadState {
            part_path: part_path.clone(),
            final_path: final_path.clone(),
            downloaded: AtomicU64::new(first_len),
            total_len: Mutex::new(known_total),
            finished: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            finalized: AtomicBool::new(false),
            promote_on_complete: AtomicBool::new(initial_promote),
            pinned: AtomicBool::new(force_save),
            track: Mutex::new(track),
            aliases: Mutex::new(initial_aliases),
            error: Mutex::new(None),
            notify: Condvar::new(),
            wait_lock: Mutex::new(()),
        });

        if let Ok(mut guard) = self.in_flight.lock() {
            guard.insert(key.to_string(), Arc::clone(&dl));
        }

        let source = ProgressiveMediaSource::new(Arc::clone(&dl))?;

        let cache_mgr = Arc::clone(self);
        let key_owned = key.to_string();
        let dl_bg = Arc::clone(&dl);
        let client_bg = client.clone();
        let mut url_bg = active_url;
        let mut headers_bg = active_headers;

        tauri::async_runtime::spawn(async move {
            let result: Result<u64, String> = async {
                let mut offset = first_len;
                let mut total_opt = known_total;
                let mut refreshes_used = 0usize;

                loop {
                    if dl_bg.cancelled.load(Ordering::Relaxed) {
                        return Err(String::from("Cancelled"));
                    }
                    if let Some(total) = total_opt {
                        if offset >= total {
                            break;
                        }
                    }

                    let end = match total_opt {
                        Some(total) => (offset + STREAM_CHUNK_BYTES - 1).min(total - 1),
                        None => offset + STREAM_CHUNK_BYTES - 1,
                    };

                    let chunk_res =
                        fetch_range_with_retry(&client_bg, &url_bg, &headers_bg, offset, end).await;

                    let (chunk, chunk_total) = match chunk_res {
                        Ok(res) => res,
                        Err(err) if err.is_forbidden && refreshes_used < MAX_STREAM_REFRESHES => {
                            refreshes_used += 1;
                            invalidate_visitor_data();
                            if let Ok(fresh) =
                                resolve_audio_stream_for_video(&client_bg, &video_id_owned).await
                            {
                                let len_matches = match (total_opt, fresh.content_length) {
                                    (Some(a), Some(b)) => a == b,
                                    _ => true,
                                };
                                if len_matches {
                                    url_bg = fresh.url;
                                    headers_bg = fresh.headers;
                                    fetch_range_with_retry(
                                        &client_bg,
                                        &url_bg,
                                        &headers_bg,
                                        offset,
                                        end,
                                    )
                                    .await
                                    .map_err(|e| e.message)?
                                } else {
                                    return Err(err.message);
                                }
                            } else {
                                return Err(err.message);
                            }
                        }
                        Err(err) => return Err(err.message),
                    };

                    if chunk_total.is_some() && total_opt.is_none() {
                        total_opt = chunk_total;
                        if let Ok(mut tg) = dl_bg.total_len.lock() {
                            *tg = chunk_total;
                        }
                    }

                    if chunk.is_empty() {
                        break;
                    }

                    writer
                        .write_all(&chunk)
                        .map_err(|e| format!("Cache write error: {e}"))?;
                    writer
                        .flush()
                        .map_err(|e| format!("Cache flush error: {e}"))?;

                    offset += chunk.len() as u64;
                    dl_bg.downloaded.store(offset, Ordering::Release);
                    dl_bg.notify.notify_all();
                }

                Ok(offset)
            }
            .await;

            match result {
                Ok(_total_written) => {
                    drop(writer);
                    dl_bg.finished.store(true, Ordering::Release);
                    let should_promote = dl_bg.promote_on_complete.load(Ordering::Acquire)
                        || cache_mgr.should_promote_for_key(
                            &key_owned,
                            dl_bg.pinned.load(Ordering::Acquire),
                        );
                    if should_promote {
                        if cache_mgr.promote_part_to_final(&key_owned, &dl_bg) {
                            let _ = fs::remove_file(&part_path);
                        }
                        if let Ok(mut guard) = cache_mgr.in_flight.lock() {
                            guard.remove(&key_owned);
                        }
                    }
                    // Otherwise keep in in_flight until either record_qualified_listen promotes on 3rd play
                    // or cancel_inflight_except deletes the temporary .part on track switch.
                    dl_bg.notify.notify_all();
                }
                Err(err) => {
                    drop(writer);
                    let _ = fs::remove_file(&part_path);
                    if let Ok(mut eg) = dl_bg.error.lock() {
                        *eg = Some(err);
                    }
                    dl_bg.finished.store(true, Ordering::Release);
                    dl_bg.notify.notify_all();
                    if let Ok(mut guard) = cache_mgr.in_flight.lock() {
                        guard.remove(&key_owned);
                    }
                }
            }
        });

        Ok(StreamPlayTarget::Progressive(source))
    }

    pub async fn wait_until_download_finished(
        &self,
        key: &str,
        target: &ProgressiveMediaSource,
    ) -> Result<(), String> {
        let dl = Arc::clone(&target.dl);
        loop {
            if dl.finished.load(Ordering::Acquire) {
                if let Some(err) = dl.error.lock().ok().and_then(|g| g.clone()) {
                    return Err(err);
                }
                if !dl.finalized.load(Ordering::Acquire) {
                    dl.pinned.store(true, Ordering::Release);
                    dl.promote_on_complete.store(true, Ordering::Release);
                    if self.promote_part_to_final(key, &dl) {
                        let _ = fs::remove_file(&dl.part_path);
                    }
                }
                if let Ok(mut guard) = self.in_flight.lock() {
                    guard.remove(key);
                }
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, source: &str, source_id: &str, title: &str, artist: &str) -> TrackInfo {
        TrackInfo {
            id: id.to_string(),
            path: String::new(),
            title: title.to_string(),
            artist: artist.to_string(),
            album: String::from("Album"),
            duration_ms: 180_000,
            cover_data_url: None,
            cover_url: None,
            source: source.to_string(),
            source_id: Some(source_id.to_string()),
            is_demo: false,
            cached: false,
        }
    }

    #[test]
    fn parses_content_range_header_total() {
        assert_eq!(parse_content_range_total("bytes 0-262143/2687663"), Some(2_687_663));
        assert_eq!(parse_content_range_total("bytes 0-100/*"), None);
    }

    #[test]
    fn evicts_least_heard_entries_before_more_played_ones() {
        let mut dir = std::env::temp_dir();
        dir.push("sonido_least_heard_evict_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mgr = AudioCacheManager {
            cache_dir: dir.clone(),
            manifest_path: dir.join("index.json"),
            manifest: Mutex::new(CacheManifest {
                max_bytes: 100,
                ..Default::default()
            }),
            in_flight: Mutex::new(HashMap::new()),
        };

        fs::write(dir.join("a.m4a"), vec![0u8; 60]).unwrap();
        mgr.register_completed("a", "a.m4a", 60);
        // Song 'a' played 5 times
        for _ in 0..5 {
            mgr.record_qualified_listen("a", None, 45_000);
        }

        fs::write(dir.join("rare.m4a"), vec![0u8; 35]).unwrap();
        mgr.register_completed("rare", "rare.m4a", 35);
        // Song 'rare' only played 1 time
        mgr.record_qualified_listen("rare", None, 35_000);

        // Adding 'new_song' (40 bytes) puts total at 135 > 100; 'rare' (1 play) should be evicted, not 'a' (5 plays)
        fs::write(dir.join("new_song.m4a"), vec![0u8; 40]).unwrap();
        mgr.register_completed("new_song", "new_song.m4a", 40);

        assert!(mgr.get_cached_path("rare").is_none(), "least-heard 'rare' should be evicted");
        assert!(mgr.get_cached_path("a").is_some(), "frequently heard 'a' should remain");
        assert!(mgr.get_cached_path("new_song").is_some(), "newly added song should remain");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn promotes_to_downloads_only_after_three_qualified_listens() {
        let mut dir = std::env::temp_dir();
        dir.push("sonido_three_plays_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mgr = AudioCacheManager::new(dir.clone());
        let tr = sample_track("t1", "spotify", "sp123", "Golden Hour", "JVKE");

        // Simulate active finished .part file for video key 'vid1'
        let part_path = dir.join("vid1.m4a.part");
        let final_path = dir.join("vid1.m4a");
        fs::write(&part_path, vec![1u8; 64]).unwrap();
        let dl = Arc::new(DownloadState {
            part_path: part_path.clone(),
            final_path: final_path.clone(),
            downloaded: AtomicU64::new(64),
            total_len: Mutex::new(Some(64)),
            finished: AtomicBool::new(true),
            cancelled: AtomicBool::new(false),
            finalized: AtomicBool::new(false),
            promote_on_complete: AtomicBool::new(false),
            pinned: AtomicBool::new(false),
            track: Mutex::new(Some(tr.clone())),
            aliases: Mutex::new(build_track_aliases(&tr, "vid1")),
            error: Mutex::new(None),
            notify: Condvar::new(),
            wait_lock: Mutex::new(()),
        });
        mgr.in_flight.lock().unwrap().insert(String::from("vid1"), dl);

        // Play 1 & 2 should NOT promote
        assert!(!mgr.record_qualified_listen("vid1", Some(&tr), 35_000));
        assert!(!mgr.is_track_downloaded(&tr));
        assert!(!mgr.record_qualified_listen("vid1", Some(&tr), 35_000));
        assert!(!mgr.is_track_downloaded(&tr));

        // Play 3 MUST promote and make Spotify track resolvable offline
        assert!(mgr.record_qualified_listen("vid1", Some(&tr), 35_000));
        assert!(mgr.is_track_downloaded(&tr));
        let found = mgr.find_downloaded_track(&tr);
        assert!(found.is_some());

        let _ = fs::remove_dir_all(&dir);
    }
}
