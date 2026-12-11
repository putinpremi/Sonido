use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::ItemKey;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::models::{LyricLine, LyricWord, LyricsTrack, TrackInfo};
use crate::sources::translit::{lyrics_need_transliteration, populate_lyrics_transliteration};

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";
const LASTWAVE_LYRICS_URL: &str = "https://clashgram.org/v1/lyrics";
const LASTWAVE_SEARCH_URL: &str = "https://clashgram.org/v1/search";
const LASTWAVE_TRACK_URL: &str = "https://clashgram.org/v1/track";
const LASTWAVE_USER_AGENT: &str =
    "Sonido/0.1.0 (https://github.com/v01dSync/Sonido; desktop music player)";
const LYRICSPLUS_MIRRORS: &[&str] = &[
    "https://lyricsplus.prjktla.my.id/v2/lyrics/get",
];
const BETTERLYRICS_TTML_URL: &str = "https://lyrics-api.boidu.dev/getLyrics";
const NETEASE_CLOUDSEARCH_URL: &str = "https://music.163.com/api/cloudsearch/pc";
const NETEASE_SEARCH_URL: &str = "https://music.163.com/api/search/get/web";
const NETEASE_LYRIC_URL: &str = "https://music.163.com/api/song/lyric";
const YTM_NEXT_URL: &str = "https://music.youtube.com/youtubei/v1/next?prettyPrint=false";
const YTM_BROWSE_URL: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";

