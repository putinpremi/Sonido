<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { check } from "@tauri-apps/plugin-updater";
  import sonidoLogo from "./assets/sonido-logo.jpg";
  import SettingsView from "./lib/components/SettingsView.svelte";
  import HomeView from "./lib/components/HomeView.svelte";
  import NowPlayingView from "./lib/components/NowPlayingView.svelte";
  import ProviderLogo from "./lib/components/ProviderLogo.svelte";
  import QueueView from "./lib/components/QueueView.svelte";
  import CinemaStage, { type CinemaTheme } from "./lib/components/CinemaStage.svelte";
  import {
    clearAudioCache,
    connectSpotifyAccount,
    connectSpotifyCookie,
    connectYtmCookies,
    disconnectSpotifyAccount,
    disconnectYtmAccount,
    downloadTrack,
    fetchLyrics,
    getAccountsLibrary,
    getAudioDevices,
    getAutoplayRecommendations,
    getCurrentLyrics,
    getCurrentPalette,
    getDiscordRpcStatus,
    getDownloadedTracks,
    getEqState,
    getGlowConfig,
    getLyricsConfig,
    getMonitors,
    getPlaybackState,
    getPlaylistTracks,
    getResolverStatus,
    importAutoeqText,
    importSpotifyLink,
    openSpotifyLoginWindow,
    openYtmLoginWindow,
    pickAndImportAutoeqFile,
    pickAudioFiles,
    pickAudioFolder,
    playTrack,
    prefetchTrack,
    recordTrackListen,
    refreshTasteRecommendations,
    removeDownloadedTrack,
    scanFiles,
    searchSongs,
    seekTo,
    selectEqPreset,
    setAudioDevice,
    setDiscordRpcConfig,
    setDownloadConfig,
    setEqConfig,
    setGlowConfig,
    setLyricsConfig,
    setPlaying,
    setSpotifyClientId,
    setVolume,
    stopPlayback,
    subscribeAudioFrames,
    syncAccountsLibrary,
    togglePlayPause,
  } from "./lib/playerApi";
  import { findActiveLineIndex, wordSweepProgress } from "./lib/lyricsSync";
  import {
    buildShuffleOrder,
    countUpcomingTracks,
    cycleRepeatMode,
    getNextTrackIndex,
    getPrevTrackIndex,
    normalizeSongKey,
    resolveOrderIndices,
    syncShuffleOrder,
    type RepeatMode,
  } from "./lib/playbackOrder";
  import type {
    AudioDeviceInfo,
    AudioFrame,
    ColorPalette,
    DiscordRpcConfig,
    DiscordRpcStatus,
    DownloadedTrackItem,
    EqConfig,
    EqStateResponse,
    GlowConfig,
    LyricsConfig,
    LyricsTrack,
    MonitorInfo,
    PlaylistSummary,
    ResolverStatus,
    SearchSourceMode,
    SyncedLibraryPayload,
    TrackInfo,
    AppUpdateState,
  } from "./lib/types";

  type NavTab = "home" | "discover" | "stage" | "queue" | "lyrics" | "settings";

  const storedTheme = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_theme_mode") : null;
  const storedLowEnd = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_low_end_mode") : null;
  const storedSidebar = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_sidebar_expanded") : null;
  const storedShuffle = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_shuffle_enabled") : null;
  const storedRepeat = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_repeat_mode") : null;
  const storedAutoQueue = typeof localStorage !== "undefined" ? localStorage.getItem("sonido_auto_queue_enabled") : null;

  let themeMode = $state<"dark" | "light">(storedTheme === "light" ? "light" : "dark");
  let lowEndMode = $state<boolean>(storedLowEnd === "true");
  let sidebarExpanded = $state<boolean>(storedSidebar === "true");
  let shuffleEnabled = $state<boolean>(storedShuffle === "true");
  let repeatMode = $state<RepeatMode>(
    storedRepeat === "all" || storedRepeat === "one" ? storedRepeat : "off",
  );
  let autoQueueEnabled = $state<boolean>(storedAutoQueue !== "false");
  let isFetchingAutoQueue = $state<boolean>(false);
  let shuffleOrder = $state<string[]>([]);

  let queue = $state<TrackInfo[]>([]);
  let searchQuery = $state("");
  let searchResults = $state<TrackInfo[]>([]);
  let isSearching = $state(false);
  let activeTab = $state<NavTab>("home");

  let currentIndex = $state<number>(-1);
  let currentTrack = $state<TrackInfo | null>(null);
  let isPlaying = $state(false);
  let isStopped = $state(false);
  let isBuffering = $state(false);
  let positionMs = $state(0);
  let durationMs = $state(0);
  let volume = $state(0.8);
  let sampleRate = $state(48000);
  let audioQuality = $state<string | null>(null);
  let errorMsg = $state<string | null>(null);
  let isDraggingOver = $state(false);

  const LYRICS_PROVIDERS = [
    { id: "auto", label: "Auto (Best Sync)" },
    { id: "betterlyrics", label: "Apple TTML" },
    { id: "lastwave", label: "LastWave" },
    { id: "lyricsplus", label: "LyricsPlus" },
    { id: "netease", label: "NetEase" },
    { id: "lrclib", label: "LRCLIB" },
    { id: "ytm", label: "YouTube" },
  ] as const;

  let resolverStatus = $state<ResolverStatus | null>(null);
  let discordRpcStatus = $state<DiscordRpcStatus | null>(null);
  let appUpdate = $state<AppUpdateState>({
    currentVersion: "0.1.0",
    phase: "idle",
    availableVersion: null,
    releaseNotes: null,
    progressPct: 0,
    downloadedBytes: 0,
    totalBytes: 0,
    lastCheckedMs: null,
    error: null,
  });
  let showGlowMenu = $state(false);
  let showLyricsMenu = $state(false);
  let showLyricsProviderMenu = $state(false);
  let showAudioMenu = $state(false);
  let audioDevices = $state<AudioDeviceInfo[]>([]);
  let preferredDevice = $state<string | null>(null);
  let glowConfig = $state<GlowConfig>({
    enabled: false,
    intensity: 0.85,
    thickness: 0.38,
    blur: 0.42,
    colorMode: "album",
    customColor1: "#ff3b30",
    customColor2: "#ff9500",
    reactMode: "pulse",
    monitorIndex: 0,
  });
  let lyricsConfig = $state<LyricsConfig>({
    enabled: false,
    fontScale: 1.0,
    opacity: 0.86,
    clickThrough: false,
    offsetMs: 0,
    provider: "auto",
  });
  let lyrics = $state<LyricsTrack | null>(null);
  let romanizeLyrics = $state(false);
  let isLoadingLyrics = $state(false);

  const hasRomanizedLyrics = $derived.by(() =>
    Boolean(lyrics?.lines.some((line) => Boolean(line.romanized))),
  );

  const activeDisplayLyrics = $derived.by<LyricsTrack | null>(() => {
    if (!lyrics || !romanizeLyrics || !hasRomanizedLyrics) return lyrics;
    return {
      ...lyrics,
      lines: lyrics.lines.map((line) => ({
        ...line,
        text: line.romanized ?? line.text,
        words: line.words.map((word) => ({
          ...word,
          text: word.romanized ?? word.text,
        })),
      })),
    };
  });
  let searchSource = $state<SearchSourceMode>("all");
  let isSyncingAccounts = $state(false);
  let isRefreshingTaste = $state(false);
  let isConnectingSpotify = $state(false);
  let librarySourceTab = $state<"queue" | "ytm" | "spotify" | "downloaded">("queue");
  let downloadedTracks = $state<DownloadedTrackItem[]>([]);
  let downloadingIds = $state<string[]>([]);
  let openTrackMenuKey = $state<string | null>(null);
  let selectedPlaylist = $state<PlaylistSummary | null>(null);
  let playlistTracks = $state<TrackInfo[]>([]);
  let isLoadingPlaylist = $state(false);
  let accountsLibrary = $state<SyncedLibraryPayload>({
    accounts: {
      youtubeMusic: {
        connected: false,
        displayName: null,
        handle: null,
        avatarUrl: null,
        playlistCount: 0,
        likedCount: 0,
        lastSyncMs: null,
        lastError: null,
      },
      spotify: {
        connected: false,
        displayName: null,
        handle: null,
        avatarUrl: null,
        playlistCount: 0,
        likedCount: 0,
        lastSyncMs: null,
        lastError: null,
      },
      spotifyClientId: "",
      spotifyRedirectUri: "http://127.0.0.1:43821/callback",
    },
    playlists: [],
    homePicks: [],
    tastePicks: [],
  });
  let eqState = $state<EqStateResponse>({
    config: {
      enabled: true,
      preset: "flat",
      preampDb: 0,
      autoPreamp: true,
      bassShelfDb: 0,
      tiltDb: 0,
      profileName: "Flat Reference (Apple Pure)",
      bands: [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000].map((freqHz) => ({
        enabled: true,
        filterType: "peaking",
        freqHz,
        gainDb: 0,
        q: 1.41,
      })),
    },
    effectivePreampDb: 0,
    curveFreqsHz: [],
    curveGainsDb: [],
  });
  let smoothPosMs = $state(0);
  let lastFramePosMs = 0;
  let lastFramePerf = 0;
  let lastLowEndFramePerf = 0;
  let lyricsScrollEl = $state<HTMLDivElement | null>(null);
  let lastScrolledLine = -1;
  let lyricsRafId = 0;
  let cinemaOpen = $state(false);
  let cinemaTheme = $state<CinemaTheme>("constellation");
  let cinemaFullscreen = $state(false);
  let cinemaClock = $state(true);
  let cinemaOled = $state(false);
  let monitors = $state<MonitorInfo[]>([]);
  let palette = $state<ColorPalette>({
    primary: [0.96, 0.96, 0.97],
    secondary: [0.82, 0.82, 0.84],
    accent: [0.92, 0.92, 0.94],
    glow: [0.92, 0.92, 0.94],
    hexes: ["#f5f5f7", "#d1d1d6", "#aeaeb2", "#8e8e93"],
  });

  // Live FFT metrics from Rust audio engine
  let subBass = $state(0);
  let bass = $state(0);
  let mid = $state(0);
  let high = $state(0);
  let beat = $state(0);
  let spectrum = $state<number[]>(new Array(32).fill(0));

  let isSeeking = false;
  let lastEndedCount = 0;
  let playSeq = 0;
  let autoQueueSeq = 0;
  let autoQueueInFlightSeedId: string | null = null;
  let activeAutoQueuePromise: Promise<number> | null = null;
  const playedHistoryKeys = new Set<string>();
  let listenTrackId: string | null = null;
  let listenAccumMs = 0;
  let listenRecorded = false;
  let listenLastTickPerf = 0;

  $effect(() => {
    document.documentElement.dataset.theme = themeMode;
    try {
      localStorage.setItem("sonido_theme_mode", themeMode);
    } catch {
      // ignore storage errors
    }
  });

  $effect(() => {
    document.documentElement.dataset.lowEnd = lowEndMode ? "true" : "false";
    try {
      localStorage.setItem("sonido_low_end_mode", lowEndMode ? "true" : "false");
    } catch {
      // ignore storage errors
    }
  });

  $effect(() => {
    try {
      localStorage.setItem("sonido_sidebar_expanded", sidebarExpanded ? "true" : "false");
    } catch {
      // ignore storage errors
    }
  });

  $effect(() => {
    try {
      localStorage.setItem("sonido_shuffle_enabled", shuffleEnabled ? "true" : "false");
    } catch {
      // ignore storage errors
    }
  });

  $effect(() => {
    try {
      localStorage.setItem("sonido_repeat_mode", repeatMode);
    } catch {
      // ignore storage errors
    }
  });

  $effect(() => {
    try {
      localStorage.setItem("sonido_auto_queue_enabled", autoQueueEnabled ? "true" : "false");
    } catch {
      // ignore storage errors
    }
  });

  function formatMs(ms: number): string {
    const totalSec = Math.max(0, Math.floor(ms / 1000));
    const min = Math.floor(totalSec / 60);
    const sec = totalSec % 60;
    return `${min}:${sec.toString().padStart(2, "0")}`;
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function coverFor(track: TrackInfo | null): string | null {
    if (!track) return null;
    return track.coverDataUrl ?? track.coverUrl ?? null;
  }

  function closePopovers() {
    showGlowMenu = false;
    showLyricsMenu = false;
    showLyricsProviderMenu = false;
    showAudioMenu = false;
    openTrackMenuKey = null;
  }

  const activeLyricsProviderLabel = $derived.by(
    () => LYRICS_PROVIDERS.find((p) => p.id === (lyricsConfig.provider || "auto"))?.label ?? "Auto (Best Sync)",
  );

  function appendTracks(tracks: TrackInfo[]): number {
    if (tracks.length === 0) return -1;
    const existingIds = new Set(queue.map((t) => t.id));
    const uniqueNew = tracks.filter((t) => !existingIds.has(t.id));
    const firstAddedIndex = queue.length;
    if (uniqueNew.length > 0) {
      queue = [...queue, ...uniqueNew];
      if (shuffleEnabled) {
        shuffleOrder = syncShuffleOrder(
          shuffleOrder,
          queue.map((t) => t.id),
          currentTrack?.id ?? null,
        );
      }
    }
    return uniqueNew.length > 0 ? firstAddedIndex : queue.findIndex((t) => t.id === tracks[0].id);
  }

  function getActivePlaybackOrder(): number[] {
    if (shuffleEnabled && shuffleOrder.length === 0 && queue.length > 0) {
      shuffleOrder = buildShuffleOrder(
        queue.map((t) => t.id),
        currentTrack?.id ?? queue[currentIndex]?.id ?? null,
      );
    }
    return resolveOrderIndices(queue, shuffleEnabled, shuffleOrder);
  }

  function toggleShuffle(startIfIdle = false) {
    const next = !shuffleEnabled;
    shuffleEnabled = next;
    if (next) {
      const anchorId = !isStopped ? (currentTrack?.id ?? queue[currentIndex]?.id ?? null) : null;
      shuffleOrder = buildShuffleOrder(
        queue.map((t) => t.id),
        anchorId,
      );
      if (startIfIdle && queue.length > 0 && (!currentTrack || isStopped)) {
        const order = resolveOrderIndices(queue, true, shuffleOrder);
        if (order.length > 0) {
          void playQueueIndex(order[0]);
        }
      }
    } else {
      shuffleOrder = [];
    }
  }

  function handleCycleRepeat() {
    repeatMode = cycleRepeatMode(repeatMode);
  }

  function prefetchUpcomingIfNeeded(activeIdx: number) {
    if (queue.length <= 1 || repeatMode === "one") return;
    const order = getActivePlaybackOrder();
    const { nextIndex } = getNextTrackIndex({
      queueLength: queue.length,
      currentIndex: activeIdx,
      order,
      repeatMode,
      reason: "auto",
    });
    if (nextIndex !== null && nextIndex !== activeIdx) {
      const nextTrack = queue[nextIndex];
      if (nextTrack && nextTrack.source !== "local" && !nextTrack.isDemo && !nextTrack.cached) {
        prefetchTrack(nextTrack).catch(() => {});
      }
    }
  }

  async function ensureAutoplayQueue(
    seedTrack: TrackInfo,
    desiredBatch = 5,
    awaitExisting = false,
  ): Promise<number> {
    if (!autoQueueEnabled || seedTrack.isDemo) return 0;

    if (activeAutoQueuePromise) {
      if (awaitExisting || autoQueueInFlightSeedId === seedTrack.id) {
        return awaitExisting ? activeAutoQueuePromise : 0;
      }
    }

    const seq = ++autoQueueSeq;
    autoQueueInFlightSeedId = seedTrack.id;
    isFetchingAutoQueue = true;

    const task = (async () => {
      try {
        const excludeIds = Array.from(
          new Set(
            queue.flatMap((t) => (t.sourceId ? [t.id, t.sourceId] : [t.id])),
          ),
        );
        const excludeKeys = Array.from(
          new Set([
            ...Array.from(playedHistoryKeys),
            ...queue.map((t) => normalizeSongKey(t.title, t.artist)),
          ]),
        );
        const recs = await getAutoplayRecommendations(
          seedTrack,
          excludeIds,
          excludeKeys,
          desiredBatch,
        );
        if (seq !== autoQueueSeq || !autoQueueEnabled || recs.length === 0) {
          return 0;
        }
        const beforeLen = queue.length;
        appendTracks(recs);
        const added = Math.max(0, queue.length - beforeLen);
        if (added > 0 && currentIndex >= 0 && !isStopped) {
          prefetchUpcomingIfNeeded(currentIndex);
        }
        return added;
      } catch {
        return 0;
      } finally {
        if (seq === autoQueueSeq) {
          isFetchingAutoQueue = false;
          autoQueueInFlightSeedId = null;
          activeAutoQueuePromise = null;
        }
      }
    })();

    activeAutoQueuePromise = task;
    return task;
  }

  function maybeTopUpAutoplay(activeIdx: number, track: TrackInfo) {
    if (!autoQueueEnabled || track.isDemo || activeIdx < 0) return;
    const order = getActivePlaybackOrder();
    const upcoming = countUpcomingTracks(order, activeIdx);
    if (upcoming >= 5) return;
    const batch = upcoming === 0 ? 5 : Math.max(2, 5 - upcoming);
    void ensureAutoplayQueue(track, batch, false);
  }

  function toggleAutoQueue() {
    const next = !autoQueueEnabled;
    autoQueueEnabled = next;
    if (next && currentTrack && !isStopped && !currentTrack.isDemo && currentIndex >= 0) {
      maybeTopUpAutoplay(currentIndex, currentTrack);
    } else if (!next) {
      autoQueueSeq += 1;
      isFetchingAutoQueue = false;
      autoQueueInFlightSeedId = null;
      activeAutoQueuePromise = null;
    }
  }

  async function refreshDownloadsState() {
    try {
      const [status, list] = await Promise.all([getResolverStatus(), getDownloadedTracks()]);
      resolverStatus = status;
      downloadedTracks = list;
      const dlTrackIds = new Set(list.map((d) => d.track.id));
      const dlKeys = new Set(list.map((d) => d.key));
      const isDl = (t: TrackInfo) =>
        t.source === "local" ||
        t.isDemo ||
        dlTrackIds.has(t.id) ||
        (!!t.sourceId && dlKeys.has(t.sourceId));
      queue = queue.map((t) => (t.source === "local" || t.isDemo ? t : { ...t, cached: isDl(t) }));
      searchResults = searchResults.map((t) => ({ ...t, cached: isDl(t) }));
      if (playlistTracks.length > 0) {
        playlistTracks = playlistTracks.map((t) => ({ ...t, cached: isDl(t) }));
      }
      if (currentTrack && currentTrack.source !== "local" && !currentTrack.isDemo) {
        currentTrack = { ...currentTrack, cached: isDl(currentTrack) };
      }
    } catch {
      // Ignore non-fatal refresh error
    }
  }

  async function refreshResolverStatus() {
    try {
      resolverStatus = await getResolverStatus();
    } catch {
      // Ignore non-fatal status check
    }
  }

  async function playQueueIndex(idx: number) {
    if (idx < 0 || idx >= queue.length) return;
    const seq = ++playSeq;
    errorMsg = null;
    const track = queue[idx];
    playedHistoryKeys.add(normalizeSongKey(track.title, track.artist));
    listenTrackId = track.id;
    listenAccumMs = 0;
    listenRecorded = false;
    listenLastTickPerf = performance.now();
    currentIndex = idx;
    currentTrack = track;
    isPlaying = false;
    isStopped = false;
    positionMs = 0;
    durationMs = track.durationMs;
    isBuffering = track.source !== "local" && !track.isDemo && !track.cached;
    try {
      const snap = await playTrack(track);
      if (seq !== playSeq) return;
      applySnapshot(snap);
      refreshResolverStatus();

      prefetchUpcomingIfNeeded(idx);
      maybeTopUpAutoplay(idx, track);
    } catch (e) {
      if (seq === playSeq) {
        errorMsg = String(e);
      }
    } finally {
      if (seq === playSeq) {
        isBuffering = false;
      }
    }
  }

  async function handlePlaySearchResult(track: TrackInfo) {
    const idx = appendTracks([track]);
    if (idx >= 0) {
      await playQueueIndex(idx);
    }
  }

  function handleQueueSearchResult(track: TrackInfo) {
    appendTracks([track]);
  }

  function handlePlayNextTrack(track: TrackInfo) {
    const existingIdx = queue.findIndex((t) => t.id === track.id);
    if (currentIndex < 0 || queue.length === 0) {
      appendTracks([track]);
      return;
    }
    if (existingIdx === currentIndex) return;
    const nextList = [...queue];
    let targetIdx = currentIndex + 1;
    if (existingIdx >= 0) {
      nextList.splice(existingIdx, 1);
      if (existingIdx < targetIdx) {
        targetIdx = Math.max(0, targetIdx - 1);
      }
    }
    nextList.splice(targetIdx, 0, track);
    queue = nextList;
    if (shuffleEnabled) {
      shuffleOrder = syncShuffleOrder(
        shuffleOrder,
        queue.map((t) => t.id),
        currentTrack?.id ?? null,
        track.id,
      );
    }
  }

  async function handleDownloadTrack(track: TrackInfo) {
    if (track.cached || track.isDemo || track.source === "local") return;
    if (downloadingIds.includes(track.id)) return;
    downloadingIds = [...downloadingIds, track.id];
    try {
      await downloadTrack(track);
      await refreshDownloadsState();
    } catch (e) {
      errorMsg = String(e);
    } finally {
      downloadingIds = downloadingIds.filter((id) => id !== track.id);
    }
  }

  async function handleDownloadPlaylist(tracks: TrackInfo[]) {
    for (const t of tracks) {
      if (!t.cached && !t.isDemo && t.source !== "local") {
        await handleDownloadTrack(t);
      }
    }
  }

  async function handleRemoveDownloaded(key: string) {
    try {
      resolverStatus = await removeDownloadedTrack(key);
      await refreshDownloadsState();
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleSetDownloadConfig(maxBytes?: number, autoCachePlays?: number) {
    try {
      resolverStatus = await setDownloadConfig(maxBytes, autoCachePlays);
      await refreshDownloadsState();
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function refreshDiscordRpcStatus() {
    try {
      discordRpcStatus = await getDiscordRpcStatus();
    } catch {
      // Ignore non-fatal status check
    }
  }

  async function handleSetDiscordRpcConfig(config: DiscordRpcConfig) {
    try {
      discordRpcStatus = await setDiscordRpcConfig(config);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleSearchSubmit(e?: Event) {
    e?.preventDefault();
    const q = searchQuery.trim();
    if (!q) return;
    errorMsg = null;
    isSearching = true;
    activeTab = "discover";
    closePopovers();
    try {
      const effectiveSource =
        accountsLibrary.accounts.spotify.connected ? searchSource : "ytm";
      searchResults = await searchSongs(q, effectiveSource);
    } catch (err) {
      errorMsg = String(err);
    } finally {
      isSearching = false;
    }
  }

  async function handleOpenSyncedPlaylist(pl: PlaylistSummary) {
    librarySourceTab = pl.provider;
    activeTab = "queue";
    selectedPlaylist = pl;
    playlistTracks = [];
    isLoadingPlaylist = true;
    errorMsg = null;
    try {
      playlistTracks = await getPlaylistTracks(pl.provider, pl.id);
    } catch (e) {
      errorMsg = String(e);
    } finally {
      isLoadingPlaylist = false;
    }
  }

  async function handlePlayPlaylistTracks(tracks: TrackInfo[], shuffle = false) {
    if (tracks.length === 0) return;
    let ordered = [...tracks];
    if (shuffle) {
      for (let i = ordered.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [ordered[i], ordered[j]] = [ordered[j], ordered[i]];
      }
    }
    const startIdx = appendTracks(ordered);
    if (shuffle) {
      shuffleEnabled = true;
      shuffleOrder = buildShuffleOrder(
        queue.map((t) => t.id),
        startIdx >= 0 ? queue[startIdx]?.id ?? null : null,
      );
    }
    if (startIdx >= 0) {
      await playQueueIndex(startIdx);
    }
  }

  function handleQueuePlaylistTracks(tracks: TrackInfo[]) {
    appendTracks(tracks);
    librarySourceTab = "queue";
  }

  async function handleSyncAccounts() {
    isSyncingAccounts = true;
    try {
      accountsLibrary = await syncAccountsLibrary();
    } catch (e) {
      errorMsg = String(e);
    } finally {
      isSyncingAccounts = false;
    }
  }

  async function handleRefreshTaste() {
    isRefreshingTaste = true;
    try {
      accountsLibrary = await refreshTasteRecommendations();
    } catch (e) {
      errorMsg = String(e);
    } finally {
      isRefreshingTaste = false;
    }
  }

  async function handleSaveSpotifyClientId(clientId: string) {
    accountsLibrary = await setSpotifyClientId(clientId);
  }

  async function handleConnectSpotify(clientId: string) {
    isConnectingSpotify = true;
    try {
      accountsLibrary = await connectSpotifyAccount(clientId);
    } finally {
      isConnectingSpotify = false;
    }
  }

  async function handleOpenSpotifyLogin() {
    await openSpotifyLoginWindow();
  }

  async function handleConnectSpotifyCookie(cookies: string) {
    accountsLibrary = await connectSpotifyCookie(cookies);
  }

  async function handleImportSpotifyLink(url: string) {
    accountsLibrary = await importSpotifyLink(url);
  }

  async function handleDisconnectSpotify() {
    accountsLibrary = await disconnectSpotifyAccount();
    if (librarySourceTab === "spotify") {
      librarySourceTab = "queue";
      selectedPlaylist = null;
      playlistTracks = [];
    }
  }

  async function handleOpenYtmLogin() {
    await openYtmLoginWindow();
  }

  async function handleConnectYtmCookies(cookies: string) {
    accountsLibrary = await connectYtmCookies(cookies);
  }

  async function handleDisconnectYtm() {
    accountsLibrary = await disconnectYtmAccount();
    if (librarySourceTab === "ytm") {
      librarySourceTab = "queue";
      selectedPlaylist = null;
      playlistTracks = [];
    }
  }

  function applySnapshot(snap: Awaited<ReturnType<typeof getPlaybackState>>) {
    isPlaying = snap.isPlaying;
    if (!isSeeking) {
      positionMs = snap.positionMs;
    }
    durationMs = snap.durationMs;
    volume = snap.volume;
    sampleRate = snap.sampleRate;
    audioQuality = snap.audioQuality;
    if (snap.currentTrack) {
      const fresh = snap.currentTrack;
      currentTrack = fresh;
      const matchedIdx = queue.findIndex((t) => t.id === fresh.id);
      if (matchedIdx >= 0) {
        currentIndex = matchedIdx;
        if (fresh.coverUrl && queue[matchedIdx].coverUrl !== fresh.coverUrl) {
          queue = queue.map((t, idx) => (idx === matchedIdx ? { ...t, coverUrl: fresh.coverUrl } : t));
        }
      }
    }
  }

  async function handleAddFiles() {
    errorMsg = null;
    try {
      const tracks = await pickAudioFiles();
      const idx = appendTracks(tracks);
      if (idx >= 0 && currentTrack === null) {
        await playQueueIndex(idx);
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleAddFolder() {
    errorMsg = null;
    try {
      const tracks = await pickAudioFolder();
      const idx = appendTracks(tracks);
      if (idx >= 0 && currentTrack === null) {
        await playQueueIndex(idx);
      }
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function playStarterTrackOrDiscover() {
    if (queue.length > 0) {
      const idx = currentIndex >= 0 && currentIndex < queue.length ? currentIndex : 0;
      await playQueueIndex(idx);
      return;
    }
    const starter =
      accountsLibrary.homePicks[0] ??
      accountsLibrary.tastePicks[0] ??
      downloadedTracks[0]?.track ??
      null;
    if (starter) {
      await handlePlaySearchResult(starter);
      return;
    }
    activeTab = "discover";
  }

  async function handleTogglePlay() {
    if (isBuffering) return;
    if (!currentTrack || isStopped) {
      await playStarterTrackOrDiscover();
      return;
    }
    const snap = await togglePlayPause();
    if (!snap.hasSource) {
      await playStarterTrackOrDiscover();
      return;
    }
    applySnapshot(snap);
  }

  async function handlePrev() {
    if (queue.length === 0) return;
    if (positionMs > 3000) {
      const snap = await seekTo(0);
      applySnapshot(snap);
      return;
    }
    const order = getActivePlaybackOrder();
    const prevIdx = getPrevTrackIndex(order, currentIndex);
    if (prevIdx !== null) {
      await playQueueIndex(prevIdx);
    }
  }

  async function advanceQueue(reason: "auto" | "manual") {
    if (queue.length === 0) return;
    let order = getActivePlaybackOrder();
    let { nextIndex, wrapPass } = getNextTrackIndex({
      queueLength: queue.length,
      currentIndex,
      order,
      repeatMode,
      reason,
    });

    if (nextIndex === null && reason === "auto" && autoQueueEnabled) {
      const seed = queue[currentIndex] ?? currentTrack;
      if (seed && !seed.isDemo) {
        const added = await ensureAutoplayQueue(seed, 5, true);
        if (added > 0) {
          order = getActivePlaybackOrder();
          const retry = getNextTrackIndex({
            queueLength: queue.length,
            currentIndex,
            order,
            repeatMode,
            reason,
          });
          nextIndex = retry.nextIndex;
          wrapPass = retry.wrapPass;
        }
      }
    }

    if (nextIndex === null) {
      isStopped = true;
      isPlaying = false;
      return;
    }

    let targetIndex = nextIndex;
    if (wrapPass && shuffleEnabled && queue.length > 1) {
      const finishedId = queue[currentIndex]?.id ?? currentTrack?.id ?? null;
      shuffleOrder = buildShuffleOrder(
        queue.map((t) => t.id),
        null,
        finishedId,
      );
      order = resolveOrderIndices(queue, true, shuffleOrder);
      targetIndex = order[0] ?? nextIndex;
    }

    await playQueueIndex(targetIndex);
  }

  async function handleNext() {
    await advanceQueue("manual");
  }

  async function handleStop() {
    isStopped = true;
    const snap = await stopPlayback();
    applySnapshot(snap);
    positionMs = 0;
  }

  async function handleVolumeInput(e: Event) {
    const val = Number((e.target as HTMLInputElement).value);
    volume = val;
    await setVolume(val);
  }

  function handleSeekInput(e: Event) {
    isSeeking = true;
    positionMs = Number((e.target as HTMLInputElement).value);
  }

  async function handleSeekCommit(e: Event) {
    const target = Number((e.target as HTMLInputElement).value);
    isSeeking = false;
    const snap = await seekTo(target);
    applySnapshot(snap);
  }

  async function handleSeekCommitMs(targetMs: number) {
    isSeeking = false;
    positionMs = targetMs;
    const snap = await seekTo(targetMs);
    applySnapshot(snap);
  }

  async function refreshAudioDevices() {
    try {
      audioDevices = await getAudioDevices();
    } catch {
      // Ignore non-fatal
    }
  }

  async function selectAudioDevice(name: string | null) {
    preferredDevice = name;
    try {
      audioDevices = await setAudioDevice(name);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function updateGlow(patch: Partial<GlowConfig>) {
    const next: GlowConfig = { ...glowConfig, ...patch };
    glowConfig = next;
    try {
      glowConfig = await setGlowConfig(next);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function updateLyricsConfig(patch: Partial<LyricsConfig>) {
    const next: LyricsConfig = { ...lyricsConfig, ...patch };
    lyricsConfig = next;
    try {
      lyricsConfig = await setLyricsConfig(next);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleRefreshLyrics(providerOverride?: string) {
    if (!currentTrack || isLoadingLyrics) return;
    isLoadingLyrics = true;
    try {
      const provider = providerOverride ?? lyricsConfig.provider ?? "auto";
      lyrics = await fetchLyrics(currentTrack, provider);
      lastScrolledLine = -1;
    } catch (e) {
      errorMsg = String(e);
    } finally {
      isLoadingLyrics = false;
    }
  }

  async function selectLyricsProvider(providerId: string) {
    await updateLyricsConfig({ provider: providerId });
    if (currentTrack) {
      await handleRefreshLyrics(providerId);
    }
  }

  async function jumpToLyricLine(startMs: number) {
    if (!currentTrack || lyrics?.syncMode === "plain") return;
    const target = Math.max(0, startMs + lyricsConfig.offsetMs);
    lastFramePosMs = target;
    lastFramePerf = performance.now();
    smoothPosMs = target;
    const snap = await seekTo(target);
    applySnapshot(snap);
  }

  function openCinemaStage(theme?: CinemaTheme) {
    if (theme) cinemaTheme = theme;
    cinemaOpen = true;
    closePopovers();
  }

  async function toggleCinemaFullscreen() {
    const next = !cinemaFullscreen;
    cinemaFullscreen = next;
    try {
      await getCurrentWebviewWindow().setFullscreen(next);
    } catch {
      cinemaFullscreen = false;
    }
  }

  async function exitCinemaStage() {
    cinemaOpen = false;
    if (cinemaFullscreen) {
      cinemaFullscreen = false;
      try {
        await getCurrentWebviewWindow().setFullscreen(false);
      } catch {
        // ignore non-fatal
      }
    }
  }

  const activeLyricIndex = $derived.by(() => {
    if (!lyrics || lyrics.syncMode === "plain" || lyrics.syncMode === "none") return -1;
    return findActiveLineIndex(lyrics.lines, Math.max(0, smoothPosMs + 80 - lyricsConfig.offsetMs));
  });

  async function handleClearCache() {
    try {
      resolverStatus = await clearAudioCache();
      downloadedTracks = [];
      queue = queue.map((t) => (t.source === "local" || t.isDemo ? t : { ...t, cached: false }));
      searchResults = searchResults.map((t) => ({ ...t, cached: false }));
      playlistTracks = playlistTracks.map((t) => ({ ...t, cached: false }));
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleUpdateEqConfig(nextConfig: EqConfig) {
    try {
      eqState = await setEqConfig(nextConfig);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleSelectEqPreset(preset: string) {
    try {
      eqState = await selectEqPreset(preset);
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleImportAutoeqFile() {
    try {
      const res = await pickAndImportAutoeqFile();
      if (res) eqState = res;
    } catch (e) {
      errorMsg = String(e);
    }
  }

  async function handleImportAutoeqText(text: string, name?: string) {
    eqState = await importAutoeqText(text, name);
  }

  async function runAppUpdate(silentOnFailure = false) {
    if (
      appUpdate.phase === "checking" ||
      appUpdate.phase === "downloading" ||
      appUpdate.phase === "installing"
    ) {
      return;
    }

    appUpdate = {
      ...appUpdate,
      phase: "checking",
      error: null,
      progressPct: 0,
      downloadedBytes: 0,
      totalBytes: 0,
    };

    try {
      const update = await check();
      const checkedAt = Date.now();
      if (!update) {
        appUpdate = {
          ...appUpdate,
          phase: "up_to_date",
          availableVersion: null,
          releaseNotes: null,
          lastCheckedMs: checkedAt,
          error: null,
        };
        return;
      }

      appUpdate = {
        ...appUpdate,
        phase: "downloading",
        availableVersion: update.version,
        releaseNotes: update.body ?? null,
        lastCheckedMs: checkedAt,
        progressPct: 0,
        downloadedBytes: 0,
        totalBytes: 0,
      };

      let downloaded = 0;
      let total = 0;
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
          appUpdate = {
            ...appUpdate,
            phase: "downloading",
            totalBytes: total,
            downloadedBytes: 0,
            progressPct: 0,
          };
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          const pct = total > 0 ? Math.min(100, Math.round((downloaded / total) * 100)) : 0;
          appUpdate = {
            ...appUpdate,
            downloadedBytes: downloaded,
            totalBytes: total,
            progressPct: pct,
          };
        } else if (event.event === "Finished") {
          appUpdate = {
            ...appUpdate,
            phase: "installing",
            progressPct: 100,
          };
        }
      });

      await relaunch();
    } catch (e) {
      if (silentOnFailure) {
        appUpdate = {
          ...appUpdate,
          phase: "idle",
          error: null,
        };
      } else {
        appUpdate = {
          ...appUpdate,
          phase: "error",
          error: String(e),
        };
      }
    }
  }

  function tickLyricsClock() {
    if (isPlaying && !isSeeking) {
      smoothPosMs = lastFramePosMs + Math.min(250, Math.max(0, performance.now() - lastFramePerf));
      lyricsRafId = requestAnimationFrame(tickLyricsClock);
    } else {
      smoothPosMs = positionMs;
      lyricsRafId = 0;
    }
  }

  $effect(() => {
    if ((activeTab === "lyrics" || activeTab === "stage" || cinemaOpen) && isPlaying) {
      if (!lyricsRafId) {
        lyricsRafId = requestAnimationFrame(tickLyricsClock);
      }
    } else {
      if (lyricsRafId) {
        cancelAnimationFrame(lyricsRafId);
        lyricsRafId = 0;
      }
      smoothPosMs = positionMs;
    }
  });

  $effect(() => {
    if (activeTab !== "lyrics" || !lyricsScrollEl) return;
    if (activeLyricIndex < 0 || activeLyricIndex === lastScrolledLine) return;
    lastScrolledLine = activeLyricIndex;
    const el = lyricsScrollEl.querySelector<HTMLElement>(`[data-line-idx="${activeLyricIndex}"]`);
    if (el) {
      // Compute offset directly so container scroll NEVER shifts the outer viewport (#app / .topbar)
      const targetTop =
        el.offsetTop - lyricsScrollEl.clientHeight / 2 + el.clientHeight / 2;
      lyricsScrollEl.scrollTo({
        top: Math.max(0, targetTop),
        behavior: lowEndMode ? "auto" : "smooth",
      });
    }
  });

  onMount(() => {
    let disposed = false;

    getVersion()
      .then((ver) => {
        if (!disposed && ver) {
          appUpdate = { ...appUpdate, currentVersion: ver };
        }
      })
      .catch(() => {});

    const startupUpdateTimer = !import.meta.env.DEV
      ? window.setTimeout(() => {
          if (!disposed) void runAppUpdate(true);
        }, 1500)
      : 0;

    subscribeAudioFrames((frame: AudioFrame) => {
      if (disposed || isBuffering) return;
      if (frame.trackId && currentTrack && frame.trackId !== currentTrack.id) {
        return;
      }
      if (lowEndMode && frame.isPlaying) {
        const now = performance.now();
        if (now - lastLowEndFramePerf < 32) return;
        lastLowEndFramePerf = now;
      }
      isPlaying = frame.isPlaying;
      if (!isSeeking) {
        positionMs = frame.positionMs;
        lastFramePosMs = frame.positionMs;
        lastFramePerf = performance.now();
        if (!lyricsRafId) smoothPosMs = frame.positionMs;
      }
      if (frame.durationMs > 0) {
        durationMs = frame.durationMs;
      }
      const visualReactive = activeTab === "stage" || activeTab === "lyrics" || cinemaOpen;
      if (visualReactive) {
        subBass = frame.subBass;
        bass = frame.bass;
        mid = frame.mid;
        high = frame.high;
        beat = frame.beat;
        spectrum = frame.spectrum;
      } else if (beat !== 0) {
        subBass = 0;
        bass = 0;
        mid = 0;
        high = 0;
        beat = 0;
      }
    });

    getPlaybackState().then((snap) => {
      if (!disposed) {
        lastEndedCount = snap.endedCount;
        applySnapshot(snap);
      }
    });
    refreshResolverStatus();
    refreshAudioDevices();
    getGlowConfig().then((cfg) => {
      if (!disposed) glowConfig = cfg;
    }).catch(() => {});
    getLyricsConfig().then((cfg) => {
      if (!disposed) lyricsConfig = cfg;
    }).catch(() => {});
    getCurrentLyrics().then((lyr) => {
      if (!disposed && lyr) lyrics = lyr;
    }).catch(() => {});
    getMonitors().then((list) => {
      if (!disposed) monitors = list;
    }).catch(() => {});
    getCurrentPalette().then((p) => {
      if (!disposed) palette = p;
    }).catch(() => {});
    getEqState().then((eq) => {
      if (!disposed) eqState = eq;
    }).catch(() => {});
    getAccountsLibrary().then((lib) => {
      if (!disposed) accountsLibrary = lib;
    }).catch(() => {});
    refreshDownloadsState();
    refreshDiscordRpcStatus();

    const unlistenDownloadsPromise = listen<ResolverStatus>(
      "sonido://downloads-updated",
      () => {
        refreshDownloadsState();
    refreshDiscordRpcStatus();
      },
    );

    const unlistenAccountsPromise = listen<SyncedLibraryPayload>(
      "sonido://accounts-updated",
      (event) => {
        accountsLibrary = event.payload;
      },
    );

    const unlistenPalettePromise = listen<ColorPalette>("sonido://palette", (event) => {
      palette = event.payload;
    });
    const unlistenLyricsPromise = listen<LyricsTrack>("sonido://lyrics", (event) => {
      lyrics = event.payload;
      lastScrolledLine = -1;
    });
    const unlistenLyricsCfgPromise = listen<LyricsConfig>("sonido://lyrics-config", (event) => {
      lyricsConfig = event.payload;
    });

    let pollTick = 0;
    const endCheckTimer = window.setInterval(async () => {
      pollTick += 1;
      const snap = await getPlaybackState();
      if (snap.playbackError && !errorMsg) {
        errorMsg = snap.playbackError;
      }

      const nowPerf = performance.now();
      if (snap.currentTrack) {
        if (listenTrackId !== snap.currentTrack.id) {
          listenTrackId = snap.currentTrack.id;
          listenAccumMs = 0;
          listenRecorded = false;
          listenLastTickPerf = nowPerf;
        } else if (snap.isPlaying && !isBuffering) {
          const dt = Math.min(1000, Math.max(0, nowPerf - listenLastTickPerf));
          listenAccumMs += dt;
          if (!listenRecorded && !snap.currentTrack.isDemo && snap.currentTrack.source !== "local") {
            const dur = snap.durationMs > 0 ? snap.durationMs : snap.currentTrack.durationMs;
            const thresholdMs =
              dur > 0 && dur < 85_000 ? Math.max(10_000, Math.round(dur * 0.35)) : 30_000;
            if (listenAccumMs >= thresholdMs) {
              listenRecorded = true;
              const activeSnapTrack = snap.currentTrack;
              recordTrackListen(activeSnapTrack, Math.round(listenAccumMs))
                .then((promoted) => {
                  if (promoted) {
                    refreshDownloadsState();
    refreshDiscordRpcStatus();
                  }
                })
                .catch(() => {});
            }
          }
        }
      }
      listenLastTickPerf = nowPerf;

      if (pollTick % 6 === 0 && isPlaying) {
        refreshResolverStatus();
      }
      if (pollTick % 6 === 0 && activeTab === "settings") {
        refreshDiscordRpcStatus();
      }
      if (snap.endedCount > lastEndedCount) {
        lastEndedCount = snap.endedCount;
        refreshResolverStatus();
        if (queue.length > 0) {
          await advanceQueue("auto");
          if (isStopped) {
            applySnapshot(snap);
          }
        } else {
          isStopped = true;
          applySnapshot(snap);
        }
      }
    }, 500);

    const unlistenPromise = listen<string>("sonido://media-key", async (event) => {
      const action = event.payload;
      if (action === "play") {
        if (isStopped || !currentTrack) await handleTogglePlay();
        else applySnapshot(await setPlaying(true));
      } else if (action === "pause") applySnapshot(await setPlaying(false));
      else if (action === "toggle") await handleTogglePlay();
      else if (action === "next") await handleNext();
      else if (action === "previous") await handlePrev();
      else if (action === "stop") await handleStop();
    });

    const webview = getCurrentWebviewWindow();
    const unlistenDropPromise = webview.onDragDropEvent(async (event) => {
      if (event.payload.type === "over") {
        isDraggingOver = true;
      } else if (event.payload.type === "leave") {
        isDraggingOver = false;
      } else if (event.payload.type === "drop") {
        isDraggingOver = false;
        const tracks = await scanFiles(event.payload.paths);
        const idx = appendTracks(tracks);
        if (idx >= 0 && !isPlaying) {
          await playQueueIndex(idx);
        }
      }
    });

    const isEditable = (target: EventTarget | null) => {
      const el = target as HTMLElement | null;
      if (!el) return false;
      const tag = el.tagName;
      if (tag === "INPUT") {
        const inputType = (el as HTMLInputElement).type.toLowerCase();
        return inputType !== "range" && inputType !== "button" && inputType !== "checkbox" && inputType !== "radio";
      }
      return tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Escape" && cinemaOpen) {
        e.preventDefault();
        exitCinemaStage();
        return;
      }
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        e.stopPropagation();
        if (e.target instanceof HTMLElement && e.target.tagName === "BUTTON") {
          e.target.blur();
        }
        if (!e.repeat) {
          handleTogglePlay();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        e.stopPropagation();
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);

    return () => {
      disposed = true;
      if (startupUpdateTimer) window.clearTimeout(startupUpdateTimer);
      window.clearInterval(endCheckTimer);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      if (lyricsRafId) cancelAnimationFrame(lyricsRafId);
      unlistenPromise.then((u) => u());
      unlistenDropPromise.then((u) => u());
      unlistenPalettePromise.then((u) => u());
      unlistenLyricsPromise.then((u) => u());
      unlistenLyricsCfgPromise.then((u) => u());
      unlistenAccountsPromise.then((u) => u());
      unlistenDownloadsPromise.then((u) => u());
    };
  });
</script>

<svelte:window
  onclick={(e) => {
    const insidePopover = e
      .composedPath()
      .some(
        (node) =>
          node instanceof Element &&
          (node.classList.contains("resolver-wrap") ||
            node.classList.contains("audio-wrap") ||
            node.classList.contains("lp-dropdown-wrap") ||
            node.classList.contains("result-more-wrap")),
      );
    if (!insidePopover) {
      closePopovers();
    }
  }}
/>

{#if cinemaOpen}
  <div class="cinema-shell">
    <CinemaStage
      theme={cinemaTheme}
      lyrics={activeDisplayLyrics}
      track={currentTrack}
      coverUrl={coverFor(currentTrack) ?? sonidoLogo}
      {palette}
      posMs={smoothPosMs}
      offsetMs={lyricsConfig.offsetMs}
      {isPlaying}
      {beat}
      {bass}
      {spectrum}
      isFullscreen={cinemaFullscreen}
      showClock={cinemaClock}
      oledDark={cinemaOled}
      hasRomanized={hasRomanizedLyrics}
      romanizeEnabled={romanizeLyrics}
      onThemeChange={(t) => (cinemaTheme = t)}
      onOffsetDelta={(delta) => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + delta })}
      onResetOffset={() => updateLyricsConfig({ offsetMs: 0 })}
      onToggleFullscreen={toggleCinemaFullscreen}
      onToggleClock={() => (cinemaClock = !cinemaClock)}
      onToggleOledDark={() => (cinemaOled = !cinemaOled)}
      onToggleRomanize={() => (romanizeLyrics = !romanizeLyrics)}
      onExit={exitCinemaStage}
    />
  </div>
{:else}
<div
  class="app-shell"
  class:drop-active={isDraggingOver}
  style={`--art-1: ${palette.hexes[0] ?? "#f5f5f7"}; --art-2: ${palette.hexes[1] ?? "#d1d1d6"}`}
>
  {#if !lowEndMode}
    <div
      class="ambient-backdrop"
      style={`background-image: url('${currentTrack?.coverUrl || sonidoLogo}');`}
      aria-hidden="true"
    ></div>
  {/if}
  <!-- Top Bar -->
  <header class="topbar">
    <button type="button" class="brand" onclick={() => { activeTab = "home"; closePopovers(); }}>
      <img
        src={sonidoLogo}
        alt="Sonido logo"
        class="brand-logo"
        style={lowEndMode ? "" : `transform: scale(${1 + beat * 0.08})`}
      />
      <span>SONIDO</span>
    </button>

    <form class="search-form" onsubmit={handleSearchSubmit}>
      <input
        type="search"
        bind:value={searchQuery}
        placeholder="Search any song, artist, or album..."
        aria-label="Search music"
      />
      <button class="search-btn" type="submit" disabled={isSearching}>
        {isSearching ? "..." : "Search"}
      </button>
    </form>

    <div class="topbar-actions">
      <!-- Screen Edge Glow Controls -->
      <div class="resolver-wrap">
        <div class="glow-split">
          <button
            type="button"
            class="pill-ctrl left"
            class:on={glowConfig.enabled}
            onclick={() => updateGlow({ enabled: !glowConfig.enabled })}
            title="Toggle ambient edge glow"
          >
            <span
              class="glow-swatch"
              style={`background: linear-gradient(135deg, ${glowConfig.colorMode === "custom" ? glowConfig.customColor1 : (palette.hexes[0] ?? "#f5f5f7")}, ${glowConfig.colorMode === "custom" ? glowConfig.customColor2 : (palette.hexes[1] ?? "#c7c7cc")})`}
            ></span>
            <span>{glowConfig.enabled ? "Glow ON" : "Glow"}</span>
          </button>
          <button
            type="button"
            class="pill-ctrl right"
            onclick={() => {
              const next = !showGlowMenu;
              closePopovers();
              showGlowMenu = next;
            }}
            title="Edge Glow Settings"
          >
            ⚙
          </button>
        </div>

        {#if showGlowMenu}
          <div class="popover glow-popover">
            <div class="pop-row">
              <strong>Sonido Edge Glow</strong>
              <button
                type="button"
                class="mini-switch"
                class:on={glowConfig.enabled}
                onclick={() => updateGlow({ enabled: !glowConfig.enabled })}
              >
                {glowConfig.enabled ? "ON" : "OFF"}
              </button>
            </div>

            <div class="pop-field">
              <span>Animation</span>
              <div class="mode-pills">
                <button type="button" class:active={glowConfig.reactMode === "pulse"} onclick={() => updateGlow({ reactMode: "pulse" })}>Audio</button>
                <button type="button" class:active={glowConfig.reactMode === "orbit"} onclick={() => updateGlow({ reactMode: "orbit" })}>Orbit</button>
                <button type="button" class:active={glowConfig.reactMode === "spectrum"} onclick={() => updateGlow({ reactMode: "spectrum" })}>Spectrum</button>
                <button type="button" class:active={glowConfig.reactMode === "breathe"} onclick={() => updateGlow({ reactMode: "breathe" })}>Breathe</button>
              </div>
            </div>

            <div class="pop-field">
              <div class="pop-row">
                <span>Colors</span>
                <div class="color-mode-tabs">
                  <button type="button" class:active={glowConfig.colorMode === "album"} onclick={() => updateGlow({ colorMode: "album" })}>Album</button>
                  <button type="button" class:active={glowConfig.colorMode === "custom"} onclick={() => updateGlow({ colorMode: "custom" })}>2 Colors</button>
                </div>
              </div>

              {#if glowConfig.colorMode === "custom"}
                <div class="custom-color-row">
                  <label class="color-dot-wrap" title="Primary Glow Color">
                    <input type="color" value={glowConfig.customColor1} oninput={(e) => updateGlow({ customColor1: (e.target as HTMLInputElement).value })} />
                    <span>Primary</span>
                  </label>
                  <label class="color-dot-wrap" title="Secondary Glow Color">
                    <input type="color" value={glowConfig.customColor2} oninput={(e) => updateGlow({ customColor2: (e.target as HTMLInputElement).value })} />
                    <span>Accent</span>
                  </label>
                </div>
              {:else}
                <div class="swatches">
                  {#each palette.hexes as hex}
                    <span class="swatch" style={`background:${hex}`} title={hex}></span>
                  {/each}
                </div>
              {/if}
            </div>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Brightness</span>
                <strong>{Math.round(glowConfig.intensity * 100)}%</strong>
              </div>
              <input class="slider" type="range" min="0.15" max="1.0" step="0.02" value={glowConfig.intensity} oninput={(e) => updateGlow({ intensity: Number((e.target as HTMLInputElement).value) })} />
            </label>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Size (Rim)</span>
                <strong>{Math.round(glowConfig.thickness * 100)}%</strong>
              </div>
              <input class="slider" type="range" min="0.05" max="1.0" step="0.02" value={glowConfig.thickness} oninput={(e) => updateGlow({ thickness: Number((e.target as HTMLInputElement).value) })} />
            </label>

            <label class="pop-slider">
              <div class="pop-row">
                <span>Blur (Bloom)</span>
                <strong>{Math.round(glowConfig.blur * 100)}%</strong>
              </div>
              <input class="slider" type="range" min="0.05" max="1.0" step="0.02" value={glowConfig.blur} oninput={(e) => updateGlow({ blur: Number((e.target as HTMLInputElement).value) })} />
            </label>

            {#if monitors.length > 1}
              <label class="pop-field">
                <span>Display</span>
                <select class="monitor-select" value={glowConfig.monitorIndex} onchange={(e) => updateGlow({ monitorIndex: Number((e.target as HTMLSelectElement).value) })}>
                  {#each monitors as m (m.index)}
                    <option value={m.index}>{m.name}</option>
                  {/each}
                </select>
              </label>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Floating Lyrics Popover -->
      <div class="resolver-wrap">
        <div class="glow-split">
          <button
            type="button"
            class="pill-ctrl left"
            class:on={lyricsConfig.enabled}
            onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}
            title="Toggle floating desktop synced lyrics"
          >
            {lyricsConfig.enabled ? "Lyrics ON" : "Lyrics"}
          </button>
          <button
            type="button"
            class="pill-ctrl right"
            onclick={() => {
              const next = !showLyricsMenu;
              closePopovers();
              showLyricsMenu = next;
            }}
            title="Floating Lyrics Settings"
          >
            ⚙
          </button>
        </div>

        {#if showLyricsMenu}
          <div class="popover glow-popover">
            <div class="pop-row">
              <strong>Sonido Floating Lyrics</strong>
              <button type="button" class="mini-switch" class:on={lyricsConfig.enabled} onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}>
                {lyricsConfig.enabled ? "ON" : "OFF"}
              </button>
            </div>
            <div class="pop-row">
              <span>Click-Through Lock</span>
              <button type="button" class="mini-switch" class:on={lyricsConfig.clickThrough} onclick={() => updateLyricsConfig({ clickThrough: !lyricsConfig.clickThrough })}>
                {lyricsConfig.clickThrough ? "LOCKED" : "DRAG"}
              </button>
            </div>
            <label class="pop-slider">
              <div class="pop-row">
                <span>Text Size</span>
                <strong>{Math.round(lyricsConfig.fontScale * 100)}%</strong>
              </div>
              <input class="slider" type="range" min="0.7" max="1.5" step="0.05" value={lyricsConfig.fontScale} oninput={(e) => updateLyricsConfig({ fontScale: Number((e.target as HTMLInputElement).value) })} />
            </label>
            <label class="pop-slider">
              <div class="pop-row">
                <span>Glass Opacity</span>
                <strong>{Math.round(lyricsConfig.opacity * 100)}%</strong>
              </div>
              <input class="slider" type="range" min="0.25" max="0.96" step="0.02" value={lyricsConfig.opacity} oninput={(e) => updateLyricsConfig({ opacity: Number((e.target as HTMLInputElement).value) })} />
            </label>
            <label class="pop-field">
              <span>Lyrics Provider</span>
              <select
                class="monitor-select"
                value={lyricsConfig.provider || "auto"}
                onchange={(e) => selectLyricsProvider((e.target as HTMLSelectElement).value)}
              >
                {#each LYRICS_PROVIDERS as p (p.id)}
                  <option value={p.id}>{p.label}</option>
                {/each}
              </select>
            </label>
            <div class="pop-field">
              <span>Cinema Stage Theme</span>
              <div class="mode-pills">
                <button type="button" onclick={() => openCinemaStage("constellation")}>Stars</button>
                <button type="button" onclick={() => openCinemaStage("editorial")}>Type</button>
                <button type="button" onclick={() => openCinemaStage("messages")}>Chat</button>
                <button type="button" onclick={() => { openCinemaStage(); toggleCinemaFullscreen(); }}>Full</button>
              </div>
            </div>
            <div class="pop-field">
              <div class="pop-row">
                <span>Sync Offset</span>
                <strong>{lyricsConfig.offsetMs >= 0 ? `+${lyricsConfig.offsetMs}` : lyricsConfig.offsetMs} ms</strong>
              </div>
              <div class="pop-actions">
                <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs - 250 })}>-0.25s</button>
                <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ offsetMs: 0 })}>Reset</button>
                <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + 250 })}>+0.25s</button>
              </div>
            </div>
          </div>
        {/if}
      </div>

      <!-- Connected Accounts Shortcut -->
      <button
        type="button"
        class="pill-btn accounts-pill"
        onclick={() => {
          activeTab = "settings";
          closePopovers();
        }}
        title="Connected YouTube Music & Spotify Accounts"
      >
        {#if accountsLibrary.accounts.youtubeMusic.connected}
          <ProviderLogo provider="ytm" size={14} />
        {/if}
        {#if accountsLibrary.accounts.spotify.connected || accountsLibrary.playlists.some((p) => p.provider === "spotify")}
          <ProviderLogo provider="spotify" size={14} />
        {/if}
        {#if !accountsLibrary.accounts.youtubeMusic.connected && !accountsLibrary.accounts.spotify.connected && !accountsLibrary.playlists.some((p) => p.provider === "spotify")}
          <span class="dot"></span>
          <span>Accounts</span>
        {:else}
          <span>
            {[
              accountsLibrary.accounts.youtubeMusic.connected ? "YTM" : null,
              accountsLibrary.accounts.spotify.connected || accountsLibrary.playlists.some((p) => p.provider === "spotify")
                ? "Spotify"
                : null,
            ]
              .filter(Boolean)
              .join(" · ")}
          </span>
        {/if}
      </button>

      <!-- Theme Switch Pill (Light / Dark) -->
      <button
        type="button"
        class="pill-btn"
        onclick={() => (themeMode = themeMode === "dark" ? "light" : "dark")}
        title="Switch between Light Mode and Dark Mode"
      >
        {#if themeMode === "dark"}
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <circle cx="12" cy="12" r="4" />
            <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" stroke-linecap="round" />
          </svg>
          <span>Light</span>
        {:else}
          <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <span>Dark</span>
        {/if}
      </button>

      <!-- Downloads Shortcut Pill -->
      <button
        type="button"
        class="pill-btn accounts-pill"
        class:accent={activeTab === "queue" && librarySourceTab === "downloaded"}
        onclick={() => {
          closePopovers();
          selectedPlaylist = null;
          playlistTracks = [];
          librarySourceTab = "downloaded";
          activeTab = "queue";
        }}
        title="Open Downloaded Songs"
      >
        <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2.1">
          <path d="M12 3v12m0 0-4.5-4.5M12 15l4.5-4.5M4 19h16" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
        <span>Downloads{downloadedTracks.length > 0 ? ` (${downloadedTracks.length})` : ""}</span>
      </button>
    </div>
  </header>

  <!-- Desktop Main Body: Left Navigation Rail + Content Canvas -->
  <div class="main-body" class:rail-collapsed={!sidebarExpanded}>
    <aside class="nav-rail" class:collapsed={!sidebarExpanded}>
      <nav class="nav-links">
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "home"}
          onclick={() => { activeTab = "home"; closePopovers(); }}
          title="Home"
          aria-label="Home"
        >
          <span class="nav-ico">⌂</span>
          {#if sidebarExpanded}
            <span>Home</span>
          {/if}
        </button>
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "discover"}
          onclick={() => { activeTab = "discover"; closePopovers(); }}
          title="Discover"
          aria-label="Discover"
        >
          <span class="nav-ico">⌕</span>
          {#if sidebarExpanded}
            <span>Discover</span>
          {/if}
        </button>
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "stage"}
          onclick={() => { activeTab = "stage"; closePopovers(); }}
          title="Now Playing"
          aria-label="Now Playing"
        >
          <span class="nav-ico">◉</span>
          {#if sidebarExpanded}
            <span>Now Playing</span>
          {/if}
        </button>
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "queue"}
          onclick={() => { activeTab = "queue"; closePopovers(); }}
          title="Queue & Library"
          aria-label="Queue & Library"
        >
          <span class="nav-ico">☰</span>
          {#if sidebarExpanded}
            <span>Queue &amp; Library</span>
            {#if queue.length > 0}
              <span class="nav-badge">{queue.length}</span>
            {/if}
          {:else if queue.length > 0}
            <span class="nav-badge compact">{queue.length}</span>
          {/if}
        </button>
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "lyrics"}
          onclick={() => { activeTab = "lyrics"; closePopovers(); }}
          title="Synced Lyrics"
          aria-label="Synced Lyrics"
        >
          <span class="nav-ico">❝</span>
          {#if sidebarExpanded}
            <span>Synced Lyrics</span>
          {/if}
        </button>
        <button
          type="button"
          class="nav-item"
          class:active={activeTab === "settings"}
          onclick={() => { activeTab = "settings"; closePopovers(); }}
          title="Settings"
          aria-label="Settings"
        >
          <span class="nav-ico">⚙</span>
          {#if sidebarExpanded}
            <span>Settings</span>
          {/if}
        </button>
      </nav>

      {#if sidebarExpanded}
        <!-- Compact Live Queue Shortcut inside Rail -->
        <div class="rail-queue">
          <div class="rail-queue-head">
            <span>Up Next</span>
            <button type="button" onclick={handleAddFiles}>+ Files</button>
          </div>
          {#if queue.length === 0}
            <p class="rail-empty">Drop audio files or search a song above.</p>
          {:else}
            <ul class="rail-list">
              {#each queue as track, i (track.id)}
                <li>
                  <button
                    type="button"
                    class="rail-track"
                    class:active={currentTrack?.id === track.id}
                    onclick={() => playQueueIndex(i)}
                  >
                    <span class="rt-num">{i + 1}</span>
                    <span class="rt-title">{track.title}</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/if}

      <div class="rail-footer">
        {#if !sidebarExpanded}
          <button
            type="button"
            class="nav-item compact-btn"
            onclick={handleAddFiles}
            title="Add Audio Files"
            aria-label="Add Audio Files"
          >
            <span class="nav-ico">+</span>
          </button>
        {/if}
        {#if lowEndMode && sidebarExpanded}
          <button type="button" class="low-end-badge" onclick={() => (activeTab = "settings")}>
            Low-End Smooth · 30Hz
          </button>
        {/if}
        <button
          type="button"
          class="nav-item rail-toggle-btn"
          onclick={() => (sidebarExpanded = !sidebarExpanded)}
          title={sidebarExpanded ? "Collapse sidebar" : "Expand sidebar"}
          aria-label={sidebarExpanded ? "Collapse sidebar" : "Expand sidebar"}
        >
          <span class="nav-ico">{sidebarExpanded ? "«" : "»"}</span>
          {#if sidebarExpanded}
            <span>Collapse</span>
          {/if}
        </button>
      </div>
    </aside>

    <!-- Scrollable Active Page -->
    <main class="content-canvas">
      {#if errorMsg}
        <div class="error-banner">{errorMsg}</div>
      {/if}

      {#if activeTab === "home"}
        <HomeView
          {queue}
          {currentTrack}
          {sonidoLogo}
          {lowEndMode}
          {accountsLibrary}
          {isRefreshingTaste}
          onRefreshTaste={handleRefreshTaste}
          onPlayTrackIndex={playQueueIndex}
          onPlayTrackItem={handlePlaySearchResult}
          onPlayMixTracks={handlePlayPlaylistTracks}
          onOpenSyncedPlaylist={handleOpenSyncedPlaylist}
          onNavigate={(tab) => (activeTab = tab)}
          onAddFiles={handleAddFiles}
          onAddFolder={handleAddFolder}
          {formatMs}
        />
      {:else if activeTab === "discover"}
        <div class="discover-view">
          <div class="discover-head">
            <div>
              <h1>Discover Music</h1>
              <p>Search any song or artist — resolved directly in Rust with zero ads</p>
            </div>
            <div class="discover-tools">
              {#if accountsLibrary.accounts.spotify.connected}
                <div class="source-switch" role="group" aria-label="Search source">
                  <button
                    type="button"
                    class="pill-mini"
                    class:accent={searchSource === "all"}
                    onclick={() => (searchSource = "all")}
                  >
                    All
                  </button>
                  <button
                    type="button"
                    class="pill-mini"
                    class:accent={searchSource === "ytm"}
                    onclick={() => (searchSource = "ytm")}
                  >
                    YTM
                  </button>
                  <button
                    type="button"
                    class="pill-mini"
                    class:accent={searchSource === "spotify"}
                    onclick={() => (searchSource = "spotify")}
                  >
                    Spotify
                  </button>
                </div>
              {/if}
              <button type="button" class="pill-btn" onclick={handleAddFiles}>+ Files</button>
              <button type="button" class="pill-btn" onclick={handleAddFolder}>+ Folder</button>
            </div>
          </div>

          {#if isSearching}
            <div class="discover-empty">Searching music catalog...</div>
          {:else if searchResults.length === 0}
            <div class="discover-empty">
              <img src={sonidoLogo} alt="Sonido" class="hero-logo" />
              <h3>Play Any Song On Demand</h3>
              <p>Type any song or artist in the search bar at the top. Songs auto-save after 3 listens for offline playback.</p>
            </div>
          {:else}
            <ul class="search-results">
              {#each searchResults as track (track.id)}
                {@const menuKey = "discover:" + track.id}
                {@const isDl = downloadingIds.includes(track.id)}
                <li class="result-row" class:active={currentTrack?.id === track.id}>
                  <button
                    type="button"
                    class="result-main"
                    onclick={() => handlePlaySearchResult(track)}
                  >
                    <img
                      class="result-art"
                      src={coverFor(track) ?? sonidoLogo}
                      alt={track.title}
                      referrerpolicy="no-referrer"
                      onerror={(e) => {
                        const img = e.currentTarget as HTMLImageElement;
                        if (img.src !== sonidoLogo) img.src = sonidoLogo;
                      }}
                    />
                    <div class="result-info">
                      <div class="result-title">
                        {track.title}
                        {#if track.source === "spotify"}
                          <span class="badge-cached badge-logo">
                            <ProviderLogo provider="spotify" size={12} />
                            <span>Spotify</span>
                          </span>
                        {:else if track.source === "ytm"}
                          <span class="badge-cached badge-logo">
                            <ProviderLogo provider="ytm" size={12} />
                            <span>YTM</span>
                          </span>
                        {/if}
                        {#if track.cached}
                          <span class="badge-cached">Downloaded</span>
                        {/if}
                      </div>
                      <div class="result-sub">{track.artist} · {track.album}</div>
                    </div>
                    <span class="result-dur">{formatMs(track.durationMs)}</span>
                  </button>

                  <div class="result-more-wrap">
                    <button
                      type="button"
                      class="more-dots-btn"
                      aria-label="More options"
                      aria-expanded={openTrackMenuKey === menuKey}
                      onclick={(e) => {
                        e.stopPropagation();
                        const next = openTrackMenuKey === menuKey ? null : menuKey;
                        closePopovers();
                        openTrackMenuKey = next;
                      }}
                    >
                      ⋯
                    </button>

                    {#if openTrackMenuKey === menuKey}
                      <div class="track-menu" role="menu">
                        <button
                          type="button"
                          role="menuitem"
                          onclick={() => {
                            openTrackMenuKey = null;
                            handlePlaySearchResult(track);
                          }}
                        >
                          Play Now
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onclick={() => {
                            openTrackMenuKey = null;
                            handlePlayNextTrack(track);
                          }}
                        >
                          Play Next
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onclick={() => {
                            openTrackMenuKey = null;
                            handleQueueSearchResult(track);
                          }}
                        >
                          Add to Queue
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          disabled={isDl || track.cached}
                          onclick={() => {
                            openTrackMenuKey = null;
                            handleDownloadTrack(track);
                          }}
                        >
                          {track.cached ? "Downloaded ✓" : isDl ? "Downloading..." : "Download for Offline"}
                        </button>
                      </div>
                    {/if}
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {:else if activeTab === "stage"}
        <NowPlayingView
          {currentTrack}
          coverUrl={coverFor(currentTrack) ?? sonidoLogo}
          {sonidoLogo}
          {palette}
          {isPlaying}
          {isBuffering}
          {positionMs}
          {durationMs}
          {sampleRate}
          {audioQuality}
          {subBass}
          {bass}
          {mid}
          {high}
          {beat}
          {spectrum}
          lyrics={activeDisplayLyrics}
          activeLyricText={activeLyricIndex >= 0 ? (activeDisplayLyrics?.lines[activeLyricIndex]?.text ?? "") : ""}
          {lowEndMode}
          {shuffleEnabled}
          {repeatMode}
          {autoQueueEnabled}
          onTogglePlay={handleTogglePlay}
          onPrev={handlePrev}
          onNext={handleNext}
          onStop={handleStop}
          onToggleShuffle={() => toggleShuffle()}
          onCycleRepeat={handleCycleRepeat}
          onToggleAutoQueue={toggleAutoQueue}
          onSeekCommitMs={handleSeekCommitMs}
          onOpenLyrics={() => (activeTab = "lyrics")}
          onOpenCinemaStage={() => openCinemaStage()}
          {formatMs}
        />
      {:else if activeTab === "queue"}
        <QueueView
          {queue}
          {currentTrack}
          {isPlaying}
          {shuffleEnabled}
          {repeatMode}
          {autoQueueEnabled}
          {isFetchingAutoQueue}
          {sonidoLogo}
          {palette}
          {accountsLibrary}
          {downloadedTracks}
          {downloadingIds}
          activeSourceTab={librarySourceTab}
          {selectedPlaylist}
          {playlistTracks}
          {isLoadingPlaylist}
          onSelectSourceTab={(tab) => {
            librarySourceTab = tab;
            if (tab === "queue" || tab === "downloaded") {
              selectedPlaylist = null;
              playlistTracks = [];
            } else if (selectedPlaylist && selectedPlaylist.provider !== tab) {
              selectedPlaylist = null;
              playlistTracks = [];
            }
          }}
          onOpenPlaylist={handleOpenSyncedPlaylist}
          onClosePlaylist={() => {
            selectedPlaylist = null;
            playlistTracks = [];
          }}
          onPlayPlaylistTracks={handlePlayPlaylistTracks}
          onQueuePlaylistTracks={handleQueuePlaylistTracks}
          onDownloadTrack={handleDownloadTrack}
          onDownloadPlaylist={handleDownloadPlaylist}
          onRemoveDownload={handleRemoveDownloaded}
          onClearDownloads={handleClearCache}
          onPlayTrackItem={handlePlaySearchResult}
          onPlayIndex={playQueueIndex}
          onToggleShuffle={() => toggleShuffle(true)}
          onCycleRepeat={handleCycleRepeat}
          onToggleAutoQueue={toggleAutoQueue}
          onAddFiles={handleAddFiles}
          onAddFolder={handleAddFolder}
          onOpenSettings={() => (activeTab = "settings")}
          onImportSpotifyLink={handleImportSpotifyLink}
          {formatMs}
          {formatBytes}
        />
      {:else if activeTab === "lyrics"}
        <div
          class="lyrics-stage"
          style={`--lyr-c1: ${palette.hexes[0] ?? "#f5f5f7"}; --lyr-c2: ${palette.hexes[1] ?? "#d1d1d6"}`}
        >
          <div class="lyrics-header">
            <div class="lyrics-meta">
              <span class="badge-cached">
                {lyrics?.syncMode === "word"
                  ? "WORD SYNCED"
                  : lyrics?.syncMode === "line"
                    ? "KINETIC SYNC"
                    : lyrics?.syncMode === "plain"
                      ? "PLAIN LYRICS"
                      : "NO LYRICS"}
              </span>
              {#if lyrics && lyrics.source !== "None"}
                <span class="lyrics-source">via {lyrics.source}</span>
              {/if}
            </div>
            <div class="lyrics-tools">
              <div class="lp-dropdown-wrap">
                <button
                  type="button"
                  class="pill-mini lp-trigger"
                  disabled={isLoadingLyrics}
                  onclick={() => {
                    const next = !showLyricsProviderMenu;
                    closePopovers();
                    showLyricsProviderMenu = next;
                  }}
                  aria-expanded={showLyricsProviderMenu}
                  title="Select lyrics provider"
                >
                  <span>Provider: {activeLyricsProviderLabel}</span>
                  <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.2">
                    <path d="m6 9 6 6 6-6" stroke-linecap="round" stroke-linejoin="round" />
                  </svg>
                </button>

                {#if showLyricsProviderMenu}
                  <div class="popover lp-menu" role="menu">
                    <div class="pop-row"><strong>Lyrics Provider</strong></div>
                    {#each LYRICS_PROVIDERS as p (p.id)}
                      {@const selected = (lyricsConfig.provider || "auto") === p.id}
                      <button
                        type="button"
                        role="menuitemradio"
                        aria-checked={selected}
                        class="lp-option"
                        class:active={selected}
                        onclick={() => {
                          showLyricsProviderMenu = false;
                          selectLyricsProvider(p.id);
                        }}
                      >
                        <span>{p.label}</span>
                        {#if selected}
                          <span class="lp-check">✓</span>
                        {/if}
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>

              {#if hasRomanizedLyrics}
                <button
                  type="button"
                  class="pill-mini"
                  class:accent={romanizeLyrics}
                  onclick={() => (romanizeLyrics = !romanizeLyrics)}
                  title="Toggle transliteration between original script and romanized text"
                >
                  {romanizeLyrics ? "Romanized ON" : "Romanize"}
                </button>
              {/if}
              <button type="button" class="pill-btn accent" onclick={() => openCinemaStage()}>
                Cinema Stage
              </button>
              <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs - 250 })}>-0.25s</button>
              <span class="lyrics-offset">{lyricsConfig.offsetMs >= 0 ? `+${lyricsConfig.offsetMs}` : lyricsConfig.offsetMs}ms</span>
              <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ offsetMs: lyricsConfig.offsetMs + 250 })}>+0.25s</button>
              <button type="button" class="pill-mini" onclick={() => updateLyricsConfig({ enabled: !lyricsConfig.enabled })}>
                {lyricsConfig.enabled ? "Float ON" : "Pop Out"}
              </button>
              <button type="button" class="pill-mini" onclick={() => handleRefreshLyrics()} disabled={!currentTrack || isLoadingLyrics}>
                {isLoadingLyrics ? "Syncing..." : "Refresh"}
              </button>
            </div>
          </div>

          <div class="lyrics-scroll" bind:this={lyricsScrollEl}>
            {#if !currentTrack}
              <div class="lyrics-empty">Search a song in Discover or add local files to start synced lyrics.</div>
            {:else if !activeDisplayLyrics || activeDisplayLyrics.lines.length === 0}
              <div class="lyrics-empty">
                No lyrics found for <strong>{currentTrack.title}</strong>. Try Refresh or place a matching <code>.lrc</code> file alongside local tracks.
              </div>
            {:else if activeDisplayLyrics.syncMode === "plain"}
              {#each activeDisplayLyrics.lines as line, idx (idx)}
                <p class="lyric-line plain">{line.text}</p>
              {/each}
            {:else}
              {@const effPos = Math.max(0, smoothPosMs + 80 - lyricsConfig.offsetMs)}
              {#each activeDisplayLyrics.lines as line, idx (idx)}
                {@const isActive = idx === activeLyricIndex}
                {@const isPast = activeLyricIndex >= 0 && idx < activeLyricIndex}
                <button
                  type="button"
                  data-line-idx={idx}
                  class="lyric-line"
                  class:active={isActive}
                  class:past={isPast}
                  onclick={() => jumpToLyricLine(line.startMs)}
                >
                  {#if line.words.length === 0}
                    <span class="lyric-interlude">{line.text}</span>
                  {:else}
                    {#each line.words as word, wi (wi)}
                      {@const wp = isActive ? wordSweepProgress(word, effPos) : isPast ? 1 : 0}
                      {@const midPulse = wp > 0.01 && wp < 0.99 ? Math.sin(wp * Math.PI) : 0}
                      <span
                        class="lyric-word"
                        style={`--wp: ${(wp * 100).toFixed(1)}%; --wlift: ${lowEndMode ? "0px" : `${(-2.5 * midPulse).toFixed(2)}px`}; --wglow: ${!lowEndMode && isActive && midPulse > 0 ? (0.45 + beat * 0.4).toFixed(2) : isActive && wp >= 1 ? "0.2" : "0"}`}
                      >
                        {word.text}
                      </span>
                    {/each}
                  {/if}
                </button>
              {/each}
            {/if}
          </div>
        </div>
      {:else}
        <SettingsView
          {themeMode}
          {lowEndMode}
          {audioDevices}
          {preferredDevice}
          {resolverStatus}
          {discordRpcStatus}
          {appUpdate}
          {eqState}
          {accountsLibrary}
          {isSyncingAccounts}
          {isConnectingSpotify}
          onSetTheme={(m) => (themeMode = m)}
          onSetLowEnd={(v) => (lowEndMode = v)}
          onSelectAudioDevice={selectAudioDevice}
          onRefreshDevices={refreshAudioDevices}
          onClearCache={handleClearCache}
          onSetDownloadConfig={handleSetDownloadConfig}
          onSetDiscordRpcConfig={handleSetDiscordRpcConfig}
          onRefreshDiscordRpcStatus={refreshDiscordRpcStatus}
          onCheckUpdate={() => runAppUpdate(false)}
          onUpdateEqConfig={handleUpdateEqConfig}
          onSelectEqPreset={handleSelectEqPreset}
          onImportAutoeqFile={handleImportAutoeqFile}
          onImportAutoeqText={handleImportAutoeqText}
          onOpenYtmLogin={handleOpenYtmLogin}
          onConnectYtmCookies={handleConnectYtmCookies}
          onDisconnectYtm={handleDisconnectYtm}
          onSaveSpotifyClientId={handleSaveSpotifyClientId}
          onConnectSpotify={handleConnectSpotify}
          onOpenSpotifyLogin={handleOpenSpotifyLogin}
          onConnectSpotifyCookie={handleConnectSpotifyCookie}
          onImportSpotifyLink={handleImportSpotifyLink}
          onDisconnectSpotify={handleDisconnectSpotify}
          onSyncAccounts={handleSyncAccounts}
          {formatBytes}
        />
      {/if}
    </main>
  </div>

  <!-- Screen 1 Inspired Floating Frosted Pill Player Dock -->
  <footer class="floating-dock">
    <div class="seek-row">
      <span class="time">{formatMs(positionMs)}</span>
      <input
        class="slider seek-slider"
        type="range"
        min="0"
        max={Math.max(1, durationMs)}
        value={Math.min(positionMs, Math.max(1, durationMs))}
        oninput={handleSeekInput}
        onchange={handleSeekCommit}
        disabled={!currentTrack}
      />
      <span class="time">{formatMs(durationMs)}</span>
    </div>

    <div class="controls-row">
      <button
        type="button"
        class="dock-left"
        onclick={() => (activeTab = "stage")}
        title="Open Now Playing view"
      >
        <img
          class="mini-art"
          src={coverFor(currentTrack) ?? sonidoLogo}
          alt=""
          referrerpolicy="no-referrer"
          onerror={(e) => {
            const img = e.currentTarget as HTMLImageElement;
            if (img.src !== sonidoLogo) img.src = sonidoLogo;
          }}
        />
        <div class="mini-meta">
          <span class="mini-title">{currentTrack?.title ?? "Ready to play"}</span>
          <span class="mini-artist">{currentTrack?.artist ?? "Search or pick any song to play"}</span>
        </div>
      </button>

      <div class="transport">
        <button
          type="button"
          class="icon-btn"
          class:active={shuffleEnabled}
          aria-pressed={shuffleEnabled}
          onclick={() => toggleShuffle()}
          title={shuffleEnabled ? "Shuffle: On" : "Shuffle: Off"}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
        <button type="button" class="icon-btn" onclick={handlePrev} title="Previous">⏮</button>
        <button type="button" class="play-btn" onclick={handleTogglePlay} title="Play / Pause (Space)">
          {isPlaying ? "⏸" : "▶"}
        </button>
        <button type="button" class="icon-btn" onclick={handleNext} title="Next">⏭</button>
        <button
          type="button"
          class="icon-btn repeat-btn"
          class:active={repeatMode !== "off"}
          aria-label={`Repeat: ${repeatMode}`}
          onclick={handleCycleRepeat}
          title={repeatMode === "one" ? "Repeat: One" : repeatMode === "all" ? "Repeat: All" : "Repeat: Off"}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2">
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
          class="icon-btn"
          class:active={autoQueueEnabled}
          aria-pressed={autoQueueEnabled}
          onclick={toggleAutoQueue}
          title={autoQueueEnabled ? "Auto-Add YTM & Spotify Songs: On" : "Auto-Add YTM & Spotify Songs: Off"}
        >
          <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18.178 8c5.096 0 5.096 8 0 8-5.095 0-7.133-8-12.739-8-4.585 0-4.585 8 0 8 5.606 0 7.644-8 12.74-8z" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
        <button type="button" class="icon-btn" onclick={handleStop} title="Stop">⏹</button>
      </div>

      <div class="volume-box">
        <div class="audio-wrap">
          <button
            type="button"
            class="pill-mini"
            onclick={() => {
              const next = !showAudioMenu;
              closePopovers();
              showAudioMenu = next;
              if (showAudioMenu) refreshAudioDevices();
            }}
            title="Audio Output Device"
            aria-label="Audio Output Device"
          >
            <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" stroke-linejoin="round" />
              {#if volume <= 0.01}
                <path d="m22 9-6 6M16 9l6 6" stroke-linecap="round" />
              {:else if volume < 0.5}
                <path d="M15.54 8.46a5 5 0 0 1 0 7.07" stroke-linecap="round" />
              {:else}
                <path d="M15.54 8.46a5 5 0 0 1 0 7.07" stroke-linecap="round" />
                <path d="M19.07 4.93a10 10 0 0 1 0 14.14" stroke-linecap="round" />
              {/if}
            </svg>
          </button>

          {#if showAudioMenu}
            <div class="popover audio-popover">
              <div class="pop-row">
                <strong>Audio Output</strong>
                <button type="button" class="mini-switch" onclick={() => selectAudioDevice(preferredDevice)}>Reconnect</button>
              </div>
              <button type="button" class="device-item" class:active={preferredDevice === null} onclick={() => selectAudioDevice(null)}>
                Auto (Windows Default)
              </button>
              {#each audioDevices as dev (dev.name)}
                <button type="button" class="device-item" class:active={dev.isActive && preferredDevice === dev.name} onclick={() => selectAudioDevice(dev.name)}>
                  <span class="dev-ellipsis">{dev.name}</span>
                  {#if dev.isActive}
                    <span class="badge-cached">Active</span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
        <input class="slider vol-slider" type="range" min="0" max="1" step="0.01" value={volume} oninput={handleVolumeInput} />
      </div>
    </div>
  </footer>
</div>
{/if}

<style>
  .cinema-shell {
    width: 100%;
    height: 100%;
  }

  .app-shell {
    position: relative;
    display: grid;
    grid-template-rows: 64px 1fr auto;
    height: 100%;
    background: var(--bg-base);
    color: var(--text-primary);
    overflow: hidden;
  }

  .ambient-backdrop {
    position: absolute;
    inset: -12%;
    z-index: 0;
    background-size: cover;
    background-position: center;
    filter: blur(72px) saturate(115%);
    opacity: 0.22;
    pointer-events: none;
    transform: translate3d(0, 0, 0) scale(1.08);
    will-change: transform;
    contain: strict;
  }

  :global(:root[data-theme="light"]) .ambient-backdrop {
    opacity: 0.14;
    filter: blur(78px) saturate(110%);
  }

  :where(.app-shell > :not(.ambient-backdrop)) {
    position: relative;
  }

  .app-shell.drop-active {
    outline: 2px dashed var(--glass-border-strong);
    outline-offset: -6px;
  }

  .topbar {
    position: relative;
    z-index: 60;
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 16px;
    padding: 0 20px;
    background: var(--bg-panel);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border-bottom: 1px solid var(--glass-border);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    letter-spacing: 0.16em;
    font-size: 0.92rem;
    color: var(--text-primary);
    background: transparent;
    border: none;
    cursor: pointer;
  }

  .brand-logo {
    width: 30px;
    height: 30px;
    border-radius: 9px;
    object-fit: cover;
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
  }

  .search-form {
    display: flex;
    gap: 8px;
    max-width: 460px;
    width: 100%;
    justify-self: center;
  }

  .search-form input {
    flex: 1;
    padding: 8px 15px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    font: inherit;
    font-size: 0.84rem;
    outline: none;
    transition: border-color 0.14s ease, background 0.14s ease;
  }

  .search-form input:focus {
    border-color: var(--glass-border-strong);
    background: var(--bg-glass-strong);
  }

  .search-btn {
    padding: 8px 16px;
    border-radius: 999px;
    border: none;
    font-size: 0.82rem;
    font-weight: 600;
    background: var(--accent);
    color: var(--accent-contrast);
    cursor: pointer;
    box-shadow: var(--glass-shadow-soft);
  }

  .topbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .resolver-wrap {
    position: relative;
  }

  .glow-split {
    display: flex;
    align-items: center;
  }

  .pill-ctrl,
  .pill-btn,
  .pill-mini {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 12px;
    border-radius: 999px;
    font-size: 0.8rem;
    font-weight: 500;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .pill-mini {
    padding: 5px 10px;
    font-size: 0.76rem;
  }

  .pill-ctrl.left {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
  }

  .pill-ctrl.right {
    border-top-left-radius: 0;
    border-bottom-left-radius: 0;
    border-left: none;
    padding: 7px 9px;
  }

  .pill-ctrl.on {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .pill-btn:hover,
  .pill-mini:hover,
  .pill-ctrl:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .pill-btn.accent,
  .pill-mini.accent {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .glow-swatch {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 1px solid var(--glass-border);
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--text-primary);
    opacity: 0.85;
  }

  .popover {
    position: absolute;
    right: 0;
    top: calc(100% + 10px);
    width: 272px;
    max-height: calc(100vh - 96px);
    overflow-y: auto;
    padding: 15px;
    border-radius: 22px;
    background: var(--bg-popover);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border-strong);
    box-shadow: var(--glass-shadow);
    z-index: 120;
    display: flex;
    flex-direction: column;
    gap: 10px;
    font-size: 0.8rem;
    color: var(--text-primary);
  }

  .pop-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    color: var(--text-secondary);
  }

  .pop-field,
  .pop-slider {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 0.78rem;
  }

  .pop-actions {
    display: flex;
    gap: 6px;
  }

  .mode-pills,
  .color-mode-tabs {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }

  .mode-pills button,
  .color-mode-tabs button {
    padding: 5px 10px;
    border-radius: 999px;
    font-size: 0.73rem;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    cursor: pointer;
  }

  .mode-pills button.active,
  .color-mode-tabs button.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .mini-switch {
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 0.7rem;
    font-weight: 600;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    cursor: pointer;
  }

  .mini-switch.on {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .swatches {
    display: flex;
    gap: 6px;
  }

  .swatch {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 1px solid var(--glass-border-strong);
  }

  .custom-color-row {
    display: flex;
    gap: 12px;
  }

  .color-dot-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.74rem;
  }

  .monitor-select {
    padding: 6px 10px;
    border-radius: 10px;
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border: 1px solid var(--glass-border);
  }

  .main-body {
    position: relative;
    z-index: 1;
    display: grid;
    grid-template-columns: 230px 1fr;
    min-height: 0;
    overflow: hidden;
    transition: grid-template-columns 0.18s ease;
  }

  .main-body.rail-collapsed {
    grid-template-columns: 64px 1fr;
  }

  .nav-rail {
    background: var(--bg-panel);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border-right: 1px solid var(--glass-border);
    padding: 16px 12px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-height: 0;
  }

  .nav-rail.collapsed {
    padding: 14px 8px;
    align-items: center;
  }

  .nav-rail.collapsed .nav-links {
    width: 100%;
    align-items: center;
    gap: 6px;
  }

  .nav-rail.collapsed .nav-item {
    position: relative;
    width: 44px;
    height: 42px;
    padding: 0;
    justify-content: center;
    border-radius: 14px;
  }

  .nav-badge.compact {
    position: absolute;
    top: 3px;
    right: 3px;
    margin-left: 0;
    font-size: 0.6rem;
    padding: 1px 5px;
    line-height: 1.2;
  }

  .rail-footer {
    margin-top: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    align-items: center;
  }

  .nav-rail:not(.collapsed) .rail-footer {
    align-items: stretch;
  }

  .nav-links {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 14px;
    font-size: 0.85rem;
    font-weight: 500;
    color: var(--text-secondary);
    background: transparent;
    border: 1px solid transparent;
    text-align: left;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
  }

  .nav-item:hover {
    background: var(--bg-glass-pill);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border);
    color: var(--text-primary);
    font-weight: 600;
    box-shadow: var(--glass-shadow-soft);
  }

  .nav-ico {
    width: 18px;
    text-align: center;
    font-size: 0.96rem;
  }

  .nav-badge {
    margin-left: auto;
    font-size: 0.7rem;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--text-primary);
  }

  .rail-queue {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 10px;
    border-top: 1px solid var(--glass-border);
  }

  .rail-queue-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.72rem;
    font-weight: 700;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    padding: 0 4px;
  }

  .rail-queue-head button {
    font-size: 0.72rem;
    color: var(--text-primary);
    background: transparent;
    border: none;
    font-weight: 600;
    cursor: pointer;
  }

  .rail-empty {
    font-size: 0.76rem;
    color: var(--text-muted);
    padding: 6px 4px;
    line-height: 1.4;
  }

  .rail-list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .rail-track {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 9px;
    border-radius: 11px;
    font-size: 0.78rem;
    color: var(--text-secondary);
    background: transparent;
    border: 1px solid transparent;
    text-align: left;
    cursor: pointer;
  }

  .rail-track:hover {
    background: var(--bg-glass-pill);
    color: var(--text-primary);
  }

  .rail-track.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border);
    color: var(--text-primary);
    font-weight: 600;
  }

  .rt-num {
    font-size: 0.7rem;
    opacity: 0.6;
    width: 16px;
  }

  .rt-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .low-end-badge {
    padding: 7px 10px;
    border-radius: 12px;
    font-size: 0.72rem;
    font-weight: 600;
    background: var(--bg-glass-pill);
    color: var(--text-secondary);
    border: 1px solid var(--glass-border);
    text-align: center;
  }

  .content-canvas {
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 22px 26px;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    contain: layout style;
    will-change: scroll-position;
  }

  .error-banner {
    padding: 10px 15px;
    border-radius: 16px;
    background: var(--danger-bg);
    border: 1px solid var(--glass-border-strong);
    color: var(--danger-text);
    font-size: 0.84rem;
  }

  .discover-view {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-height: 100%;
  }

  .discover-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 12px;
  }

  .discover-head h1 {
    margin: 0;
    font-size: 1.8rem;
    font-weight: 700;
    letter-spacing: -0.025em;
  }

  .discover-head p {
    font-size: 0.86rem;
    color: var(--text-secondary);
    margin: 4px 0 0;
  }

  .discover-tools {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .source-switch {
    display: inline-flex;
    gap: 4px;
    padding: 3px;
    border-radius: 999px;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
  }

  .discover-empty {
    margin: auto;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 40px 20px;
    color: var(--text-secondary);
    max-width: 460px;
  }

  .discover-empty h3 {
    margin: 0;
    color: var(--text-primary);
    font-size: 1.2rem;
  }

  .hero-logo {
    width: 78px;
    height: 78px;
    border-radius: 22px;
    object-fit: cover;
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
  }

  .search-results {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .result-row {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    transition: background 0.14s ease, border-color 0.14s ease;
  }

  .result-row:hover {
    background: var(--bg-card-hover);
    border-color: var(--glass-border-strong);
  }

  .result-row.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border-strong);
  }

  .result-main {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: 50px 1fr auto;
    align-items: center;
    gap: 14px;
    padding: 4px;
    border: none;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .result-art {
    width: 50px;
    height: 50px;
    border-radius: 12px;
    object-fit: cover;
  }

  .result-info {
    min-width: 0;
  }

  .result-title {
    font-size: 0.92rem;
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .result-sub {
    font-size: 0.78rem;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .result-dur {
    font-size: 0.78rem;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .result-more-wrap {
    position: relative;
    flex-shrink: 0;
  }

  .more-dots-btn {
    width: 34px;
    height: 34px;
    border-radius: 999px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    display: grid;
    place-items: center;
    font-size: 1.15rem;
    letter-spacing: 0.05em;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
  }

  .more-dots-btn:hover {
    background: var(--bg-glass-pill);
    border-color: var(--glass-border);
    color: var(--text-primary);
  }

  .track-menu {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 80;
    min-width: 190px;
    padding: 6px;
    border-radius: 16px;
    background: var(--bg-popover);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border-strong);
    box-shadow: var(--glass-shadow);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .track-menu button {
    border: none;
    background: transparent;
    color: var(--text-primary);
    text-align: left;
    padding: 8px 12px;
    border-radius: 10px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.12s ease;
  }

  .track-menu button:hover:not(:disabled) {
    background: var(--bg-card-hover);
  }

  .track-menu button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .badge-cached {
    font-size: 0.68rem;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--accent-soft);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    font-weight: 600;
  }

  .badge-logo,
  .accounts-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  /* Synced Lyrics View — Pure Apple Liquid Glass */
  .lyrics-stage {
    flex: 1;
    min-height: 440px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border-radius: 28px;
    padding: 22px 26px;
    color: var(--text-primary);
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow);
  }

  .lyrics-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .lyrics-meta,
  .lyrics-tools {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .lyrics-stage :global(.pill-mini) {
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-color: var(--glass-border);
  }

  .lyrics-source,
  .lyrics-offset {
    font-size: 0.76rem;
    color: var(--text-secondary);
  }

  .lp-dropdown-wrap {
    position: relative;
  }

  .lp-trigger {
    gap: 7px;
  }

  .lp-menu {
    width: 224px;
    padding: 12px;
    gap: 6px;
    z-index: 130;
  }

  .lp-option {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 11px;
    border-radius: 12px;
    font-size: 0.78rem;
    font-weight: 500;
    color: var(--text-secondary);
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    text-align: left;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
  }

  .lp-option:hover {
    background: var(--bg-card-hover);
    color: var(--text-primary);
  }

  .lp-option.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .lp-check {
    font-size: 0.78rem;
    font-weight: 700;
  }

  :global(.monitor-select option) {
    background: #14161b;
    color: #f5f5f7;
  }

  :global(:root[data-theme="light"] .monitor-select option) {
    background: #ffffff;
    color: #141519;
  }

  .lyrics-scroll {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 22px 10px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .lyrics-empty {
    margin: auto;
    text-align: center;
    color: var(--text-secondary);
    max-width: 440px;
    line-height: 1.5;
  }

  .lyric-line {
    width: 100%;
    text-align: left;
    display: flex;
    flex-wrap: wrap;
    gap: 0.3em;
    padding: 9px 14px;
    border-radius: 14px;
    background: transparent;
    border: 1px solid transparent;
    font-size: 1.48rem;
    font-weight: 700;
    line-height: 1.35;
    letter-spacing: -0.02em;
    color: var(--text-muted);
    cursor: pointer;
    transform: scale(0.985);
    transform-origin: left center;
    transition: transform 0.25s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.25s ease, background 0.2s ease;
  }

  .lyric-line.past {
    opacity: 0.56;
  }

  .lyric-line.active {
    transform: scale(1.025);
    opacity: 1;
    background: var(--bg-card);
    border-color: var(--glass-border);
  }

  .lyric-line.plain {
    font-size: 1.08rem;
    font-weight: 500;
    color: var(--text-secondary);
    transform: none;
    cursor: default;
  }

  .lyric-word {
    display: inline-block;
    color: transparent;
    background-image: linear-gradient(
      90deg,
      var(--text-primary) 0%,
      var(--text-primary) var(--wp, 0%),
      var(--text-muted) var(--wp, 0%),
      var(--text-muted) 100%
    );
    -webkit-background-clip: text;
    background-clip: text;
    transform: translateY(var(--wlift, 0px));
  }

  .lyric-line:not(.active):not(.past) .lyric-word {
    background-image: none;
    color: var(--text-muted);
  }

  .lyric-line.past .lyric-word {
    background-image: none;
    color: var(--text-secondary);
  }

  .lyric-interlude {
    color: var(--text-muted);
    letter-spacing: 0.2em;
  }

  /* Floating Apple Liquid Glass Bottom Pill Dock */
  .floating-dock {
    position: relative;
    z-index: 45;
    margin: 0 20px 16px;
    padding: 12px 22px;
    border-radius: 28px;
    background: var(--bg-panel);
    border: 1px solid var(--glass-border-strong);
    box-shadow: var(--glass-shadow);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .seek-row {
    display: grid;
    grid-template-columns: 42px 1fr 42px;
    align-items: center;
    gap: 10px;
  }

  .time {
    font-size: 0.72rem;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  .controls-row {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
  }

  .dock-left {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    background: transparent;
    border: none;
    color: var(--text-primary);
    text-align: left;
    cursor: pointer;
  }

  .mini-art {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    object-fit: cover;
    border: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  .mini-meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .mini-title {
    font-size: 0.85rem;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-artist {
    font-size: 0.74rem;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .icon-btn {
    position: relative;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    cursor: pointer;
    transition: background 0.14s ease, border-color 0.14s ease, color 0.14s ease;
  }

  .icon-btn:hover {
    background: var(--bg-card-hover);
  }

  .icon-btn.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .repeat-one-badge {
    position: absolute;
    font-size: 0.56rem;
    font-weight: 800;
    line-height: 1;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    pointer-events: none;
  }

  .play-btn {
    width: 54px;
    height: 38px;
    border-radius: 999px;
    border: none;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-contrast);
    font-weight: 700;
    font-size: 0.96rem;
    cursor: pointer;
    box-shadow: var(--glass-shadow-soft);
  }

  .play-btn:hover {
    opacity: 0.92;
  }

  .volume-box {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .slider {
    accent-color: var(--slider-fill);
    cursor: pointer;
  }

  .vol-slider {
    width: 96px;
  }

  .audio-wrap {
    position: relative;
  }

  .audio-popover {
    top: auto;
    bottom: calc(100% + 12px);
    right: 0;
    width: 280px;
  }

  .device-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 12px;
    text-align: left;
    font-size: 0.78rem;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    color: var(--text-primary);
    cursor: pointer;
  }

  .device-item.active {
    border-color: var(--glass-border-strong);
    background: var(--bg-glass-strong);
    font-weight: 600;
  }

  .dev-ellipsis {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
