<script lang="ts">
  import type { AudioDeviceInfo, EqConfig, EqStateResponse, ResolverStatus } from "../types";

  interface Props {
    themeMode: "dark" | "light";
    lowEndMode: boolean;
    audioDevices: AudioDeviceInfo[];
    preferredDevice: string | null;
    resolverStatus: ResolverStatus | null;
    eqState: EqStateResponse;
    onSetTheme: (mode: "dark" | "light") => void;
    onSetLowEnd: (enabled: boolean) => void;
    onSelectAudioDevice: (name: string) => void;
    onRefreshDevices: () => void;
    onClearCache: () => void;
    onUpdateEqConfig: (config: EqConfig) => void;
    onSelectEqPreset: (preset: string) => void;
    onImportAutoeqFile: () => void;
    onImportAutoeqText: (text: string, name?: string) => Promise<void>;
    formatBytes: (bytes: number) => string;
  }

  let {
    themeMode,
    lowEndMode,
    audioDevices,
    preferredDevice,
    resolverStatus,
    eqState,
    onSetTheme,
    onSetLowEnd,
    onSelectAudioDevice,
    onRefreshDevices,
    onClearCache,
    onUpdateEqConfig,
    onSelectEqPreset,
    onImportAutoeqFile,
    onImportAutoeqText,
    formatBytes,
  }: Props = $props();

  let pasteOpen = $state(false);
  let pasteName = $state("");
  let pasteText = $state("");
  let pasteError = $state<string | null>(null);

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
      <h1>Settings & AutoEQ</h1>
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

    <!-- Stream Cache & Resolver Info -->
    <div class="glass-card">
      <div class="card-top">
        <div>
          <h3>Stream Cache</h3>
          <p>
            {#if resolverStatus}
              {resolverStatus.cacheFiles} files · {formatBytes(resolverStatus.cacheBytes)} used
            {:else}
              Calculating cache usage...
            {/if}
          </p>
        </div>
        <button type="button" class="glass-btn" onclick={onClearCache}>Clear Cache</button>
      </div>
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
</style>
