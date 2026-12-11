<script lang="ts">
  import type { ColorPalette, LyricsTrack, TrackInfo } from "../types";
  import type { RepeatMode } from "../playbackOrder";

  interface Props {
    currentTrack: TrackInfo | null;
    coverUrl: string;
    sonidoLogo: string;
    palette: ColorPalette;
    isPlaying: boolean;
    isBuffering: boolean;
    positionMs: number;
    durationMs: number;
    sampleRate: number;
    audioQuality: string | null;
    subBass: number;
    bass: number;
    mid: number;
    high: number;
    beat: number;
    spectrum: number[];
    lyrics: LyricsTrack | null;
    activeLyricText: string;
    lowEndMode: boolean;
    shuffleEnabled: boolean;
    repeatMode: RepeatMode;
    autoQueueEnabled: boolean;
    onTogglePlay: () => void;
    onPrev: () => void;
    onNext: () => void;
    onStop: () => void;
    onToggleShuffle: () => void;
    onCycleRepeat: () => void;
    onToggleAutoQueue: () => void;
    onSeekCommitMs: (ms: number) => void;
    onOpenLyrics: () => void;
    onOpenCinemaStage: () => void;
    formatMs: (ms: number) => string;
  }

  let {
    currentTrack,
    coverUrl,
    sonidoLogo,
    isPlaying,
    isBuffering,
    positionMs,
    durationMs,
    sampleRate,
    audioQuality,
    beat,
    spectrum,
    activeLyricText,
    lowEndMode,
    shuffleEnabled,
    repeatMode,
    autoQueueEnabled,
    onTogglePlay,
    onPrev,
    onNext,
    onStop,
    onToggleShuffle,
    onCycleRepeat,
    onToggleAutoQueue,
    onSeekCommitMs,
    onOpenLyrics,
    onOpenCinemaStage,
    formatMs,
  }: Props = $props();

  const progressRatio = $derived(durationMs > 0 ? Math.min(1, Math.max(0, positionMs / durationMs)) : 0);

  // Clean symmetric monochrome waveform envelope shaped lightly by live audio spectrum
  const waveBars = $derived.by(() => {
    const count = 48;
    const arr: number[] = [];
    for (let i = 0; i < count; i++) {
      const staticShape =
        0.24 +
        0.34 * Math.abs(Math.sin(i * 0.42 + 0.6)) +
        0.2 * Math.abs(Math.cos(i * 0.21));
      const specVal = spectrum.length > 0 ? spectrum[i % spectrum.length] ?? 0 : 0;
      const energy = isPlaying && !lowEndMode ? Math.min(1, staticShape * 0.72 + specVal * 0.48) : staticShape * 0.76;
      arr.push(Math.max(0.14, Math.min(1, energy)));
    }
    return arr;
  });

  const eqBars = $derived.by(() => {
    const count = 24;
    const out: number[] = [];
    for (let i = 0; i < count; i++) {
      const val = spectrum[i] ?? 0.08;
      out.push(isPlaying ? Math.max(0.08, Math.min(1, val * 1.15)) : 0.08);
    }
    return out;
  });

  function handleWaveClick(e: MouseEvent) {
    if (!durationMs) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    onSeekCommitMs(Math.round(ratio * durationMs));
  }
</script>

