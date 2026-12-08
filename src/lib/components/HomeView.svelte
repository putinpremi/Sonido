<script lang="ts">
  import ProviderLogo from "./ProviderLogo.svelte";
  import type { PlaylistSummary, SyncedLibraryPayload, TrackInfo } from "../types";

  interface Props {
    queue: TrackInfo[];
    currentTrack: TrackInfo | null;
    sonidoLogo: string;
    lowEndMode: boolean;
    accountsLibrary: SyncedLibraryPayload;
    isRefreshingTaste?: boolean;
    onRefreshTaste?: () => void;
    onPlayTrackIndex: (index: number) => void;
    onPlayTrackItem: (track: TrackInfo) => void;
    onPlayMixTracks: (tracks: TrackInfo[], shuffle?: boolean) => void;
    onOpenSyncedPlaylist: (playlist: PlaylistSummary) => void;
    onNavigate: (tab: "home" | "discover" | "stage" | "queue" | "lyrics" | "settings") => void;
    onAddFiles: () => void;
    onAddFolder: () => void;
    formatMs: (ms: number) => string;
  }

  let {
    queue,
    currentTrack,
    sonidoLogo,
    lowEndMode,
    accountsLibrary,
    isRefreshingTaste = false,
    onRefreshTaste,
    onPlayTrackIndex,
    onPlayTrackItem,
    onPlayMixTracks,
    onOpenSyncedPlaylist,
    onNavigate,
    onAddFiles,
    onAddFolder,
    formatMs,
  }: Props = $props();

  const moods = ["All", "Focus", "Chill", "Late Night", "Hi-Res", "Acoustic"];
  let selectedMood = $state("All");
  let speedDialPage = $state(0);
  let tastePage = $state(0);
  let showAllTaste = $state(false);
  let mixPage = $state(0);
  let showAllMixes = $state(false);

  const SPEED_DIAL_PAGE_SIZE = 12;
  const TASTE_PAGE_SIZE = 12;
  const MIX_PAGE_SIZE = 18;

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

  const quickPickTracks = $derived(queue);
  const syncedPlaylists = $derived(accountsLibrary.playlists);
  const combinedPicks = $derived(accountsLibrary.homePicks.filter(isPlayableSongTrack));
  const tastePicks = $derived((accountsLibrary.tastePicks ?? []).filter(isPlayableSongTrack));

  function isPlayableSongTrack(t: TrackInfo): boolean {
    const tl = t.title.trim().toLowerCase();
    const al = t.artist.trim().toLowerCase();
    if (!tl || al === "youtube music") return false;
    if (
      tl.includes("youtube station") ||
      tl.includes(": the station") ||
      tl.includes("station (live)") ||
      tl.includes("romantic station") ||
      tl.includes("loop tour") ||
      tl.includes("supermix") ||
      tl.includes("replay mix")
    ) {
      return false;
    }
    return true;
  }

  // Speed dial contains ONLY playable songs (no playlists or stations)
  const speedDialAll = $derived.by<TrackInfo[]>(() => {
    const out: TrackInfo[] = [];
    const seen = new Set<string>();
    const pushTrack = (t: TrackInfo) => {
      if (!isPlayableSongTrack(t)) return;
      const title = t.title.trim();
      const key = `${title.toLowerCase()}::${t.artist.trim().toLowerCase()}`;
      if (seen.has(key)) return;
      seen.add(key);
      out.push(t);
    };
    for (const t of combinedPicks) {
      pushTrack(t);
      if (out.length >= 36) break;
    }
    if (out.length < 36) {
      for (const t of tastePicks) {
        pushTrack(t);
        if (out.length >= 36) break;
      }
    }
    if (out.length < 12) {
      for (const t of queue) {
        pushTrack(t);
        if (out.length >= 36) break;
      }
    }
    return out;
  });

  const speedDialPageCount = $derived(Math.max(1, Math.ceil(speedDialAll.length / SPEED_DIAL_PAGE_SIZE)));
  const speedDialVisible = $derived.by(() => {
    const safePage = Math.min(speedDialPage, speedDialPageCount - 1);
    const start = safePage * SPEED_DIAL_PAGE_SIZE;
    return speedDialAll.slice(start, start + SPEED_DIAL_PAGE_SIZE);
  });

  const tastePageCount = $derived(Math.max(1, Math.ceil(tastePicks.length / TASTE_PAGE_SIZE)));
  const tasteVisible = $derived.by(() => {
    if (showAllTaste) return tastePicks;
    const safePage = Math.min(tastePage, tastePageCount - 1);
    const start = safePage * TASTE_PAGE_SIZE;
    return tastePicks.slice(start, start + TASTE_PAGE_SIZE);
  });

  const mixPageCount = $derived(Math.max(1, Math.ceil(combinedPicks.length / MIX_PAGE_SIZE)));
  const mixVisible = $derived.by(() => {
    if (showAllMixes) return combinedPicks;
    const safePage = Math.min(mixPage, mixPageCount - 1);
    const start = safePage * MIX_PAGE_SIZE;
    return combinedPicks.slice(start, start + MIX_PAGE_SIZE);
  });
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

  <!-- YouTube Music-Style Speed Dial (First section, songs only) -->
  {#if speedDialVisible.length > 0}
    <div class="section-block">
      <div class="section-head">
        <h3>Speed dial</h3>
        <div class="section-controls">
          {#if speedDialAll.length > 0}
            <button
              type="button"
              class="section-pill"
              onclick={() => onPlayMixTracks(speedDialAll, true)}
            >
              Shuffle
            </button>
          {/if}
          {#if speedDialPageCount > 1}
            <button
              type="button"
              class="pager-btn"
              disabled={speedDialPage <= 0}
              onclick={() => (speedDialPage = Math.max(0, speedDialPage - 1))}
              aria-label="Previous speed dial page"
            >
              ‹
            </button>
            <button
              type="button"
              class="pager-btn"
              disabled={speedDialPage >= speedDialPageCount - 1}
              onclick={() => (speedDialPage = Math.min(speedDialPageCount - 1, speedDialPage + 1))}
              aria-label="Next speed dial page"
            >
              ›
            </button>
          {/if}
        </div>
      </div>

      <div class="speed-dial-grid">
        {#each speedDialVisible as song, idx (song.id + ":" + idx)}
          <button
            type="button"
            class="dial-card"
            class:active={currentTrack?.id === song.id}
            onclick={() => onPlayTrackItem(song)}
          >
            <img
              src={song.coverUrl || sonidoLogo}
              alt={song.title}
              loading="lazy"
              decoding="async"
              referrerpolicy="no-referrer"
            />
            <div class="dial-scrim"></div>
            <div class="dial-caption">
              <span>{song.title}</span>
            </div>
            <span class="dial-hover-play" aria-hidden="true">▶</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Randomized Recommendations Based on User Taste -->
  {#if tasteVisible.length > 0}
    <div class="section-block">
      <div class="section-head">
        <h3>Recommended for your taste</h3>
        <div class="section-controls">
          {#if onRefreshTaste}
            <button
              type="button"
              class="section-pill"
              disabled={isRefreshingTaste}
              onclick={onRefreshTaste}
            >
              {isRefreshingTaste ? "Refreshing..." : "Refresh"}
            </button>
          {/if}
          <button
            type="button"
            class="section-pill"
            onclick={() => onPlayMixTracks(tastePicks, true)}
          >
            Shuffle
          </button>
          <button
            type="button"
            class="section-pill"
            onclick={() => onPlayMixTracks(tastePicks, false)}
          >
            Play all
          </button>
          <button
            type="button"
            class="section-pill"
            onclick={() => (showAllTaste = !showAllTaste)}
          >
            {showAllTaste ? "Paged" : `All (${tastePicks.length})`}
          </button>
          {#if !showAllTaste && tastePageCount > 1}
            <button
              type="button"
              class="pager-btn"
              disabled={tastePage <= 0}
              onclick={() => (tastePage = Math.max(0, tastePage - 1))}
              aria-label="Previous taste recommendations page"
            >
              ‹
            </button>
            <button
              type="button"
              class="pager-btn"
              disabled={tastePage >= tastePageCount - 1}
              onclick={() => (tastePage = Math.min(tastePageCount - 1, tastePage + 1))}
              aria-label="Next taste recommendations page"
            >
              ›
            </button>
          {/if}
        </div>
      </div>

      <div class="picks-grid">
        {#each tasteVisible as item, idx (item.id + idx)}
          <button
            type="button"
            class="pick-card"
            class:active={currentTrack?.id === item.id}
            onclick={() => onPlayTrackItem(item)}
          >
            <img
              src={item.coverUrl || sonidoLogo}
              alt={item.title}
              loading="lazy"
              decoding="async"
              referrerpolicy="no-referrer"
            />
            <div class="pick-meta">
              <strong>{item.title}</strong>
              <span>{item.artist}</span>
            </div>
            <span class="pick-dur">{item.durationMs > 0 ? formatMs(item.durationMs) : "Play"}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Spotify-Style Jump Back In / Playlists Grid -->
  {#if syncedPlaylists.length > 0}
    <div class="section-block">
      <div class="section-head">
        <h3>Jump back in</h3>
        <button type="button" class="text-link" onclick={() => onNavigate("queue")}>Open Library</button>
      </div>
      <div class="jump-grid">
        {#each syncedPlaylists as pl (pl.provider + ":" + pl.id)}
          <button
            type="button"
            class="jump-card"
            onclick={() => onOpenSyncedPlaylist(pl)}
          >
            <img
              src={pl.coverUrl || sonidoLogo}
              alt={pl.title}
              loading="lazy"
              decoding="async"
              referrerpolicy="no-referrer"
            />
            <div class="jump-meta">
              <strong>{pl.title}</strong>
              <span>{pl.trackCount > 0 ? `${pl.trackCount} tracks` : (pl.subtitle ?? "Playlist")}</span>
            </div>
            <span class="jump-play" aria-hidden="true">▶</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Combined Song Mixes & Recommendations (Spotify + YouTube Music blended) -->
  {#if mixVisible.length > 0}
    <div class="section-block">
      <div class="section-head">
        <h3>Song mixes &amp; recommendations</h3>
        <div class="section-controls">
          <button
            type="button"
            class="section-pill"
            onclick={() => onPlayMixTracks(combinedPicks, false)}
          >
            Play all
          </button>
          <button
            type="button"
            class="section-pill"
            onclick={() => (showAllMixes = !showAllMixes)}
          >
            {showAllMixes ? "Paged" : `All (${combinedPicks.length})`}
          </button>
          {#if !showAllMixes && mixPageCount > 1}
            <button
              type="button"
              class="pager-btn"
              disabled={mixPage <= 0}
              onclick={() => (mixPage = Math.max(0, mixPage - 1))}
              aria-label="Previous mixes page"
            >
              ‹
            </button>
            <button
              type="button"
              class="pager-btn"
              disabled={mixPage >= mixPageCount - 1}
              onclick={() => (mixPage = Math.min(mixPageCount - 1, mixPage + 1))}
              aria-label="Next mixes page"
            >
              ›
            </button>
          {/if}
        </div>
      </div>

      <div class="picks-grid">
        {#each mixVisible as item, idx (item.id + idx)}
          <button
            type="button"
            class="pick-card"
            class:active={currentTrack?.id === item.id}
            onclick={() => onPlayTrackItem(item)}
          >
            <img
              src={item.coverUrl || sonidoLogo}
              alt={item.title}
              loading="lazy"
              decoding="async"
              referrerpolicy="no-referrer"
            />
            <div class="pick-meta">
              <strong>{item.title}</strong>
              <span>{item.artist}</span>
            </div>
            <span class="pick-dur">{item.durationMs > 0 ? formatMs(item.durationMs) : "Play"}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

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
      <button type="button" class="sound-pill brand-pill" onclick={() => onNavigate("settings")}>
        {#if accountsLibrary.accounts.youtubeMusic.connected}
          <ProviderLogo provider="ytm" size={14} />
        {/if}
        {#if accountsLibrary.accounts.spotify.connected || syncedPlaylists.some((p) => p.provider === "spotify")}
          <ProviderLogo provider="spotify" size={14} />
        {/if}
        {#if accountsLibrary.accounts.youtubeMusic.connected || accountsLibrary.accounts.spotify.connected || syncedPlaylists.some((p) => p.provider === "spotify")}
          <span>Manage Accounts</span>
        {:else}
          <span>+ Connect YTM / Spotify</span>
        {/if}
      </button>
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
            <img src={item.coverUrl || sonidoLogo} alt={item.title} loading="lazy" decoding="async" />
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
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.16s cubic-bezier(0.22, 1, 0.36, 1), color 0.16s ease, border-color 0.16s ease;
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

  .section-block {
    display: flex;
    flex-direction: column;
    gap: 12px;
    contain: layout style;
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
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    contain: layout paint style;
    transition: background 0.16s cubic-bezier(0.22, 1, 0.36, 1), transform 0.16s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.16s ease;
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
    color: var(--text-primary);
    border-radius: 999px;
    padding: 9px 16px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.15s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.15s ease;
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
    contain: layout paint style;
    transition: background 0.15s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.15s ease;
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

  .brand-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .section-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .section-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 5px 12px;
    font-size: 0.74rem;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .section-pill:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .section-pill:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .pager-btn {
    width: 28px;
    height: 28px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    display: grid;
    place-items: center;
    font-size: 1rem;
    line-height: 1;
    cursor: pointer;
    transition: background 0.14s ease, opacity 0.14s ease;
  }

  .pager-btn:hover:not(:disabled) {
    background: var(--bg-card-hover);
  }

  .pager-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  /* Spotify-style Jump Back In quick mix cards */
  .jump-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px;
  }

  .jump-card {
    display: grid;
    grid-template-columns: 56px 1fr auto;
    align-items: center;
    gap: 12px;
    padding: 0 12px 0 0;
    height: 56px;
    border-radius: 14px;
    overflow: hidden;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    contain: layout paint style;
    transition: background 0.16s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.16s ease;
  }

  .jump-card:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .jump-card img {
    width: 56px;
    height: 56px;
    object-fit: cover;
    display: block;
  }

  .jump-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .jump-meta strong,
  .jump-meta span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .jump-meta strong {
    font-size: 0.84rem;
    font-weight: 600;
  }

  .jump-meta span {
    font-size: 0.72rem;
    color: var(--text-secondary);
  }

  .jump-play {
    width: 28px;
    height: 28px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: 0.68rem;
    opacity: 0;
    transform: scale(0.9);
    transition: opacity 0.16s ease, transform 0.16s ease;
  }

  .jump-card:hover .jump-play {
    opacity: 1;
    transform: scale(1);
  }

  /* YouTube Music-style Speed Dial square artwork tiles */
  .speed-dial-grid {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 12px;
  }

  @media (max-width: 1180px) {
    .speed-dial-grid {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }

  @media (max-width: 780px) {
    .speed-dial-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }

  .dial-card {
    position: relative;
    aspect-ratio: 1 / 1;
    border-radius: 16px;
    overflow: hidden;
    padding: 0;
    border: 1px solid var(--glass-border);
    background: var(--bg-card);
    cursor: pointer;
    text-align: left;
    contain: layout paint style;
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1), border-color 0.18s ease;
  }

  .dial-card:hover {
    transform: translate3d(0, -2px, 0);
    border-color: var(--glass-border-strong);
  }

  .dial-card.active {
    border-color: var(--accent);
  }

  .dial-card img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .dial-scrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(to top, rgba(0, 0, 0, 0.84) 0%, rgba(0, 0, 0, 0.25) 45%, transparent 100%);
    pointer-events: none;
  }

  .dial-caption {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    color: #ffffff;
    font-size: 0.78rem;
    font-weight: 600;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.7);
  }

  .dial-caption span:first-child {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dial-hover-play {
    position: absolute;
    top: 10px;
    right: 10px;
    width: 30px;
    height: 30px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    background: rgba(18, 18, 22, 0.86);
    color: #ffffff;
    font-size: 0.72rem;
    opacity: 0;
    transform: scale(0.88);
    transition: opacity 0.16s cubic-bezier(0.22, 1, 0.36, 1), transform 0.16s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .dial-card:hover .dial-hover-play {
    opacity: 1;
    transform: scale(1);
  }

  .pick-dur {
    font-size: 0.72rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