static LASTWAVE_COOLDOWN_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastWaveWord {
    #[serde(default)]
    text: Option<String>,
    #[serde(default, alias = "startMs", alias = "start_ms")]
    start: Option<u64>,
    #[serde(default, alias = "endMs", alias = "end_ms")]
    end: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastWaveLine {
    #[serde(default, alias = "startMs", alias = "start_ms")]
    start: Option<u64>,
    #[serde(default, alias = "endMs", alias = "end_ms")]
    end: Option<u64>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    words: Vec<LastWaveWord>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastWaveLyricsResp {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    duration_ms: Option<u64>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default, alias = "sync_type")]
    sync_type: Option<String>,
    #[serde(default)]
    lines: Vec<LastWaveLine>,
    #[serde(default, alias = "synced_lyrics")]
    synced_lyrics: Option<String>,
    #[serde(default, alias = "plain_lyrics")]
    plain_lyrics: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricsPlusMetadata {
    #[serde(default)]
    source: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricsPlusResp {
    #[serde(default, alias = "type")]
    sync_type: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    metadata: Option<LyricsPlusMetadata>,
    #[serde(default)]
    lyrics: Vec<LyricsPlusLine>,
}

#[derive(Debug, Deserialize)]
struct BetterLyricsResp {
    #[serde(default)]
    ttml: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricsPlusLine {
    #[serde(default)]
    time: Option<u64>,
    #[serde(default)]
    duration: Option<u64>,
    #[serde(default)]
    text: String,
    #[serde(default, alias = "syllabus")]
    syllables: Vec<LyricsPlusSyllable>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LyricsPlusSyllable {
    #[serde(default)]
    time: Option<u64>,
    #[serde(default)]
    duration: Option<u64>,
    #[serde(default)]
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    #[serde(default)]
    track_name: Option<String>,
    #[serde(default)]
    artist_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NetEaseSearchResp {
    result: Option<NetEaseSearchResult>,
}

#[derive(Debug, Deserialize)]
struct NetEaseSearchResult {
    #[serde(default)]
    songs: Vec<NetEaseSong>,
}

#[derive(Debug, Deserialize)]
struct NetEaseArtist {
    name: String,
}

#[derive(Debug, Deserialize)]
struct NetEaseSong {
    id: u64,
    name: String,
    #[serde(default, alias = "dt")]
    duration: u64,
    #[serde(default, alias = "ar")]
    artists: Vec<NetEaseArtist>,
}

#[derive(Debug, Deserialize)]
struct NetEaseLyricField {
    #[serde(default)]
    lyric: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NetEaseLyricResp {
    lrc: Option<NetEaseLyricField>,
    klyric: Option<NetEaseLyricField>,
    yrc: Option<NetEaseLyricField>,
}

pub struct LyricsCacheManager {
    cache_dir: PathBuf,
    io_lock: Mutex<()>,
}

impl LyricsCacheManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&cache_dir);
        Self {
            cache_dir,
            io_lock: Mutex::new(()),
        }
    }

    fn key_path(&self, track: &TrackInfo) -> PathBuf {
        let raw_key = track.source_id.as_deref().unwrap_or(&track.id);
        let safe: String = raw_key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let trimmed = if safe.len() > 80 {
            &safe[safe.len() - 80..]
        } else {
            &safe
        };
        let hash = fnv1a_64(raw_key.as_bytes());
        // _v6 upgrades cached lyrics to include LastWave word/line sync alongside existing providers
        self.cache_dir.join(format!("{trimmed}_{hash:016x}_v6.json"))
    }

    pub fn load_cached(&self, track: &TrackInfo) -> Option<LyricsTrack> {
        let path = self.key_path(track);
        let _guard = self.io_lock.lock().ok()?;
        let data = fs::read(path).ok()?;
        let mut parsed: LyricsTrack = serde_json::from_slice(&data).ok()?;
        parsed.track_id = track.id.clone();
        if parsed.sync_mode == "none" && parsed.lines.is_empty() {
            return None;
        }
        Some(parsed)
    }

    pub fn save_cached(&self, track: &TrackInfo, lyrics: &LyricsTrack) {
        if lyrics.lines.is_empty() {
            return;
        }
        let path = self.key_path(track);
        if let Ok(_guard) = self.io_lock.lock() {
            if let Ok(json_bytes) = serde_json::to_vec(lyrics) {
                let _ = fs::write(path, json_bytes);
            }
        }
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn sync_rank(mode: &str) -> u8 {
    match mode {
        "word" => 3,
        "line" => 2,
        "plain" => 1,
        _ => 0,
    }
}

pub async fn resolve_lyrics_for_track(
    client: &reqwest::Client,
    cache: &LyricsCacheManager,
    track: &TrackInfo,
    force_refresh: bool,
    provider: Option<&str>,
) -> LyricsTrack {
    if track.is_demo || track.source == "demo" {
        return demo_synced_lyrics(track);
    }

    let selected = provider.unwrap_or("auto").trim().to_ascii_lowercase();
    if selected != "auto" && !selected.is_empty() {
        let fetched = match selected.as_str() {
            "betterlyrics" => fetch_betterlyrics_ttml(client, track).await,
            "lastwave" => fetch_lastwave_lyrics(client, track).await,
            "lyricsplus" => fetch_lyricsplus_lyrics(client, track).await,
            "netease" => fetch_netease_lyrics(client, track).await,
            "lrclib" => fetch_lrclib_lyrics(client, track).await,
            "ytm" => match track.source_id.as_deref() {
                Some(video_id) => fetch_ytm_lyrics(client, track, video_id).await,
                None => None,
            },
            _ => None,
        };
        if let Some(mut found) = fetched {
            if lyrics_need_transliteration(&found) {
                populate_lyrics_transliteration(client, &mut found).await;
            }
            return found;
        }
        let label = match selected.as_str() {
            "betterlyrics" => "BetterLyrics (Apple TTML)",
            "lastwave" => "LastWave",
            "lyricsplus" => "LyricsPlus",
            "netease" => "NetEase",
            "lrclib" => "LRCLIB",
            "ytm" => "YouTube Music",
            _ => "Selected Provider",
        };
        return LyricsTrack {
            track_id: track.id.clone(),
            sync_mode: String::from("none"),
            source: format!("{label} (Not found)"),
            lines: Vec::new(),
        };
    }

    // 1. Local sidecar .lrc or embedded file lyrics tags
    let mut local_fallback: Option<LyricsTrack> = None;
    if track.source == "local" && !track.path.is_empty() {
        let audio_path = PathBuf::from(&track.path);
        if let Some(mut sidecar) = load_sidecar_lrc(&audio_path, &track.id, track.duration_ms) {
            if sidecar.sync_mode == "word" {
                if lyrics_need_transliteration(&sidecar) {
                    populate_lyrics_transliteration(client, &mut sidecar).await;
                }
                return sidecar;
            }
            local_fallback = Some(sidecar);
        } else if let Some(mut embedded) = load_embedded_lyrics(&audio_path, &track.id, track.duration_ms) {
            if embedded.sync_mode == "word" {
                if lyrics_need_transliteration(&embedded) {
                    populate_lyrics_transliteration(client, &mut embedded).await;
                }
                return embedded;
            }
            local_fallback = Some(embedded);
        }
    }

    // 2. Disk cache hit (unless user clicked Refresh)
    if !force_refresh {
        if let Some(mut cached) = cache.load_cached(track) {
            if let Some(mut local) = local_fallback.clone() {
                if sync_rank(&local.sync_mode) > sync_rank(&cached.sync_mode) {
                    if lyrics_need_transliteration(&local) {
                        populate_lyrics_transliteration(client, &mut local).await;
                    }
                    return local;
                }
            }
            if lyrics_need_transliteration(&cached) {
                populate_lyrics_transliteration(client, &mut cached).await;
                cache.save_cached(track, &cached);
            }
            return cached;
        }
    }

    // 3. Query word-sync (LyricsPlus, BetterLyrics TTML, LastWave), NetEase YRC/klyric, and LRCLIB
    // concurrently so true word-by-word timestamps win without stacking network latency.
    let (lyricsplus_res, betterlyrics_res, lastwave_res, netease_res, lrclib_res) = tokio::join!(
        fetch_lyricsplus_lyrics(client, track),
        fetch_betterlyrics_ttml(client, track),
        fetch_lastwave_lyrics(client, track),
        fetch_netease_lyrics(client, track),
        fetch_lrclib_lyrics(client, track),
    );

    let mut candidates: Vec<LyricsTrack> = Vec::new();
    if let Some(l) = local_fallback {
        candidates.push(l);
    }
    if let Some(l) = lyricsplus_res {
        candidates.push(l);
    }
    if let Some(l) = betterlyrics_res {
        candidates.push(l);
    }
    if let Some(l) = lastwave_res {
        candidates.push(l);
    }
    if let Some(l) = netease_res {
        candidates.push(l);
    }
    if let Some(l) = lrclib_res {
        candidates.push(l);
    }

    // Prefer true word-sync > LastWave/LRCLIB line-sync > NetEase/LyricsPlus line-sync > plain
    if let Some(mut best) = candidates.into_iter().max_by_key(|c| {
        let provider_bias = if c.source.contains("Local") || c.source.contains("Embedded") {
            40
        } else if c.source.contains("Apple") && c.sync_mode == "word" {
            35
        } else if c.source.contains("BetterLyrics") && c.sync_mode == "word" {
            34
        } else if c.source.contains("LastWave") && c.sync_mode == "word" {
            33
        } else if c.source.contains("WordSync") && c.sync_mode == "word" {
            32
        } else if c.source.contains("NetEase") && c.sync_mode == "word" {
            30
        } else if c.source.contains("LastWave") {
            22
        } else if c.source.contains("LRCLIB") {
            20
        } else {
            10
        };
        (sync_rank(&c.sync_mode) as i32) * 100 + provider_bias
    }) {
        if lyrics_need_transliteration(&best) {
            populate_lyrics_transliteration(client, &mut best).await;
        }
        cache.save_cached(track, &best);
        return best;
    }

    // 4. YouTube Music plain lyrics fallback (for niche YouTube songs)
    if let Some(video_id) = track.source_id.as_deref() {
        if let Some(mut ytm) = fetch_ytm_lyrics(client, track, video_id).await {
            if lyrics_need_transliteration(&ytm) {
                populate_lyrics_transliteration(client, &mut ytm).await;
            }
            cache.save_cached(track, &ytm);
            return ytm;
        }
    }

    LyricsTrack {
        track_id: track.id.clone(),
        sync_mode: String::from("none"),
        source: String::from("None"),
        lines: Vec::new(),
    }
}

fn demo_synced_lyrics(track: &TrackInfo) -> LyricsTrack {
    let lrc = "\
[00:00.20] <00:00.20> Sonido <00:00.85> Ambient <00:01.60> Engine <00:02.45> Online\n\
[00:03.60] <00:03.60> Native <00:04.30> Rust <00:05.00> DSP <00:05.85> & <00:06.25> 60Hz <00:07.10> FFT\n\
[00:08.10] <00:08.10> Zero <00:08.85> ads <00:09.60> pure <00:10.40> studio <00:11.35> sound\n\
[00:12.40] <00:12.40> Search <00:13.20> any <00:13.95> song <00:14.70> for <00:15.30> live <00:16.05> synced <00:16.90> lyrics\n\
[00:18.10] <00:18.10> Word <00:18.85> by <00:19.45> word <00:20.20> pulse <00:21.10> locked <00:21.95> to <00:22.65> the <00:23.25> beat\n\
[00:24.30] <00:24.30> Edge <00:25.10> Glow <00:25.85> active <00:26.80> across <00:27.60> every <00:28.45> edge\n";

    parse_lrc(lrc, &track.id, "Sonido Demo", track.duration_ms.max(30_000))
}

fn load_sidecar_lrc(audio_path: &Path, track_id: &str, duration_ms: u64) -> Option<LyricsTrack> {
    let lrc_path = audio_path.with_extension("lrc");
    let raw = fs::read_to_string(lrc_path).ok()?;
    let parsed = parse_lrc(&raw, track_id, "Local .lrc", duration_ms);
    if parsed.lines.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn load_embedded_lyrics(audio_path: &Path, track_id: &str, duration_ms: u64) -> Option<LyricsTrack> {
    let tagged = Probe::open(audio_path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let raw = tag.get_string(&ItemKey::Lyrics)?;
    let parsed = parse_lrc(raw, track_id, "Embedded Lyrics", duration_ms);
    if parsed.lines.is_empty() {
        let plain = parse_plain_lyrics(raw, track_id, "Embedded Lyrics");
        if plain.lines.is_empty() {
            None
        } else {
            Some(plain)
        }
    } else {
        Some(parsed)
    }
}

const YT_NOISE_KEYWORDS: &[&str] = &[
    "feat",
    "ft.",
    "from ",
    "soundtrack",
    "official",
    "lyric",
    "audio",
    "video",
    "hd",
    "hq",
    "mv",
    "m/v",
];

const EXTRA_STRIP_KEYWORDS: &[&str] = &[
    "feat",
    "ft.",
    "from ",
    "soundtrack",
    "official",
    "lyric",
    "audio",
    "video",
    "remaster",
    "deluxe",
    "version",
    "sped up",
    "slowed",
    "hd",
    "hq",
    "mv",
    "m/v",
];

fn strip_yt_noise(raw: &str, keywords: &[&str]) -> String {
    let mut s = raw.trim().to_string();
    loop {
        let before = s.clone();
        s = strip_trailing_meta_group(&s, '(', ')', keywords);
        s = strip_trailing_meta_group(&s, '[', ']', keywords);
        if s == before {
            break;
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Strips YouTube/soundtrack/edition parentheticals and bilingual prefixes into a clean search title.
pub fn clean_track_title(raw: &str) -> String {
    let mut s = strip_yt_noise(raw, EXTRA_STRIP_KEYWORDS);

    if let Some((left, right)) = s.split_once(" - ") {
        let l = left.trim();
        let r = right.trim();
        if !l.is_empty() && !r.is_empty() && (l.chars().any(|c| !c.is_ascii()) || r.len() >= 4) {
            let l_ascii_lower = l.to_ascii_lowercase();
            let r_ascii_lower = r.to_ascii_lowercase();
            if r_ascii_lower.contains("stay with me") && l_ascii_lower.contains("stay with me") {
                s = r.to_string();
            } else if l.chars().any(|c| !c.is_ascii()) && r.is_ascii() {
                s = r.to_string();
            }
        }
    }

    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Returns ordered title variants preserving meaningful edition tags like `(Twin Version)` first,
/// followed by cleaned title and any bilingual native-script title prefix.
fn extract_title_variants(raw: &str) -> Vec<String> {
    let mut variants: Vec<String> = Vec::new();
    let mut push_unique = |val: String| {
        let trimmed = val.trim();
        if !trimmed.is_empty() && !variants.iter().any(|existing| existing.eq_ignore_ascii_case(trimmed)) {
            variants.push(trimmed.to_string());
        }
    };

    let with_edition = strip_yt_noise(raw, YT_NOISE_KEYWORDS);
    if let Some((left, right)) = with_edition.split_once(" - ") {
        let l = left.trim();
        let r = right.trim();
        if !l.is_empty() && l.chars().any(|c| !c.is_ascii()) && r.is_ascii() && r.len() >= 3 {
            push_unique(r.to_string());
            push_unique(clean_track_title(raw));
            push_unique(l.to_string());
            return variants;
        }
    }

    push_unique(with_edition);
    push_unique(clean_track_title(raw));
    variants
}

fn strip_trailing_meta_group(input: &str, open: char, close: char, keywords: &[&str]) -> String {
    let trimmed = input.trim_end();
    if !trimmed.ends_with(close) {
        return trimmed.to_string();
    }
    let Some(start_idx) = trimmed.rfind(open) else {
        return trimmed.to_string();
    };
    let inner = trimmed[start_idx + open.len_utf8()..trimmed.len() - close.len_utf8()]
        .to_ascii_lowercase();
    if keywords.iter().any(|kw| inner.contains(kw)) {
        trimmed[..start_idx].trim_end().to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn clean_artist_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_topic = trimmed
        .strip_suffix(" - Topic")
        .or_else(|| trimmed.strip_suffix(" - topic"))
        .unwrap_or(trimmed);
    let primary = without_topic
        .split([',', '&', '×'])
        .next()
        .unwrap_or(without_topic)
        .trim();
    if primary.is_empty() {
        String::from("Unknown Artist")
    } else {
        primary.to_string()
    }
}

async fn fetch_lyricsplus_lyrics(client: &reqwest::Client, track: &TrackInfo) -> Option<LyricsTrack> {
    let title_variants = extract_title_variants(&track.title);
    let clean_artist = clean_artist_name(&track.artist);
    if title_variants.is_empty() || clean_artist == "Unknown Artist" {
        return None;
    }

    let mut fallback_line: Option<LyricsTrack> = None;

    for title in &title_variants {
        // Omitting strict `duration` avoids rejecting Apple Word hits whose YouTube duration differs by a few seconds.
        let params = [
            ("title", title.as_str()),
            ("artist", clean_artist.as_str()),
            ("source", "apple,musixmatch-word,lyricsplus,musixmatch,spotify"),
        ];

        for url in LYRICSPLUS_MIRRORS {
            let Ok(resp) = client
                .get(*url)
                .timeout(Duration::from_secs(7))
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                )
                .query(&params)
                .send()
                .await
            else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(payload) = resp.json::<LyricsPlusResp>().await else {
                continue;
            };
            if let Some(parsed) = parse_lyricsplus_resp(&payload, &track.id, track.duration_ms) {
                if parsed.sync_mode == "word" {
                    return Some(parsed);
                }
                if fallback_line.is_none() {
                    fallback_line = Some(parsed);
                }
            }
        }
    }
    fallback_line
}

async fn fetch_betterlyrics_ttml(client: &reqwest::Client, track: &TrackInfo) -> Option<LyricsTrack> {
    let title_variants = extract_title_variants(&track.title);
    let clean_artist = clean_artist_name(&track.artist);
    if title_variants.is_empty() || clean_artist == "Unknown Artist" {
        return None;
    }

    let mut fallback_line: Option<LyricsTrack> = None;

    for title in &title_variants {
        let mut params = vec![
            ("s", title.clone()),
            ("a", clean_artist.clone()),
        ];
        if track.duration_ms > 5_000 {
            let secs = (track.duration_ms as f64 / 1000.0).round() as u64;
            params.push(("d", secs.to_string()));
        }

        let Ok(resp) = client
            .get(BETTERLYRICS_TTML_URL)
            .timeout(Duration::from_secs(7))
            .header(
                "User-Agent",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            )
            .query(&params)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(payload) = resp.json::<BetterLyricsResp>().await else {
            continue;
        };
        let Some(ref raw_ttml) = payload.ttml else {
            continue;
        };
        if let Some(parsed) = parse_apple_ttml(raw_ttml, &track.id, "BetterLyrics (Apple TTML)", track.duration_ms) {
            if parsed.sync_mode == "word" {
                return Some(parsed);
            }
            if fallback_line.is_none() {
                fallback_line = Some(parsed);
            }
        }
    }

    fallback_line
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn is_lastwave_cooled_down() -> bool {
    now_epoch_ms() < LASTWAVE_COOLDOWN_UNTIL_MS.load(Ordering::Relaxed)
}

fn note_lastwave_rate_limit(retry_after_header: Option<&str>) {
    let secs = retry_after_header
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(60)
        .clamp(15, 300);
    LASTWAVE_COOLDOWN_UNTIL_MS.store(now_epoch_ms().saturating_add(secs * 1000), Ordering::Relaxed);
}

async fn fetch_lastwave_lyrics(client: &reqwest::Client, track: &TrackInfo) -> Option<LyricsTrack> {
    if is_lastwave_cooled_down() {
        return None;
    }

    let title_variants = extract_title_variants(&track.title);
    let clean_artist = clean_artist_name(&track.artist);
    if title_variants.is_empty() {
        return None;
    }

    let generic_album = matches!(
        track.album.trim().to_ascii_lowercase().as_str(),
        "" | "for your taste" | "youtube music" | "spotify" | "single" | "unknown album"
    );

    let mut fallback_line: Option<LyricsTrack> = None;

    for title in &title_variants {
        if is_lastwave_cooled_down() {
            return fallback_line;
        }
        let mut params = vec![("title", title.clone())];
        if clean_artist != "Unknown Artist" {
            params.push(("artist", clean_artist.clone()));
        }
        if !generic_album {
            params.push(("album", track.album.trim().to_string()));
        }
        if track.duration_ms > 5_000 {
            params.push(("duration_ms", track.duration_ms.to_string()));
            params.push(("tolerance", String::from("5")));
        }
        if let Some(ref sid) = track.source_id {
            if track.source == "spotify" {
                params.push(("spotify_id", sid.clone()));
            } else if matches!(track.source.as_str(), "ytm" | "youtube") {
                params.push(("yt_id", sid.clone()));
            }
        }

        let Ok(resp) = client
            .get(LASTWAVE_LYRICS_URL)
            .timeout(Duration::from_secs(7))
            .header("User-Agent", LASTWAVE_USER_AGENT)
            .query(&params)
            .send()
            .await
        else {
            continue;
        };

        if resp.status().as_u16() == 429 {
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok());
            note_lastwave_rate_limit(retry_after);
            return fallback_line;
        }

        if resp.status().is_success() {
            if let Ok(payload) = resp.json::<LastWaveLyricsResp>().await {
                if let Some(parsed) = parse_lastwave_resp(&payload, &track.id, track.duration_ms) {
                    if parsed.sync_mode == "word" {
                        return Some(parsed);
                    }
                    if fallback_line.is_none() {
                        fallback_line = Some(parsed);
                    }
                }
            }
        }
    }

    if is_lastwave_cooled_down() {
        return fallback_line;
    }

    // Fallback: query /v1/search when /v1/lyrics misses (404)
    let search_title = &title_variants[0];
    let q = if clean_artist != "Unknown Artist" {
        format!("{search_title} {clean_artist}")
    } else {
        search_title.clone()
    };
    let mut s_params = vec![("q", q), ("title", search_title.clone()), ("limit", String::from("8"))];
    if clean_artist != "Unknown Artist" {
        s_params.push(("artist", clean_artist.clone()));
    }

    if let Ok(resp) = client
        .get(LASTWAVE_SEARCH_URL)
        .timeout(Duration::from_secs(7))
        .header("User-Agent", LASTWAVE_USER_AGENT)
        .query(&s_params)
        .send()
        .await
    {
        if resp.status().as_u16() == 429 {
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok());
            note_lastwave_rate_limit(retry_after);
            return fallback_line;
        }
        if resp.status().is_success() {
            if let Ok(raw_json) = resp.json::<Value>().await {
                let candidates = parse_lastwave_search_results(raw_json);
                if let Some(best) = pick_best_lastwave_candidate(&candidates, track, search_title, &clean_artist) {
                    if let Some(parsed) = parse_lastwave_resp(best, &track.id, track.duration_ms) {
                        if parsed.sync_mode == "word" || fallback_line.is_none() {
                            return Some(parsed);
                        }
                    } else if let Some(hit_id) = best.id {
                        let track_url = format!("{LASTWAVE_TRACK_URL}/{hit_id}");
                        if let Ok(tr_resp) = client
                            .get(&track_url)
                            .timeout(Duration::from_secs(7))
                            .header("User-Agent", LASTWAVE_USER_AGENT)
                            .send()
                            .await
                        {
                            if tr_resp.status().is_success() {
                                if let Ok(full_rec) = tr_resp.json::<LastWaveLyricsResp>().await {
                                    if let Some(parsed) = parse_lastwave_resp(&full_rec, &track.id, track.duration_ms) {
                                        if parsed.sync_mode == "word" || fallback_line.is_none() {
                                            return Some(parsed);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fallback_line
}

fn parse_lastwave_search_results(raw: Value) -> Vec<LastWaveLyricsResp> {
    let items_opt = match raw {
        Value::Array(arr) => Some(arr),
        Value::Object(mut map) => map
            .remove("results")
            .or_else(|| map.remove("tracks"))
            .or_else(|| map.remove("items"))
            .or_else(|| map.remove("data"))
            .and_then(|v| v.as_array().cloned()),
        _ => None,
    };
    let Some(arr) = items_opt else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|item| serde_json::from_value::<LastWaveLyricsResp>(item).ok())
        .collect()
}

fn pick_best_lastwave_candidate<'a>(
    candidates: &'a [LastWaveLyricsResp],
    track: &TrackInfo,
    clean_title: &str,
    clean_artist: &str,
) -> Option<&'a LastWaveLyricsResp> {
    let target_title = clean_title.to_ascii_lowercase();
    let target_artist = clean_artist.to_ascii_lowercase();
    let target_ms = track.duration_ms;

    candidates
        .iter()
        .filter_map(|c| {
            let mut score: i64 = 0;
            let sync = c
                .sync_type
                .as_deref()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let has_words = sync == "word" || c.lines.iter().any(|l| !l.words.is_empty());
            let has_lines = !c.lines.is_empty()
                || c.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty())
                || c.id.is_some();
            if !has_lines {
                return None;
            }
            if has_words {
                score += 400;
            } else if sync == "line" {
                score += 220;
            } else {
                score += 80;
            }

            if let Some(ref ct) = c.title {
                let ctl = ct.to_ascii_lowercase();
                if ctl == target_title {
                    score += 280;
                } else if ctl.contains(&target_title) || target_title.contains(&ctl) {
                    score += 140;
                }
            }
            if let Some(ref ca) = c.artist {
                let cal = ca.to_ascii_lowercase();
                if cal == target_artist {
                    score += 250;
                } else if cal.contains(&target_artist) || target_artist.contains(&cal) {
                    score += 120;
                }
            }
            if target_ms > 5_000 {
                let cand_ms = c
                    .duration_ms
                    .or_else(|| c.duration.map(|d| (d.max(0.0) * 1000.0).round() as u64));
                if let Some(cms) = cand_ms {
                    let diff = cms.abs_diff(target_ms);
                    if diff <= 3_000 {
                        score += 180;
                    } else if diff <= 8_000 {
                        score += 80;
                    } else if diff > 25_000 {
                        score -= 220;
                    }
                }
            }

            if score >= 260 {
                Some((score, c))
            } else {
                None
            }
        })
        .max_by_key(|(s, _)| *s)
        .map(|(_, c)| c)
}

fn parse_lastwave_resp(
    payload: &LastWaveLyricsResp,
    track_id: &str,
    track_duration_ms: u64,
) -> Option<LyricsTrack> {
    if payload.lines.is_empty() {
        if let Some(ref lrc) = payload.synced_lyrics {
            let parsed = parse_lrc(lrc, track_id, "LastWave (Line)", track_duration_ms);
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
        if let Some(ref plain) = payload.plain_lyrics {
            let parsed = parse_plain_lyrics(plain, track_id, "LastWave (Plain)");
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
        return None;
    }

    let sync_kind = payload
        .sync_type
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if sync_kind == "plain" {
        let joined = payload
            .lines
            .iter()
            .filter_map(|l| l.text.as_deref())
            .collect::<Vec<_>>()
            .join("\n");
        let parsed = parse_plain_lyrics(&joined, track_id, "LastWave (Plain)");
        return if parsed.lines.is_empty() {
            None
        } else {
            Some(parsed)
        };
    }

    let mut parsed_lines: Vec<LyricLine> = Vec::with_capacity(payload.lines.len());
    let mut any_word_synced = false;

    for (idx, item) in payload.lines.iter().enumerate() {
        let mut words = parse_lastwave_words(&item.words);
        let raw_text = item
            .text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                words
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            });
        if raw_text.is_empty() || is_credit_metadata_line(&raw_text) {
            continue;
        }

        let start_ms = item
            .start
            .or_else(|| words.first().map(|w| w.start_ms))
            .unwrap_or(0);
        let next_start = payload
            .lines
            .get(idx + 1)
            .and_then(|next| next.start.or_else(|| next.words.first().and_then(|w| w.start)));
        let fallback_end = next_start
            .filter(|ns| *ns > start_ms)
            .unwrap_or_else(|| {
                if track_duration_ms > start_ms {
                    (start_ms + 3_800).min(track_duration_ms)
                } else {
                    start_ms + 3_800
                }
            });
        let end_ms = item
            .end
            .or_else(|| words.last().map(|w| w.end_ms))
            .unwrap_or(fallback_end)
            .max(start_ms + 240);

        let is_word_line = !words.is_empty();
        if is_word_line {
            any_word_synced = true;
        } else {
            words = synthesize_word_timings(&raw_text, start_ms, end_ms);
        }

        parsed_lines.push(LyricLine {
            start_ms,
            end_ms,
            text: raw_text,
            romanized: None,
            words,
            is_word_synced: is_word_line,
        });
    }

    if parsed_lines.is_empty() {
        return None;
    }

    parsed_lines.sort_by_key(|l| l.start_ms);

    let is_word = any_word_synced || sync_kind == "word";
    let mode = if any_word_synced {
        "word"
    } else if is_word || sync_kind == "line" || parsed_lines.iter().any(|l| l.start_ms > 0) {
        "line"
    } else {
        "plain"
    };
    let source_label = match mode {
        "word" => "LastWave (Word Sync)",
        "line" => "LastWave (Line)",
        _ => "LastWave (Plain)",
    };

    Some(LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(mode),
        source: String::from(source_label),
        lines: parsed_lines,
    })
}

fn parse_lastwave_words(raw_words: &[LastWaveWord]) -> Vec<LyricWord> {
    if raw_words.is_empty() {
        return Vec::new();
    }

    let has_timed = raw_words.iter().any(|w| w.start.is_some());
    if !has_timed {
        return Vec::new();
    }

    let has_whitespace = raw_words.iter().any(|w| {
        w.text
            .as_deref()
            .is_some_and(|t| t.chars().any(char::is_whitespace))
    });

    if has_whitespace {
        let pieces = raw_words
            .iter()
            .filter_map(|w| {
                let start = w.start?;
                let end = w.end.unwrap_or(start + 180).max(start + 60);
                let raw = w.text.as_deref()?;
                let ends_space = raw.chars().last().is_some_and(char::is_whitespace);
                let clean = raw.trim();
                if clean.is_empty() {
                    None
                } else {
                    Some((start, end, clean.to_string(), ends_space))
                }
            })
            .collect();
        return merge_syllable_pieces(pieces);
    }

    raw_words
        .iter()
        .filter_map(|w| {
            let start = w.start?;
            let end = w.end.unwrap_or(start + 180).max(start + 60);
            let clean = w.text.as_deref()?.trim();
            if clean.is_empty() {
                None
            } else {
                Some(LyricWord {
                    text: clean.to_string(),
                    romanized: None,
                    start_ms: start,
                    end_ms: end,
                })
            }
        })
        .collect()
}

/// Parses Apple Music TTML `<p begin="..." end="..."><span begin="..." end="...">...</span></p>` payloads.
pub fn parse_apple_ttml(
    raw_xml: &str,
    track_id: &str,
    source: &str,
    track_duration_ms: u64,
) -> Option<LyricsTrack> {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut any_word_synced = false;
    let mut scan = raw_xml;

    while let Some(p_start) = scan.find("<p ") {
        let after_p = &scan[p_start + 3..];
        let Some(tag_end) = after_p.find('>') else {
            break;
        };
        let p_attrs = &after_p[..tag_end];
        let body_start = &after_p[tag_end + 1..];
        let Some(p_close) = body_start.find("</p>") else {
            break;
        };
        let p_body = &body_start[..p_close];
        scan = &body_start[p_close + 4..];

        let Some(line_start) = extract_xml_attr(p_attrs, "begin").and_then(parse_ttml_time_ms) else {
            continue;
        };
        let parsed_line_end = extract_xml_attr(p_attrs, "end").and_then(parse_ttml_time_ms);

        let pieces = collect_ttml_leaf_spans(p_body, line_start);
        let words = merge_syllable_pieces(pieces);
        let has_words = !words.is_empty();
        if has_words {
            any_word_synced = true;
        }

        let text = if has_words {
            words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
        } else {
            decode_xml_entities(&strip_inline_xml_tags(p_body))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        if text.is_empty() {
            continue;
        }

        let end_ms = parsed_line_end
            .or_else(|| words.last().map(|w| w.end_ms))
            .unwrap_or_else(|| {
                if track_duration_ms > line_start {
                    (line_start + 4_000).min(track_duration_ms)
                } else {
                    line_start + 4_000
                }
            })
            .max(line_start + 300);

        let final_words = if has_words {
            words
        } else {
            synthesize_word_timings(&text, line_start, end_ms.max(line_start + 360))
        };

        lines.push(LyricLine {
            start_ms: line_start,
            end_ms,
            text,
            romanized: None,
            words: final_words,
            is_word_synced: has_words,
        });
    }

    if lines.is_empty() {
        return None;
    }

    lines.sort_by_key(|l| l.start_ms);

    let is_word = any_word_synced || raw_xml.contains("itunes:timing=\"Word\"");
    Some(LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(if is_word { "word" } else { "line" }),
        source: String::from(if is_word { source } else { "BetterLyrics (Line)" }),
        lines,
    })
}

fn collect_ttml_leaf_spans(p_body: &str, line_start: u64) -> Vec<(u64, u64, String, bool)> {
    let mut pieces: Vec<(u64, u64, String, bool)> = Vec::new();
    let mut cursor = p_body;

    while let Some(span_idx) = cursor.find("<span") {
        let after_span = &cursor[span_idx + 5..];
        let Some(tag_end) = after_span.find('>') else {
            break;
        };
        let attrs = &after_span[..tag_end];
        let inner = &after_span[tag_end + 1..];
        let Some(close_idx) = inner.find("</span>") else {
            cursor = inner;
            continue;
        };
        // Wrapper spans (e.g. ttm:role="x-bg") contain nested <span> tags; step into them rather than stopping at their first inner closing tag.
        if let Some(nested_open) = inner.find("<span") {
            if nested_open < close_idx {
                cursor = inner;
                continue;
            }
        }

        let span_text = &inner[..close_idx];
        let remainder = &inner[close_idx + 7..];
        cursor = remainder;

        let start_ms = extract_xml_attr(attrs, "begin")
            .and_then(parse_ttml_time_ms)
            .unwrap_or(line_start);
        let end_ms = extract_xml_attr(attrs, "end")
            .and_then(parse_ttml_time_ms)
            .unwrap_or(start_ms + 180)
            .max(start_ms + 60);

        let decoded = decode_xml_entities(&strip_inline_xml_tags(span_text));
        let trailing_space = decoded.chars().last().map(|c| c.is_whitespace()).unwrap_or(false)
            || remainder.chars().next().map(|c| c.is_whitespace()).unwrap_or(false);
        let clean = decoded.trim();
        if clean.is_empty() {
            continue;
        }
        pieces.push((start_ms, end_ms, clean.to_string(), trailing_space));
    }

    pieces
}

fn extract_xml_attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    for quote in ['"', '\''] {
        let pattern = format!("{key}={quote}");
        let mut search_from = 0;
        while let Some(rel) = attrs[search_from..].find(&pattern) {
            let idx = search_from + rel;
            let boundary_ok = idx == 0 || attrs.as_bytes()[idx - 1].is_ascii_whitespace();
            if boundary_ok {
                let val_start = idx + pattern.len();
                if let Some(val_end) = attrs[val_start..].find(quote) {
                    return Some(&attrs[val_start..val_start + val_end]);
                }
            }
            search_from = idx + pattern.len();
        }
    }
    None
}

fn parse_ttml_time_ms(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if let Some(ms_str) = s.strip_suffix("ms") {
        return ms_str.trim().parse::<f64>().ok().map(|v| v.max(0.0).round() as u64);
    }
    if let Some(sec_str) = s.strip_suffix('s') {
        return sec_str.trim().parse::<f64>().ok().map(|v| (v.max(0.0) * 1000.0).round() as u64);
    }
    let parts: Vec<&str> = s.split(':').collect();
    let secs = match parts.as_slice() {
        [sec] => sec.parse::<f64>().ok()?,
        [min, sec] => min.parse::<f64>().ok()? * 60.0 + sec.parse::<f64>().ok()?,
        [hr, min, sec] => {
            hr.parse::<f64>().ok()? * 3600.0
                + min.parse::<f64>().ok()? * 60.0
                + sec.parse::<f64>().ok()?
        }
        _ => return None,
    };
    Some((secs.max(0.0) * 1000.0).round() as u64)
}

fn strip_inline_xml_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_xml_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    raw.replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn parse_lyricsplus_resp(
    payload: &LyricsPlusResp,
    track_id: &str,
    track_duration_ms: u64,
) -> Option<LyricsTrack> {
    if payload.lyrics.is_empty() {
        return None;
    }
    let mut any_word_synced = false;
    let mut lines: Vec<LyricLine> = Vec::with_capacity(payload.lyrics.len());

    for idx in 0..payload.lyrics.len() {
        let item = &payload.lyrics[idx];
        let start_ms = item.time?;
        let next_start = payload
            .lyrics
            .get(idx + 1)
            .and_then(|n| n.time)
            .unwrap_or_else(|| {
                if track_duration_ms > start_ms {
                    track_duration_ms
                } else {
                    start_ms + 4_000
                }
            });

        let words = merge_lyricsplus_syllables(&item.syllables);
        let has_words = !words.is_empty();
        if has_words {
            any_word_synced = true;
        }
        let text = if has_words {
            words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
        } else {
            item.text.trim().to_string()
        };
        if text.is_empty() {
            continue;
        }
        let item_end = item.duration.map(|d| start_ms + d).unwrap_or(next_start);
        let end_ms = item_end.max(start_ms + 300);

        let final_words = if has_words {
            words
        } else {
            let line_cap = if next_start > start_ms + 900 {
                next_start - 120
            } else {
                next_start
            };
            let natural_end = end_ms.min(line_cap).max(start_ms + 360);
            synthesize_word_timings(&text, start_ms, natural_end)
        };

        lines.push(LyricLine {
            start_ms,
            end_ms,
            text,
            romanized: None,
            words: final_words,
            is_word_synced: has_words,
        });
    }

    if lines.is_empty() {
        return None;
    }

    let is_word = any_word_synced
        || payload
            .sync_type
            .as_deref()
            .map(|s| {
                let low = s.to_ascii_lowercase();
                low.contains("word") || low.contains("syllable")
            })
            .unwrap_or(false);

    let meta_source = payload
        .metadata
        .as_ref()
        .and_then(|m| m.source.as_deref())
        .filter(|s| !s.trim().is_empty());

    let provider_tag = meta_source
        .or_else(|| payload.provider.as_deref().filter(|s| !s.trim().is_empty()))
        .map(|s| format!("WordSync ({s})"))
        .unwrap_or_else(|| String::from(if is_word { "Apple / WordSync" } else { "LyricsPlus" }));

    Some(LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(if is_word { "word" } else { "line" }),
        source: provider_tag,
        lines,
    })
}

fn merge_lyricsplus_syllables(syls: &[LyricsPlusSyllable]) -> Vec<LyricWord> {
    let pieces = syls
        .iter()
        .filter_map(|s| {
            let t = s.time?;
            let d = s.duration.unwrap_or(180).max(60);
            let ends_space = s.text.chars().last().map(|c| c.is_whitespace()).unwrap_or(false);
            let clean = s.text.trim();
            if clean.is_empty() {
                None
            } else {
                Some((t, t + d, clean.to_string(), ends_space))
            }
        })
        .collect();
    merge_syllable_pieces(pieces)
}

/// Merges timed syllable pieces `(start_ms, end_ms, text, ends_with_space)` into spoken words.
fn merge_syllable_pieces(pieces: Vec<(u64, u64, String, bool)>) -> Vec<LyricWord> {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut acc_text = String::new();
    let mut acc_start = 0_u64;
    let mut acc_end = 0_u64;

    for (start, end, seg, ended_space) in pieces {
        if acc_text.is_empty() {
            acc_start = start;
        }
        acc_text.push_str(&seg);
        acc_end = acc_end.max(end);

        if ended_space {
            words.push(LyricWord {
                text: std::mem::take(&mut acc_text),
                romanized: None,
                start_ms: acc_start,
                end_ms: acc_end.max(acc_start + 80),
            });
        }
    }

    if !acc_text.is_empty() {
        words.push(LyricWord {
            text: acc_text,
            romanized: None,
            start_ms: acc_start,
            end_ms: acc_end.max(acc_start + 80),
        });
    }

    words
}

async fn fetch_netease_lyrics(client: &reqwest::Client, track: &TrackInfo) -> Option<LyricsTrack> {
    let title_variants = extract_title_variants(&track.title);
    let clean_artist = clean_artist_name(&track.artist);
    if title_variants.is_empty() {
        return None;
    }

    let cookie = "os=pc; osver=Microsoft-Windows-10-Professional-build-19041; appver=3.0.0;";
    let mut ranked_ids: Vec<(i64, u64)> = Vec::new();

    for search_url in [NETEASE_CLOUDSEARCH_URL, NETEASE_SEARCH_URL] {
        for title in title_variants.iter().take(2) {
            let q = if clean_artist != "Unknown Artist" {
                format!("{title} {clean_artist}")
            } else {
                title.clone()
            };

            let Ok(search_resp) = client
                .post(search_url)
                .timeout(Duration::from_secs(7))
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                )
                .header("Referer", "https://music.163.com/")
                .header("Cookie", cookie)
                .form(&[("s", q.as_str()), ("type", "1"), ("offset", "0"), ("limit", "8")])
                .send()
                .await
            else {
                continue;
            };
            if !search_resp.status().is_success() {
                continue;
            }
            let Ok(search_json) = search_resp.json::<NetEaseSearchResp>().await else {
                continue;
            };
            let Some(songs) = search_json.result.map(|r| r.songs) else {
                continue;
            };
            for (score, id) in rank_netease_songs(&songs, track, &title_variants, &track.artist) {
                if let Some(existing) = ranked_ids.iter_mut().find(|(_, eid)| *eid == id) {
                    existing.0 = existing.0.max(score);
                } else {
                    ranked_ids.push((score, id));
                }
            }
            if ranked_ids.len() >= 3 {
                break;
            }
        }
        if !ranked_ids.is_empty() {
            break;
        }
    }

    ranked_ids.sort_by(|a, b| b.0.cmp(&a.0));
    let top_ids: Vec<(i64, u64)> = ranked_ids.into_iter().take(4).collect();
    if top_ids.is_empty() {
        return None;
    }

    // Fetch up to 4 top matching NetEase IDs concurrently so duplicate releases where only song[1+]
    // carries `yrc` (e.g. `Eenie Meenie`) resolve to true word-sync instead of falling back to LRC.
    let (r0, r1, r2, r3) = tokio::join!(
        fetch_opt_netease_lyric(client, top_ids.first().map(|x| x.1), cookie, &track.id, track.duration_ms),
        fetch_opt_netease_lyric(client, top_ids.get(1).map(|x| x.1), cookie, &track.id, track.duration_ms),
        fetch_opt_netease_lyric(client, top_ids.get(2).map(|x| x.1), cookie, &track.id, track.duration_ms),
        fetch_opt_netease_lyric(client, top_ids.get(3).map(|x| x.1), cookie, &track.id, track.duration_ms),
    );

    [r0, r1, r2, r3]
        .into_iter()
        .flatten()
        .max_by_key(|t| sync_rank(&t.sync_mode))
}

async fn fetch_opt_netease_lyric(
    client: &reqwest::Client,
    song_id: Option<u64>,
    cookie: &str,
    track_id: &str,
    duration_ms: u64,
) -> Option<LyricsTrack> {
    let song_id = song_id?;
    let lyric_resp = client
        .get(NETEASE_LYRIC_URL)
        .timeout(Duration::from_secs(7))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .header("Referer", "https://music.163.com/")
        .header("Cookie", cookie)
        .query(&[
            ("id", song_id.to_string()),
            ("lv", String::from("-1")),
            ("kv", String::from("-1")),
            ("tv", String::from("-1")),
            ("yv", String::from("1")),
        ])
        .send()
        .await
        .ok()?;
    if !lyric_resp.status().is_success() {
        return None;
    }

    let payload: NetEaseLyricResp = lyric_resp.json().await.ok()?;

    if let Some(ref yrc_text) = payload.yrc.and_then(|y| y.lyric) {
        let parsed = parse_netease_yrc(yrc_text, track_id, "NetEase YRC");
        if !parsed.lines.is_empty() {
            return Some(parsed);
        }
    }

    if let Some(ref krc_text) = payload.klyric.and_then(|k| k.lyric) {
        let parsed = parse_netease_klyric(krc_text, track_id, "NetEase KRC", duration_ms);
        if !parsed.lines.is_empty() && parsed.sync_mode == "word" {
            return Some(parsed);
        }
    }

    if let Some(ref lrc_text) = payload.lrc.and_then(|l| l.lyric) {
        let parsed = parse_lrc(lrc_text, track_id, "NetEase LRC", duration_ms);
        if !parsed.lines.is_empty() {
            return Some(parsed);
        }
    }

    None
}

fn rank_netease_songs(
    songs: &[NetEaseSong],
    track: &TrackInfo,
    title_variants: &[String],
    raw_artist: &str,
) -> Vec<(i64, u64)> {
    let target_titles: Vec<String> = title_variants
        .iter()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let user_title_lower = track.title.to_ascii_lowercase();
    let artist_tokens: Vec<String> = raw_artist
        .split([',', '&', '×', ';'])
        .map(|part| clean_artist_name(part).to_ascii_lowercase())
        .filter(|a| !a.is_empty() && a != "unknown artist")
        .collect();

    let mismatch_flags = [
        "instrumental",
        "karaoke",
        "off vocal",
        "remix",
        "slowed",
        "sped up",
        "cover",
    ];

    let mut ranked: Vec<(i64, u64)> = Vec::new();

    for s in songs {
        let title_lower = s.name.to_ascii_lowercase();
        // Exact edition match (e.g. `cupid (twin version)`) beats generic substring matches.
        let title_match = if target_titles.first().map(|t| t == &title_lower).unwrap_or(false) {
            360
        } else if target_titles.iter().any(|t| t == &title_lower) {
            300
        } else if target_titles
            .iter()
            .any(|t| title_lower.contains(t) || t.contains(&title_lower))
        {
            140
        } else {
            -250
        };

        let mismatch_penalty: i64 = if mismatch_flags
            .iter()
            .any(|kw| title_lower.contains(kw) && !user_title_lower.contains(kw))
        {
            -500
        } else {
            0
        };

        let artist_match = if artist_tokens.is_empty() {
            40
        } else if s.artists.iter().any(|a| {
            let al = a.name.to_ascii_lowercase();
            artist_tokens
                .iter()
                .any(|ta| al == *ta || al.contains(ta) || ta.contains(&al))
        }) {
            280
        } else {
            -200
        };

        let dur_score = if track.duration_ms > 10_000 && s.duration > 10_000 {
            let diff = s.duration.abs_diff(track.duration_ms);
            if diff <= 3_000 {
                220
            } else if diff <= 9_000 {
                90
            } else if diff > 18_000 {
                -400
            } else {
                0
            }
        } else {
            0
        };

        let score = title_match + artist_match + dur_score + mismatch_penalty;
        if score >= 220 {
            ranked.push((score, s.id));
        }
    }

    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    ranked
}

/// Parses NetEase `yrc` word-by-word lyrics:
/// `[lineStartMs,lineDurMs](wordStartMs,wordDurMs,0)Word (wordStartMs,wordDurMs,0)next`
pub fn parse_netease_yrc(raw: &str, track_id: &str, source: &str) -> LyricsTrack {
    let mut lines = Vec::new();

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('{') {
            continue;
        }
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find(']') else {
            continue;
        };
        let header = &trimmed[1..close];
        let mut hparts = header.split(',');
        let Ok(line_start) = hparts.next().unwrap_or("").trim().parse::<u64>() else {
            continue;
        };
        let line_dur = hparts
            .next()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(3000)
            .max(300);
        let line_end = line_start + line_dur;

        let body = &trimmed[close + 1..];
        let words = parse_paren_word_tokens(body)
            .into_iter()
            .map(|mut w| {
                if w.start_ms < line_start && w.start_ms <= line_dur + 2000 {
                    w.start_ms += line_start;
                    w.end_ms += line_start;
                }
                w
            })
            .collect::<Vec<_>>();
        if words.is_empty() {
            continue;
        }
        let text = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");

        // Skip NetEase instrumental / composer credit lines with zero word timing
        if is_credit_metadata_line(&text) {
            continue;
        }

        lines.push(LyricLine {
            start_ms: line_start,
            end_ms: line_end,
            text,
            romanized: None,
            words,
            is_word_synced: true,
        });
    }

    lines.sort_by_key(|l| l.start_ms);

    LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(if lines.is_empty() { "none" } else { "word" }),
        source: source.to_string(),
        lines,
    }
}

/// Parses NetEase `klyric` format `[mm:ss.xx](startMs,durMs)word...`.
pub fn parse_netease_klyric(
    raw: &str,
    track_id: &str,
    source: &str,
    track_duration_ms: u64,
) -> LyricsTrack {
    let mut lines: Vec<LyricLine> = Vec::new();
    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close) = trimmed.find(']') else {
            continue;
        };
        let Some(line_start) = parse_timestamp_ms(&trimmed[1..close]) else {
            continue;
        };
        let body = &trimmed[close + 1..];
        let words = parse_paren_word_tokens(body)
            .into_iter()
            .map(|mut w| {
                if w.start_ms < line_start && w.start_ms <= 20_000 {
                    w.start_ms += line_start;
                    w.end_ms += line_start;
                }
                w
            })
            .collect::<Vec<_>>();
        if words.is_empty() {
            continue;
        }
        let text = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if is_credit_metadata_line(&text) {
            continue;
        }
        let end_ms = words
            .last()
            .map(|w| w.end_ms)
            .unwrap_or(line_start + 2500)
            .max(line_start + 300);
        lines.push(LyricLine {
            start_ms: line_start,
            end_ms,
            text,
            romanized: None,
            words,
            is_word_synced: true,
        });
    }
    if lines.is_empty() {
        return parse_lrc(raw, track_id, source, track_duration_ms);
    }
    LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from("word"),
        source: source.to_string(),
        lines,
    }
}

fn is_credit_metadata_line(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.starts_with("作词")
        || trimmed.starts_with("作曲")
        || trimmed.starts_with("编曲")
        || trimmed.starts_with("纯音乐")
}

/// Parses `(startMs,durMs[,flag])token` sequences and merges intra-word syllables
/// (tokens with no trailing whitespace belong to the same spoken word).
fn parse_paren_word_tokens(body: &str) -> Vec<LyricWord> {
    let mut raw_pieces: Vec<(u64, u64, String, bool)> = Vec::new();
    let mut rest = body;

    while let Some(open) = rest.find('(') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find(')') else {
            break;
        };
        let meta = &after_open[..close];
        let mut parts = meta.split(',');
        let start_opt = parts.next().and_then(|s| s.trim().parse::<u64>().ok());
        let dur_opt = parts.next().and_then(|s| s.trim().parse::<u64>().ok());

        let after_close = &after_open[close + 1..];
        let next_open = after_close.find('(').unwrap_or(after_close.len());
        let text_seg = &after_close[..next_open];
        rest = &after_close[next_open..];

        let (Some(start), Some(dur)) = (start_opt, dur_opt) else {
            continue;
        };
        let ends_with_space = text_seg.chars().last().map(|c| c.is_whitespace()).unwrap_or(false);
        let clean = text_seg.trim();
        if clean.is_empty() {
            continue;
        }
        raw_pieces.push((start, start + dur.max(60), clean.to_string(), ends_with_space));
    }

    merge_syllable_pieces(raw_pieces)
}

async fn fetch_lrclib_lyrics(client: &reqwest::Client, track: &TrackInfo) -> Option<LyricsTrack> {
    let clean_title = clean_track_title(&track.title);
    let clean_artist = clean_artist_name(&track.artist);
    let duration_secs = if track.duration_ms > 0 {
        Some((track.duration_ms as f64 / 1000.0).round() as u64)
    } else {
        None
    };

    if !clean_title.is_empty() && clean_artist != "Unknown Artist" {
        let mut params = vec![
            ("track_name", clean_title.clone()),
            ("artist_name", clean_artist.clone()),
        ];
        if let Some(d) = duration_secs {
            params.push(("duration", d.to_string()));
        }
        if let Ok(resp) = client
            .get(LRCLIB_GET_URL)
            .timeout(Duration::from_secs(6))
            .query(&params)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(rec) = resp.json::<LrcLibRecord>().await {
                    if let Some(parsed) = record_to_lyrics(&rec, track) {
                        if parsed.sync_mode != "plain" {
                            return Some(parsed);
                        }
                    }
                }
            }
        }
    }

    let mut queries = Vec::new();
    if !clean_title.is_empty() && clean_artist != "Unknown Artist" {
        queries.push(format!("{clean_title} {clean_artist}"));
    }
    if track.title != clean_title && clean_artist != "Unknown Artist" {
        queries.push(format!("{} {clean_artist}", track.title.trim()));
    }
    if !clean_title.is_empty() {
        queries.push(clean_title.clone());
    }

    let mut best_plain: Option<LyricsTrack> = None;

    for q in queries {
        let Ok(resp) = client
            .get(LRCLIB_SEARCH_URL)
            .timeout(Duration::from_secs(6))
            .query(&[("q", q.as_str())])
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(records) = resp.json::<Vec<LrcLibRecord>>().await else {
            continue;
        };
        if let Some(best) = pick_best_lrclib_record(&records, track, &clean_title, &clean_artist) {
            if let Some(parsed) = record_to_lyrics(best, track) {
                if parsed.sync_mode == "word" || parsed.sync_mode == "line" {
                    return Some(parsed);
                }
                if best_plain.is_none() {
                    best_plain = Some(parsed);
                }
            }
        }
    }

    best_plain
}

fn pick_best_lrclib_record<'a>(
    records: &'a [LrcLibRecord],
    track: &TrackInfo,
    clean_title: &str,
    clean_artist: &str,
) -> Option<&'a LrcLibRecord> {
    let target_title = clean_title.to_ascii_lowercase();
    let target_artist = clean_artist.to_ascii_lowercase();
    let target_dur = track.duration_ms as f64 / 1000.0;

    records.iter().max_by_key(|r| {
        let mut score: i64 = 0;
        let has_synced = r
            .synced_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_plain = r
            .plain_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        if has_synced {
            score += 1000;
        } else if has_plain {
            score += 200;
        } else {
            return i64::MIN;
        }

        if let Some(ref rt) = r.track_name {
            let rtl = rt.to_ascii_lowercase();
            if rtl == target_title {
                score += 250;
            } else if rtl.contains(&target_title) || target_title.contains(&rtl) {
                score += 120;
            }
        }

        if let Some(ref ra) = r.artist_name {
            let ral = ra.to_ascii_lowercase();
            if ral == target_artist {
                score += 250;
            } else if ral.contains(&target_artist) || target_artist.contains(&ral) {
                score += 120;
            }
        }

        if target_dur > 5.0 {
            if let Some(rd) = r.duration {
                let diff = (rd - target_dur).abs();
                if diff <= 2.5 {
                    score += 200;
                } else if diff <= 8.0 {
                    score += 90;
                } else if diff > 25.0 {
                    score -= 180;
                }
            }
        }

        score
    })
}

fn record_to_lyrics(rec: &LrcLibRecord, track: &TrackInfo) -> Option<LyricsTrack> {
    if let Some(ref synced) = rec.synced_lyrics {
        if !synced.trim().is_empty() {
            let parsed = parse_lrc(synced, &track.id, "LRCLIB", track.duration_ms);
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
    }
    if let Some(ref plain) = rec.plain_lyrics {
        if !plain.trim().is_empty() {
            let parsed = parse_plain_lyrics(plain, &track.id, "LRCLIB (Plain)");
            if !parsed.lines.is_empty() {
                return Some(parsed);
            }
        }
    }
    None
}

async fn fetch_ytm_lyrics(
    client: &reqwest::Client,
    track: &TrackInfo,
    video_id: &str,
) -> Option<LyricsTrack> {
    let next_body = json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241127.01.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "videoId": video_id
    });

    let next_resp = client
        .post(YTM_NEXT_URL)
        .timeout(Duration::from_secs(5))
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&next_body)
        .send()
        .await
        .ok()?;
    if !next_resp.status().is_success() {
        return None;
    }
    let next_json: Value = next_resp.json().await.ok()?;
    let browse_id = find_ytm_lyrics_browse_id(&next_json)?;

    let browse_body = json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241127.01.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "browseId": browse_id
    });

    let browse_resp = client
        .post(YTM_BROWSE_URL)
        .timeout(Duration::from_secs(5))
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&browse_body)
        .send()
        .await
        .ok()?;
    if !browse_resp.status().is_success() {
        return None;
    }
    let browse_json: Value = browse_resp.json().await.ok()?;
    let raw_text = extract_ytm_description_lyrics(&browse_json)?;
    let parsed = parse_plain_lyrics(&raw_text, &track.id, "YouTube Music (Plain)");
    if parsed.lines.is_empty() {
        None
    } else {
        Some(parsed)
    }
}

