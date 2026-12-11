export interface TrackInfo {
  id: string;
  path: string;
  title: string;
  artist: string;
  album: string;
  durationMs: number;
  coverDataUrl: string | null;
  coverUrl: string | null;
  source: string;
  sourceId: string | null;
  isDemo: boolean;
  cached: boolean;
}

export interface PlaybackSnapshot {
  isPlaying: boolean;
  hasSource: boolean;
  positionMs: number;
  durationMs: number;
  volume: number;
  currentTrack: TrackInfo | null;
  sampleRate: number;
  audioQuality: string | null;
  endedCount: number;
  playbackError: string | null;
}

export interface AudioFrame {
  trackId: string | null;
  positionMs: number;
  durationMs: number;
  isPlaying: boolean;
  subBass: number;
  bass: number;
  mid: number;
  high: number;
  energy: number;
  beat: number;
  spectrum: number[];
}

export interface ResolverStatus {
  directStreamer: string;
  cacheBytes: number;
  cacheFiles: number;
  cacheLimitBytes: number;
  autoCachePlays: number;
}

export interface DownloadedTrackItem {
  key: string;
  track: TrackInfo;
  sizeBytes: number;
  playCount: number;
  totalListenedMs: number;
  lastAccessed: number;
  pinned: boolean;
}

export interface DiscordRpcConfig {
  enabled: boolean;
  showTimestamps: boolean;
  clearOnPause: boolean;
  showButtons: boolean;
}

export interface DiscordRpcStatus {
  config: DiscordRpcConfig;
  connected: boolean;
  lastError: string | null;
}

export interface ColorPalette {
  primary: [number, number, number];
  secondary: [number, number, number];
  accent: [number, number, number];
  glow: [number, number, number];
  hexes: string[];
}

export interface GlowConfig {
  enabled: boolean;
  intensity: number;
  thickness: number;
  blur: number;
  colorMode: "album" | "custom";
  customColor1: string;
  customColor2: string;
  reactMode: "pulse" | "spectrum" | "breathe" | "orbit";
  monitorIndex: number;
}

export interface MonitorInfo {
  index: number;
  name: string;
  width: number;
  height: number;
  isPrimary: boolean;
}

export interface AudioDeviceInfo {
  name: string;
  isDefault: boolean;
  isActive: boolean;
}

export interface LyricWord {
  text: string;
  romanized?: string | null;
  startMs: number;
  endMs: number;
}

export interface LyricLine {
  startMs: number;
  endMs: number;
  text: string;
  romanized?: string | null;
  words: LyricWord[];
  isWordSynced: boolean;
}

export interface LyricsTrack {
  trackId: string;
  syncMode: "word" | "line" | "plain" | "none";
  source: string;
  lines: LyricLine[];
}

export interface LyricsConfig {
  enabled: boolean;
  fontScale: number;
  opacity: number;
  clickThrough: boolean;
  offsetMs: number;
  provider: string;
}

export interface EqBandConfig {
  enabled: boolean;
  filterType: "peaking" | "lowShelf" | "highShelf" | "lowPass" | "highPass";
  freqHz: number;
  gainDb: number;
  q: number;
}

export interface EqConfig {
  enabled: boolean;
  preset: string;
  preampDb: number;
  autoPreamp: boolean;
  bassShelfDb: number;
  tiltDb: number;
  profileName: string | null;
  bands: EqBandConfig[];
}

export interface EqStateResponse {
  config: EqConfig;
  effectivePreampDb: number;
  curveFreqsHz: number[];
  curveGainsDb: number[];
}

export interface AccountProviderStatus {
  connected: boolean;
  displayName: string | null;
  handle: string | null;
  avatarUrl: string | null;
  playlistCount: number;
  likedCount: number;
  lastSyncMs: number | null;
  lastError: string | null;
}

export interface AccountsSummary {
  youtubeMusic: AccountProviderStatus;
  spotify: AccountProviderStatus;
  spotifyClientId: string;
  spotifyRedirectUri: string;
}

export interface PlaylistSummary {
  id: string;
  provider: "ytm" | "spotify";
  title: string;
  subtitle: string | null;
  coverUrl: string | null;
  trackCount: number;
  isLikedSongs: boolean;
}

export interface SyncedLibraryPayload {
  accounts: AccountsSummary;
  playlists: PlaylistSummary[];
  homePicks: TrackInfo[];
  tastePicks: TrackInfo[];
}

export type SearchSourceMode = "all" | "ytm" | "spotify";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "downloading"
  | "installing"
  | "up_to_date"
  | "error";

export interface AppUpdateState {
  currentVersion: string;
  phase: UpdatePhase;
  availableVersion: string | null;
  releaseNotes: string | null;
  progressPct: number;
  downloadedBytes: number;
  totalBytes: number;
  lastCheckedMs: number | null;
  error: string | null;
}
