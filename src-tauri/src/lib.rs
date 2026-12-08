mod audio;
mod discord_rpc;
mod media_controls;
mod metadata;
mod models;
mod sources;
mod visuals;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use audio::dsp::{parse_autoeq_text, EqConfig, EqStateResponse};
use audio::engine::AudioEngine;
use discord_rpc::{DiscordRpcConfig, DiscordRpcManager, DiscordRpcStatus};
use media_controls::SystemMediaManager;
use metadata::{demo_track_info, read_track_metadata, scan_audio_folder};
use models::{
    AudioDeviceInfo, AudioFrame, DownloadedTrackItem, LyricsTrack, PlaybackSnapshot, ResolverStatus,
    SyncedLibraryPayload, TrackInfo,
};
use sources::accounts::{
    extract_sapisid, fetch_spotify_oembed_thumb, format_cookies_to_header,
    is_placeholder_or_collage_cover, AccountsManager, DiscoveredSpotifyPlaylist,
};
use sources::cache::{AudioCacheManager, StreamPlayTarget};
use sources::lyrics::{resolve_lyrics_for_track, LyricsCacheManager};
use sources::puller::{resolve_audio_stream, resolve_video_id};
use sources::search::search_music;
use visuals::colors::{ColorPalette, PaletteCache};
use visuals::glow_window::{
    apply_glow_window, list_monitors, reassert_glow_topmost, GlowConfig, MonitorInfo,
    GLOW_WINDOW_LABEL,
};
use visuals::lyrics_window::{
    apply_lyrics_window, LyricsConfig, LYRICS_WINDOW_LABEL,
};

pub struct AppState {
    pub engine: Arc<AudioEngine>,
    pub media: Arc<SystemMediaManager>,
    pub discord: Arc<DiscordRpcManager>,
    pub http: reqwest::Client,
    pub cache: Arc<AudioCacheManager>,
    pub lyrics_cache: Arc<LyricsCacheManager>,
    pub palette_cache: Arc<PaletteCache>,
    pub current_palette: Arc<Mutex<ColorPalette>>,
    pub current_lyrics: Arc<Mutex<Option<LyricsTrack>>>,
    pub glow_config: Arc<Mutex<GlowConfig>>,
    pub lyrics_config: Arc<Mutex<LyricsConfig>>,
    pub eq_config_path: PathBuf,
    pub accounts: Arc<AccountsManager>,
}

const YTM_LOGIN_WINDOW_LABEL: &str = "ytm-login";
const SPOTIFY_LOGIN_WINDOW_LABEL: &str = "spotify-login";

impl AppState {
    fn resolver_status(&self) -> ResolverStatus {
        let (cache_bytes, cache_files, cache_limit_bytes, auto_cache_plays) = self.cache.stats();
        ResolverStatus {
            direct_streamer: String::from("Native Rust InnerTube + Piped"),
            cache_bytes,
            cache_files,
            cache_limit_bytes,
            auto_cache_plays,
        }
    }
}

fn spawn_palette_refresh(app: AppHandle, state: &AppState, track: TrackInfo) {
    let http = state.http.clone();
    let palette_cache = Arc::clone(&state.palette_cache);
    let current_palette = Arc::clone(&state.current_palette);

    tauri::async_runtime::spawn(async move {
        let palette = palette_cache.palette_for_track(&http, &track).await;
        if let Ok(mut guard) = current_palette.lock() {
            *guard = palette.clone();
        }
        let _ = app.emit("sonido://palette", &palette);
    });
}

fn spawn_lyrics_refresh(app: AppHandle, state: &AppState, track: TrackInfo) {
    let http = state.http.clone();
    let lyrics_cache = Arc::clone(&state.lyrics_cache);
    let current_lyrics = Arc::clone(&state.current_lyrics);
    let engine = Arc::clone(&state.engine);
    let provider = state
        .lyrics_config
        .lock()
        .map(|g| g.provider.clone())
        .unwrap_or_else(|_| String::from("auto"));

    tauri::async_runtime::spawn(async move {
        let resolved =
            resolve_lyrics_for_track(&http, &lyrics_cache, &track, false, Some(provider.as_str()))
                .await;
        // Drop stale resolution if user already switched to another track
        let still_current = engine
            .snapshot()
            .current_track
            .map(|t| t.id == track.id)
            .unwrap_or(true);
        if !still_current {
            return;
        }
        if let Ok(mut guard) = current_lyrics.lock() {
            *guard = Some(resolved.clone());
        }
        let _ = app.emit("sonido://lyrics", &resolved);
    });
}

#[tauri::command]
fn subscribe_audio_frames(state: State<'_, AppState>, channel: Channel<AudioFrame>) {
    state.engine.set_channel(channel);
}

#[tauri::command]
fn subscribe_glow_frames(state: State<'_, AppState>, channel: Channel<AudioFrame>) {
    state.engine.set_glow_channel(Some(channel));
}

#[tauri::command]
fn subscribe_lyrics_frames(state: State<'_, AppState>, channel: Channel<AudioFrame>) {
    state.engine.set_lyrics_channel(Some(channel));
}

