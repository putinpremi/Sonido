<script lang="ts">
  import type { TrackInfo } from "../types";

  interface Props {
    queue: TrackInfo[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    sonidoLogo: string;
    paletteHex1: string;
    paletteHex2: string;
    lowEndMode: boolean;
    onPlayTrackIndex: (index: number) => void;
    onNavigate: (tab: "home" | "discover" | "stage" | "queue" | "lyrics" | "settings") => void;
    onAddFiles: () => void;
    onAddFolder: () => void;
    formatMs: (ms: number) => string;
  }

  let {
    queue,
    currentTrack,
    isPlaying,
    sonidoLogo,
    lowEndMode,
    onPlayTrackIndex,
    onNavigate,
    onAddFiles,
    onAddFolder,
    formatMs,
  }: Props = $props();

  const moods = ["All", "Focus", "Chill", "Late Night", "Hi-Res", "Acoustic"];
  let selectedMood = $state("All");

  const greeting = $derived.by(() => {
    const h = new Date().getHours();
    if (h < 12) return "Good morning";
    if (h < 18) return "Good afternoon";
    return "Good evening";
  });

  const dateLabel = $derived.by(() =>
    new Date().toLocaleDateString(undefined, {
      weekday: "long",
      month: "long",
      day: "numeric",
    }),
  );

  const quickPickTracks = $derived(queue.slice(0, 8));
</script>

<section class="home-root" class:low-end={lowEndMode}>
  <!-- Top mood capsules -->
  <div class="mood-row">
    {#each moods as mood (mood)}
      <button
        type="button"
        class="mood-pill"
        class:active={selectedMood === mood}
        onclick={() => (selectedMood = mood)}
      >
        {mood}
      </button>
    {/each}
  </div>

  <!-- Greeting -->
  <header class="greeting-head">
    <h1>{greeting}</h1>
    <p>{dateLabel}</p>
  </header>

  <!-- Hero Liquid Glass Card -->
  <div class="hero-glass">
    <div class="hero-content">
      <span class="hero-badge">SONIDO LIQUID GLASS</span>
      <h2>{currentTrack ? currentTrack.title : "Infinite Radio"}</h2>
      <p>
        {#if currentTrack}
          {currentTrack.artist}{currentTrack.album ? ` · ${currentTrack.album}` : ""}
        {:else}
          An endless lossless listening session shaped by your queue and synced lyrics.
        {/if}
      </p>

      <div class="hero-actions">
        <button
          type="button"
          class="glass-primary-btn"
          onclick={() => onNavigate(currentTrack ? "stage" : "discover")}
        >
          {#if currentTrack && isPlaying}
            Open Now Playing
          {:else if currentTrack}
            Resume Track
          {:else}
            Discover Music
          {/if}
        </button>

        <button
          type="button"
          class="glass-secondary-btn"
          onclick={() => onNavigate(currentTrack ? "discover" : "queue")}
        >
          {currentTrack ? "Search Music" : "Open Queue"}
        </button>
      </div>
    </div>

    <div class="hero-art-wrap">
      <img
        src={currentTrack?.coverUrl || sonidoLogo}
        alt={currentTrack?.title || "Sonido"}
        class="hero-art"
      />
    </div>
  </div>

  <!-- Quick Access -->
  <div class="section-block">
    <div class="section-head">
      <h3>Quick access</h3>
      <span class="section-sub">{queue.length} {queue.length === 1 ? "track" : "tracks"} ready</span>
    </div>

    <div class="quick-grid">
      <button type="button" class="glass-tile" onclick={() => onNavigate("queue")}>
        <div class="tile-icon">
          <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M4 6h16M4 12h16M4 18h10" stroke-linecap="round" />
          </svg>
        </div>
        <div class="tile-copy">
          <strong>Queue & Library</strong>
          <span>Your active session</span>
        </div>
      </button>

      <button type="button" class="glass-tile" onclick={() => onNavigate("discover")}>
        <div class="tile-icon">
          <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9">
            <circle cx="11" cy="11" r="7" />
            <path d="m20 20-3.5-3.5" stroke-linecap="round" />
          </svg>
        </div>
        <div class="tile-copy">
          <strong>Discover & Stream</strong>
          <span>YouTube Music catalog</span>
        </div>
      </button>

      <button type="button" class="glass-tile" onclick={() => onNavigate("lyrics")}>
        <div class="tile-icon">
          <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M9 18V6l11-2v12" stroke-linecap="round" stroke-linejoin="round" />
            <circle cx="6" cy="18" r="3" />
            <circle cx="17" cy="16" r="3" />
          </svg>
        </div>
        <div class="tile-copy">
          <strong>Synced Lyrics</strong>
          <span>Apple TTML & Cinema Stage</span>
        </div>
      </button>

      <button type="button" class="glass-tile" onclick={() => onNavigate("settings")}>
        <div class="tile-icon">
          <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6" stroke-linecap="round" />
          </svg>
        </div>
        <div class="tile-copy">
          <strong>Audio & Glass</strong>
          <span>Output, theme & EQ curve</span>
        </div>
      </button>
    </div>
  </div>

  <!-- Your Sound / Import Actions -->
  <div class="section-block">
    <div class="section-head">
      <h3>Library sources</h3>
    </div>
    <div class="sound-pills">
      <button type="button" class="sound-pill" onclick={onAddFiles}>+ Add Audio Files</button>
      <button type="button" class="sound-pill" onclick={onAddFolder}>+ Add Music Folder</button>
    </div>
  </div>

  <!-- Quick Picks -->
  {#if quickPickTracks.length > 0}
    <div class="section-block">
      <div class="section-head">
        <h3>Quick picks</h3>
        <button type="button" class="text-link" onclick={() => onNavigate("queue")}>See all</button>
      </div>
      <div class="picks-grid">
        {#each quickPickTracks as item, idx (item.id + idx)}
          <button
            type="button"
            class="pick-card"
            class:active={currentTrack?.id === item.id}
            onclick={() => onPlayTrackIndex(idx)}
          >
            <img src={item.coverUrl || sonidoLogo} alt={item.title} />
            <div class="pick-meta">
              <strong>{item.title}</strong>
              <span>{item.artist}</span>
            </div>
            <span class="pick-dur">{formatMs(item.durationMs)}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
</section>

<style>
  .home-root {
    display: flex;
    flex-direction: column;
    gap: 22px;
    padding: 4px 2px 24px;
  }

  .mood-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .mood-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.16s ease, color 0.16s ease, border-color 0.16s ease;
  }

  .mood-pill:hover {
    background: var(--bg-card-hover);
    color: var(--text-primary);
  }

  .mood-pill.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .greeting-head h1 {
    margin: 0;
    font-size: 1.95rem;
    font-weight: 700;
    letter-spacing: -0.03em;
    color: var(--text-primary);
  }

  .greeting-head p {
    margin: 4px 0 0;
    font-size: 0.84rem;
    color: var(--text-secondary);
  }

  .hero-glass {
    position: relative;
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 24px;
    padding: 24px 26px;
    border-radius: 26px;
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow);
    overflow: hidden;
  }

  .hero-content {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .hero-badge {
    align-self: flex-start;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: var(--accent-soft);
    border: 1px solid var(--glass-border);
    color: var(--text-secondary);
  }

  .hero-content h2 {
    margin: 0;
    font-size: 1.6rem;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .hero-content p {
    margin: 0;
    font-size: 0.88rem;
    line-height: 1.45;
    color: var(--text-secondary);
    max-width: 540px;
  }

  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 6px;
  }

  .glass-primary-btn {
    border: none;
    border-radius: 999px;
    padding: 10px 20px;
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    box-shadow: var(--glass-shadow-soft);
    transition: transform 0.14s ease, opacity 0.14s ease;
  }

  .glass-primary-btn:hover {
    transform: translateY(-1px);
    opacity: 0.94;
  }

  .glass-secondary-btn {
    border: 1px solid var(--glass-border);
    border-radius: 999px;
    padding: 10px 18px;
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    font-size: 0.84rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease;
  }

  .glass-secondary-btn:hover {
    background: var(--bg-card-hover);
  }

  .hero-art-wrap {
    width: 122px;
    height: 122px;
    border-radius: 20px;
    overflow: hidden;
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
    flex-shrink: 0;
  }

  .hero-art {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .section-block {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .section-head h3 {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .section-sub {
    font-size: 0.78rem;
    color: var(--text-muted);
  }

  .text-link {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
  }

  .text-link:hover {
    color: var(--text-primary);
  }

  .quick-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 12px;
  }

  .glass-tile {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 15px 16px;
    border-radius: 20px;
    background: var(--bg-card);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: background 0.16s ease, transform 0.14s ease, border-color 0.16s ease;
  }

  .glass-tile:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
    transform: translateY(-1px);
  }

  .tile-icon {
    width: 42px;
    height: 42px;
    border-radius: 13px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    flex-shrink: 0;
  }

  .tile-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .tile-copy strong {
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .tile-copy span {
    font-size: 0.75rem;
    color: var(--text-secondary);
  }

  .sound-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .sound-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 9px 16px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .sound-pill:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .picks-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 10px;
  }

  .pick-card {
    display: grid;
    grid-template-columns: 44px 1fr auto;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .pick-card:hover {
    background: var(--bg-card-hover);
  }

  .pick-card.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border-strong);
  }

  .pick-card img {
    width: 44px;
    height: 44px;
    border-radius: 10px;
    object-fit: cover;
  }

  .pick-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .pick-meta strong,
  .pick-meta span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pick-meta strong {
    font-size: 0.84rem;
    font-weight: 600;
  }

  .pick-meta span {
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .pick-dur {
    font-size: 0.72rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 720px) {
    .hero-glass {
      grid-template-columns: 1fr;
    }
    .hero-art-wrap {
      display: none;
    }
  }
</style>