<section class="np-root" class:low-end={lowEndMode}>
  <div class="np-glass-card">
    <div class="np-artwork-col">
      <div
        class="np-art-frame"
        style={!lowEndMode && isPlaying ? `transform: scale(${1 + beat * 0.018});` : ""}
      >
        <img src={coverUrl || sonidoLogo} alt={currentTrack?.title || "Sonido"} />
      </div>
    </div>

    <div class="np-controls-col">
      <div class="np-header">
        <span class="np-kicker">NOW PLAYING</span>
        <div class="np-badges">
          <span class="glass-chip">
            {#if isBuffering}
              Buffering...
            {:else if audioQuality}
              {audioQuality}
            {:else if currentTrack}
              Output · {(sampleRate / 1000).toFixed(1)} kHz
            {:else}
              No Audio Loaded
            {/if}
          </span>
          {#if currentTrack?.cached}
            <span class="glass-chip">Downloaded</span>
          {/if}
        </div>
      </div>

      <div class="np-title-block">
        <h1>{currentTrack ? currentTrack.title : "Nothing playing"}</h1>
        <p>
          {#if currentTrack}
            {currentTrack.artist}{currentTrack.album ? ` — ${currentTrack.album}` : ""}
          {:else}
            Pick a track from Discover or Queue to begin playback.
          {/if}
        </p>
      </div>

      {#if activeLyricText}
        <button type="button" class="np-lyric-pill" onclick={onOpenLyrics}>
          <span>{activeLyricText}</span>
        </button>
      {/if}

      <!-- Apple Liquid Glass Waveform Scrubber -->
      <div class="wave-block">
        <button
          type="button"
          class="wave-track"
          aria-label="Seek position"
          onclick={handleWaveClick}
        >
          {#each waveBars as h, idx (idx)}
            {@const barPos = (idx + 0.5) / waveBars.length}
            <span
              class="wave-bar"
              class:played={barPos <= progressRatio}
              style={`height: ${Math.round(h * 100)}%;`}
            ></span>
          {/each}
        </button>

        <div class="wave-times">
          <span>{formatMs(positionMs)}</span>
          <span>{durationMs > 0 ? `-${formatMs(Math.max(0, durationMs - positionMs))}` : "0:00"}</span>
        </div>
      </div>

      <!-- Frosted Glass Transport Controls -->
      <div class="np-transport">
        <button
          type="button"
          class="glass-circle"
          class:active={shuffleEnabled}
          aria-pressed={shuffleEnabled}
          onclick={onToggleShuffle}
          title={shuffleEnabled ? "Shuffle: On" : "Shuffle: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>

        <button type="button" class="glass-circle" onclick={onPrev} title="Previous">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor">
            <path d="M6 6h2v12H6zm3.5 6 9-6v12z" />
          </svg>
        </button>

        <button type="button" class="glass-play-pill" onclick={onTogglePlay}>
          {#if isPlaying}
            <svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor">
              <path d="M7 5h3.5v14H7zm6.5 0H17v14h-3.5z" />
            </svg>
            <span>Pause</span>
          {:else}
            <svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor">
              <path d="M8 5v14l11-7z" />
            </svg>
            <span>Play</span>
          {/if}
        </button>

        <button type="button" class="glass-circle" onclick={onNext} title="Next">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor">
            <path d="M16 6h2v12h-2zM5.5 18l9-6-9-6z" />
          </svg>
        </button>

        <button
          type="button"
          class="glass-circle repeat-btn"
          class:active={repeatMode !== "off"}
          aria-label={`Repeat: ${repeatMode}`}
          onclick={onCycleRepeat}
          title={repeatMode === "one" ? "Repeat: One" : repeatMode === "all" ? "Repeat: All" : "Repeat: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2">
            <path d="m17 2 4 4-4 4" stroke-linecap="round" stroke-linejoin="round" />
            <path d="M3 11v-1a4 4 0 0 1 4-4h14" stroke-linecap="round" stroke-linejoin="round" />
            <path d="m7 22-4-4 4-4" stroke-linecap="round" stroke-linejoin="round" />
            <path d="M21 13v1a4 4 0 0 1-4 4H3" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          {#if repeatMode === "one"}
            <span class="repeat-one-badge">1</span>
          {/if}
        </button>

        <button
          type="button"
          class="glass-circle"
          class:active={autoQueueEnabled}
          aria-pressed={autoQueueEnabled}
          onclick={onToggleAutoQueue}
          title={autoQueueEnabled ? "Auto-Add YTM & Spotify Songs: On" : "Auto-Add YTM & Spotify Songs: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18.178 8c5.096 0 5.096 8 0 8-5.095 0-7.133-8-12.739-8-4.585 0-4.585 8 0 8 5.606 0 7.644-8 12.74-8z" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>

        <button type="button" class="glass-circle" onclick={onStop} title="Stop">
          <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor">
            <rect x="6" y="6" width="12" height="12" rx="2" />
          </svg>
        </button>

        <button type="button" class="glass-pill-btn" onclick={onOpenLyrics}>Lyrics</button>
        <button type="button" class="glass-pill-btn" onclick={onOpenCinemaStage}>Cinema Stage</button>
      </div>

      <!-- Subtle Monochrome Frosted Spectrum Strip -->
      <div class="spectrum-strip" aria-hidden="true">
        {#each eqBars as val, idx (idx)}
          <span class="spec-bar" style={`height: ${Math.round(val * 100)}%;`}></span>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  .np-root {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100%;
    padding: 8px 4px 20px;
  }

  .np-glass-card {
    width: min(980px, 100%);
    display: grid;
    grid-template-columns: minmax(250px, 340px) 1fr;
    gap: 32px;
    align-items: center;
    padding: 28px;
    border-radius: 30px;
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow);
  }

  .np-artwork-col {
    display: flex;
    justify-content: center;
  }

  .np-art-frame {
    width: 100%;
    aspect-ratio: 1 / 1;
    max-width: 330px;
    border-radius: 24px;
    overflow: hidden;
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow);
    transition: transform 0.16s ease-out;
  }

  .np-art-frame img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .np-controls-col {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .np-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
  }

  .np-kicker {
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.12em;
    color: var(--text-muted);
  }

  .np-badges {
    display: flex;
    gap: 6px;
  }

  .glass-chip {
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 0.72rem;
    font-weight: 500;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-secondary);
  }

  .np-title-block h1 {
    margin: 0;
    font-size: 1.85rem;
    font-weight: 700;
    letter-spacing: -0.028em;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .np-title-block p {
    margin: 4px 0 0;
    font-size: 0.92rem;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .np-lyric-pill {
    align-self: flex-start;
    max-width: 100%;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 14px;
    padding: 8px 14px;
    font-size: 0.84rem;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .wave-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .wave-track {
    width: 100%;
    height: 44px;
    padding: 0;
    border: none;
    background: transparent;
    display: grid;
    grid-template-columns: repeat(48, 1fr);
    align-items: center;
    gap: 3px;
    cursor: pointer;
  }

  .wave-bar {
    width: 100%;
    min-height: 5px;
    border-radius: 999px;
    background: var(--slider-track);
    transition: background 0.14s ease, height 0.1s ease-out;
  }

  .wave-bar.played {
    background: var(--slider-fill);
  }

  .wave-times {
    display: flex;
    justify-content: space-between;
    font-size: 0.74rem;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .np-transport {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }

  .glass-circle {
    position: relative;
    width: 44px;
    height: 44px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 0.14s ease, transform 0.12s ease, border-color 0.14s ease, color 0.14s ease;
  }

  .glass-circle:hover {
    background: var(--bg-card-hover);
    transform: translateY(-1px);
  }

  .glass-circle.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .repeat-one-badge {
    position: absolute;
    font-size: 0.62rem;
    font-weight: 800;
    line-height: 1;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    pointer-events: none;
  }

  .glass-play-pill {
    height: 46px;
    padding: 0 24px;
    border-radius: 999px;
    border: none;
    background: var(--accent);
    color: var(--accent-contrast);
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 0.9rem;
    font-weight: 600;
    cursor: pointer;
    box-shadow: var(--glass-shadow-soft);
    transition: transform 0.12s ease, opacity 0.12s ease;
  }

  .glass-play-pill:hover {
    transform: translateY(-1px);
    opacity: 0.93;
  }

  .glass-pill-btn {
    height: 40px;
    padding: 0 15px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease;
  }

  .glass-pill-btn:hover {
    background: var(--bg-card-hover);
  }

  .spectrum-strip {
    height: 28px;
    display: grid;
    grid-template-columns: repeat(24, 1fr);
    align-items: end;
    gap: 4px;
    padding-top: 6px;
    opacity: 0.65;
  }

  .spec-bar {
    border-radius: 999px;
    background: var(--text-primary);
    min-height: 3px;
    transition: height 0.08s ease-out;
  }

  @media (max-width: 820px) {
    .np-glass-card {
      grid-template-columns: 1fr;
    }
    .np-art-frame {
      max-width: 240px;
    }
  }
</style>
