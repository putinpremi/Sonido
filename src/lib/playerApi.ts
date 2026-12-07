import { Channel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AudioDeviceInfo,
  AudioFrame,
  ColorPalette,
  EqConfig,
  EqStateResponse,
  GlowConfig,
  LyricsConfig,
  LyricsTrack,
  MonitorInfo,
  PlaybackSnapshot,
  ResolverStatus,
  TrackInfo,
} from "./types";

export async function subscribeAudioFrames(onFrame: (frame: AudioFrame) => void): Promise<void> {
  const channel = new Channel<AudioFrame>();
  channel.onmessage = onFrame;
  await invoke("subscribe_audio_frames", { channel });
}

export async function pickAudioFiles(): Promise<TrackInfo[]> {
  const selected = await open({
    multiple: true,
    filters: [
      {
        name: "Audio Files",
        extensions: ["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"],
      },
    ],
  });
  if (!selected) return [];
  const paths = Array.isArray(selected) ? selected : [selected];
  return invoke<TrackInfo[]>("scan_files", { paths });
}

export async function pickAudioFolder(): Promise<TrackInfo[]> {
  const selected = await open({
    directory: true,
    multiple: false,
  });
  if (!selected || Array.isArray(selected)) return [];
  return invoke<TrackInfo[]>("scan_folder", { path: selected });
}

export function scanFiles(paths: string[]): Promise<TrackInfo[]> {
  return invoke<TrackInfo[]>("scan_files", { paths });
}

export function searchSongs(query: string): Promise<TrackInfo[]> {
  return invoke<TrackInfo[]>("search_songs", { query });
}

export function playTrack(track: TrackInfo): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("play_track", { track });
}

export function prefetchTrack(track: TrackInfo): Promise<void> {
  return invoke<void>("prefetch_track", { track });
}

export function playDemo(): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("play_demo");
}

export function togglePlayPause(): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("toggle_play_pause");
}

export function setPlaying(playing: boolean): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("set_playing", { playing });
}

export function seekTo(positionMs: number): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("seek_to", { positionMs });
}

export function setVolume(volume: number): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("set_volume", { volume });
}

export function stopPlayback(): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("stop_playback");
}

export function getPlaybackState(): Promise<PlaybackSnapshot> {
  return invoke<PlaybackSnapshot>("get_playback_state");
}

export function getResolverStatus(): Promise<ResolverStatus> {
  return invoke<ResolverStatus>("get_resolver_status");
}

export function clearAudioCache(): Promise<ResolverStatus> {
  return invoke<ResolverStatus>("clear_audio_cache");
}

export function getGlowConfig(): Promise<GlowConfig> {
  return invoke<GlowConfig>("get_glow_config");
}

export function setGlowConfig(config: GlowConfig): Promise<GlowConfig> {
  return invoke<GlowConfig>("set_glow_config", { config });
}

export function getMonitors(): Promise<MonitorInfo[]> {
  return invoke<MonitorInfo[]>("get_monitors");
}

export function getCurrentPalette(): Promise<ColorPalette> {
  return invoke<ColorPalette>("get_current_palette");
}

export function getAudioDevices(): Promise<AudioDeviceInfo[]> {
  return invoke<AudioDeviceInfo[]>("get_audio_devices");
}

export function setAudioDevice(deviceName: string | null): Promise<AudioDeviceInfo[]> {
  return invoke<AudioDeviceInfo[]>("set_audio_device", { deviceName });
}

export function getCurrentLyrics(): Promise<LyricsTrack | null> {
  return invoke<LyricsTrack | null>("get_current_lyrics");
}

export function fetchLyrics(track: TrackInfo, provider?: string): Promise<LyricsTrack> {
  return invoke<LyricsTrack>("fetch_lyrics", { track, provider: provider ?? null });
}

export function getLyricsConfig(): Promise<LyricsConfig> {
  return invoke<LyricsConfig>("get_lyrics_config");
}

export function setLyricsConfig(config: LyricsConfig): Promise<LyricsConfig> {
  return invoke<LyricsConfig>("set_lyrics_config", { config });
}

export function getEqState(): Promise<EqStateResponse> {
  return invoke<EqStateResponse>("get_eq_state");
}

export function setEqConfig(config: EqConfig): Promise<EqStateResponse> {
  return invoke<EqStateResponse>("set_eq_config", { config });
}

export function selectEqPreset(preset: string): Promise<EqStateResponse> {
  return invoke<EqStateResponse>("select_eq_preset", { preset });
}

export async function pickAndImportAutoeqFile(): Promise<EqStateResponse | null> {
  const selected = await open({
    multiple: false,
    filters: [
      {
        name: "AutoEQ / EqualizerAPO Profile",
        extensions: ["txt"],
      },
    ],
  });
  if (!selected || Array.isArray(selected)) return null;
  return invoke<EqStateResponse>("import_autoeq_file", { path: selected });
}

export function importAutoeqText(text: string, name?: string): Promise<EqStateResponse> {
  return invoke<EqStateResponse>("import_autoeq_text", { text, name: name ?? null });
}
