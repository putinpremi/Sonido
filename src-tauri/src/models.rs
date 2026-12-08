use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_data_url: Option<String>,
    pub cover_url: Option<String>,
    pub source: String,
    pub source_id: Option<String>,
    pub is_demo: bool,
    pub cached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountProviderStatus {
    pub connected: bool,
    pub display_name: Option<String>,
    pub handle: Option<String>,
    pub avatar_url: Option<String>,
    pub playlist_count: usize,
    pub liked_count: usize,
    pub last_sync_ms: Option<u64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AccountsSummary {
    pub youtube_music: AccountProviderStatus,
    pub spotify: AccountProviderStatus,
    pub spotify_client_id: String,
    pub spotify_redirect_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub provider: String, // "ytm" | "spotify"
    pub title: String,
    pub subtitle: Option<String>,
    pub cover_url: Option<String>,
    pub track_count: usize,
    pub is_liked_songs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncedLibraryPayload {
    pub accounts: AccountsSummary,
    pub playlists: Vec<PlaylistSummary>,
    pub home_picks: Vec<TrackInfo>,
    #[serde(default)]
    pub taste_picks: Vec<TrackInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolverStatus {
    pub direct_streamer: String,
    pub cache_bytes: u64,
    pub cache_files: usize,
    pub cache_limit_bytes: u64,
    #[serde(default)]
    pub auto_cache_plays: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedTrackItem {
    pub key: String,
    pub track: TrackInfo,
    pub size_bytes: u64,
    pub play_count: u32,
    pub total_listened_ms: u64,
    pub last_accessed: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub is_playing: bool,
    pub has_source: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub current_track: Option<TrackInfo>,
    pub sample_rate: u32,
    pub audio_quality: Option<String>,
    pub ended_count: u64,
    pub playback_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioFrame {
    pub track_id: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub is_playing: bool,
    pub sub_bass: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub energy: f32,
    pub beat: f32,
    pub spectrum: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub is_default: bool,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub text: String,
    #[serde(default)]
    pub romanized: Option<String>,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
    #[serde(default)]
    pub romanized: Option<String>,
    pub words: Vec<LyricWord>,
    pub is_word_synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsTrack {
    pub track_id: String,
    pub sync_mode: String, // "word" | "line" | "plain" | "none"
    pub source: String,
    pub lines: Vec<LyricLine>,
}
