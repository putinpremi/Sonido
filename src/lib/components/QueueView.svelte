<script lang="ts">
  import ProviderLogo from "./ProviderLogo.svelte";
  import type { RepeatMode } from "../playbackOrder";
  import type {
    ColorPalette,
    DownloadedTrackItem,
    PlaylistSummary,
    SyncedLibraryPayload,
    TrackInfo,
  } from "../types";

  interface Props {
    queue: TrackInfo[];
    currentTrack: TrackInfo | null;
    isPlaying: boolean;
    shuffleEnabled: boolean;
    repeatMode: RepeatMode;
    autoQueueEnabled: boolean;
    isFetchingAutoQueue: boolean;
    sonidoLogo: string;
    palette: ColorPalette;
    accountsLibrary: SyncedLibraryPayload;
    downloadedTracks: DownloadedTrackItem[];
    downloadingIds: string[];
    activeSourceTab?: "queue" | "ytm" | "spotify" | "downloaded";
    selectedPlaylist: PlaylistSummary | null;
    playlistTracks: TrackInfo[];
    isLoadingPlaylist: boolean;
    onSelectSourceTab: (tab: "queue" | "ytm" | "spotify" | "downloaded") => void;
    onOpenPlaylist: (pl: PlaylistSummary) => void;
    onClosePlaylist: () => void;
    onPlayPlaylistTracks: (tracks: TrackInfo[], shuffle?: boolean) => void;
    onQueuePlaylistTracks: (tracks: TrackInfo[]) => void;
    onDownloadTrack: (track: TrackInfo) => Promise<void>;
    onDownloadPlaylist: (tracks: TrackInfo[]) => Promise<void>;
    onRemoveDownload: (key: string) => Promise<void>;
    onClearDownloads: () => void;
    onPlayTrackItem: (track: TrackInfo) => void;
    onPlayIndex: (index: number) => void;
    onToggleShuffle: () => void;
    onCycleRepeat: () => void;
    onToggleAutoQueue: () => void;
    onAddFiles: () => void;
    onAddFolder: () => void;
    onOpenSettings: () => void;
    onImportSpotifyLink: (url: string) => Promise<void>;
    formatMs: (ms: number) => string;
    formatBytes: (bytes: number) => string;
  }

  let {
    queue,
    currentTrack,
    isPlaying,
    shuffleEnabled,
    repeatMode,
    autoQueueEnabled,
    isFetchingAutoQueue,
    sonidoLogo,
    accountsLibrary,
    downloadedTracks,
    downloadingIds,
    activeSourceTab = "queue",
    selectedPlaylist,
    playlistTracks,
    isLoadingPlaylist,
    onSelectSourceTab,
    onOpenPlaylist,
    onClosePlaylist,
    onPlayPlaylistTracks,
    onQueuePlaylistTracks,
    onDownloadTrack,
    onDownloadPlaylist,
    onRemoveDownload,
    onClearDownloads,
    onPlayTrackItem,
    onPlayIndex,
    onToggleShuffle,
    onCycleRepeat,
    onToggleAutoQueue,
    onAddFiles,
    onAddFolder,
    onOpenSettings,
    onImportSpotifyLink,
    formatMs,
    formatBytes,
  }: Props = $props();

  let sortMode = $state<"added" | "title">("added");
  let spotifyUrlInput = $state("");
  let spotifyImportError = $state<string | null>(null);
  let isImportingSpotify = $state(false);

  async function submitSpotifyImport() {
    if (!spotifyUrlInput.trim()) return;
    spotifyImportError = null;
    isImportingSpotify = true;
    try {
      await onImportSpotifyLink(spotifyUrlInput.trim());
      spotifyUrlInput = "";
    } catch (e) {
      spotifyImportError = String(e);
    } finally {
      isImportingSpotify = false;
    }
  }

  const ytmPlaylists = $derived(accountsLibrary.playlists.filter((p) => p.provider === "ytm"));
  const spotifyPlaylists = $derived(
    accountsLibrary.playlists.filter((p) => p.provider === "spotify"),
  );
  const visiblePlaylists = $derived(
    activeSourceTab === "spotify" ? spotifyPlaylists : ytmPlaylists,
  );

  const sortedItems = $derived.by(() => {
    const mapped = queue.map((song, originalIndex) => ({ song, originalIndex }));
    if (sortMode === "title") {
      return [...mapped].sort((a, b) => a.song.title.localeCompare(b.song.title));
    }
    return mapped;
  });

  const heroArt = $derived(currentTrack?.coverUrl || queue[0]?.coverUrl || sonidoLogo);

  function handleHeroShuffle() {
    if (queue.length === 0) {
      onAddFiles();
      return;
    }
    onToggleShuffle();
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
        <button
          type="button"
          class="glass-icon-btn"
          class:active={shuffleEnabled}
          aria-pressed={shuffleEnabled}
          onclick={handleHeroShuffle}
          title={shuffleEnabled ? "Shuffle: On" : "Shuffle: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>

        <button
          type="button"
          class="glass-icon-btn repeat-btn"
          class:active={repeatMode !== "off"}
          aria-label={`Repeat: ${repeatMode}`}
          onclick={onCycleRepeat}
          title={repeatMode === "one" ? "Repeat: One" : repeatMode === "all" ? "Repeat: All" : "Repeat: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9">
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
          class="glass-icon-btn"
          class:active={autoQueueEnabled}
          aria-pressed={autoQueueEnabled}
          onclick={onToggleAutoQueue}
          title={autoQueueEnabled ? "Auto-Add YTM & Spotify Songs: On" : "Auto-Add YTM & Spotify Songs: Off"}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9">
            <path d="M18.178 8c5.096 0 5.096 8 0 8-5.095 0-7.133-8-12.739-8-4.585 0-4.585 8 0 8 5.606 0 7.644-8 12.74-8z" stroke-linecap="round" stroke-linejoin="round" />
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

  <!-- Source Switcher: Active Queue / YouTube Music / Spotify / Downloaded -->
  <div class="library-tabs">
    <button
      type="button"
      class="lib-tab"
      class:active={activeSourceTab === "queue"}
      onclick={() => onSelectSourceTab("queue")}
    >
      Active Queue ({queue.length})
    </button>
    <button
      type="button"
      class="lib-tab"
      class:active={activeSourceTab === "ytm"}
      onclick={() => onSelectSourceTab("ytm")}
    >
      <ProviderLogo provider="ytm" size={14} />
      <span>YouTube Music {accountsLibrary.accounts.youtubeMusic.connected ? `(${ytmPlaylists.length})` : ""}</span>
    </button>
    <button
      type="button"
      class="lib-tab"
      class:active={activeSourceTab === "spotify"}
      onclick={() => onSelectSourceTab("spotify")}
    >
      <ProviderLogo provider="spotify" size={14} />
      <span>Spotify {accountsLibrary.accounts.spotify.connected || spotifyPlaylists.length > 0 ? `(${spotifyPlaylists.length})` : ""}</span>
    </button>
    <button
      type="button"
      class="lib-tab"
      class:active={activeSourceTab === "downloaded"}
      onclick={() => onSelectSourceTab("downloaded")}
    >
      <span>Downloaded ({downloadedTracks.length})</span>
    </button>
  </div>

  {#if activeSourceTab === "queue"}
    <!-- Sort Toolbar -->
    <div class="queue-toolbar">
      <button
        type="button"
        class="sort-pill"
        onclick={() => (sortMode = sortMode === "added" ? "title" : "added")}
      >
        {sortMode === "added" ? "Order added ↑" : "Title A–Z ↑"}
      </button>

      <span class="count-label">
        {#if isFetchingAutoQueue}
          Adding similar songs… ·
        {/if}
        {queue.length} {queue.length === 1 ? "Track" : "Tracks"}
      </span>
    </div>

    <!-- Track List -->
    {#if sortedItems.length === 0}
      <div class="empty-glass">
        <h3>Your queue is empty</h3>
        <p>Search any song in Discover, open a synced YouTube Music / Spotify playlist, or add local audio files.</p>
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
  {:else if activeSourceTab === "downloaded"}
    {@const totalDlBytes = downloadedTracks.reduce((acc, item) => acc + item.sizeBytes, 0)}
    <div class="playlist-detail-bar">
      <div class="playlist-detail-meta">
        <strong>Downloaded for Offline</strong>
        <span>
          {downloadedTracks.length} {downloadedTracks.length === 1 ? "song" : "songs"} · {formatBytes(totalDlBytes)}
        </span>
      </div>
      <div class="playlist-detail-actions">
        <button
          type="button"
          class="glass-play-btn"
          disabled={downloadedTracks.length === 0}
          onclick={() => onPlayPlaylistTracks(downloadedTracks.map((d) => d.track), false)}
        >
          Play All
        </button>
        <button
          type="button"
          class="glass-outline-btn"
          disabled={downloadedTracks.length === 0}
          onclick={() => onPlayPlaylistTracks(downloadedTracks.map((d) => d.track), true)}
        >
          Shuffle
        </button>
        <button
          type="button"
          class="glass-outline-btn"
          disabled={downloadedTracks.length === 0}
          onclick={onClearDownloads}
        >
          Clear All
        </button>
      </div>
    </div>

    {#if downloadedTracks.length === 0}
      <div class="empty-glass">
        <h3>No downloaded songs yet</h3>
        <p>Songs save here automatically after listening 3 times, or click Download on any song or playlist for instant offline playback.</p>
      </div>
    {:else}
      <div class="track-list">
        {#each downloadedTracks as item (item.key)}
          {@const active = currentTrack?.id === item.track.id}
          <div class="track-row track-row-split" class:active>
            <button
              type="button"
              class="track-row-main"
              onclick={() => onPlayTrackItem(item.track)}
            >
              <img
                class="row-thumb"
                src={item.track.coverUrl || sonidoLogo}
                alt={item.track.title}
                referrerpolicy="no-referrer"
              />
              <div class="row-copy">
                <strong>{item.track.title}</strong>
                <span>{item.track.artist}{item.track.album ? ` · ${item.track.album}` : ""}</span>
              </div>
              <span class="dl-meta-pill">
                {item.playCount > 0 ? `${item.playCount} ${item.playCount === 1 ? "play" : "plays"} · ` : ""}{formatBytes(item.sizeBytes)}
              </span>
              <span class="row-dur">{item.track.durationMs > 0 ? formatMs(item.track.durationMs) : ""}</span>
            </button>
            <button
              type="button"
              class="row-action-btn"
              title="Remove from Downloads"
              aria-label="Remove from Downloads"
              onclick={() => onRemoveDownload(item.key)}
            >
              ✕
            </button>
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    {@const isConnected =
      activeSourceTab === "spotify"
        ? accountsLibrary.accounts.spotify.connected || spotifyPlaylists.length > 0
        : accountsLibrary.accounts.youtubeMusic.connected}
    {#if activeSourceTab === "spotify" && !selectedPlaylist}
      <div class="spotify-import-bar">
        <ProviderLogo provider="spotify" size={18} />
        <input
          type="text"
          class="import-input"
          placeholder="Paste Spotify playlist or album link (https://open.spotify.com/playlist/...)"
          bind:value={spotifyUrlInput}
          onkeydown={(e) => e.key === "Enter" && submitSpotifyImport()}
        />
        <button
          type="button"
          class="glass-outline-btn"
          disabled={isImportingSpotify || !spotifyUrlInput.trim()}
          onclick={submitSpotifyImport}
        >
          {isImportingSpotify ? "Importing..." : "+ Import Link"}
        </button>
      </div>
      {#if spotifyImportError}
        <p class="import-err">{spotifyImportError}</p>
      {/if}
    {/if}
    {#if !isConnected}
      <div class="empty-glass">
        <ProviderLogo provider={activeSourceTab === "spotify" ? "spotify" : "ytm"} size={32} />
        <h3>
          {activeSourceTab === "spotify" ? "Spotify" : "YouTube Music"} is not connected
        </h3>
        <p>
          {activeSourceTab === "spotify"
            ? "Connect Spotify in Settings or paste any Spotify playlist/album link above."
            : "Connect your YouTube Music account in Settings to browse and play your playlists here."}
        </p>
        <div class="empty-actions">
          <button type="button" class="glass-play-btn" onclick={onOpenSettings}>
            Connect Account
          </button>
        </div>
      </div>
    {:else if selectedPlaylist}
      <div class="playlist-detail-bar">
        <button type="button" class="sort-pill" onclick={onClosePlaylist}>← All Playlists</button>
        <div class="playlist-detail-meta">
          <strong>{selectedPlaylist.title}</strong>
          <span>{playlistTracks.length} tracks</span>
        </div>
        <div class="playlist-detail-actions">
          <button
            type="button"
            class="glass-play-btn"
            disabled={isLoadingPlaylist || playlistTracks.length === 0}
            onclick={() => onPlayPlaylistTracks(playlistTracks, false)}
          >
            Play All
          </button>
          <button
            type="button"
            class="glass-outline-btn"
            disabled={isLoadingPlaylist || playlistTracks.length === 0}
            onclick={() => onPlayPlaylistTracks(playlistTracks, true)}
          >
            Shuffle
          </button>
          <button
            type="button"
            class="glass-outline-btn"
            disabled={isLoadingPlaylist || playlistTracks.length === 0}
            onclick={() => onQueuePlaylistTracks(playlistTracks)}
          >
            + Queue
          </button>
          <button
            type="button"
            class="glass-outline-btn"
            disabled={isLoadingPlaylist || playlistTracks.length === 0}
            onclick={() => onDownloadPlaylist(playlistTracks)}
          >
            Download Playlist
          </button>
        </div>
      </div>

      {#if isLoadingPlaylist}
        <div class="empty-glass">
          <h3>Loading playlist tracks...</h3>
          <p>Fetching {selectedPlaylist.title} from {selectedPlaylist.provider === "spotify" ? "Spotify" : "YouTube Music"}.</p>
        </div>
      {:else if playlistTracks.length === 0}
        <div class="empty-glass">
          <h3>No playable tracks found in this playlist</h3>
        </div>
      {:else}
        <div class="track-list">
          {#each playlistTracks as item, idx (item.id + idx)}
            {@const active = currentTrack?.id === item.id}
            {@const isDl = downloadingIds.includes(item.id)}
            <div class="track-row track-row-split" class:active>
              <button
                type="button"
                class="track-row-main"
                onclick={() => onPlayTrackItem(item)}
              >
                <img
                  class="row-thumb"
                  src={item.coverUrl || sonidoLogo}
                  alt={item.title}
                  referrerpolicy="no-referrer"
                />
                <div class="row-copy">
                  <strong>{item.title}</strong>
                  <span>{item.artist}{item.album ? ` · ${item.album}` : ""}</span>
                </div>
                {#if item.cached}
                  <span class="dl-meta-pill">Downloaded</span>
                {/if}
                <span class="row-dur">{formatMs(item.durationMs)}</span>
              </button>
              <button
                type="button"
                class="row-action-btn"
                disabled={isDl || item.cached}
                title={item.cached ? "Downloaded for offline" : isDl ? "Downloading..." : "Download for offline"}
                aria-label={item.cached ? "Downloaded" : "Download song"}
                onclick={() => onDownloadTrack(item)}
              >
                {item.cached ? "✓" : isDl ? "…" : "↓"}
              </button>
            </div>
          {/each}
        </div>
      {/if}
    {:else if visiblePlaylists.length === 0}
      <div class="empty-glass">
        <h3>No synced playlists yet</h3>
        <p>Click Sync Library Now in Settings to pull your playlists.</p>
      </div>
    {:else}
      <div class="playlist-grid">
        {#each visiblePlaylists as pl (pl.provider + ":" + pl.id)}
          <button type="button" class="playlist-card" onclick={() => onOpenPlaylist(pl)}>
            <img src={pl.coverUrl || sonidoLogo} alt={pl.title} referrerpolicy="no-referrer" />
            <div class="playlist-card-meta">
              <strong>{pl.title}</strong>
              <span class="sub-with-logo">
                <ProviderLogo provider={pl.provider} size={13} />
                <span>{pl.subtitle ?? (pl.provider === "spotify" ? "Spotify" : "YouTube Music")}</span>
              </span>
            </div>
            {#if pl.trackCount > 0}
              <span class="row-dur">{pl.trackCount}</span>
            {/if}
          </button>
        {/each}
      </div>
    {/if}
  {/if}
</section>

<style>
  .queue-root {
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 4px 2px 24px;
  }

  .library-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .lib-tab {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 7px 15px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }

  .sub-with-logo {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .spotify-import-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: 16px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
  }

  .import-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.82rem;
    outline: none;
  }

  .import-err {
    margin: 0;
    font-size: 0.76rem;
    color: #ff6b6b;
  }

  .lib-tab.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .playlist-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 12px;
  }

  .playlist-card {
    display: grid;
    grid-template-columns: 52px 1fr auto;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: 18px;
    border: 1px solid var(--glass-border);
    background: var(--bg-card);
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .playlist-card:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .playlist-card img {
    width: 52px;
    height: 52px;
    border-radius: 12px;
    object-fit: cover;
  }

  .playlist-card-meta {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .playlist-card-meta strong,
  .playlist-card-meta span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .playlist-card-meta strong {
    font-size: 0.86rem;
  }

  .playlist-card-meta span {
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .playlist-detail-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
    padding: 12px 16px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
  }

  .playlist-detail-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-right: auto;
  }

  .playlist-detail-meta strong {
    font-size: 0.96rem;
    color: var(--text-primary);
  }

  .playlist-detail-meta span {
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .playlist-detail-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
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
    position: relative;
    width: 38px;
    height: 38px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease, color 0.14s ease;
  }

  .glass-icon-btn:hover {
    background: var(--bg-card-hover);
  }

  .glass-icon-btn.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .repeat-one-badge {
    position: absolute;
    font-size: 0.58rem;
    font-weight: 800;
    line-height: 1;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    pointer-events: none;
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

  .track-row-split {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px 6px 10px;
  }

  .track-row-main {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: 44px 1fr auto auto;
    align-items: center;
    gap: 14px;
    padding: 4px;
    border: none;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .dl-meta-pill {
    font-size: 0.7rem;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--accent-soft);
    border: 1px solid var(--glass-border);
    color: var(--text-secondary);
    white-space: nowrap;
  }

  .row-action-btn {
    width: 30px;
    height: 30px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    display: grid;
    place-items: center;
    font-size: 0.85rem;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .row-action-btn:hover:not(:disabled) {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .row-action-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }
</style>
