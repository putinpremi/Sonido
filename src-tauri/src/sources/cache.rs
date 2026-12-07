use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use symphonia::core::io::MediaSource;

use crate::sources::puller::ResolvedStream;

const DEFAULT_CACHE_LIMIT_BYTES: u64 = 1_500_000_000; // 1.5 GB
const INITIAL_CHUNK_BYTES: u64 = 131_072; // 128 KB (fast ~80ms start + full moov/sidx)
const STREAM_CHUNK_BYTES: u64 = 262_144; // 256 KB per Range worker for smooth progressive flush
const CONCURRENT_CHUNKS: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    key: String,
    file_name: String,
    size_bytes: u64,
    last_accessed: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CacheManifest {
    entries: HashMap<String, CacheEntry>,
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
    error: Mutex<Option<String>>,
    notify: Condvar,
    wait_lock: Mutex<()>,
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
        self.dl.final_path.clone()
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

async fn fetch_range_chunk(
    client: &reqwest::Client,
    url: &str,
    headers: &HashMap<String, String>,
    start: u64,
    end_inclusive: u64,
) -> Result<(Vec<u8>, Option<u64>), String> {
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

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Audio chunk request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Audio CDN returned HTTP {}", resp.status()));
    }

    let total_from_range = resp
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_range_total);

    let full_len = if total_from_range.is_some() {
        total_from_range
    } else if start == 0 && resp.status() == reqwest::StatusCode::OK {
        resp.content_length()
    } else {
        None
    };

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Audio chunk read error: {e}"))?;

    Ok((bytes.to_vec(), full_len))
}