fn find_ytm_lyrics_browse_id(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(tab) = map.get("tabRenderer") {
                let title = tab
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if title.contains("lyric") {
                    if let Some(bid) = tab
                        .pointer("/endpoint/browseEndpoint/browseId")
                        .and_then(|v| v.as_str())
                    {
                        return Some(bid.to_string());
                    }
                }
            }
            for v in map.values() {
                if let Some(found) = find_ytm_lyrics_browse_id(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_ytm_lyrics_browse_id),
        _ => None,
    }
}

fn extract_ytm_description_lyrics(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(shelf) = map.get("musicDescriptionShelfRenderer") {
                if let Some(runs) = shelf.pointer("/description/runs").and_then(|v| v.as_array()) {
                    let text: String = runs
                        .iter()
                        .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
                        .collect();
                    if !text.trim().is_empty() {
                        return Some(text);
                    }
                }
            }
            for v in map.values() {
                if let Some(found) = extract_ytm_description_lyrics(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(extract_ytm_description_lyrics),
        _ => None,
    }
}

/// Parses `[mm:ss.xx]` or `[mm:ss.xxx]` (and Enhanced LRC `<mm:ss.xx>`) timestamp tokens.
fn parse_timestamp_ms(inner: &str) -> Option<u64> {
    let trimmed = inner.trim();
    let colon = trimmed.find(':')?;
    let mins: u64 = trimmed[..colon].trim().parse().ok()?;
    let rest = &trimmed[colon + 1..];

    let (secs_str, frac_str) = if let Some(dot) = rest.find('.') {
        (&rest[..dot], &rest[dot + 1..])
    } else if let Some(colon2) = rest.find(':') {
        (&rest[..colon2], &rest[colon2 + 1..])
    } else {
        (rest, "0")
    };

    let secs: u64 = secs_str.trim().parse().ok()?;
    let frac_digits: String = frac_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let frac_ms: u64 = match frac_digits.len() {
        0 => 0,
        1 => frac_digits.parse::<u64>().ok()? * 100,
        2 => frac_digits.parse::<u64>().ok()? * 10,
        _ => frac_digits[..3].parse::<u64>().ok()?,
    };

    Some(mins * 60_000 + secs * 1_000 + frac_ms)
}

pub fn parse_lrc(raw: &str, track_id: &str, source: &str, track_duration_ms: u64) -> LyricsTrack {
    let mut offset_ms: i64 = 0;
    let mut raw_entries: Vec<(u64, String)> = Vec::new();

    for line in raw.lines() {
        let mut cursor = line.trim();
        if cursor.is_empty() {
            continue;
        }

        let mut line_timestamps: Vec<u64> = Vec::new();
        while cursor.starts_with('[') {
            let Some(close) = cursor.find(']') else {
                break;
            };
            let tag = &cursor[1..close];
            if let Some(ts) = parse_timestamp_ms(tag) {
                line_timestamps.push(ts);
            } else if let Some(val) = tag
                .strip_prefix("offset:")
                .or_else(|| tag.strip_prefix("OFFSET:"))
            {
                if let Ok(parsed) = val.trim().parse::<i64>() {
                    offset_ms = parsed;
                }
            }
            cursor = cursor[close + 1..].trim_start();
        }

        if line_timestamps.is_empty() {
            continue;
        }
        let body = cursor.trim();
        if body.is_empty() {
            for ts in line_timestamps {
                raw_entries.push((ts, String::new()));
            }
            continue;
        }
        for ts in line_timestamps {
            raw_entries.push((ts, body.to_string()));
        }
    }

    if raw_entries.is_empty() {
        return LyricsTrack {
            track_id: track_id.to_string(),
            sync_mode: String::from("none"),
            source: source.to_string(),
            lines: Vec::new(),
        };
    }

    for (ts, _) in &mut raw_entries {
        let shifted = (*ts as i64) - offset_ms;
        *ts = shifted.max(0) as u64;
    }
    raw_entries.sort_by_key(|e| e.0);

    let mut any_word_synced = false;
    let mut lines: Vec<LyricLine> = Vec::with_capacity(raw_entries.len());

    for idx in 0..raw_entries.len() {
        let (start_ms, ref body) = raw_entries[idx];
        let next_start = raw_entries
            .get(idx + 1)
            .map(|e| e.0)
            .unwrap_or_else(|| {
                if track_duration_ms > start_ms {
                    track_duration_ms
                } else {
                    start_ms + 5_000
                }
            });

        let (plain_text, explicit_words) = parse_enhanced_words(body, start_ms, next_start);
        let syl_count: usize = plain_text
            .split_whitespace()
            .map(estimate_syllables)
            .sum();
        // Sung vocal phrasing averages ~185ms/syllable (~5.4 syl/sec), keeping the
        // last word highlighted as the singer lands it instead of dragging across gaps.
        let max_natural_span = (260 + (syl_count as u64) * 185).max(850);
        let line_cap = if next_start > start_ms + 900 {
            next_start - 120
        } else {
            next_start
        };
        let natural_end = line_cap.min(start_ms + max_natural_span).max(start_ms + 360);
        let end_ms = next_start.max(start_ms + 360);

        let (words, is_word_synced) = if !explicit_words.is_empty() {
            any_word_synced = true;
            (explicit_words, true)
        } else {
            (synthesize_word_timings(&plain_text, start_ms, natural_end), false)
        };

        if plain_text.is_empty() {
            if !lines.is_empty() && next_start.saturating_sub(start_ms) >= 1500 {
                lines.push(LyricLine {
                    start_ms,
                    end_ms,
                    text: String::from("•••"),
                    romanized: None,
                    words: Vec::new(),
                    is_word_synced: false,
                });
            }
            continue;
        }

        lines.push(LyricLine {
            start_ms,
            end_ms,
            text: plain_text,
            romanized: None,
            words,
            is_word_synced,
        });
    }

    LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(if any_word_synced { "word" } else { "line" }),
        source: source.to_string(),
        lines,
    }
}

