mod audio;
mod media_controls;
mod metadata;
mod models;
mod sources;
mod visuals;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

use audio::dsp::{parse_autoeq_text, EqConfig, EqStateResponse};
use audio::engine::AudioEngine;
use media_controls::SystemMediaManager;
use metadata::{demo_track_info, read_track_metadata, scan_audio_folder};
use models::{AudioDeviceInfo, AudioFrame, LyricsTrack, PlaybackSnapshot, ResolverStatus, TrackInfo};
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
    pub http: reqwest::Client,
    pub cache: Arc<AudioCacheManager>,
    pub lyrics_cache: Arc<LyricsCacheManager>,
    pub palette_cache: Arc<PaletteCache>,
    pub current_palette: Arc<Mutex<ColorPalette>>,
    pub current_lyrics: Arc<Mutex<Option<LyricsTrack>>>,
    pub glow_config: Arc<Mutex<GlowConfig>>,
    pub lyrics_config: Arc<Mutex<LyricsConfig>>,
    pub eq_config_path: PathBuf,
}

impl AppState {
    fn resolver_status(&self) -> ResolverStatus {
        let (cache_bytes, cache_files, cache_limit_bytes) = self.cache.stats();
        ResolverStatus {
            direct_streamer: String::from("Native Rust InnerTube + Piped"),
            cache_bytes,
            cache_files,
            cache_limit_bytes,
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
async fn search_songs(state: State<'_, AppState>, query: String) -> Result<Vec<TrackInfo>, String> {
    let mut results = search_music(&state.http, &query).await?;
    for track in &mut results {
        let key = track.source_id.as_deref().unwrap_or(&track.id);
        track.cached = state.cache.get_cached_path(key).is_some();
    }
    Ok(results)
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
        let snap = state.engine.play_demo(demo)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    if track.source == "local" {
        let pb = PathBuf::from(&track.path);
        let fresh_meta = read_track_metadata(&pb)?;
        spawn_palette_refresh(app.clone(), &state, fresh_meta.clone());
        spawn_lyrics_refresh(app, &state, fresh_meta.clone());
        state.media.update_metadata(&fresh_meta);
        let snap = state.engine.load_and_play_file(pb, fresh_meta)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    // Cloud / on-demand track: check LRU cache by video_id or track.id
    let video_id = resolve_video_id(&state.http, &track).await?;
    track.source_id = Some(video_id.clone());

    if let Some(cached_path) = state.cache.get_cached_path(&video_id) {
        track.cached = true;
        spawn_palette_refresh(app.clone(), &state, track.clone());
        spawn_lyrics_refresh(app, &state, track.clone());
        state.media.update_metadata(&track);
        let snap = state.engine.load_and_play_file(cached_path, track)?;
        state.media.update_playback(snap.is_playing, snap.position_ms);
        return Ok(snap);
    }

    let resolved = resolve_audio_stream(&state.http, &track).await?;
    match state
        .cache
        .start_or_attach(&state.http, &resolved.video_id, &resolved)
        .await?
    {
        StreamPlayTarget::CachedFile(path) => {
            track.cached = true;
            spawn_palette_refresh(app.clone(), &state, track.clone());
            spawn_lyrics_refresh(app, &state, track.clone());
            state.media.update_metadata(&track);
            let snap = state.engine.load_and_play_file(path, track)?;
            state.media.update_playback(snap.is_playing, snap.position_ms);
            Ok(snap)
        }
        StreamPlayTarget::Progressive(prog_source) => {
            track.cached = false;
            let final_path = prog_source.final_path();
            spawn_palette_refresh(app.clone(), &state, track.clone());
            spawn_lyrics_refresh(app, &state, track.clone());
            state.media.update_metadata(&track);
            let snap = state.engine.load_and_play_stream(
                Box::new(prog_source),
                resolved.ext,
                Some(final_path),
                track,
            )?;
            state.media.update_playback(snap.is_playing, snap.position_ms);
            Ok(snap)
        }
    }
}

#[tauri::command]
async fn prefetch_track(state: State<'_, AppState>, track: TrackInfo) -> Result<(), String> {
    if track.is_demo || track.source == "local" {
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
        .start_or_attach(&state.http, &resolved.video_id, &resolved)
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
    let snap = state.engine.load_and_play_file(pb, track)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
    Ok(snap)
}

#[tauri::command]
fn play_demo(app: AppHandle, state: State<'_, AppState>) -> Result<PlaybackSnapshot, String> {
    let track = demo_track_info();
    spawn_palette_refresh(app.clone(), &state, track.clone());
    spawn_lyrics_refresh(app, &state, track.clone());
    state.media.update_metadata(&track);
    let snap = state.engine.play_demo(track)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
    Ok(snap)
}

#[tauri::command]
fn toggle_play_pause(state: State<'_, AppState>) -> PlaybackSnapshot {
    let snap = state.engine.toggle_play_pause();
    state.media.update_playback(snap.is_playing, snap.position_ms);
    snap
}

#[tauri::command]
fn set_playing(state: State<'_, AppState>, playing: bool) -> PlaybackSnapshot {
    let snap = state.engine.set_playing(playing);
    state.media.update_playback(snap.is_playing, snap.position_ms);
    snap
}

#[tauri::command]
fn seek_to(state: State<'_, AppState>, position_ms: u64) -> Result<PlaybackSnapshot, String> {
    let snap = state.engine.seek_to(position_ms)?;
    state.media.update_playback(snap.is_playing, snap.position_ms);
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
fn clear_audio_cache(state: State<'_, AppState>) -> Result<ResolverStatus, String> {
    state.cache.clear()?;
    Ok(state.resolver_status())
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

            if let Ok(raw) = std::fs::read_to_string(&eq_config_path) {
                if let Ok(saved_eq) = serde_json::from_str::<EqConfig>(&raw) {
                    let _ = engine.set_eq_config(saved_eq);
                }
            }

            app.manage(AppState {
                engine,
                media: Arc::clone(&media),
                http,
                cache: Arc::new(AudioCacheManager::new(cache_dir)),
                lyrics_cache: Arc::new(LyricsCacheManager::new(lyrics_cache_dir)),
                palette_cache: Arc::new(PaletteCache::new()),
                current_palette: Arc::new(Mutex::new(ColorPalette::default())),
                current_lyrics: Arc::new(Mutex::new(None)),
                glow_config: Arc::new(Mutex::new(GlowConfig::default())),
                lyrics_config: Arc::new(Mutex::new(LyricsConfig::default())),
                eq_config_path,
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
                        if let Some(glow) = window.app_handle().get_webview_window(GLOW_WINDOW_LABEL) {
                            let _ = glow.close();
                        }
                        if let Some(lyrics) = window.app_handle().get_webview_window(LYRICS_WINDOW_LABEL) {
                            let _ = lyrics.close();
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
            clear_audio_cache,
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