async fn fetch_range_with_retry(
    client: &reqwest::Client,
    url: &str,
    headers: &HashMap<String, String>,
    start: u64,
    end_inclusive: u64,
) -> Result<(Vec<u8>, Option<u64>), String> {
    let mut last_err = String::from("Unknown range fetch failure");
    for (attempt, delay_ms) in [0u64, 150, 400, 900].into_iter().enumerate() {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        match fetch_range_chunk(client, url, headers, start, end_inclusive).await {
            Ok(res) => return Ok(res),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

pub struct AudioCacheManager {
    cache_dir: PathBuf,
    manifest_path: PathBuf,
    max_bytes: u64,
    manifest: Mutex<CacheManifest>,
    in_flight: Mutex<HashMap<String, Arc<DownloadState>>>,
}

impl AudioCacheManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&cache_dir);
        let manifest_path = cache_dir.join("index.json");
        let manifest = Self::load_manifest(&manifest_path, &cache_dir);
        Self {
            cache_dir,
            manifest_path,
            max_bytes: DEFAULT_CACHE_LIMIT_BYTES,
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

    pub fn stats(&self) -> (u64, usize, u64) {
        if let Ok(guard) = self.manifest.lock() {
            let bytes: u64 = guard.entries.values().map(|e| e.size_bytes).sum();
            let count = guard.entries.len();
            return (bytes, count, self.max_bytes);
        }
        (0, 0, self.max_bytes)
    }

    pub fn clear(&self) -> Result<(), String> {
        self.cancel_all_inflight();
        if let Ok(mut guard) = self.manifest.lock() {
            for entry in guard.entries.values() {
                let _ = fs::remove_file(self.cache_dir.join(&entry.file_name));
            }
            guard.entries.clear();
            self.save_manifest_locked(&guard);
        }
        Ok(())
    }

    pub fn cancel_all_inflight(&self) {
        self.cancel_inflight_except(None);
    }

    pub fn cancel_inflight_except(&self, keep_key: Option<&str>) {
        if let Ok(mut inflight) = self.in_flight.lock() {
            let keys_to_cancel: Vec<String> = inflight
                .keys()
                .filter(|k| Some(k.as_str()) != keep_key)
                .cloned()
                .collect();
            for k in keys_to_cancel {
                if let Some(dl) = inflight.remove(&k) {
                    dl.cancelled.store(true, Ordering::Relaxed);
                    dl.notify.notify_all();
                }
            }
        }
    }

    fn register_completed(&self, key: &str, file_name: &str, size_bytes: u64) {
        if let Ok(mut guard) = self.manifest.lock() {
            guard.entries.insert(
                key.to_string(),
                CacheEntry {
                    key: key.to_string(),
                    file_name: file_name.to_string(),
                    size_bytes,
                    last_accessed: Self::now_epoch(),
                },
            );

            let mut total: u64 = guard.entries.values().map(|e| e.size_bytes).sum();
            if total > self.max_bytes {
                let mut ordered: Vec<(String, u64, String, u64)> = guard
                    .entries
                    .values()
                    .map(|e| (e.key.clone(), e.last_accessed, e.file_name.clone(), e.size_bytes))
                    .collect();
                ordered.sort_by_key(|item| item.1);

                for (evict_key, _, fname, sz) in ordered {
                    if total <= self.max_bytes {
                        break;
                    }
                    if evict_key == key {
                        continue;
                    }
                    let _ = fs::remove_file(self.cache_dir.join(&fname));
                    guard.entries.remove(&evict_key);
                    total = total.saturating_sub(sz);
                }
            }
            self.save_manifest_locked(&guard);
        }
    }

    pub async fn start_or_attach(
        self: &Arc<Self>,
        client: &reqwest::Client,
        key: &str,
        resolved: &ResolvedStream,
    ) -> Result<StreamPlayTarget, String> {
        if let Some(cached) = self.get_cached_path(key) {
            return Ok(StreamPlayTarget::CachedFile(cached));
        }

        if let Ok(guard) = self.in_flight.lock() {
            if let Some(existing) = guard.get(key) {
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

        // Pre-fetch the first chunk synchronously before returning so we verify HTTP 200/206
        // and guarantee MP4 header atoms are on disk before Symphonia probes the stream.
        let first_end = resolved
            .content_length
            .map(|len| len.saturating_sub(1).min(INITIAL_CHUNK_BYTES - 1))
            .unwrap_or(INITIAL_CHUNK_BYTES - 1);

        let (first_bytes, range_total) = fetch_range_chunk(
            client,
            &resolved.url,
            &resolved.headers,
            0,
            first_end,
        )
        .await?;

        let known_total = range_total.or(resolved.content_length);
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

        // If the entire file fit inside the first chunk, finalize immediately
        if let Some(total) = known_total {
            if first_len >= total {
                drop(writer);
                fs::rename(&part_path, &final_path)
                    .map_err(|e| format!("Failed finalizing audio cache file: {e}"))?;
                self.register_completed(key, &final_name, first_len);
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
        let url_bg = resolved.url.clone();
        let headers_bg = resolved.headers.clone();

        tauri::async_runtime::spawn(async move {
            let result: Result<u64, String> = async {
                let mut offset = first_len;
                let mut total_opt = known_total;

                loop {
                    if dl_bg.cancelled.load(Ordering::Relaxed) {
                        return Err(String::from("Cancelled"));
                    }
                    if let Some(total) = total_opt {
                        if offset >= total {
                            break;
                        }

                        // Download chunks in parallel, write prefixes as they finish, and retry sequentially if needed
                        let mut ranges = Vec::with_capacity(CONCURRENT_CHUNKS);
                        let mut cur = offset;
                        for _ in 0..CONCURRENT_CHUNKS {
                            if cur >= total {
                                break;
                            }
                            let end = (cur + STREAM_CHUNK_BYTES - 1).min(total - 1);
                            ranges.push((cur, end));
                            cur = end + 1;
                        }

                        let futs = ranges.iter().map(|&(s, e)| {
                            let c = client_bg.clone();
                            let u = url_bg.clone();
                            let h = headers_bg.clone();
                            async move { fetch_range_with_retry(&c, &u, &h, s, e).await }
                        });

                        let batch_results = join_all(futs).await;
                        for ((s, e), chunk_res) in ranges.into_iter().zip(batch_results.into_iter()) {
                            if dl_bg.cancelled.load(Ordering::Relaxed) {
                                return Err(String::from("Cancelled"));
                            }
                            let (chunk, _) = match chunk_res {
                                Ok(res) => res,
                                Err(_) => fetch_range_with_retry(&client_bg, &url_bg, &headers_bg, s, e).await?,
                            };
                            if chunk.is_empty() {
                                continue;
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
                    } else {
                        let end = offset + STREAM_CHUNK_BYTES - 1;
                        let (chunk, chunk_total) =
                            fetch_range_with_retry(&client_bg, &url_bg, &headers_bg, offset, end).await?;

                        if chunk_total.is_some() {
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
                }

                Ok(offset)
            }
            .await;

            match result {
                Ok(total_written) => {
                    drop(writer);
                    let finalized_ok = fs::rename(&part_path, &final_path).is_ok()
                        || fs::copy(&part_path, &final_path).is_ok();
                    if finalized_ok {
                        dl_bg.finalized.store(true, Ordering::Release);
                        cache_mgr.register_completed(&key_owned, &final_name, total_written);
                        let _ = fs::remove_file(&part_path);
                    }
                    dl_bg.finished.store(true, Ordering::Release);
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
                }
            }

            if let Ok(mut guard) = cache_mgr.in_flight.lock() {
                guard.remove(&key_owned);
            }
        });

        Ok(StreamPlayTarget::Progressive(source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_content_range_header_total() {
        assert_eq!(parse_content_range_total("bytes 0-262143/2687663"), Some(2_687_663));
        assert_eq!(parse_content_range_total("bytes 0-100/*"), None);
    }

    #[test]
    fn lru_cache_evicts_oldest_entries_when_over_limit() {
        let mut dir = std::env::temp_dir();
        dir.push("sonido_lru_cache_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let mgr = AudioCacheManager {
            cache_dir: dir.clone(),
            manifest_path: dir.join("index.json"),
            max_bytes: 100,
            manifest: Mutex::new(CacheManifest::default()),
            in_flight: Mutex::new(HashMap::new()),
        };

        fs::write(dir.join("a.m4a"), vec![0u8; 60]).unwrap();
        mgr.register_completed("a", "a.m4a", 60);
        std::thread::sleep(Duration::from_millis(10));

        if let Ok(mut g) = mgr.manifest.lock() {
            if let Some(e) = g.entries.get_mut("a") {
                e.last_accessed = 1;
            }
        }

        fs::write(dir.join("b.m4a"), vec![0u8; 60]).unwrap();
        mgr.register_completed("b", "b.m4a", 60);

        assert!(mgr.get_cached_path("a").is_none(), "oldest entry 'a' should be evicted");
        assert!(mgr.get_cached_path("b").is_some(), "newest entry 'b' should remain");

        let _ = fs::remove_dir_all(&dir);
    }
}
