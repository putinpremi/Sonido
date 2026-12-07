<script lang="ts">
  import type { ColorPalette, TrackInfo } from "../types";

  interface Props {
    queue: TrackInfo[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    sonidoLogo: string;
    palette: ColorPalette;
    onPlayIndex: (index: number) => void;
    onAddFiles: () => void;
    onAddFolder: () => void;
    formatMs: (ms: number) => string;
  }

  let {
    queue,
    currentTrack,
    isPlaying,
    sonidoLogo,
    onPlayIndex,
    onAddFiles,
    onAddFolder,
    formatMs,
  }: Props = $props();

  let sortMode = $state<"added" | "title">("added");

  const sortedItems = $derived.by(() => {
    const mapped = queue.map((song, originalIndex) => ({ song, originalIndex }));
    if (sortMode === "title") {
      return [...mapped].sort((a, b) => a.song.title.localeCompare(b.song.title));
    }
    return mapped;
  });

  const heroArt = $derived(currentTrack?.coverUrl || queue[0]?.coverUrl || sonidoLogo);

  function playShuffle() {
    if (queue.length === 0) {
      onAddFiles();
      return;
    }
    const idx = Math.floor(Math.random() * queue.length);
    onPlayIndex(idx);
  }
</script>

<section class="queue-root">
  <!-- Apple Liquid Glass Header Banner (zero green, zero purple-blue) -->
  <div class="queue-hero">
    <div class="hero-thumb">
      <img src={heroArt} alt="Queue artwork" />
    </div>

    <div class="hero-info">
      <span class="hero-tag">PLAYING QUEUE & LOCAL LIBRARY</span>
      <h1>Sonido Session</h1>
      <p>
        YouTube Music Streams & Local Files · {queue.length}
        {queue.length === 1 ? "track" : "tracks"}
      </p>

      <div class="hero-btns">
        <button type="button" class="glass-icon-btn" onclick={playShuffle} title="Shuffle queue">
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>

        <button
          type="button"
          class="glass-play-btn"
          onclick={() => (queue.length > 0 ? onPlayIndex(0) : onAddFiles())}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor">
            <path d="M8 5v14l11-7z" />
          </svg>
          <span>Play</span>
        </button>

        <button type="button" class="glass-outline-btn" onclick={onAddFiles}>+ Files</button>
        <button type="button" class="glass-outline-btn" onclick={onAddFolder}>+ Folder</button>
      </div>
    </div>
  </div>

  <!-- Sort Toolbar -->
  <div class="queue-toolbar">
    <button
      type="button"
      class="sort-pill"
      onclick={() => (sortMode = sortMode === "added" ? "title" : "added")}
    >
      {sortMode === "added" ? "Order added ↑" : "Title A–Z ↑"}
    </button>

    <span class="count-label">{queue.length} {queue.length === 1 ? "Track" : "Tracks"}</span>
  </div>

  <!-- Track List -->
  {#if sortedItems.length === 0}
    <div class="empty-glass">
      <h3>Your queue is empty</h3>
      <p>Search any song in Discover or add local audio files to start listening.</p>
      <div class="empty-actions">
        <button type="button" class="glass-play-btn" onclick={onAddFiles}>+ Add Files</button>
        <button type="button" class="glass-outline-btn" onclick={onAddFolder}>+ Add Folder</button>
      </div>
    </div>
  {:else}
    <div class="track-list">
      {#each sortedItems as entry (entry.song.id + entry.originalIndex)}
        {@const active = currentTrack?.id === entry.song.id}
        <button
          type="button"
          class="track-row"
          class:active
          onclick={() => onPlayIndex(entry.originalIndex)}
        >
          <img
            class="row-thumb"
            src={entry.song.coverUrl || sonidoLogo}
            alt={entry.song.title}
          />
          <div class="row-copy">
            <strong>{entry.song.title}</strong>
            <span>
              {entry.song.artist}{entry.song.album ? ` · ${entry.song.album}` : ""}
            </span>
          </div>

          <span class="row-dur">{formatMs(entry.song.durationMs)}</span>

          <div class="row-status">
            {#if active && isPlaying}
              <span class="eq-bars" aria-hidden="true">
                <i></i><i></i><i></i>
              </span>
            {:else if active}
              <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor">
                <path d="M7 5h3.5v14H7zm6.5 0H17v14h-3.5z" />
              </svg>
            {:else}
              <svg viewBox="0 0 24 24" width="14" height="14" fill="currentColor">
                <path d="M8 5v14l11-7z" />
              </svg>
            {/if}
          </div>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .queue-root {
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 4px 2px 24px;
  }

  .queue-hero {
    display: flex;
    align-items: center;
    gap: 22px;
    padding: 24px;
    border-radius: 26px;
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow);
  }

  .hero-thumb {
    width: 112px;
    height: 112px;
    border-radius: 20px;
    overflow: hidden;
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
    flex-shrink: 0;
  }

  .hero-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .hero-info {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .hero-tag {
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--text-muted);
  }

  .hero-info h1 {
    margin: 0;
    font-size: 1.8rem;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--text-primary);
  }

  .hero-info p {
    margin: 0;
    font-size: 0.84rem;
    color: var(--text-secondary);
  }

  .hero-btns {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }

  .glass-icon-btn {
    width: 38px;
    height: 38px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 0.14s ease;
  }

  .glass-icon-btn:hover {
    background: var(--bg-card-hover);
  }

  .glass-play-btn {
    height: 38px;
    padding: 0 20px;
    border-radius: 999px;
    border: none;
    background: var(--accent);
    color: var(--accent-contrast);
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    box-shadow: var(--glass-shadow-soft);
    transition: transform 0.12s ease, opacity 0.12s ease;
  }

  .glass-play-btn:hover {
    transform: translateY(-1px);
    opacity: 0.94;
  }

  .glass-outline-btn {
    height: 38px;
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

  .glass-outline-btn:hover {
    background: var(--bg-card-hover);
  }

  .queue-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .sort-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.14s ease;
  }

  .sort-pill:hover {
    background: var(--bg-card-hover);
  }

  .count-label {
    font-size: 0.78rem;
    color: var(--text-secondary);
  }

  .empty-glass {
    padding: 40px 24px;
    border-radius: 24px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }

  .empty-glass h3 {
    margin: 0;
    font-size: 1.05rem;
    color: var(--text-primary);
  }

  .empty-glass p {
    margin: 0;
    font-size: 0.84rem;
    color: var(--text-secondary);
    max-width: 420px;
  }

  .empty-actions {
    display: flex;
    gap: 10px;
    margin-top: 6px;
  }

  .track-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .track-row {
    width: 100%;
    display: grid;
    grid-template-columns: 44px 1fr auto 34px;
    align-items: center;
    gap: 14px;
    padding: 10px 14px;
    border-radius: 18px;
    background: var(--bg-card);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .track-row:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .track-row.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border-strong);
    box-shadow: var(--glass-shadow-soft);
  }

  .row-thumb {
    width: 44px;
    height: 44px;
    border-radius: 11px;
    object-fit: cover;
  }

  .row-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .row-copy strong,
  .row-copy span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .row-copy strong {
    font-size: 0.9rem;
    font-weight: 600;
  }

  .row-copy span {
    font-size: 0.76rem;
    color: var(--text-secondary);
  }

  .row-dur {
    font-size: 0.78rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .row-status {
    width: 30px;
    height: 30px;
    border-radius: 999px;
    background: var(--accent-soft);
    display: grid;
    place-items: center;
    color: var(--text-primary);
  }

  .eq-bars {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
  }

  .eq-bars i {
    display: block;
    width: 2.5px;
    height: 100%;
    border-radius: 999px;
    background: var(--text-primary);
    animation: eqPulse 0.75s ease-in-out infinite alternate;
  }

  .eq-bars i:nth-child(2) {
    animation-delay: 0.2s;
  }

  .eq-bars i:nth-child(3) {
    animation-delay: 0.4s;
  }

  @keyframes eqPulse {
    from {
      transform: scaleY(0.3);
    }
    to {
      transform: scaleY(1);
    }
  }
</style>