#[tauri::command]
fn get_current_lyrics(state: State<'_, AppState>) -> Option<LyricsTrack> {
    state
        .current_lyrics
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

#[tauri::command]
async fn fetch_lyrics(
    app: AppHandle,
    state: State<'_, AppState>,
    track: TrackInfo,
    provider: Option<String>,
) -> Result<LyricsTrack, String> {
    let chosen = provider.unwrap_or_else(|| {
        state
            .lyrics_config
            .lock()
            .map(|g| g.provider.clone())
            .unwrap_or_else(|_| String::from("auto"))
    });
    let resolved = resolve_lyrics_for_track(
        &state.http,
        &state.lyrics_cache,
        &track,
        true,
        Some(chosen.as_str()),
    )
    .await;
    if let Ok(mut guard) = state.current_lyrics.lock() {
        *guard = Some(resolved.clone());
    }
    let _ = app.emit("sonido://lyrics", &resolved);
    Ok(resolved)
}

#[tauri::command]
fn get_lyrics_config(state: State<'_, AppState>) -> LyricsConfig {
    state
        .lyrics_config
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn set_lyrics_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: LyricsConfig,
) -> Result<LyricsConfig, String> {
    if !config.enabled {
        state.engine.set_lyrics_channel(None);
    }
    if let Ok(mut guard) = state.lyrics_config.lock() {
        *guard = config.clone();
    }
    apply_lyrics_window(&app, &config)?;
    let _ = app.emit("sonido://lyrics-config", &config);
    Ok(config)
}

#[tauri::command]
fn get_current_palette(state: State<'_, AppState>) -> ColorPalette {
    state
        .current_palette
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn get_glow_config(state: State<'_, AppState>) -> GlowConfig {
    state
        .glow_config
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn set_glow_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: GlowConfig,
) -> Result<GlowConfig, String> {
    if !config.enabled {
        state.engine.set_glow_channel(None);
    }
    if let Ok(mut guard) = state.glow_config.lock() {
        *guard = config.clone();
    }
    apply_glow_window(&app, &config)?;
    Ok(config)
}

#[tauri::command]
fn get_monitors(app: AppHandle) -> Vec<MonitorInfo> {
    list_monitors(&app)
}

#[tauri::command]
fn get_audio_devices(state: State<'_, AppState>) -> Vec<AudioDeviceInfo> {
    state.engine.list_output_devices()
}

fn persist_eq_config(path: &PathBuf, config: &EqConfig) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, json);
    }
}

#[tauri::command]
fn get_eq_state(state: State<'_, AppState>) -> EqStateResponse {
    state.engine.get_eq_state()
}

#[tauri::command]
fn set_eq_config(state: State<'_, AppState>, config: EqConfig) -> EqStateResponse {
    let res = state.engine.set_eq_config(config);
    persist_eq_config(&state.eq_config_path, &res.config);
    res
}

#[tauri::command]
fn select_eq_preset(state: State<'_, AppState>, preset: String) -> EqStateResponse {
    let current = state.engine.get_eq_state().config;
    let mut next = EqConfig::from_preset(&preset);
    next.enabled = current.enabled;
    next.auto_preamp = current.auto_preamp;
    let res = state.engine.set_eq_config(next);
    persist_eq_config(&state.eq_config_path, &res.config);
    res
}

#[tauri::command]
fn import_autoeq_file(state: State<'_, AppState>, path: String) -> Result<EqStateResponse, String> {
    let pb = PathBuf::from(&path);
    let content = std::fs::read_to_string(&pb)
        .map_err(|e| format!("Failed to read AutoEQ file '{path}': {e}"))?;
    let name = pb
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string());
    let cfg = parse_autoeq_text(name, &content)?;
    let res = state.engine.set_eq_config(cfg);
    persist_eq_config(&state.eq_config_path, &res.config);
    Ok(res)
}

#[tauri::command]
fn import_autoeq_text(
    state: State<'_, AppState>,
    name: Option<String>,
    text: String,
) -> Result<EqStateResponse, String> {
    let cfg = parse_autoeq_text(name, &text)?;
    let res = state.engine.set_eq_config(cfg);
    persist_eq_config(&state.eq_config_path, &res.config);
    Ok(res)
}

#[tauri::command]
fn set_audio_device(
    state: State<'_, AppState>,
    device_name: Option<String>,
) -> Result<Vec<AudioDeviceInfo>, String> {
    state.engine.reopen_output_device(device_name)
}

#[tauri::command]
fn scan_files(paths: Vec<String>) -> Vec<TrackInfo> {
    paths
        .into_iter()
        .filter_map(|p| read_track_metadata(&PathBuf::from(p)).ok())
        .collect()
}

#[tauri::command]
fn scan_folder(path: String) -> Vec<TrackInfo> {
    scan_audio_folder(&PathBuf::from(path))
}

#[tauri::command]
async fn search_songs(
    state: State<'_, AppState>,
    query: String,
    source: Option<String>,
) -> Result<Vec<TrackInfo>, String> {
    let mode = source.as_deref().unwrap_or("ytm");
    let mut results = match mode {
        "spotify" => state.accounts.search_spotify(&state.http, &query).await?,
        "all" if state.accounts.is_spotify_connected() => {
            let (ytm_res, sp_res) = tokio::join!(
                search_music(&state.http, &query),
                state.accounts.search_spotify(&state.http, &query)
            );
            let ytm = ytm_res.unwrap_or_default();
            let sp = sp_res.unwrap_or_default();
            let mut combined = Vec::with_capacity(ytm.len() + sp.len());
            let max_len = ytm.len().max(sp.len());
            for i in 0..max_len {
                if let Some(t) = ytm.get(i) {
                    combined.push(t.clone());
                }
                if let Some(t) = sp.get(i) {
                    combined.push(t.clone());
                }
            }
            combined
        }
        _ => search_music(&state.http, &query).await?,
    };
    mark_cached_flags(&state.cache, &mut results);
    Ok(results)
}

fn mark_cached_flags(cache: &AudioCacheManager, tracks: &mut [TrackInfo]) {
    for track in tracks {
        track.cached = cache.is_track_downloaded(track);
    }
}

fn mark_payload_cached(cache: &AudioCacheManager, payload: &mut SyncedLibraryPayload) {
    mark_cached_flags(cache, &mut payload.home_picks);
    mark_cached_flags(cache, &mut payload.taste_picks);
}