/// Parses inline Enhanced LRC `<mm:ss.xx>` word timestamps when present.
fn parse_enhanced_words(body: &str, line_start: u64, line_end: u64) -> (String, Vec<LyricWord>) {
    if !body.contains('<') {
        return (body.trim().to_string(), Vec::new());
    }

    let mut segments: Vec<(Option<u64>, String)> = Vec::new();
    let mut rest = body;
    let mut current_ts: Option<u64> = None;

    while let Some(open) = rest.find('<') {
        let before = &rest[..open];
        if !before.trim().is_empty() {
            segments.push((current_ts, before.trim().to_string()));
        }
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('>') {
            let tag = &after_open[..close];
            if let Some(ts) = parse_timestamp_ms(tag) {
                current_ts = Some(ts);
            }
            rest = &after_open[close + 1..];
        } else {
            break;
        }
    }
    if !rest.trim().is_empty() {
        segments.push((current_ts, rest.trim().to_string()));
    }

    if segments.iter().filter(|s| s.0.is_some()).count() < 2 {
        let stripped = segments
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join(" ");
        return (
            if stripped.is_empty() {
                body.trim().to_string()
            } else {
                stripped
            },
            Vec::new(),
        );
    }

    let mut words = Vec::new();
    let mut full_text = Vec::new();

    for idx in 0..segments.len() {
        let (ts_opt, ref txt) = segments[idx];
        let start = ts_opt.unwrap_or(line_start);
        let end = segments
            .get(idx + 1)
            .and_then(|s| s.0)
            .unwrap_or_else(|| line_end.max(start + 550))
            .max(start + 120);

        let sub_words: Vec<&str> = txt.split_whitespace().collect();
        if sub_words.len() <= 1 {
            for w in sub_words {
                full_text.push(w.to_string());
                words.push(LyricWord {
                    text: w.to_string(),
                    romanized: None,
                    start_ms: start,
                    end_ms: end,
                });
            }
        } else {
            let sub_timed = synthesize_word_timings(txt, start, end);
            for tw in sub_timed {
                full_text.push(tw.text.clone());
                words.push(tw);
            }
        }
    }

    (full_text.join(" "), words)
}

