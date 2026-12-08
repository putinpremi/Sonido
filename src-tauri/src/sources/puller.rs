use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::models::TrackInfo;
use crate::sources::search::{score_candidate, search_ytm_innertube};

const INNERTUBE_PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const SW_JS_DATA_URL: &str = "https://www.youtube.com/sw.js_data";

const PIPED_INSTANCES: &[&str] = &[
    "https://pipedapi.kavin.rocks",
    "https://pipedapi.tokhmi.xyz",
    "https://pipedapi.adminforge.de",
];

#[derive(Debug, Clone)]
pub struct ResolvedStream {
    pub url: String,
    pub ext: String,
    pub content_length: Option<u64>,
    pub headers: HashMap<String, String>,
    pub video_id: String,
}

const VISITOR_DATA_TTL: Duration = Duration::from_secs(300);
const VISITOR_ID_URL: &str = "https://www.youtube.com/youtubei/v1/visitor_id?prettyPrint=false";

struct CachedVisitorData {
    value: String,
    fetched_at: Instant,
}

static VISITOR_DATA_CACHE: Mutex<Option<CachedVisitorData>> = Mutex::new(None);

pub fn invalidate_visitor_data() {
    if let Ok(mut guard) = VISITOR_DATA_CACHE.lock() {
        *guard = None;
    }
}

async fn get_visitor_data(client: &reqwest::Client) -> String {
    if let Ok(guard) = VISITOR_DATA_CACHE.lock() {
        if let Some(ref cached) = *guard {
            if cached.fetched_at.elapsed() < VISITOR_DATA_TTL && !cached.value.is_empty() {
                return cached.value.clone();
            }
        }
    }

    refresh_visitor_data(client).await
}

async fn refresh_visitor_data(client: &reqwest::Client) -> String {
    invalidate_visitor_data();
    let fetched = match fetch_visitor_data(client).await {
        Some(v) if !v.is_empty() => v,
        _ => fetch_visitor_id_endpoint(client).await.unwrap_or_default(),
    };
    if !fetched.is_empty() {
        if let Ok(mut guard) = VISITOR_DATA_CACHE.lock() {
            *guard = Some(CachedVisitorData {
                value: fetched.clone(),
                fetched_at: Instant::now(),
            });
        }
    }
    fetched
}

async fn fetch_visitor_id_endpoint(client: &reqwest::Client) -> Option<String> {
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": "2.20250101.00.00",
                "hl": "en",
                "gl": "US"
            }
        }
    });
    let resp = client
        .post(VISITOR_ID_URL)
        .timeout(Duration::from_secs(8))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .json(&body)
        .send()
        .await
        .ok()?;
    let root: Value = resp.json().await.ok()?;
    root.pointer("/responseContext/visitorData")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

async fn fetch_visitor_data(client: &reqwest::Client) -> Option<String> {
    let text = client
        .get(SW_JS_DATA_URL)
        .timeout(Duration::from_secs(8))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .send()
        .await
        .ok()?
        .text()
        .await
        .ok()?;
    extract_visitor_data_token(&text)
}

pub fn extract_visitor_data_token(raw: &str) -> Option<String> {
    let start = raw.find("\"Cg")?;
    let rest = &raw[start + 1..];
    let end = rest.find('"')?;
    let token = &rest[..end];
    if token.len() >= 12 {
        Some(token.to_string())
    } else {
        None
    }
}

pub async fn resolve_video_id(
    client: &reqwest::Client,
    track: &TrackInfo,
) -> Result<String, String> {
    if matches!(track.source.as_str(), "ytm" | "youtube") {
        if let Some(id) = track.source_id.as_ref().filter(|s| !s.is_empty()) {
            return Ok(id.clone());
        }
    }

    let query = format!("{} - {}", track.artist, track.title);
    let candidates = search_ytm_innertube(client, &query).await?;
    let best = candidates
        .into_iter()
        .max_by_key(|c| score_candidate(track, c))
        .and_then(|c| c.source_id)
        .ok_or_else(|| format!("No playable audio match found for \"{query}\""))?;
    Ok(best)
}