#[tauri::command]
fn get_accounts_library(state: State<'_, AppState>) -> SyncedLibraryPayload {
    let mut payload = state.accounts.payload();
    mark_payload_cached(&state.cache, &mut payload);
    payload
}

#[tauri::command]
async fn sync_accounts_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state.accounts.sync_all(&state.http).await;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
async fn refresh_taste_recommendations(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state
        .accounts
        .refresh_taste_recommendations(&state.http)
        .await;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
fn set_spotify_client_id(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: String,
) -> SyncedLibraryPayload {
    let payload = state.accounts.set_spotify_client_id(client_id);
    let _ = app.emit("sonido://accounts-updated", &payload);
    payload
}

#[tauri::command]
async fn connect_spotify_account(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: Option<String>,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state
        .accounts
        .connect_spotify_pkce(&state.http, client_id)
        .await?;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
fn disconnect_spotify_account(app: AppHandle, state: State<'_, AppState>) -> SyncedLibraryPayload {
    let payload = state.accounts.disconnect_spotify();
    let _ = app.emit("sonido://accounts-updated", &payload);
    payload
}

#[tauri::command]
async fn connect_spotify_cookie(
    app: AppHandle,
    state: State<'_, AppState>,
    cookies: String,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state
        .accounts
        .connect_spotify_cookie(&state.http, &cookies)
        .await?;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
async fn open_spotify_login_window(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(SPOTIFY_LOGIN_WINDOW_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let url = Url::parse("https://open.spotify.com/")
        .map_err(|e| format!("Invalid Spotify URL: {e}"))?;

    let init_script = r#"
(function () {
  if (window.__sonidoSpHooked) return;
  window.__sonidoSpHooked = true;
  const store = (window.__sonidoSpAuth = window.__sonidoSpAuth || {
    accessToken: "",
    clientToken: "",
    expiresAtMs: 0,
    displayName: "",
    avatarUrl: "",
    playlists: {},
  });

  function addPlaylist(id, title, coverUrl) {
    if (!id || !/^[A-Za-z0-9]{10,}$/.test(id)) return;
    const prev = store.playlists[id] || {};
    store.playlists[id] = {
      id: id,
      title: (title && String(title).trim()) || prev.title || "Spotify Playlist",
      coverUrl: (coverUrl && String(coverUrl).trim()) || prev.coverUrl || null,
    };
  }

  function walkJson(node, depth) {
    if (!node || depth > 12 || typeof node !== "object") return;
    if (Array.isArray(node)) {
      for (let i = 0; i < node.length; i++) walkJson(node[i], depth + 1);
      return;
    }
    try {
      const uri = node.uri || node._uri;
      if (typeof uri === "string" && uri.startsWith("spotify:playlist:")) {
        const pid = uri.slice("spotify:playlist:".length).split(":")[0];
        const name = node.name || (node.data && node.data.name);
        let cover = null;
        const srcs =
          (node.images && node.images.items && node.images.items[0] && node.images.items[0].sources) ||
          (node.coverArt && node.coverArt.sources);
        if (Array.isArray(srcs) && srcs[0] && srcs[0].url) cover = srcs[0].url;
        if (name) addPlaylist(pid, name, cover);
      }
      if (typeof node.displayName === "string" && node.displayName.trim() && (node.username || node.avatar)) {
        store.displayName = node.displayName.trim();
        const av = node.avatar && node.avatar.sources && node.avatar.sources[0] && node.avatar.sources[0].url;
        if (av) store.avatarUrl = av;
      }
      for (const k of Object.keys(node)) walkJson(node[k], depth + 1);
    } catch (_) {}
  }

  function scanDom() {
    try {
      const userBtn = document.querySelector('[data-testid="user-widget-link"]');
      if (userBtn) {
        const label = userBtn.getAttribute("aria-label") || userBtn.getAttribute("title");
        if (label && !store.displayName) store.displayName = label.trim();
        const avImg = userBtn.querySelector("img");
        if (avImg && avImg.src && !store.avatarUrl) store.avatarUrl = avImg.src;
      }
      const links = document.querySelectorAll('a[href*="/playlist/"]');
      for (const a of links) {
        const href = a.getAttribute("href") || "";
        const m = href.match(/\/playlist\/([A-Za-z0-9]{10,})/);
        if (m) {
          const text = (a.textContent || "").trim().split("\n")[0];
          const row = a.closest('[role="listitem"], [data-encore-id="listRow"], li');
          const img = row ? row.querySelector("img") : null;
          addPlaylist(m[1], text, img ? img.src : null);
        }
      }
      const rows = document.querySelectorAll('[aria-labelledby*="spotify:playlist:"]');
      for (const row of rows) {
        const attr = row.getAttribute("aria-labelledby") || "";
        const m = attr.match(/spotify:playlist:([A-Za-z0-9]{10,})/);
        if (m) {
          const titleEl = row.querySelector('[data-encore-id="listRowTitle"], p, span');
          const title = (titleEl ? titleEl.textContent : row.textContent || "").trim().split("\n")[0];
          const img = row.querySelector("img");
          addPlaylist(m[1], title, img ? img.src : null);
        }
      }
    } catch (_) {}
  }

  function readSessionScript() {
    try {
      const el = document.getElementById("session");
      if (!el || !el.textContent) return;
      const data = JSON.parse(el.textContent);
      if (data && data.accessToken && data.isAnonymous !== true) {
        store.accessToken = String(data.accessToken);
        if (data.accessTokenExpirationTimestampMs) {
          store.expiresAtMs = Number(data.accessTokenExpirationTimestampMs) || 0;
        }
      }
    } catch (_) {}
  }

  function inspectHeader(name, val) {
    if (!name || !val) return;
    const k = String(name).toLowerCase();
    const v = String(val);
    if (k === "authorization" && v.startsWith("Bearer ") && v.length > 24) {
      store.accessToken = v.slice(7).trim();
    } else if (k === "client-token" && v.length > 10) {
      store.clientToken = v.trim();
    }
  }

  const origFetch = window.fetch;
  if (typeof origFetch === "function") {
    window.fetch = function (input, init) {
      try {
        const hdrs = (init && init.headers) || (input && input.headers);
        if (hdrs) {
          if (typeof hdrs.forEach === "function") {
            hdrs.forEach((v, k) => inspectHeader(k, v));
          } else if (Array.isArray(hdrs)) {
            for (const pair of hdrs) {
              if (pair && pair.length >= 2) inspectHeader(pair[0], pair[1]);
            }
          } else {
            for (const k of Object.keys(hdrs)) inspectHeader(k, hdrs[k]);
          }
        }
      } catch (_) {}
      const p = origFetch.apply(this, arguments);
      try {
        const reqUrl = typeof input === "string" ? input : (input && input.url) || "";
        if (reqUrl.includes("api-partner.spotify.com") || reqUrl.includes("api.spotify.com")) {
          p.then((res) => {
            try {
              res.clone().json().then((j) => walkJson(j, 0)).catch(() => {});
            } catch (_) {}
          }).catch(() => {});
        }
      } catch (_) {}
      return p;
    };
  }

  const origSetHeader = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    try { inspectHeader(name, value); } catch (_) {}
    return origSetHeader.apply(this, arguments);
  };

  window.__sonidoReadSpotifyAuth = function () {
    readSessionScript();
    scanDom();
    return {
      href: String(location.href || ""),
      accessToken: store.accessToken || "",
      clientToken: store.clientToken || "",
      expiresAtMs: store.expiresAtMs || 0,
      displayName: store.displayName || "",
      avatarUrl: store.avatarUrl || "",
      playlists: Object.values(store.playlists || {}),
    };
  };

  readSessionScript();
  document.addEventListener("DOMContentLoaded", readSessionScript);
})();
"#;

    let win = WebviewWindowBuilder::new(&app, SPOTIFY_LOGIN_WINDOW_LABEL, WebviewUrl::External(url))
        .title("Sign in to Spotify Web — Sonido")
        .inner_size(980.0, 740.0)
        .center()
        .resizable(true)
        .initialization_script(init_script)
        .build()
        .map_err(|e| format!("Failed opening Spotify sign-in window: {e}"))?;

    let _ = win.show();
    let _ = win.set_focus();

    let app_handle = app.clone();
    let accounts = Arc::clone(&state.accounts);
    let http = state.http.clone();
    let cache = Arc::clone(&state.cache);

    tauri::async_runtime::spawn(async move {
        let target_url = Url::parse("https://open.spotify.com/").unwrap();
        let mut last_token = String::new();
        let mut logged_in_wait_ticks = 0u32;

        for _ in 0..300 {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            let Some(login_win) = app_handle.get_webview_window(SPOTIFY_LOGIN_WINDOW_LABEL) else {
                break;
            };
            let Ok(cookies) = login_win.cookies_for_url(target_url.clone()) else {
                continue;
            };
            let Some(sp_dc) = cookies
                .iter()
                .find(|c| c.name() == "sp_dc" && !c.value().is_empty())
                .map(|c| c.value().to_string())
            else {
                continue;
            };

            let (tx, rx) = tokio::sync::oneshot::channel::<String>();
            let tx_cell = std::sync::Mutex::new(Some(tx));
            let eval_res = login_win.eval_with_callback(
                "window.__sonidoReadSpotifyAuth ? window.__sonidoReadSpotifyAuth() : null",
                move |raw| {
                    if let Ok(mut guard) = tx_cell.lock() {
                        if let Some(sender) = guard.take() {
                            let _ = sender.send(raw);
                        }
                    }
                },
            );
            if eval_res.is_err() {
                continue;
            }
            let Ok(raw_json) = rx.await else {
                continue;
            };

            let mut parsed = serde_json::from_str::<serde_json::Value>(&raw_json).ok();
            if let Some(serde_json::Value::String(inner)) = parsed.as_ref() {
                parsed = serde_json::from_str::<serde_json::Value>(inner).ok();
            }
            let Some(obj) = parsed else {
                continue;
            };
            let href = obj.get("href").and_then(|x| x.as_str()).unwrap_or("");
            if !href.starts_with("https://open.spotify.com") {
                continue;
            }
            let access_token = obj
                .get("accessToken")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if access_token.is_empty() {
                continue;
            }

            let discovered_playlists: Vec<DiscoveredSpotifyPlaylist> = obj
                .get("playlists")
                .and_then(|p| serde_json::from_value(p.clone()).ok())
                .unwrap_or_default();

            // Wait up to ~4.8 seconds after sign-in if playlists haven't finished hydrating in sidebar yet
            if discovered_playlists.is_empty() && logged_in_wait_ticks < 4 {
                logged_in_wait_ticks += 1;
                continue;
            }
            if access_token == last_token && discovered_playlists.is_empty() {
                continue;
            }
            last_token = access_token.clone();

            let client_token = obj
                .get("clientToken")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let expires_at_ms = obj
                .get("expiresAtMs")
                .and_then(|x| x.as_u64())
                .filter(|&v| v > 0);
            let display_name_hint = obj
                .get("displayName")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let avatar_hint = obj
                .get("avatarUrl")
                .and_then(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            if let Ok(mut payload) = accounts
                .connect_spotify_web_session(
                    &http,
                    sp_dc,
                    access_token,
                    client_token,
                    expires_at_ms,
                    display_name_hint,
                    avatar_hint,
                    discovered_playlists,
                )
                .await
            {
                mark_payload_cached(&cache, &mut payload);
                let _ = app_handle.emit("sonido://accounts-updated", &payload);
                if let Some(w) = app_handle.get_webview_window(SPOTIFY_LOGIN_WINDOW_LABEL) {
                    let _ = w.close();
                }
                break;
            }
        }
    });

    Ok(())
}

#[tauri::command]
async fn import_spotify_link(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state.accounts.import_spotify_link(&state.http, &url).await?;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
async fn connect_ytm_cookies(
    app: AppHandle,
    state: State<'_, AppState>,
    cookies: String,
) -> Result<SyncedLibraryPayload, String> {
    let mut payload = state
        .accounts
        .connect_youtube_music_cookies(&state.http, &cookies)
        .await?;
    mark_payload_cached(&state.cache, &mut payload);
    let _ = app.emit("sonido://accounts-updated", &payload);
    Ok(payload)
}

#[tauri::command]
fn disconnect_ytm_account(app: AppHandle, state: State<'_, AppState>) -> SyncedLibraryPayload {
    let payload = state.accounts.disconnect_youtube_music();
    let _ = app.emit("sonido://accounts-updated", &payload);
    payload
}

#[tauri::command]
async fn open_ytm_login_window(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(YTM_LOGIN_WINDOW_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let url = Url::parse("https://music.youtube.com/")
        .map_err(|e| format!("Invalid YouTube Music URL: {e}"))?;

    let win = WebviewWindowBuilder::new(&app, YTM_LOGIN_WINDOW_LABEL, WebviewUrl::External(url))
        .title("Sign in to YouTube Music — Sonido")
        .inner_size(980.0, 720.0)
        .center()
        .resizable(true)
        .build()
        .map_err(|e| format!("Failed opening YouTube Music sign-in window: {e}"))?;

    let _ = win.show();
    let _ = win.set_focus();

    let app_handle = app.clone();
    let accounts = Arc::clone(&state.accounts);
    let http = state.http.clone();
    let cache = Arc::clone(&state.cache);

    tauri::async_runtime::spawn(async move {
        let target_url = Url::parse("https://music.youtube.com/").unwrap();
        let mut last_cookie_header = String::new();
        for _ in 0..300 {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            let Some(login_win) = app_handle.get_webview_window(YTM_LOGIN_WINDOW_LABEL) else {
                break;
            };
            let Ok(cookies) = login_win.cookies_for_url(target_url.clone()) else {
                continue;
            };
            let pairs: Vec<(String, String)> = cookies
                .iter()
                .map(|c| (c.name().to_string(), c.value().to_string()))
                .collect();
            let has_sid = pairs
                .iter()
                .any(|(k, v)| (k == "SID" || k == "__Secure-3PSID") && !v.is_empty());
            let header = format_cookies_to_header(&pairs);
            if !has_sid || extract_sapisid(&header).is_none() || header == last_cookie_header {
                continue;
            }
            last_cookie_header = header.clone();

            if let Ok(mut payload) = accounts.connect_youtube_music_cookies(&http, &header).await {
                mark_payload_cached(&cache, &mut payload);
                let _ = app_handle.emit("sonido://accounts-updated", &payload);
                if let Some(w) = app_handle.get_webview_window(YTM_LOGIN_WINDOW_LABEL) {
                    let _ = w.close();
                }
                break;
            }
        }
    });

    Ok(())
}

#[tauri::command]
async fn get_playlist_tracks(
    state: State<'_, AppState>,
    provider: String,
    playlist_id: String,
) -> Result<Vec<TrackInfo>, String> {
    let mut tracks = state
        .accounts
        .fetch_playlist_tracks(&state.http, &provider, &playlist_id)
        .await?;
    mark_cached_flags(&state.cache, &mut tracks);
    Ok(tracks)
}

#[tauri::command]
async fn play_track(
    app: AppHandle,
    state: State<'_, AppState>,
    mut track: TrackInfo,
) -> Result<PlaybackSnapshot, String> {
    // Cancel any blocked progressive download & silence old playback immediately
    let keep_key = track.source_id.as_deref();
    state.cache.cancel_inflight_except(keep_key);
    state.engine.prepare_track_switch(track.clone());

    if track.is_demo || track.source == "demo" {
        let demo = demo_track_info();
        spawn_palette_refresh(app.clone(), &state, demo.clone());
        spawn_lyrics_refresh(app, &state, demo.clone());
        state.media.update_metadata(&demo);
        state.discord.update_metadata(&demo);
        let snap = state.engine.play_demo(demo)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        state.discord.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    if track.source == "local" {
        let pb = PathBuf::from(&track.path);
        let fresh_meta = read_track_metadata(&pb)?;
        spawn_palette_refresh(app.clone(), &state, fresh_meta.clone());
        spawn_lyrics_refresh(app, &state, fresh_meta.clone());
        state.media.update_metadata(&fresh_meta);
        state.discord.update_metadata(&fresh_meta);
        let snap = state.engine.load_and_play_file(pb, fresh_meta)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        state.discord.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    // Offline-first check: match any completed local Download by video_id, Spotify alias, or title+artist
    // BEFORE attempting any network lookup so downloaded YTM and Spotify tracks play 100% offline.
    if let Some((_dl_key, cached_path, saved_meta)) = state.cache.find_downloaded_track(&track) {
        track.cached = true;
        if track.cover_url.is_none() {
            track.cover_url = saved_meta.and_then(|m| m.cover_url);
        }
        spawn_palette_refresh(app.clone(), &state, track.clone());
        spawn_lyrics_refresh(app, &state, track.clone());
        state.media.update_metadata(&track);
        state.discord.update_metadata(&track);
        let snap = state.engine.load_and_play_file(cached_path, track)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        state.discord.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    // If this Spotify track still carries a playlist mosaic/missing cover, resolve its real song artwork first.
    if track.source == "spotify"
        && is_placeholder_or_collage_cover(track.cover_url.as_deref(), None)
    {
        if let Some(sp_id) = track.source_id.as_deref().filter(|s| !s.is_empty()) {
            if let Some(real_cover) = fetch_spotify_oembed_thumb(&state.http, sp_id).await {
                track.cover_url = Some(real_cover);
            }
        }
    }

    // Cloud / on-demand track: check LRU cache by video_id or track.id
    let video_id = resolve_video_id(&state.http, &track).await?;
    track.source_id = Some(video_id.clone());

    if let Some(cached_path) = state.cache.get_cached_path(&video_id) {
        track.cached = true;
        spawn_palette_refresh(app.clone(), &state, track.clone());
        spawn_lyrics_refresh(app, &state, track.clone());
        state.media.update_metadata(&track);
        state.discord.update_metadata(&track);
        let snap = state.engine.load_and_play_file(cached_path, track)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        state.discord.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    let resolved = resolve_audio_stream(&state.http, &track).await?;
    match state
        .cache
        .start_or_attach_with_options(
            &state.http,
            &resolved.video_id,
            &resolved,
            Some(track.clone()),
            false,
        )
        .await?
    {
        StreamPlayTarget::CachedFile(path) => {
            track.cached = true;
            spawn_palette_refresh(app.clone(), &state, track.clone());
            spawn_lyrics_refresh(app, &state, track.clone());
            state.media.update_metadata(&track);
            state.discord.update_metadata(&track);
            let snap = state.engine.load_and_play_file(path, track)?;
            state.media.update_playback(snap.is_playing, snap.position_ms);
            state.discord.update_playback(snap.is_playing, snap.position_ms);
            Ok(snap)
        }
        StreamPlayTarget::Progressive(prog_source) => {
            track.cached = state.cache.is_track_downloaded(&track);
            let final_path = prog_source.final_path();
            spawn_palette_refresh(app.clone(), &state, track.clone());
            spawn_lyrics_refresh(app, &state, track.clone());
            state.media.update_metadata(&track);
            state.discord.update_metadata(&track);
            let snap = state.engine.load_and_play_stream(
                Box::new(prog_source),
                resolved.ext,
                Some(final_path),
                track,
            )?;
            state.media.update_playback(snap.is_playing, snap.position_ms);
            state.discord.update_playback(snap.is_playing, snap.position_ms);
            Ok(snap)
        }
    }
}

#[tauri::command]
async fn prefetch_track(state: State<'_, AppState>, track: TrackInfo) -> Result<(), String> {
    if track.is_demo || track.source == "local" || state.cache.is_track_downloaded(&track) {
        return Ok(());
    }
    let video_id = resolve_video_id(&state.http, &track).await?;
    if state.cache.get_cached_path(&video_id).is_some() {
        return Ok(());
    }
    let mut track_with_id = track;
    track_with_id.source_id = Some(video_id);
    let resolved = resolve_audio_stream(&state.http, &track_with_id).await?;
    let _ = state
        .cache
        .start_or_attach_with_options(
            &state.http,
            &resolved.video_id,
            &resolved,
            Some(track_with_id),
            false,
        )
        .await?;
    Ok(())
}

#[tauri::command]
fn play_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<PlaybackSnapshot, String> {
    let pb = PathBuf::from(&path);
    let track = read_track_metadata(&pb)?;
    spawn_palette_refresh(app.clone(), &state, track.clone());
    spawn_lyrics_refresh(app, &state, track.clone());
    state.media.update_metadata(&track);
    state.discord.update_metadata(&track);
    let snap = state.engine.load_and_play_file(pb, track)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
    state.discord.update_playback(snap.is_playing, snap.position_ms);
    Ok(snap)
}

#[tauri::command]
fn play_demo(app: AppHandle, state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let track = demo_track_info();
    spawn_palette_refresh(app.clone(), &state, track.clone());
    spawn_lyrics_refresh(app, &state, track.clone());
    state.media.update_metadata(&track);
    state.discord.update_metadata(&track);
    let snap = state.engine.play_demo(track)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
    state.discord.update_playback(snap.is_playing, snap.position_ms);
    Ok(snap)
}

#[tauri::command]
fn toggle_play_pause(state: State<'_, AppState>) -> PlaybackSnapshot {
    let snap = state.engine.toggle_play_pause();
    state.media.update_playback(snap.is_playing, snap.position_ms);
    state.discord.update_playback(snap.is_playing, snap.position_ms);
    snap
}

#[tauri::command]
fn set_playing(state: State<'_, AppState>, playing: bool) -> PlaybackSnapshot {
    let snap = state.engine.set_playing(playing);
    state.media.update_playback(snap.is_playing, snap.position_ms);
    state.discord.update_playback(snap.is_playing, snap.position_ms);
    snap
}

#[tauri::command]
fn seek_to(state: State<'_, AppState>, position_ms: u64) -> Result<PlaybackSnapshot, String> {
    let snap = state.engine.seek_to(position_ms)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
    state.discord.update_playback(snap.is_playing, snap.position_ms);
    Ok(snap)
}

#[tauri::command]
fn set_volume(state: State<'_, AppState>, volume: f32) -> PlaybackSnapshot {
    state.engine.set_volume(volume)
}

#[tauri::command]
fn stop_playback(state: State<'_, AppState>) -> PlaybackSnapshot {
    let snap = state.engine.stop();
    state.media.update_playback(false, 0);
    state.discord.clear_presence();
    snap
}

#[tauri::command]
fn get_playback_state(state: State<'_, AppState>) -> PlaybackSnapshot {
    state.engine.snapshot()
}

#[tauri::command]
fn get_resolver_status(state: State<'_, AppState>) -> ResolverStatus {
    state.resolver_status()
}

#[tauri::command]
fn get_downloaded_tracks(state: State<'_, AppState>) -> Vec<DownloadedTrackItem> {
    state.cache.list_downloaded_tracks()
}

#[tauri::command]
async fn download_track(
    app: AppHandle,
    state: State<'_, AppState>,
    mut track: TrackInfo,
) -> Result<ResolverStatus, String> {
    if track.is_demo || track.source == "local" {
        return Ok(state.resolver_status());
    }
    if state.cache.is_track_downloaded(&track) {
        return Ok(state.resolver_status());
    }
    if track.source == "spotify"
        && is_placeholder_or_collage_cover(track.cover_url.as_deref(), None)
    {
        if let Some(sp_id) = track.source_id.as_deref().filter(|s| !s.is_empty()) {
            if let Some(real_cover) = fetch_spotify_oembed_thumb(&state.http, sp_id).await {
                track.cover_url = Some(real_cover);
            }
        }
    }
    let resolved = resolve_audio_stream(&state.http, &track).await?;
    if track.source != "spotify" {
        track.source_id = Some(resolved.video_id.clone());
    }
    match state
        .cache
        .start_or_attach_with_options(
            &state.http,
            &resolved.video_id,
            &resolved,
            Some(track),
            true,
        )
        .await?
    {
        StreamPlayTarget::CachedFile(_) => {}
        StreamPlayTarget::Progressive(prog) => {
            state
                .cache
                .wait_until_download_finished(&resolved.video_id, &prog)
                .await?;
        }
    }
    let status = state.resolver_status();
    let _ = app.emit("sonido://downloads-updated", &status);
    Ok(status)
}

#[tauri::command]
fn remove_downloaded_track(
    app: AppHandle,
    state: State<'_, AppState>,
    key: String,
) -> Result<ResolverStatus, String> {
    state.cache.remove_entry(&key)?;
    let status = state.resolver_status();
    let _ = app.emit("sonido://downloads-updated", &status);
    Ok(status)
}

#[tauri::command]
fn set_download_config(
    app: AppHandle,
    state: State<'_, AppState>,
    max_bytes: Option<u64>,
    auto_cache_plays: Option<u32>,
) -> ResolverStatus {
    let active_key = state
        .engine
        .snapshot()
        .current_track
        .and_then(|t| t.source_id);
    state
        .cache
        .set_config(max_bytes, auto_cache_plays, active_key.as_deref());
    let status = state.resolver_status();
    let _ = app.emit("sonido://downloads-updated", &status);
    status
}

#[tauri::command]
fn record_track_listen(
    app: AppHandle,
    state: State<'_, AppState>,
    track: TrackInfo,
    listened_ms: u64,
) -> bool {
    if track.is_demo || track.source == "local" {
        return false;
    }
    let active_sid = state
        .engine
        .snapshot()
        .current_track
        .filter(|ct| ct.id == track.id)
        .and_then(|ct| ct.source_id);
    let key = active_sid
        .or_else(|| {
            state
                .cache
                .find_downloaded_track(&track)
                .map(|(k, _, _)| k)
        })
        .or_else(|| track.source_id.clone())
        .unwrap_or_else(|| track.id.clone());

    let promoted = state
        .cache
        .record_qualified_listen(&key, Some(&track), listened_ms);
    if promoted {
        let status = state.resolver_status();
        let _ = app.emit("sonido://downloads-updated", &status);
    }
    promoted
}

#[tauri::command]
fn clear_audio_cache(app: AppHandle, state: State<'_, AppState>) -> Result<ResolverStatus, String> {
    state.cache.clear()?;
    let status = state.resolver_status();
    let _ = app.emit("sonido://downloads-updated", &status);
    Ok(status)
}

#[tauri::command]
fn get_discord_rpc_status(state: State<'_, AppState>) -> DiscordRpcStatus {
    state.discord.status()
}

#[tauri::command]
fn set_discord_rpc_config(
    state: State<'_, AppState>,
    config: DiscordRpcConfig,
) -> DiscordRpcStatus {
    state.discord.set_config(config)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let engine = Arc::new(
        AudioEngine::new().expect("Failed to initialize Sonido Rust audio engine"),
    );
    engine.spawn_device_watchdog();
    let media = Arc::new(SystemMediaManager::new());
    let http = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
        .expect("Failed to build HTTP client");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            media.init(app.handle());

            let app_data = app
                .path()
                .app_local_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("Sonido"));
            let cache_dir = app_data.join("cache").join("audio");
            let lyrics_cache_dir = app_data.join("cache").join("lyrics");
            let eq_config_path = app_data.join("eq_config.json");
            let discord_config_path = app_data.join("discord_rpc.json");
            let accounts = Arc::new(AccountsManager::new(app_data.join("accounts.dat")));
            let discord = Arc::new(DiscordRpcManager::new(discord_config_path));

            if let Ok(raw) = std::fs::read_to_string(&eq_config_path) {
                if let Ok(saved_eq) = serde_json::from_str::<EqConfig>(&raw) {
                    let _ = engine.set_eq_config(saved_eq);
                }
            }

            let cache = Arc::new(AudioCacheManager::new(cache_dir));

            if accounts.is_ytm_connected() || accounts.is_spotify_connected() {
                let sync_accounts = Arc::clone(&accounts);
                let sync_http = http.clone();
                let sync_cache = Arc::clone(&cache);
                let sync_app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let mut payload = sync_accounts.sync_all(&sync_http).await;
                    mark_payload_cached(&sync_cache, &mut payload);
                    let _ = sync_app.emit("sonido://accounts-updated", &payload);
                });
            }

            app.manage(AppState {
                engine,
                media: Arc::clone(&media),
                discord,
                http,
                cache,
                lyrics_cache: Arc::new(LyricsCacheManager::new(lyrics_cache_dir)),
                palette_cache: Arc::new(PaletteCache::new()),
                current_palette: Arc::new(Mutex::new(ColorPalette::default())),
                current_lyrics: Arc::new(Mutex::new(None)),
                glow_config: Arc::new(Mutex::new(GlowConfig::default())),
                lyrics_config: Arc::new(Mutex::new(LyricsConfig::default())),
                eq_config_path,
                accounts,
            });

            // Re-assert topmost z-order while glow-overlay is active so clicking the
            // Windows Start button or taskbar never hides the bottom edge glow.
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                    reassert_glow_topmost(&app_handle);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    WindowEvent::CloseRequested { .. } => {
                        window.app_handle().state::<AppState>().discord.shutdown();
                        if let Some(glow) = window.app_handle().get_webview_window(GLOW_WINDOW_LABEL) {
                            let _ = glow.close();
                        }
                        if let Some(lyrics) = window.app_handle().get_webview_window(LYRICS_WINDOW_LABEL) {
                            let _ = lyrics.close();
                        }
                        if let Some(ytm_login) = window.app_handle().get_webview_window(YTM_LOGIN_WINDOW_LABEL) {
                            let _ = ytm_login.close();
                        }
                        if let Some(sp_login) = window.app_handle().get_webview_window(SPOTIFY_LOGIN_WINDOW_LABEL) {
                            let _ = sp_login.close();
                        }
                    }
                    WindowEvent::Focused(_) => {
                        let app_handle = window.app_handle().clone();
                        reassert_glow_topmost(&app_handle);
                        tauri::async_runtime::spawn(async move {
                            for delay_ms in [60u64, 180, 420] {
                                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                                reassert_glow_topmost(&app_handle);
                            }
                        });
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            subscribe_audio_frames,
            subscribe_glow_frames,
            subscribe_lyrics_frames,
            get_current_palette,
            get_current_lyrics,
            fetch_lyrics,
            get_glow_config,
            set_glow_config,
            get_lyrics_config,
            set_lyrics_config,
            get_monitors,
            get_audio_devices,
            set_audio_device,
            get_eq_state,
            set_eq_config,
            select_eq_preset,
            import_autoeq_file,
            import_autoeq_text,
            scan_files,
            scan_folder,
            search_songs,
            get_accounts_library,
            sync_accounts_library,
            refresh_taste_recommendations,
            set_spotify_client_id,
            connect_spotify_account,
            connect_spotify_cookie,
            open_spotify_login_window,
            disconnect_spotify_account,
            import_spotify_link,
            connect_ytm_cookies,
            disconnect_ytm_account,
            open_ytm_login_window,
            get_playlist_tracks,
            play_track,
            prefetch_track,
            play_file,
            play_demo,
            toggle_play_pause,
            set_playing,
            seek_to,
            set_volume,
            stop_playback,
            get_playback_state,
            get_resolver_status,
            get_downloaded_tracks,
            download_track,
            remove_downloaded_track,
            set_download_config,
            record_track_listen,
            clear_audio_cache,
            get_discord_rpc_status,
            set_discord_rpc_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sonido");
}

#[cfg(test)]
mod live_e2e_tests {
    use super::*;
    use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::{MediaSource, MediaSourceStream};
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    #[test]
    #[ignore]
    fn live_e2e_search_resolve_and_symphonia_decode() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let http = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap();

        let mut cache_dir = std::env::temp_dir();
        cache_dir.push("sonido_live_e2e_cache");
        let _ = std::fs::remove_dir_all(&cache_dir);
        let cache = Arc::new(AudioCacheManager::new(cache_dir.clone()));

        let (prog_source, ext) = rt.block_on(async {
            let results = search_music(&http, "snowman sia").await.expect("search failed");
            assert!(!results.is_empty(), "expected search results");
            let first = &results[0];
            println!("Found: {} - {} ({:?})", first.artist, first.title, first.source_id);

            let resolved = resolve_audio_stream(&http, first).await.expect("resolve failed");
            println!("Resolved ext={} len={:?}", resolved.ext, resolved.content_length);

            match cache
                .start_or_attach(&http, &resolved.video_id, &resolved)
                .await
                .expect("start_or_attach failed")
            {
                StreamPlayTarget::Progressive(p) => (Box::new(p) as Box<dyn MediaSource>, resolved.ext),
                StreamPlayTarget::CachedFile(path) => {
                    let f = std::fs::File::open(path).unwrap();
                    (Box::new(f) as Box<dyn MediaSource>, resolved.ext)
                }
            }
        });

        let mss = MediaSourceStream::new(prog_source, Default::default());
        let mut hint = Hint::new();
        hint.with_extension(&ext);
        let mut probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
            .expect("symphonia probe failed");
        let track = probed
            .format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .expect("no audio track");
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .expect("decoder init failed");

        let mut decoded_frames = 0_usize;
        for _ in 0..10 {
            let pkt = probed.format.next_packet().expect("next_packet failed");
            let buf = decoder.decode(&pkt).expect("decode failed");
            decoded_frames += buf.frames();
        }
        println!("Successfully decoded {decoded_frames} audio frames from live stream!");
        assert!(decoded_frames > 0);
        let _ = std::fs::remove_dir_all(&cache_dir);
    }
}
