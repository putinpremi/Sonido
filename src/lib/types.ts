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
  startMs: number;
  endMs: number;
}

export interface LyricLine {
  startMs: number;
  endMs: number;
  text: string;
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
