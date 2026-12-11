<script lang="ts">
  import ProviderLogo from "./ProviderLogo.svelte";
  import type {
    AppUpdateState,
    AudioDeviceInfo,
    DiscordRpcConfig,
    DiscordRpcStatus,
    EqConfig,
    EqStateResponse,
    ResolverStatus,
    SyncedLibraryPayload,
  } from "../types";

  interface Props {
    themeMode: "dark" | "light";
    lowEndMode: boolean;
    audioDevices: AudioDeviceInfo[];
    preferredDevice: string | null;
    resolverStatus: ResolverStatus | null;
    discordRpcStatus: DiscordRpcStatus | null;
    appUpdate: AppUpdateState;
    eqState: EqStateResponse;
    accountsLibrary: SyncedLibraryPayload;
    isSyncingAccounts: boolean;
    isConnectingSpotify: boolean;
    onSetTheme: (mode: "dark" | "light") => void;
    onSetLowEnd: (enabled: boolean) => void;
    onSelectAudioDevice: (name: string) => void;
    onRefreshDevices: () => void;
    onClearCache: () => void;
    onSetDownloadConfig: (maxBytes?: number, autoCachePlays?: number) => Promise<void>;
    onSetDiscordRpcConfig: (config: DiscordRpcConfig) => Promise<void>;
    onRefreshDiscordRpcStatus: () => void;
    onCheckUpdate: () => Promise<void>;
    onUpdateEqConfig: (config: EqConfig) => void;
    onSelectEqPreset: (preset: string) => void;
    onImportAutoeqFile: () => void;
    onImportAutoeqText: (text: string, name?: string) => Promise<void>;
    onOpenYtmLogin: () => Promise<void>;
    onConnectYtmCookies: (cookies: string) => Promise<void>;
    onDisconnectYtm: () => Promise<void>;
    onSaveSpotifyClientId: (clientId: string) => Promise<void>;
    onConnectSpotify: (clientId: string) => Promise<void>;
    onOpenSpotifyLogin: () => Promise<void>;
    onConnectSpotifyCookie: (cookies: string) => Promise<void>;
    onImportSpotifyLink: (url: string) => Promise<void>;
    onDisconnectSpotify: () => Promise<void>;
    onSyncAccounts: () => Promise<void>;
    formatBytes: (bytes: number) => string;
  }

  let {
    themeMode,
    lowEndMode,
    audioDevices,
    preferredDevice,
    resolverStatus,
    discordRpcStatus,
    appUpdate,
    eqState,
    accountsLibrary,
    isSyncingAccounts,
    isConnectingSpotify,
    onSetTheme,
    onSetLowEnd,
    onSelectAudioDevice,
    onRefreshDevices,
    onClearCache,
    onSetDownloadConfig,
    onSetDiscordRpcConfig,
    onRefreshDiscordRpcStatus,
    onCheckUpdate,
    onUpdateEqConfig,
    onSelectEqPreset,
    onImportAutoeqFile,
    onImportAutoeqText,
    onOpenYtmLogin,
    onConnectYtmCookies,
    onDisconnectYtm,
    onSaveSpotifyClientId,
    onConnectSpotify,
    onOpenSpotifyLogin,
    onConnectSpotifyCookie,
    onImportSpotifyLink,
    onDisconnectSpotify,
    onSyncAccounts,
    formatBytes,
  }: Props = $props();

  let pasteOpen = $state(false);
  let pasteName = $state("");
  let pasteText = $state("");
  let pasteError = $state<string | null>(null);

  let ytmCookieOpen = $state(false);
  let ytmCookieInput = $state("");
  let ytmActionError = $state<string | null>(null);
  let isConnectingYtm = $state(false);

  let spotifyClientIdInput = $state("");
  let spotifyActionError = $state<string | null>(null);
  let spotifyCookieOpen = $state(false);
  let spotifyCookieInput = $state("");
  let isConnectingSpotifyCookie = $state(false);
  let spotifyOauthOpen = $state(false);
  let spotifyLinkInput = $state("");
  let isImportingSpotifyLink = $state(false);
  let copiedRedirect = $state(false);

  const DOWNLOAD_LIMIT_PRESETS = [
    { label: "500 MB", bytes: 500 * 1024 * 1024 },
    { label: "1 GB", bytes: 1024 * 1024 * 1024 },
    { label: "1.5 GB", bytes: 1536 * 1024 * 1024 },
    { label: "3 GB", bytes: 3 * 1024 * 1024 * 1024 },
    { label: "5 GB", bytes: 5 * 1024 * 1024 * 1024 },
  ];
  const AUTO_SAVE_PLAY_OPTIONS = [2, 3, 5];

  let customSizeInput = $state("");
  let customSizeUnit = $state<"MB" | "GB">("GB");
  let customPlaysInput = $state("");

  const activeDiscordCfg = $derived<DiscordRpcConfig>(
    discordRpcStatus?.config ?? {
      enabled: true,
      showTimestamps: true,
      clearOnPause: false,
      showButtons: true,
    },
  );

  async function toggleDiscordField(
    patch: Partial<DiscordRpcConfig>,
  ) {
    await onSetDiscordRpcConfig({
      ...activeDiscordCfg,
      ...patch,
    });
  }

  async function applyCustomSize() {
    const val = Number(customSizeInput);
    if (!Number.isFinite(val) || val <= 0) return;
    const multiplier = customSizeUnit === "GB" ? 1024 * 1024 * 1024 : 1024 * 1024;
    const bytes = Math.round(val * multiplier);
    await onSetDownloadConfig(bytes, undefined);
    customSizeInput = "";
  }

  async function applyCustomPlays() {
    const val = Math.round(Number(customPlaysInput));
    if (!Number.isFinite(val) || val < 1) return;
    await onSetDownloadConfig(undefined, Math.min(100, val));
    customPlaysInput = "";
  }

  $effect(() => {
    const saved = accountsLibrary.accounts.spotifyClientId;
    if (saved && !spotifyClientIdInput) {
      spotifyClientIdInput = saved;
    }
  });

  async function handleYtmSignIn() {
    ytmActionError = null;
    try {
      await onOpenYtmLogin();
    } catch (e) {
      ytmActionError = String(e);
    }
  }

  async function handleYtmCookieSubmit() {
    ytmActionError = null;
    isConnectingYtm = true;
    try {
      await onConnectYtmCookies(ytmCookieInput);
      ytmCookieOpen = false;
      ytmCookieInput = "";
    } catch (e) {
      ytmActionError = String(e);
    } finally {
      isConnectingYtm = false;
    }
  }

  async function handleSpotifyWebSignIn() {
    spotifyActionError = null;
    try {
      await onOpenSpotifyLogin();
    } catch (e) {
      spotifyActionError = String(e);
    }
  }

  async function handleSpotifyCookieSubmit() {
    spotifyActionError = null;
    isConnectingSpotifyCookie = true;
    try {
      await onConnectSpotifyCookie(spotifyCookieInput);
      spotifyCookieOpen = false;
      spotifyCookieInput = "";
    } catch (e) {
      spotifyActionError = String(e);
    } finally {
      isConnectingSpotifyCookie = false;
    }
  }

  async function handleSpotifyConnect() {
    spotifyActionError = null;
    try {
      const cid = spotifyClientIdInput.trim();
      if (cid) {
        await onSaveSpotifyClientId(cid);
      }
      await onConnectSpotify(cid);
    } catch (e) {
      spotifyActionError = String(e);
    }
  }

  async function handleImportSpotifyUrl() {
    if (!spotifyLinkInput.trim()) return;
    spotifyActionError = null;
    isImportingSpotifyLink = true;
    try {
      await onImportSpotifyLink(spotifyLinkInput.trim());
      spotifyLinkInput = "";
    } catch (e) {
      spotifyActionError = String(e);
    } finally {
      isImportingSpotifyLink = false;
    }
  }

  async function copyRedirectUri() {
    try {
      await navigator.clipboard.writeText(accountsLibrary.accounts.spotifyRedirectUri);
      copiedRedirect = true;
      setTimeout(() => (copiedRedirect = false), 1800);
    } catch {
      // ignore clipboard restrictions
    }
  }

  const eq = $derived(eqState.config);

  function cloneEq(overrides: Partial<EqConfig> = {}): EqConfig {
    return {
      ...eq,
      bands: eq.bands.map((b) => ({ ...b })),
      ...overrides,
    };
  }

  function updateBandGain(index: number, gainDb: number) {
    const bands = eq.bands.map((b, i) => (i === index ? { ...b, gainDb } : { ...b }));
    onUpdateEqConfig({
      ...eq,
      preset: eq.preset === "autoeq" ? "autoeq" : "custom",
      bands,
    });
  }

  function toggleBand(index: number) {
    const bands = eq.bands.map((b, i) => (i === index ? { ...b, enabled: !b.enabled } : { ...b }));
    onUpdateEqConfig({
      ...eq,
      preset: eq.preset === "autoeq" ? "autoeq" : "custom",
      bands,
    });
  }

  function formatFreq(hz: number): string {
    if (hz >= 1000) {
      const k = hz / 1000;
      return Number.isInteger(k) ? `${k}k` : `${k.toFixed(1)}k`;
    }
    return `${Math.round(hz)}`;
  }

  function shortFilterTag(filterType: string): string {
    switch (filterType) {
      case "lowShelf":
        return "LS";
      case "highShelf":
        return "HS";
      case "lowPass":
        return "LP";
      case "highPass":
        return "HP";
      default:
        return "PK";
    }
  }

  const curvePath = $derived.by(() => {
    const freqs = eqState.curveFreqsHz;
    const gains = eqState.curveGainsDb;
    if (!freqs.length || freqs.length !== gains.length) {
      return "M 0 75 L 600 75";
    }
    const minLog = Math.log10(20);
    const maxLog = Math.log10(20000);
    const pts = freqs.map((f, i) => {
      const x = ((Math.log10(Math.max(20, Math.min(20000, f))) - minLog) / (maxLog - minLog)) * 600;
      const g = Math.max(-14, Math.min(14, gains[i]));
      const y = 75 - (g / 14) * 62;
      return `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`;
    });
    return pts.join(" ");
  });

  const curveFillPath = $derived(`${curvePath} L 600 75 L 0 75 Z`);

  async function submitPasteAutoeq() {
    pasteError = null;
    try {
      await onImportAutoeqText(pasteText, pasteName.trim() || undefined);
      pasteOpen = false;
      pasteText = "";
      pasteName = "";
    } catch (e) {
      pasteError = String(e);
    }
  }