fn estimate_syllables(word: &str) -> usize {
    let clean: String = word
        .chars()
        .filter(|c| c.is_alphabetic() || !c.is_ascii())
        .collect();
    if clean.is_empty() {
        return 1;
    }
    // Non-ASCII characters (CJK/Japanese kana/kanji) typically represent 1 syllable each
    let non_ascii_count = clean.chars().filter(|c| !c.is_ascii()).count();
    if non_ascii_count > 0 {
        return non_ascii_count.max(1);
    }

    let lower = clean.to_ascii_lowercase();
    let mut syllables = 0_usize;
    let mut prev_vowel = false;
    for ch in lower.chars() {
        let is_v = matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y');
        if is_v && !prev_vowel {
            syllables += 1;
        }
        prev_vowel = is_v;
    }
    if lower.ends_with('e') && syllables > 1 && !lower.ends_with("le") {
        syllables -= 1;
    }
    syllables.max(1)
}

/// Distributes `[start_ms .. end_ms]` across words using estimated syllable count plus
/// clause-break breath pauses after commas/dashes/punctuation so line-only LRC paces naturally.
fn synthesize_word_timings(text: &str, start_ms: u64, end_ms: u64) -> Vec<LyricWord> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let span = end_ms.saturating_sub(start_ms).max(tokens.len() as u64 * 120) as f64;

    let mut speak_weights = Vec::with_capacity(tokens.len());
    let mut gap_weights = Vec::with_capacity(tokens.len());
    let mut total_weight = 0.0_f64;

    for (idx, w) in tokens.iter().enumerate() {
        let syl = estimate_syllables(w) as f64;
        let len_hint = (w.chars().filter(|c| c.is_alphanumeric()).count() as f64) * 0.14;
        let sw = (syl * 1.15 + len_hint + 0.35).max(0.75);

        let last_char = w.chars().last().unwrap_or(' ');
        let is_last = idx + 1 == tokens.len();
        let gw = if is_last {
            0.0
        } else if matches!(last_char, ',' | ';' | '—' | '-') {
            0.75
        } else if matches!(last_char, '.' | '!' | '?') {
            0.95
        } else {
            0.08
        };

        speak_weights.push(sw);
        gap_weights.push(gw);
        total_weight += sw + gw;
    }
    total_weight = total_weight.max(1.0);

    let mut acc = 0.0;
    let mut out = Vec::with_capacity(tokens.len());
    for ((token, sw), gw) in tokens
        .into_iter()
        .zip(speak_weights.into_iter())
        .zip(gap_weights.into_iter())
    {
        let ws = start_ms + ((acc / total_weight) * span).round() as u64;
        acc += sw;
        let we = (start_ms + ((acc / total_weight) * span).round() as u64).max(ws + 80);
        acc += gw;
        out.push(LyricWord {
            text: token.to_string(),
            romanized: None,
            start_ms: ws,
            end_ms: we,
        });
    }
    out
}