async fn probe_stream_past_1mb(client: &reqwest::Client, resolved: &ResolvedStream) -> bool {
    if resolved
        .content_length
        .map(|len| len <= 1_048_576)
        .unwrap_or(false)
    {
        return true;
    }
    let mut req = client
        .get(&resolved.url)
        .timeout(Duration::from_secs(8))
        .header("Range", "bytes=1048576-1048576");
    for (k, v) in &resolved.headers {
        req = req.header(k.as_str(), v.as_str());
    }
    match req.send().await {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

pub async fn resolve_audio_stream_for_video(
    client: &reqwest::Client,
    video_id: &str,
) -> Result<ResolvedStream, String> {
    let visitor_data = get_visitor_data(client).await;

    // 1. Primary: Native Rust InnerTube VISIONOS client (returns direct audio/mp4 M4A URLs supporting full Range 206)
    let mut last_err;
    match extract_innertube_visionos(client, video_id, &visitor_data).await {
        Ok(resolved) => return Ok(resolved),
        Err(e) => last_err = e,
    }

    // 1b. If VISIONOS failed (stale/empty visitorData or transient bot check), refresh visitorData and retry VISIONOS once
    let fresh_vd = refresh_visitor_data(client).await;
    if !fresh_vd.is_empty() && fresh_vd != visitor_data {
        match extract_innertube_visionos(client, video_id, &fresh_vd).await {
            Ok(resolved) => return Ok(resolved),
            Err(e) => last_err = format!("{last_err} | VISIONOS-retry: {e}"),
        }
    }

    // 2. Secondary: Native Rust InnerTube IOS client (only accept if it survives past 1 MiB, since un-tokenized IOS often 403s at 1 MiB)
    match extract_innertube_ios(client, video_id, &fresh_vd).await {
        Ok(resolved) if probe_stream_past_1mb(client, &resolved).await => return Ok(resolved),
        Ok(_) => {
            last_err = format!("{last_err} | IOS: CDN blocked stream past 1 MiB (403)");
        }
        Err(e) => last_err = format!("{last_err} | IOS: {e}"),
    }

    // 3. Fallback: Federated Piped JSON audio endpoints
    match extract_with_piped(client, video_id).await {
        Ok(resolved) => return Ok(resolved),
        Err(e) => last_err = format!("{last_err} | Piped: {e}"),
    }

    Err(last_err)
}

pub async fn resolve_audio_stream(
    client: &reqwest::Client,
    track: &TrackInfo,
) -> Result<ResolvedStream, String> {
    let video_id = resolve_video_id(client, track).await?;
    let last_err = match resolve_audio_stream_for_video(client, &video_id).await {
        Ok(resolved) => return Ok(resolved),
        Err(e) => e,
    };

    // If the primary video ID is region/bot-blocked, try up to 2 alternate search matches for the same song
    let query = format!("{} - {}", track.artist, track.title);
    if !track.title.trim().is_empty() {
        if let Ok(mut candidates) = search_ytm_innertube(client, &query).await {
            candidates.sort_by_key(|c| std::cmp::Reverse(score_candidate(track, c)));
            let mut tried = 0usize;
            for cand in candidates {
                let Some(alt_id) = cand.source_id.filter(|id| !id.is_empty() && id != &video_id)
                else {
                    continue;
                };
                tried += 1;
                if let Ok(resolved) = resolve_audio_stream_for_video(client, &alt_id).await {
                    return Ok(resolved);
                }
                if tried >= 2 {
                    break;
                }
            }
        }
    }

    Err(format!(
        "Could not resolve direct audio stream for \"{} - {}\" ({last_err})",
        track.artist, track.title
    ))
}

async fn extract_innertube_visionos(
    client: &reqwest::Client,
    video_id: &str,
    visitor_data: &str,
) -> Result<ResolvedStream, String> {
    let ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
    let body = json!({
        "context": {
            "client": {
                "clientName": "VISIONOS",
                "clientVersion": "0.1",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice14,1",
                "osName": "visionOS",
                "osVersion": "2.0",
                "hl": "en",
                "gl": "US",
                "visitorData": visitor_data
            }
        },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true
    });

    call_innertube_player(client, video_id, None, None, ua, visitor_data, body).await
}

async fn extract_innertube_ios(
    client: &reqwest::Client,
    video_id: &str,
    visitor_data: &str,
) -> Result<ResolvedStream, String> {
    let ua = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
    let body = json!({
        "context": {
            "client": {
                "clientName": "IOS",
                "clientVersion": "20.10.4",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en",
                "gl": "US",
                "visitorData": visitor_data
            }
        },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true
    });

    call_innertube_player(
        client,
        video_id,
        Some("5"),
        Some("20.10.4"),
        ua,
        visitor_data,
        body,
    )
    .await
}

async fn call_innertube_player(
    client: &reqwest::Client,
    video_id: &str,
    client_id: Option<&str>,
    client_ver: Option<&str>,
    user_agent: &str,
    visitor_data: &str,
    body: Value,
) -> Result<ResolvedStream, String> {
    let mut req = client
        .post(INNERTUBE_PLAYER_URL)
        .timeout(Duration::from_secs(12))
        .header("User-Agent", user_agent)
        .json(&body);

    if let Some(id) = client_id {
        req = req.header("X-YouTube-Client-Name", id);
    }
    if let Some(ver) = client_ver {
        req = req.header("X-YouTube-Client-Version", ver);
    }
    if !visitor_data.is_empty() {
        req = req.header("X-Goog-Visitor-Id", visitor_data);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("InnerTube player request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("InnerTube player HTTP {}", resp.status()));
    }

    let root: Value = resp
        .json()
        .await
        .map_err(|e| format!("InnerTube player JSON parse failed: {e}"))?;

    let (url, content_length) = pick_best_m4a(&root).ok_or_else(|| {
        let reason = root
            .pointer("/playabilityStatus/reason")
            .and_then(|v| v.as_str())
            .unwrap_or("No direct audio/mp4 stream URL returned");
        reason.to_string()
    })?;

    let mut headers = HashMap::new();
    headers.insert(String::from("User-Agent"), user_agent.to_string());

    Ok(ResolvedStream {
        url,
        ext: String::from("m4a"),
        content_length,
        headers,
        video_id: video_id.to_string(),
    })
}

/// Picks the highest-bitrate direct `audio/mp4` URL and optional contentLength from InnerTube `streamingData.adaptiveFormats`.
pub fn pick_best_m4a(root: &Value) -> Option<(String, Option<u64>)> {
    let formats = root.pointer("/streamingData/adaptiveFormats")?.as_array()?;

    formats
        .iter()
        .filter_map(|fmt| {
            let mime = fmt.get("mimeType")?.as_str()?;
            if !mime.starts_with("audio/mp4") {
                return None;
            }
            let url = fmt.get("url")?.as_str()?;
            let bitrate = fmt
                .get("bitrate")
                .or_else(|| fmt.get("averageBitrate"))
                .and_then(|b| b.as_u64())
                .unwrap_or(0);
            let content_length = fmt
                .get("contentLength")
                .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()));
            Some((bitrate, url.to_string(), content_length))
        })
        .max_by_key(|(bitrate, _, _)| *bitrate)
        .map(|(_, url, len)| (url, len))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PipedStreamsResponse {
    audio_streams: Option<Vec<PipedAudioStream>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PipedAudioStream {
    url: Option<String>,
    mime_type: Option<String>,
    bitrate: Option<u64>,
    content_length: Option<u64>,
}

async fn extract_with_piped(
    client: &reqwest::Client,
    video_id: &str,
) -> Result<ResolvedStream, String> {
    for base in PIPED_INSTANCES {
        let endpoint = format!("{base}/streams/{video_id}");
        let Ok(resp) = client
            .get(&endpoint)
            .timeout(Duration::from_secs(6))
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(parsed) = resp.json::<PipedStreamsResponse>().await else {
            continue;
        };
        if let Some(streams) = parsed.audio_streams {
            let best_m4a = streams
                .into_iter()
                .filter(|s| {
                    s.mime_type
                        .as_deref()
                        .map(|m| m.contains("mp4"))
                        .unwrap_or(false)
                })
                .max_by_key(|s| s.bitrate.unwrap_or(0));

            if let Some(stream) = best_m4a {
                if let Some(url) = stream.url {
                    return Ok(ResolvedStream {
                        url,
                        ext: String::from("m4a"),
                        content_length: stream.content_length,
                        headers: HashMap::new(),
                        video_id: video_id.to_string(),
                    });
                }
            }
        }
    }
    Err(String::from("All Piped fallback instances failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_visitor_data_token_from_sw_js() {
        let sample = r#")]}' [["some", "CgtyaV9kYWF0YTEyMzQ1Njc4OTA%3D"]]"#;
        assert_eq!(
            extract_visitor_data_token(sample).as_deref(),
            Some("CgtyaV9kYWF0YTEyMzQ1Njc4OTA%3D")
        );
    }

    #[test]
    fn picks_highest_bitrate_audio_mp4_url() {
        let sample = json!({
            "streamingData": {
                "adaptiveFormats": [
                    {
                        "itag": 251,
                        "mimeType": "audio/webm; codecs=\"opus\"",
                        "bitrate": 160000,
                        "url": "https://cdn.example/opus"
                    },
                    {
                        "itag": 139,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"",
                        "bitrate": 48000,
                        "contentLength": "1013744",
                        "url": "https://cdn.example/low.m4a"
                    },
                    {
                        "itag": 140,
                        "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                        "bitrate": 129500,
                        "contentLength": "2687663",
                        "url": "https://cdn.example/high.m4a"
                    }
                ]
            }
        });
        assert_eq!(
            pick_best_m4a(&sample),
            Some((
                String::from("https://cdn.example/high.m4a"),
                Some(2_687_663)
            ))
        );
    }
}