</script>

<section class="settings-root">
  <header class="settings-head">
    <div>
      <span class="kicker">AUDIO ENGINE & APPEARANCE</span>
      <h1>Settings</h1>
    </div>

    <!-- Segmented Liquid Glass Dark / Light Switch -->
    <div class="segmented-glass" role="group" aria-label="Appearance mode">
      <button
        type="button"
        class:active={themeMode === "dark"}
        onclick={() => onSetTheme("dark")}
      >
        Dark Glass
      </button>
      <button
        type="button"
        class:active={themeMode === "light"}
        onclick={() => onSetTheme("light")}
      >
        Light Glass
      </button>
    </div>
  </header>

  <div class="settings-grid">
    <!-- Low-End Smooth Mode -->
    <div class="glass-card">
      <div class="card-row">
        <div>
          <h3>Low-End Smooth Mode</h3>
          <p>
            Turns off heavy glass blur and throttles visualizer frame rate to ~30 Hz for weaker GPUs without affecting audio quality.
          </p>
        </div>
        <button
          type="button"
          class="ios-switch"
          class:on={lowEndMode}
          aria-label="Toggle Low-End Smooth Mode"
          aria-pressed={lowEndMode}
          onclick={() => onSetLowEnd(!lowEndMode)}
        >
          <span class="knob"></span>
        </button>
      </div>
    </div>

    <!-- Audio Output Device -->
    <div class="glass-card">
      <div class="card-top">
        <div>
          <h3>Audio Output Device</h3>
          <p>Select your speakers, DAC, or headphones</p>
        </div>
        <button type="button" class="glass-btn" onclick={onRefreshDevices}>Refresh</button>
      </div>

      <div class="device-list">
        {#if audioDevices.length === 0}
          <span class="empty-note">Default system audio device active</span>
        {:else}
          {#each audioDevices as dev (dev.name)}
            {@const isSelected = preferredDevice ? preferredDevice === dev.name : dev.isDefault}
            <button
              type="button"
              class="device-row"
              class:active={isSelected}
              onclick={() => onSelectAudioDevice(dev.name)}
            >
              <span>{dev.name}</span>
              {#if isSelected}
                <span class="active-tag">Active</span>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>

    <!-- Real-Time Parametric DSP & AutoEQ Engine -->
    <div class="glass-card span-wide">
      <div class="card-top eq-head">
        <div>
          <div class="eq-title-row">
            <h3>Real-Time AutoEQ &amp; Parametric DSP</h3>
            <span class="eq-badge" class:active={eq.enabled}>
              {eq.enabled ? "DSP ACTIVE" : "BYPASSED"}
            </span>
            {#if eq.profileName}
              <span class="eq-profile-pill">{eq.profileName}</span>
            {/if}
          </div>
          <p>
            64-bit Rust biquad chain in the audio callback · Effective Preamp:
            <strong>{eqState.effectivePreampDb >= 0 ? "+" : ""}{eqState.effectivePreampDb.toFixed(1)} dB</strong>
          </p>
        </div>

        <div class="eq-head-actions">
          <select
            class="glass-select"
            value={eq.preset}
            aria-label="EQ Target Preset"
            onchange={(e) => onSelectEqPreset((e.target as HTMLSelectElement).value)}
          >
            <option value="flat">Flat Reference (Apple Pure)</option>
            <option value="harman">Harman Neutral</option>
            <option value="warm">Warm Acoustic</option>
            <option value="vocal">Vocal Clarity</option>
            <option value="vshape">V-Shape Punch</option>
            {#if eq.preset === "autoeq"}
              <option value="autoeq">AutoEQ: {eq.profileName ?? "Imported"}</option>
            {/if}
            {#if eq.preset === "custom"}
              <option value="custom">Custom Curve</option>
            {/if}
          </select>

          <button type="button" class="glass-btn" onclick={onImportAutoeqFile}>
            Import AutoEQ .txt
          </button>
          <button type="button" class="glass-btn" onclick={() => (pasteOpen = !pasteOpen)}>
            {pasteOpen ? "Close Paste" : "Paste Profile"}
          </button>
          <button type="button" class="glass-btn" onclick={() => onSelectEqPreset("flat")}>
            Reset
          </button>

          <button
            type="button"
            class="ios-switch"
            class:on={eq.enabled}
            aria-label="Toggle Parametric EQ DSP"
            aria-pressed={eq.enabled}
            onclick={() => onUpdateEqConfig(cloneEq({ enabled: !eq.enabled }))}
          >
            <span class="knob"></span>
          </button>
        </div>
      </div>

      {#if pasteOpen}
        <div class="autoeq-paste-box">
          <div class="paste-row">
            <input
              type="text"
              class="glass-input"
              placeholder="Profile name (optional, e.g. Sennheiser HD 600)"
              bind:value={pasteName}
            />
            <button type="button" class="glass-btn primary" onclick={submitPasteAutoeq}>
              Apply AutoEQ
            </button>
          </div>
          <textarea
            class="glass-textarea"
            rows="4"
            placeholder="Paste EqualizerAPO / AutoEQ parametric text (Preamp: -6.2 dB&#10;Filter 1: ON PK Fc 105 Hz Gain 5.5 dB Q 0.70)"
            bind:value={pasteText}
          ></textarea>
          {#if pasteError}
            <p class="paste-error">{pasteError}</p>
          {/if}
        </div>
      {/if}

      <div class="curve-box" class:dimmed={!eq.enabled}>
        <svg viewBox="0 0 600 150" preserveAspectRatio="none" class="curve-svg">
          <line x1="0" y1="13" x2="600" y2="13" stroke="currentColor" stroke-opacity="0.08" />
          <line x1="0" y1="44" x2="600" y2="44" stroke="currentColor" stroke-opacity="0.08" />
          <line x1="0" y1="75" x2="600" y2="75" stroke="currentColor" stroke-opacity="0.18" stroke-dasharray="4 4" />
          <line x1="0" y1="106" x2="600" y2="106" stroke="currentColor" stroke-opacity="0.08" />
          <line x1="0" y1="137" x2="600" y2="137" stroke="currentColor" stroke-opacity="0.08" />
          <path d={curveFillPath} fill="currentColor" fill-opacity="0.08" />
          <path
            d={curvePath}
            fill="none"
            stroke="currentColor"
            stroke-width="2.4"
            stroke-opacity={eq.enabled ? "0.94" : "0.35"}
          />
        </svg>
        <div class="curve-axis">
          <span>20 Hz</span>
          <span>100 Hz</span>
          <span>1 kHz</span>
          <span>10 kHz</span>
          <span>20 kHz</span>
        </div>
      </div>

      <div class="sliders-row">
        <label class="slider-control">
          <div class="slider-head">
            <span>Bass Shelf (105 Hz)</span>
            <strong>{eq.bassShelfDb >= 0 ? "+" : ""}{eq.bassShelfDb.toFixed(1)} dB</strong>
          </div>
          <input
            type="range"
            min="-6"
            max="12"
            step="0.5"
            value={eq.bassShelfDb}
            oninput={(e) =>
              onUpdateEqConfig(cloneEq({ bassShelfDb: parseFloat((e.target as HTMLInputElement).value) }))}
          />
        </label>

        <label class="slider-control">
          <div class="slider-head">
            <span>Spectral Tilt (1 kHz Pivot)</span>
            <strong>{eq.tiltDb >= 0 ? "+" : ""}{eq.tiltDb.toFixed(1)} dB</strong>
          </div>
          <input
            type="range"
            min="-6"
            max="6"
            step="0.5"
            value={eq.tiltDb}
            oninput={(e) =>
              onUpdateEqConfig(cloneEq({ tiltDb: parseFloat((e.target as HTMLInputElement).value) }))}
          />
        </label>

        <label class="slider-control">
          <div class="slider-head">
            <span>Preamp Trim ({eq.autoPreamp ? "Auto Headroom" : "Manual"})</span>
            <strong>{eq.preampDb >= 0 ? "+" : ""}{eq.preampDb.toFixed(1)} dB</strong>
          </div>
          <div class="preamp-row">
            <input
              type="range"
              min="-12"
              max="6"
              step="0.5"
              value={eq.preampDb}
              oninput={(e) =>
                onUpdateEqConfig(cloneEq({ preampDb: parseFloat((e.target as HTMLInputElement).value) }))}
            />
            <button
              type="button"
              class="mini-pill"
              class:on={eq.autoPreamp}
              onclick={() => onUpdateEqConfig(cloneEq({ autoPreamp: !eq.autoPreamp }))}
              title="Automatically attenuate preamp by peak positive EQ boost to prevent clipping"
            >
              Auto {eq.autoPreamp ? "ON" : "OFF"}
            </button>
          </div>
        </label>
      </div>

      <!-- Parametric / Graphic Band Rack -->
      <div class="bands-grid" class:dimmed={!eq.enabled}>
        {#each eq.bands as band, i (i)}
          <div class="band-col" class:disabled={!band.enabled}>
            <span class="band-gain">
              {band.gainDb >= 0 ? "+" : ""}{band.gainDb.toFixed(1)}
            </span>
            <input
              class="band-slider"
              type="range"
              min="-12"
              max="12"
              step="0.5"
              aria-label={`Band ${formatFreq(band.freqHz)} Hz gain`}
              value={band.gainDb}
              oninput={(e) => updateBandGain(i, parseFloat((e.target as HTMLInputElement).value))}
            />
            <button
              type="button"
              class="band-freq-btn"
              class:off={!band.enabled}
              onclick={() => toggleBand(i)}
              title={`Toggle ${formatFreq(band.freqHz)} Hz (${band.filterType}, Q=${band.q.toFixed(2)})`}
            >
              <span>{formatFreq(band.freqHz)}</span>
              <small>{shortFilterTag(band.filterType)}</small>
            </button>
          </div>
        {/each}
      </div>
    </div>

    <!-- Connected Music Accounts (YouTube Music & Spotify) -->
    <div class="glass-card span-wide">
      <div class="card-top eq-head">
        <div>
          <div class="eq-title-row">
            <h3>Connected Music Accounts</h3>
            {#if accountsLibrary.accounts.youtubeMusic.connected}
              <span class="eq-badge active brand-badge">
                <ProviderLogo provider="ytm" size={13} />
                <span>YTM CONNECTED</span>
              </span>
            {/if}
            {#if accountsLibrary.accounts.spotify.connected || accountsLibrary.playlists.some((p) => p.provider === "spotify")}
              <span class="eq-badge active brand-badge">
                <ProviderLogo provider="spotify" size={13} />
                <span>SPOTIFY {accountsLibrary.accounts.spotify.connected ? "CONNECTED" : "IMPORTED"}</span>
              </span>
            {/if}
          </div>
          <p>
            Connect YouTube Music, Spotify, or both to sync your playlists, liked songs, and listening picks locally (DPAPI-encrypted on Windows).
          </p>
        </div>
        {#if accountsLibrary.accounts.youtubeMusic.connected || accountsLibrary.accounts.spotify.connected}
          <button
            type="button"
            class="glass-btn"
            disabled={isSyncingAccounts}
            onclick={onSyncAccounts}
          >
            {isSyncingAccounts ? "Syncing..." : "Sync Library Now"}
          </button>
        {/if}
      </div>

      <div class="accounts-grid">
        <!-- YouTube Music Account -->
        <div class="account-box">
          <div class="account-head">
            <div class="avatar-stack">
              {#if accountsLibrary.accounts.youtubeMusic.avatarUrl}
                <img
                  src={accountsLibrary.accounts.youtubeMusic.avatarUrl}
                  alt="YouTube Music avatar"
                  class="account-avatar"
                  referrerpolicy="no-referrer"
                />
                <span class="avatar-logo-badge"><ProviderLogo provider="ytm" size={18} /></span>
              {:else}
                <div class="account-avatar logo-box">
                  <ProviderLogo provider="ytm" size={28} />
                </div>
              {/if}
            </div>
            <div class="account-meta">
              <strong class="brand-title">
                <ProviderLogo provider="ytm" size={16} />
                <span>YouTube Music</span>
              </strong>
              {#if accountsLibrary.accounts.youtubeMusic.connected}
                <span>
                  {accountsLibrary.accounts.youtubeMusic.displayName ?? "Signed In"}
                  {accountsLibrary.accounts.youtubeMusic.handle
                    ? ` (${accountsLibrary.accounts.youtubeMusic.handle})`
                    : ""}
                </span>
                <small>
                  {accountsLibrary.accounts.youtubeMusic.playlistCount} playlists ·
                  {accountsLibrary.accounts.youtubeMusic.likedCount} liked songs
                </small>
              {:else}
                <span>Not connected · Sync playlists, Liked Music & history</span>
              {/if}
            </div>
          </div>

          <div class="account-actions">
            {#if accountsLibrary.accounts.youtubeMusic.connected}
              <button type="button" class="glass-btn" onclick={handleYtmSignIn}>
                Switch Account
              </button>
              <button type="button" class="glass-btn" onclick={onDisconnectYtm}>
                Disconnect
              </button>
            {:else}
              <button type="button" class="glass-btn primary" onclick={handleYtmSignIn}>
                Sign in with YouTube Music
              </button>
              <button
                type="button"
                class="glass-btn"
                onclick={() => (ytmCookieOpen = !ytmCookieOpen)}
              >
                {ytmCookieOpen ? "Close Cookies" : "Paste Cookies"}
              </button>
            {/if}
          </div>

          {#if ytmCookieOpen}
            <div class="autoeq-paste-box">
              <textarea
                class="glass-textarea"
                rows="3"
                placeholder="Paste Cookie header or Cookie-Editor JSON from music.youtube.com (must include SAPISID / __Secure-3PAPISID)"
                bind:value={ytmCookieInput}
              ></textarea>
              <div class="account-actions">
                <button
                  type="button"
                  class="glass-btn primary"
                  disabled={isConnectingYtm}
                  onclick={handleYtmCookieSubmit}
                >
                  {isConnectingYtm ? "Verifying..." : "Connect with Cookies"}
                </button>
              </div>
            </div>
          {/if}

          {#if ytmActionError || accountsLibrary.accounts.youtubeMusic.lastError}
            <p class="paste-error">
              {ytmActionError ?? accountsLibrary.accounts.youtubeMusic.lastError}
            </p>
          {/if}
        </div>

        <!-- Spotify Account -->
        <div class="account-box">
          <div class="account-head">
            <div class="avatar-stack">
              {#if accountsLibrary.accounts.spotify.avatarUrl}
                <img
                  src={accountsLibrary.accounts.spotify.avatarUrl}
                  alt="Spotify avatar"
                  class="account-avatar"
                  referrerpolicy="no-referrer"
                />
                <span class="avatar-logo-badge"><ProviderLogo provider="spotify" size={18} /></span>
              {:else}
                <div class="account-avatar logo-box">
                  <ProviderLogo provider="spotify" size={28} />
                </div>
              {/if}
            </div>
            <div class="account-meta">
              <strong class="brand-title">
                <ProviderLogo provider="spotify" size={16} />
                <span>Spotify</span>
              </strong>
              {#if accountsLibrary.accounts.spotify.connected}
                <span>
                  {accountsLibrary.accounts.spotify.displayName ?? "Signed In"}
                  {accountsLibrary.accounts.spotify.handle
                    ? ` (${accountsLibrary.accounts.spotify.handle})`
                    : ""}
                </span>
                <small>
                  {accountsLibrary.accounts.spotify.playlistCount} playlists ·
                  {accountsLibrary.accounts.spotify.likedCount} liked songs
                </small>
              {:else}
                <span>Sign in via Spotify Web (Free &amp; Premium) or paste sp_dc cookie — no API key needed</span>
              {/if}
            </div>
          </div>

          <div class="account-actions">
            {#if accountsLibrary.accounts.spotify.connected}
              <button
                type="button"
                class="glass-btn"
                onclick={handleSpotifyWebSignIn}
              >
                Switch / Refresh Web
              </button>
              <button
                type="button"
                class="glass-btn"
                onclick={() => (spotifyCookieOpen = !spotifyCookieOpen)}
              >
                {spotifyCookieOpen ? "Close sp_dc" : "Paste sp_dc"}
              </button>
              <button
                type="button"
                class="glass-btn"
                onclick={() => (spotifyOauthOpen = !spotifyOauthOpen)}
              >
                {spotifyOauthOpen ? "Hide OAuth" : "OAuth API"}
              </button>
              <button type="button" class="glass-btn" onclick={onDisconnectSpotify}>
                Disconnect
              </button>
            {:else}
              <button
                type="button"
                class="glass-btn primary"
                onclick={handleSpotifyWebSignIn}
              >
                Sign in with Spotify Web
              </button>
              <button
                type="button"
                class="glass-btn"
                onclick={() => (spotifyCookieOpen = !spotifyCookieOpen)}
              >
                {spotifyCookieOpen ? "Close sp_dc" : "Paste sp_dc Cookie"}
              </button>
              <button
                type="button"
                class="glass-btn"
                onclick={() => (spotifyOauthOpen = !spotifyOauthOpen)}
              >
                {spotifyOauthOpen ? "Hide OAuth" : "OAuth API"}
              </button>
            {/if}
          </div>

          {#if spotifyCookieOpen}
            <div class="autoeq-paste-box">
              <textarea
                class="glass-textarea"
                rows="3"
                placeholder="Paste your Spotify sp_dc cookie value, full Cookie header, or Cookie-Editor JSON from open.spotify.com"
                bind:value={spotifyCookieInput}
              ></textarea>
              <div class="account-actions">
                <button
                  type="button"
                  class="glass-btn primary"
                  disabled={isConnectingSpotifyCookie || !spotifyCookieInput.trim()}
                  onclick={handleSpotifyCookieSubmit}
                >
                  {isConnectingSpotifyCookie ? "Verifying..." : "Connect with sp_dc"}
                </button>
              </div>
            </div>
          {/if}

          {#if spotifyOauthOpen}
            <div class="autoeq-paste-box">
              <div class="spotify-setup">
                <label class="field-label">
                  <span>Spotify Developer App Client ID (Requires Spotify Premium on app owner)</span>
                  <div class="paste-row">
                    <input
                      type="text"
                      class="glass-input"
                      placeholder="Paste your Spotify Client ID from developer.spotify.com"
                      bind:value={spotifyClientIdInput}
                      onblur={() => onSaveSpotifyClientId(spotifyClientIdInput)}
                    />
                  </div>
                </label>
                <div class="redirect-row">
                  <small>Redirect URI: <code>{accountsLibrary.accounts.spotifyRedirectUri}</code></small>
                  <button type="button" class="mini-pill" onclick={copyRedirectUri}>
                    {copiedRedirect ? "Copied" : "Copy URI"}
                  </button>
                </div>
              </div>
              <div class="account-actions">
                <button
                  type="button"
                  class="glass-btn primary"
                  disabled={isConnectingSpotify}
                  onclick={handleSpotifyConnect}
                >
                  {isConnectingSpotify ? "Waiting for Browser..." : "Connect via OAuth"}
                </button>
              </div>
            </div>
          {/if}

          {#if spotifyActionError || accountsLibrary.accounts.spotify.lastError}
            <p class="paste-error">
              {spotifyActionError ?? accountsLibrary.accounts.spotify.lastError}
            </p>
          {/if}

          <div class="spotify-setup">
            <label class="field-label">
              <span>Import Spotify Playlist / Album Link (Works with Free &amp; Premium)</span>
              <div class="paste-row">
                <input
                  type="text"
                  class="glass-input"
                  placeholder="https://open.spotify.com/playlist/..."
                  bind:value={spotifyLinkInput}
                  onkeydown={(e) => e.key === "Enter" && handleImportSpotifyUrl()}
                />
                <button
                  type="button"
                  class="glass-btn"
                  disabled={isImportingSpotifyLink || !spotifyLinkInput.trim()}
                  onclick={handleImportSpotifyUrl}
                >
                  {isImportingSpotifyLink ? "Importing..." : "Import"}
                </button>
              </div>
            </label>
          </div>
        </div>
      </div>
    </div>

    <!-- Downloads & Offline Storage -->
    <div class="glass-card span-wide">
      <div class="card-top">
        <div>
          <h3>Downloads &amp; Offline</h3>
          <p>
            {#if resolverStatus}
              {resolverStatus.cacheFiles} {resolverStatus.cacheFiles === 1 ? "song" : "songs"} · {formatBytes(resolverStatus.cacheBytes)} / {formatBytes(resolverStatus.cacheLimitBytes)} used
            {:else}
              Calculating downloaded storage...
            {/if}
          </p>
        </div>
        <button type="button" class="glass-btn" onclick={onClearCache}>Clear Downloads</button>
      </div>

      <div class="dl-settings-rows">
        <div class="dl-setting-group">
          <span class="dl-label">Storage Limit</span>
          <div class="dl-pills">
            {#each DOWNLOAD_LIMIT_PRESETS as opt (opt.bytes)}
              <button
                type="button"
                class="dl-pill"
                class:active={resolverStatus ? Math.abs(resolverStatus.cacheLimitBytes - opt.bytes) < 20 * 1024 * 1024 : opt.bytes === 1536 * 1024 * 1024}
                onclick={() => onSetDownloadConfig(opt.bytes, undefined)}
              >
                {opt.label}
              </button>
            {/each}
            <div class="dl-custom-box">
              <input
                type="number"
                class="dl-custom-input"
                min="50"
                step="any"
                placeholder="Custom"
                bind:value={customSizeInput}
                onkeydown={(e) => e.key === "Enter" && applyCustomSize()}
                aria-label="Custom storage limit"
              />
              <select
                class="dl-custom-unit"
                bind:value={customSizeUnit}
                aria-label="Storage limit unit"
              >
                <option value="MB">MB</option>
                <option value="GB">GB</option>
              </select>
              <button
                type="button"
                class="dl-apply-btn"
                disabled={!customSizeInput || Number(customSizeInput) <= 0}
                onclick={applyCustomSize}
              >
                Set
              </button>
            </div>
          </div>
        </div>

        <div class="dl-setting-group">
          <span class="dl-label">Auto-Save After Listening</span>
          <div class="dl-pills">
            {#each AUTO_SAVE_PLAY_OPTIONS as plays (plays)}
              <button
                type="button"
                class="dl-pill"
                class:active={(resolverStatus?.autoCachePlays ?? 3) === plays}
                onclick={() => onSetDownloadConfig(undefined, plays)}
              >
                {plays} Plays
              </button>
            {/each}
            <div class="dl-custom-box">
              <input
                type="number"
                class="dl-custom-input plays"
                min="1"
                max="100"
                step="1"
                placeholder="Custom"
                bind:value={customPlaysInput}
                onkeydown={(e) => e.key === "Enter" && applyCustomPlays()}
                aria-label="Custom play count threshold"
              />
              <button
                type="button"
                class="dl-apply-btn"
                disabled={!customPlaysInput || Number(customPlaysInput) < 1}
                onclick={applyCustomPlays}
              >
                Set
              </button>
            </div>
          </div>
        </div>
      </div>

      <p class="dl-hint">
        Songs are automatically downloaded for offline playback after listening ≥30s across {resolverStatus?.autoCachePlays ?? 3} plays (or immediately via Download). When full, the least-heard songs are automatically uncached.
      </p>
    </div>

    <!-- Discord Rich Presence -->
    <div class="glass-card span-wide">
      <div class="card-top">
        <div>
          <div class="eq-title-row">
            <h3>Discord Rich Presence</h3>
            <span
              class="eq-badge"
              class:active={Boolean(discordRpcStatus?.connected && activeDiscordCfg.enabled)}
            >
              {#if !activeDiscordCfg.enabled}
                DISABLED
              {:else if discordRpcStatus?.connected}
                CONNECTED TO DISCORD
              {:else}
                WAITING FOR DISCORD
              {/if}
            </span>
          </div>
          <p>
            Show your live Listening status, song artwork, and synced progress bar on your Discord profile.
          </p>
        </div>
        <button
          type="button"
          class="ios-switch"
          class:on={activeDiscordCfg.enabled}
          aria-label="Toggle Discord Rich Presence"
          aria-pressed={activeDiscordCfg.enabled}
          onclick={() => toggleDiscordField({ enabled: !activeDiscordCfg.enabled })}
        >
          <span class="knob"></span>
        </button>
      </div>

      <div class="dl-settings-rows">
        <div class="dl-setting-group">
          <span class="dl-label">Presence Options</span>
          <div class="dl-pills">
            <button
              type="button"
              class="dl-pill"
              class:active={activeDiscordCfg.showTimestamps}
              onclick={() =>
                toggleDiscordField({ showTimestamps: !activeDiscordCfg.showTimestamps })}
            >
              Progress Bar
            </button>
            <button
              type="button"
              class="dl-pill"
              class:active={activeDiscordCfg.clearOnPause}
              onclick={() =>
                toggleDiscordField({ clearOnPause: !activeDiscordCfg.clearOnPause })}
            >
              Hide When Paused
            </button>
            <button
              type="button"
              class="dl-pill"
              class:active={activeDiscordCfg.showButtons}
              onclick={() =>
                toggleDiscordField({ showButtons: !activeDiscordCfg.showButtons })}
            >
              Song Link Button
            </button>
          </div>
        </div>

        <div class="dl-setting-group">
          <div class="dl-pills">
            <button type="button" class="glass-btn" onclick={onRefreshDiscordRpcStatus}>
              Refresh Status
            </button>
          </div>
        </div>
      </div>

      {#if discordRpcStatus?.lastError && activeDiscordCfg.enabled && !discordRpcStatus.connected}
        <p class="dl-hint">{discordRpcStatus.lastError}. Make sure Discord desktop app is open.</p>
      {/if}
    </div>

    <!-- Software Updates (Update button is strictly in Settings only) -->
    <div class="glass-card span-wide">
      <div class="card-top">
        <div>
          <div class="eq-title-row">
            <h3>Software Updates</h3>
            <span
              class="eq-badge"
              class:active={appUpdate.phase === "up_to_date" || appUpdate.phase === "downloading" || appUpdate.phase === "installing"}
            >
              {#if appUpdate.phase === "checking"}
                CHECKING...
              {:else if appUpdate.phase === "downloading"}
                DOWNLOADING {appUpdate.progressPct}%
              {:else if appUpdate.phase === "installing"}
                INSTALLING...
              {:else if appUpdate.phase === "up_to_date"}
                UP TO DATE
              {:else if appUpdate.phase === "error"}
                CHECK FAILED
              {:else}
                v{appUpdate.currentVersion}
              {/if}
            </span>
          </div>
          <p>
            Current version: <strong>v{appUpdate.currentVersion}</strong> · Automatically checks and installs signed updates when Sonido opens.
          </p>
        </div>

        <button
          type="button"
          class="glass-btn primary"
          disabled={appUpdate.phase === "checking" || appUpdate.phase === "downloading" || appUpdate.phase === "installing"}
          onclick={onCheckUpdate}
        >
          {#if appUpdate.phase === "checking"}
            Checking...
          {:else if appUpdate.phase === "downloading"}
            Downloading ({appUpdate.progressPct}%)
          {:else if appUpdate.phase === "installing"}
            Installing...
          {:else}
            Check for Updates
          {/if}
        </button>
      </div>

      {#if appUpdate.phase === "downloading" || appUpdate.phase === "installing"}
        <div class="update-progress-wrap">
          <div class="update-progress-track">
            <div class="update-progress-fill" style={`width: ${appUpdate.progressPct}%`}></div>
          </div>
          <span class="dl-hint">
            {#if appUpdate.phase === "installing"}
              Installing v{appUpdate.availableVersion} and restarting Sonido...
            {:else if appUpdate.totalBytes > 0}
              Downloading v{appUpdate.availableVersion} · {formatBytes(appUpdate.downloadedBytes)} / {formatBytes(appUpdate.totalBytes)}
            {:else}
              Downloading v{appUpdate.availableVersion}...
            {/if}
          </span>
        </div>
      {:else if appUpdate.error}
        <p class="dl-hint update-err">{appUpdate.error}</p>
      {:else}
        <p class="dl-hint">
          {#if appUpdate.lastCheckedMs}
            Last checked at {new Date(appUpdate.lastCheckedMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}.
          {/if}
          Signed auto-updates work automatically on installed NSIS/MSI builds.
        </p>
      {/if}
    </div>
  </div>
</section>

<style>
  .settings-root {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 4px 2px 24px;
  }

  .settings-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 14px;
  }

  .kicker {
    display: block;
    font-size: 0.68rem;
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--text-muted);
    margin-bottom: 4px;
  }

  .settings-head h1 {
    margin: 0;
    font-size: 1.75rem;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: var(--text-primary);
  }

  .segmented-glass {
    display: inline-flex;
    padding: 4px;
    border-radius: 999px;
    background: var(--bg-glass-pill);
    backdrop-filter: var(--glass-blur-soft);
    -webkit-backdrop-filter: var(--glass-blur-soft);
    border: 1px solid var(--glass-border);
  }

  .segmented-glass button {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 7px 16px;
    font-size: 0.8rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }

  .segmented-glass button.active {
    background: var(--accent);
    color: var(--accent-contrast);
    font-weight: 600;
  }

  .settings-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 14px;
  }

  .glass-card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 20px;
    border-radius: 24px;
    background: var(--bg-glass);
    backdrop-filter: var(--glass-blur);
    -webkit-backdrop-filter: var(--glass-blur);
    border: 1px solid var(--glass-border);
    box-shadow: var(--glass-shadow-soft);
  }

  .span-wide {
    grid-column: 1 / -1;
  }

  .card-row,
  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .glass-card h3 {
    margin: 0;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .glass-card p {
    margin: 4px 0 0;
    font-size: 0.8rem;
    line-height: 1.4;
    color: var(--text-secondary);
  }

  /* Pure Liquid Glass Switch (zero green) */
  .ios-switch {
    position: relative;
    width: 48px;
    height: 28px;
    border-radius: 999px;
    border: 1px solid var(--glass-border-strong);
    background: var(--accent-soft);
    padding: 3px;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 0.16s ease;
  }

  .ios-switch .knob {
    display: block;
    width: 20px;
    height: 20px;
    border-radius: 999px;
    background: var(--text-primary);
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1), background 0.16s ease;
  }

  .ios-switch.on {
    background: var(--accent);
    border-color: transparent;
  }

  .ios-switch.on .knob {
    transform: translateX(20px);
    background: var(--accent-contrast);
  }

  .glass-btn {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    flex-shrink: 0;
  }

  .glass-btn:hover {
    background: var(--bg-card-hover);
  }

  .glass-select {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 999px;
    padding: 7px 14px;
    font-size: 0.78rem;
    outline: none;
  }

  .device-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .empty-note {
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  .device-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-radius: 14px;
    border: 1px solid var(--glass-border);
    background: var(--bg-card);
    color: var(--text-primary);
    font-size: 0.82rem;
    cursor: pointer;
    text-align: left;
  }

  .device-row.active {
    background: var(--bg-glass-strong);
    border-color: var(--glass-border-strong);
    font-weight: 600;
  }

  .active-tag {
    font-size: 0.7rem;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--accent);
    color: var(--accent-contrast);
  }

  .curve-box {
    position: relative;
    width: 100%;
    height: 152px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    padding: 10px 14px 22px;
    color: var(--text-primary);
    transition: opacity 0.16s ease;
  }

  .curve-box.dimmed,
  .bands-grid.dimmed {
    opacity: 0.45;
  }

  .curve-svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .curve-axis {
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: 6px;
    display: flex;
    justify-content: space-between;
    font-size: 0.66rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    pointer-events: none;
  }

  .eq-head {
    flex-wrap: wrap;
    align-items: flex-start;
  }

  .eq-title-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .eq-badge,
  .eq-profile-pill {
    font-size: 0.66rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 3px 9px;
    border-radius: 999px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-secondary);
  }

  .eq-badge.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .eq-head-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .autoeq-paste-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
  }

  .paste-row {
    display: flex;
    gap: 10px;
    align-items: center;
  }

  .glass-input,
  .glass-textarea {
    width: 100%;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 12px;
    padding: 8px 12px;
    font-size: 0.8rem;
    font-family: inherit;
    outline: none;
  }

  .glass-textarea {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    resize: vertical;
  }

  .glass-btn.primary {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .paste-error {
    margin: 0;
    color: #ff6b6b;
    font-size: 0.76rem;
  }

  .preamp-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mini-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 4px 10px;
    font-size: 0.7rem;
    font-weight: 600;
    cursor: pointer;
    flex-shrink: 0;
  }

  .mini-pill.on {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }

  .bands-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(58px, 1fr));
    gap: 8px;
    padding: 12px 10px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
    transition: opacity 0.16s ease;
  }

  .band-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .band-col.disabled {
    opacity: 0.45;
  }

  .band-gain {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .band-slider {
    writing-mode: vertical-lr;
    direction: rtl;
    width: 24px;
    height: 112px;
    cursor: pointer;
  }

  .band-freq-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-primary);
    border-radius: 10px;
    padding: 4px 7px;
    font-size: 0.72rem;
    font-weight: 600;
    cursor: pointer;
    width: 100%;
  }

  .band-freq-btn.off {
    text-decoration: line-through;
    color: var(--text-muted);
  }

  .band-freq-btn small {
    font-size: 0.6rem;
    font-weight: 500;
    color: var(--text-muted);
  }

  .accounts-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 14px;
  }

  .account-box {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border-radius: 18px;
    background: var(--bg-card);
    border: 1px solid var(--glass-border);
  }

  .account-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .account-avatar {
    width: 44px;
    height: 44px;
    border-radius: 999px;
    object-fit: cover;
    border: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  .brand-badge,
  .brand-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .avatar-stack {
    position: relative;
    width: 44px;
    height: 44px;
    flex-shrink: 0;
  }

  .avatar-logo-badge {
    position: absolute;
    right: -3px;
    bottom: -3px;
    display: inline-flex;
    border-radius: 999px;
    background: var(--bg-card);
    padding: 1px;
  }

  .account-avatar.logo-box {
    display: grid;
    place-items: center;
    background: var(--bg-glass-pill);
  }

  .account-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .account-meta strong {
    font-size: 0.94rem;
    color: var(--text-primary);
  }

  .account-meta span {
    font-size: 0.78rem;
    color: var(--text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .account-meta small {
    font-size: 0.72rem;
    color: var(--text-muted);
  }

  .account-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .spotify-setup {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field-label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .redirect-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .redirect-row small {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .redirect-row code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    color: var(--text-secondary);
  }

  .sliders-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 18px;
  }

  .slider-control {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .slider-head {
    display: flex;
    justify-content: space-between;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }

  .slider-head strong {
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .slider-control input[type="range"] {
    width: 100%;
  }

  .dl-settings-rows {
    display: flex;
    flex-wrap: wrap;
    gap: 18px;
    align-items: center;
    justify-content: space-between;
  }

  .dl-setting-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .dl-label {
    font-size: 0.74rem;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .dl-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .dl-pill {
    border: 1px solid var(--glass-border);
    background: var(--bg-glass-pill);
    color: var(--text-secondary);
    border-radius: 999px;
    padding: 6px 12px;
    font-size: 0.76rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
  }

  .dl-pill:hover {
    background: var(--bg-card-hover);
    color: var(--text-primary);
  }

  .dl-pill.active {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
    font-weight: 600;
  }

  .dl-hint {
    margin: 0;
    font-size: 0.75rem;
    line-height: 1.4;
    color: var(--text-muted);
  }

  .dl-custom-box {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 4px 2px 10px;
    border-radius: 999px;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
  }

  .dl-custom-input {
    width: 64px;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.76rem;
    outline: none;
    font-variant-numeric: tabular-nums;
  }

  .dl-custom-input.plays {
    width: 58px;
  }

  .dl-custom-unit {
    border: none;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.74rem;
    font-weight: 600;
    outline: none;
    cursor: pointer;
  }

  .dl-custom-unit option {
    background: var(--bg-popover);
    color: var(--text-primary);
  }

  .dl-apply-btn {
    border: none;
    border-radius: 999px;
    padding: 4px 10px;
    background: var(--accent);
    color: var(--accent-contrast);
    font-size: 0.72rem;
    font-weight: 600;
    cursor: pointer;
  }

  .dl-apply-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .update-progress-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .update-progress-track {
    width: 100%;
    height: 7px;
    border-radius: 999px;
    background: var(--bg-glass-pill);
    border: 1px solid var(--glass-border);
    overflow: hidden;
  }

  .update-progress-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    transition: width 0.16s ease-out;
  }

  .update-err {
    color: #f87171;
  }
</style>