pub fn parse_plain_lyrics(raw: &str, track_id: &str, source: &str) -> LyricsTrack {
    let lines: Vec<LyricLine> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|text| LyricLine {
            start_ms: 0,
            end_ms: 0,
            text: text.to_string(),
            romanized: None,
            words: text
                .split_whitespace()
                .map(|w| LyricWord {
                    text: w.to_string(),
                    romanized: None,
                    start_ms: 0,
                    end_ms: 0,
                })
                .collect(),
            is_word_synced: false,
        })
        .collect();

    LyricsTrack {
        track_id: track_id.to_string(),
        sync_mode: String::from(if lines.is_empty() { "none" } else { "plain" }),
        source: source.to_string(),
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_lrc_with_offset_and_syllable_pause_pacing() {
        let sample = "\
[offset:500]
[00:10.50] Waitin' on calls, flippin' through stations
[00:14.00] Second line
";
        let parsed = parse_lrc(sample, "t1", "LRCLIB", 30_000);
        assert_eq!(parsed.sync_mode, "line");
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].start_ms, 10_000);
        assert_eq!(parsed.lines[0].words.len(), 6);
        // Comma after "calls," creates a longer breath pause than a normal word gap
        let normal_gap = parsed.lines[0].words[1]
            .start_ms
            .saturating_sub(parsed.lines[0].words[0].end_ms);
        let calls_end = parsed.lines[0].words[2].end_ms;
        let flippin_start = parsed.lines[0].words[3].start_ms;
        let comma_gap = flippin_start.saturating_sub(calls_end);
        assert!(
            comma_gap > normal_gap + 35,
            "expected breath pause after comma ({comma_gap}ms vs normal {normal_gap}ms)"
        );
    }

    #[test]
    fn parses_enhanced_lrc_word_timestamps() {
        let sample = "[00:05.00] <00:05.00> Hello <00:05.60> bright <00:06.20> world\n[00:08.00] Next line\n";
        let parsed = parse_lrc(sample, "t2", "Enhanced", 20_000);
        assert_eq!(parsed.sync_mode, "word");
        assert!(parsed.lines[0].is_word_synced);
        assert_eq!(parsed.lines[0].words.len(), 3);
        assert_eq!(parsed.lines[0].words[1].text, "bright");
        assert_eq!(parsed.lines[0].words[1].start_ms, 5600);
        assert_eq!(parsed.lines[0].words[1].end_ms, 6200);
    }

    #[test]
    fn parses_netease_yrc_word_tokens_and_merges_syllables() {
        let yrc = "\
{\"t\":0,\"c\":[{\"tx\":\"Artist\"}]}\n\
[12000,2800](12000,320,0)Speed(12320,280,0)in' (12600,400,0)car (13000,600,0)goin'\n\
[15000,1000](15000,500,0)作词: Test\n";
        let parsed = parse_netease_yrc(yrc, "t3", "NetEase YRC");
        assert_eq!(parsed.sync_mode, "word");
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].text, "Speedin' car goin'");
        assert_eq!(parsed.lines[0].words.len(), 3);
        assert_eq!(parsed.lines[0].words[0].text, "Speedin'");
        assert_eq!(parsed.lines[0].words[0].start_ms, 12000);
        assert_eq!(parsed.lines[0].words[0].end_ms, 12600);
    }

    #[test]
    fn parses_lyricsplus_word_syllabus() {
        let resp = LyricsPlusResp {
            sync_type: Some(String::from("WORD_SYNCED")),
            provider: Some(String::from("apple")),
            metadata: None,
            lyrics: vec![LyricsPlusLine {
                time: Some(46_000),
                duration: Some(2_300),
                text: String::from("Touch, baby"),
                syllables: vec![
                    LyricsPlusSyllable {
                        time: Some(46_000),
                        duration: Some(450),
                        text: String::from("Touch, "),
                    },
                    LyricsPlusSyllable {
                        time: Some(46_500),
                        duration: Some(300),
                        text: String::from("ba"),
                    },
                    LyricsPlusSyllable {
                        time: Some(46_800),
                        duration: Some(400),
                        text: String::from("by "),
                    },
                ],
            }],
        };
        let parsed = parse_lyricsplus_resp(&resp, "t4", 200_000).expect("should parse word syllables");
        assert_eq!(parsed.sync_mode, "word");
        assert_eq!(parsed.lines[0].words.len(), 2);
        assert_eq!(parsed.lines[0].words[1].text, "baby");
        assert_eq!(parsed.lines[0].words[1].start_ms, 46_500);
        assert_eq!(parsed.lines[0].words[1].end_ms, 47_200);
    }

    #[test]
    fn parses_lyricsplus_metadata_source_for_apple_bias() {
        let json_str = r#"{
            "type": "Word",
            "metadata": { "source": "Apple" },
            "lyrics": [{
                "time": 1053,
                "duration": 2253,
                "text": "Her love",
                "syllabus": [
                    { "time": 1053, "duration": 400, "text": "Her " },
                    { "time": 1453, "duration": 363, "text": "love" }
                ]
            }]
        }"#;
        let parsed_json: LyricsPlusResp = serde_json::from_str(json_str).expect("valid json");
        let track = parse_lyricsplus_resp(&parsed_json, "t_meta", 150_000).expect("parsed");
        assert_eq!(track.sync_mode, "word");
        assert_eq!(track.source, "WordSync (Apple)");
    }

    #[test]
    fn parses_apple_ttml_with_syllable_merge_and_background_spans() {
        let ttml = r#"
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:itunes="http://music.apple.com/lyric-ttml-internal" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" itunes:timing="Word">
  <body>
    <div>
      <p begin="24.866" end="29.849" itunes:key="L1"><span begin="24.866" end="25.137">I&apos;m</span> <span begin="27.771" end="28.550">right</span><span begin="28.550" end="29.034">est</span> <span ttm:role="x-bg"><span begin="29.100" end="29.700">(oh)</span></span></p>
      <p begin="1:04.417" end="1:08.000" itunes:key="L2"><span begin="1:04.417" end="1:05.500">Way</span></p>
    </div>
  </body>
</tt>"#;
        let parsed = parse_apple_ttml(ttml, "ttml1", "BetterLyrics (Apple TTML)", 212_000)
            .expect("should parse TTML");
        assert_eq!(parsed.sync_mode, "word");
        assert_eq!(parsed.lines.len(), 2);
        assert_eq!(parsed.lines[0].words.len(), 3);
        assert_eq!(parsed.lines[0].words[0].text, "I'm");
        assert_eq!(parsed.lines[0].words[1].text, "rightest");
        assert_eq!(parsed.lines[0].words[1].start_ms, 27_771);
        assert_eq!(parsed.lines[0].words[1].end_ms, 29_034);
        assert_eq!(parsed.lines[0].words[2].text, "(oh)");
        assert_eq!(parsed.lines[1].start_ms, 64_417);
    }

    #[test]
    fn ranks_netease_candidates_preserving_edition_and_filtering_instrumentals() {
        let track = TrackInfo {
            id: String::from("cupid"),
            path: String::new(),
            title: String::from("Cupid (Twin Version)"),
            artist: String::from("FIFTY FIFTY"),
            album: String::new(),
            duration_ms: 175_000,
            cover_data_url: None,
            cover_url: None,
            source: String::from("youtube"),
            source_id: None,
            is_demo: false,
            cached: false,
        };
        let songs = vec![
            NetEaseSong {
                id: 2025227742,
                name: String::from("Cupid"),
                duration: 174_312,
                artists: vec![NetEaseArtist { name: String::from("FIFTY FIFTY") }],
            },
            NetEaseSong {
                id: 2025227743,
                name: String::from("Cupid (Twin Version)"),
                duration: 174_253,
                artists: vec![NetEaseArtist { name: String::from("FIFTY FIFTY") }],
            },
            NetEaseSong {
                id: 999999,
                name: String::from("Cupid (Twin Version) [Instrumental]"),
                duration: 174_253,
                artists: vec![NetEaseArtist { name: String::from("FIFTY FIFTY") }],
            },
        ];
        let variants = extract_title_variants(&track.title);
        let ranked = rank_netease_songs(&songs, &track, &variants, &track.artist);
        assert_eq!(ranked[0].1, 2025227743);
        assert!(ranked.iter().all(|(_, id)| *id != 999999));
    }

    #[test]
    #[ignore]
    fn live_word_sync_blinding_lights_and_snowman() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let client = reqwest::Client::new();
            let cache_dir = std::env::temp_dir().join("sonido_live_lyrics_test_cache");
            let cache = LyricsCacheManager::new(cache_dir.clone());

            let samples = [
                ("Blinding Lights", "The Weeknd", 202_000_u64),
                ("Snowman", "Sia", 166_000),
                ("Sailor Song", "Gigi Perez", 212_000),
                ("Mockingbird", "Eminem", 251_000),
                ("The Real Slim Shady", "Eminem", 285_000),
                ("Cupid (Twin Version)", "FIFTY FIFTY", 175_000),
                ("Earrings", "Malcolm Todd", 152_000),
                ("Eenie Meenie", "Sean Kingston", 202_000),
                ("Flower In A Hurricane [From GTAVI]", "Justice", 225_000),
            ];

            let mut word_hits = 0usize;
            for (idx, (title, artist, dur)) in samples.iter().enumerate() {
                let track = TrackInfo {
                    id: format!("live_{idx}"),
                    path: String::new(),
                    title: (*title).to_string(),
                    artist: (*artist).to_string(),
                    album: String::new(),
                    duration_ms: *dur,
                    cover_data_url: None,
                    cover_url: None,
                    source: String::from("youtube"),
                    source_id: None,
                    is_demo: false,
                    cached: false,
                };
                let resolved = resolve_lyrics_for_track(&client, &cache, &track, true, None).await;
                println!(
                    "Resolved [{title} / {artist}] => mode={} src={} lines={}",
                    resolved.sync_mode,
                    resolved.source,
                    resolved.lines.len()
                );
                if resolved.sync_mode == "word" {
                    word_hits += 1;
                }
            }
            let _ = fs::remove_dir_all(&cache_dir);
            assert!(
                word_hits >= 8,
                "Expected at least 8/9 queue hits to resolve word-sync, got {word_hits}"
            );
        });
    }

    #[test]
    fn cleans_youtube_and_soundtrack_titles() {
        assert_eq!(
            clean_track_title(
                "Tokyo Drift (Fast & Furious) (From \"The Fast And The Furious: Tokyo Drift\" Soundtrack)"
            ),
            "Tokyo Drift (Fast & Furious)"
        );
        assert_eq!(
            clean_track_title("少女A - Young Girl A (feat. Kagamine Rin)"),
            "Young Girl A"
        );
        assert_eq!(clean_artist_name("Siinamota - Topic"), "Siinamota");
    }

    #[test]
    fn parses_lastwave_word_and_syllable_lyrics() {
        let json_str = r#"{
            "id": 2,
            "title": "Wildest Dreams",
            "artist": "Taylor Swift",
            "durationMs": 220420,
            "syncType": "word",
            "source": "lastwave",
            "lines": [
                {
                    "start": 8410,
                    "end": 12200,
                    "text": "He said, Let's go",
                    "words": [
                        { "text": "He ", "start": 8410, "end": 8690 },
                        { "text": "said, ", "start": 8690, "end": 9100 },
                        { "text": "Let", "start": 9100, "end": 9250 },
                        { "text": "'s ", "start": 9250, "end": 9420 },
                        { "text": "go", "start": 9420, "end": 12200 }
                    ]
                }
            ]
        }"#;
        let payload: LastWaveLyricsResp = serde_json::from_str(json_str).expect("valid lastwave json");
        let parsed = parse_lastwave_resp(&payload, "lw_1", 220_420).expect("should parse lastwave words");
        assert_eq!(parsed.sync_mode, "word");
        assert_eq!(parsed.source, "LastWave (Word Sync)");
        assert_eq!(parsed.lines.len(), 1);
        assert!(parsed.lines[0].is_word_synced);
        let words: Vec<&str> = parsed.lines[0].words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(words, vec!["He", "said,", "Let's", "go"]);
        assert_eq!(parsed.lines[0].words[2].start_ms, 9100);
        assert_eq!(parsed.lines[0].words[2].end_ms, 9420);
    }

    #[test]
    fn picks_best_lastwave_search_candidate_favoring_word_sync() {
        let track = TrackInfo {
            id: String::from("sp_123"),
            path: String::new(),
            title: String::from("Wildest Dreams"),
            artist: String::from("Taylor Swift"),
            album: String::from("1989"),
            duration_ms: 220_000,
            cover_data_url: None,
            cover_url: None,
            source: String::from("spotify"),
            source_id: Some(String::from("abc")),
            is_demo: false,
            cached: false,
        };
        let search_json = json!({
            "results": [
                {
                    "id": 10,
                    "title": "Wildest Dreams",
                    "artist": "Taylor Swift",
                    "durationMs": 220400,
                    "syncType": "line"
                },
                {
                    "id": 20,
                    "title": "Wildest Dreams",
                    "artist": "Taylor Swift",
                    "durationMs": 220420,
                    "syncType": "word"
                }
            ]
        });
        let candidates = parse_lastwave_search_results(search_json);
        let best = pick_best_lastwave_candidate(&candidates, &track, "Wildest Dreams", "Taylor Swift")
            .expect("should pick candidate");
        assert_eq!(best.id, Some(20));
    }
}
