import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { findActiveLineIndex, wordSweepProgress } from "../../lib/lyricsSync";
import type { AudioFrame, ColorPalette, LyricsConfig, LyricsTrack } from "../../lib/types";

function rgbToHex(rgb: [number, number, number]): string {
  const c = (n: number) =>
    Math.round(Math.min(1, Math.max(0, n)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${c(rgb[0])}${c(rgb[1])}${c(rgb[2])}`;
}

async function boot() {
  const cardEl = document.getElementById("card") as HTMLDivElement;
  const activeLineEl = document.getElementById("active-line") as HTMLDivElement;
  const nextLineEl = document.getElementById("next-line") as HTMLDivElement;
  const offsetBackBtn = document.getElementById("offset-back") as HTMLButtonElement;
  const offsetFwdBtn = document.getElementById("offset-fwd") as HTMLButtonElement;
  const closeBtn = document.getElementById("close-btn") as HTMLButtonElement;

  let config: LyricsConfig = {
    enabled: true,
    fontScale: 1.0,
    opacity: 0.86,
    clickThrough: false,
    offsetMs: 0,
    provider: "auto",
  };
  let lyrics: LyricsTrack | null = null;
  let lastFramePosMs = 0;
  let lastFramePerf = performance.now();
  let isPlaying = false;
  let beat = 0;
  let renderedLineIdx = -99;
  let renderedTrackId = "";
  let wordEls: HTMLSpanElement[] = [];

  const applyConfigStyles = () => {
    document.documentElement.style.setProperty("--card-opacity", config.opacity.toFixed(2));
    document.documentElement.style.setProperty("--font-scale", config.fontScale.toFixed(2));
  };

  const applyPalette = (p: ColorPalette) => {
    const c1 = p.hexes?.[0] ?? rgbToHex(p.primary);
    const c2 = p.hexes?.[1] ?? rgbToHex(p.secondary);
    document.documentElement.style.setProperty("--accent-1", c1);
    document.documentElement.style.setProperty("--accent-2", c2);
  };

  const renderLineDom = (idx: number) => {
    activeLineEl.innerHTML = "";
    wordEls = [];

    if (!lyrics || lyrics.lines.length === 0) {
      const hint = document.createElement("span");
      hint.className = "empty-hint";
      hint.textContent = "Play any track to view synced lyrics";
      activeLineEl.appendChild(hint);
      nextLineEl.textContent = "";
      return;
    }

    if (lyrics.syncMode === "plain") {
      const span = document.createElement("span");
      span.className = "empty-hint";
      span.textContent = lyrics.lines[0]?.text ?? "";
      activeLineEl.appendChild(span);
      nextLineEl.textContent = lyrics.lines[1]?.text ?? "";
      return;
    }

    if (idx < 0) {
      const intro = document.createElement("span");
      intro.className = "empty-hint";
      intro.textContent = "•••";
      activeLineEl.appendChild(intro);
      nextLineEl.textContent = lyrics.lines[0]?.text ?? "";
      return;
    }

    const line = lyrics.lines[idx];
    if (line.words.length === 0) {
      const interlude = document.createElement("span");
      interlude.className = "empty-hint";
      interlude.textContent = line.text || "•••";
      activeLineEl.appendChild(interlude);
    } else {
      for (const word of line.words) {
        const span = document.createElement("span");
        span.className = "word";
        span.textContent = word.text;
        activeLineEl.appendChild(span);
        wordEls.push(span);
      }
    }

    const upcoming = lyrics.lines[idx + 1];
    nextLineEl.textContent = upcoming ? upcoming.text : "";
  };

  const frameTick = () => {
    const now = performance.now();
    const interpolatedPosMs = isPlaying
      ? lastFramePosMs + Math.min(250, Math.max(0, now - lastFramePerf))
      : lastFramePosMs;
    const effectivePosMs = Math.max(0, interpolatedPosMs + 80 - config.offsetMs);

    cardEl.style.boxShadow = `0 16px 40px rgba(0,0,0,0.45), 0 0 ${18 + beat * 24}px rgba(124,92,255,${(0.16 + beat * 0.25).toFixed(2)})`;

    if (lyrics && lyrics.syncMode !== "plain" && lyrics.syncMode !== "none") {
      const idx = findActiveLineIndex(lyrics.lines, effectivePosMs);
      if (idx !== renderedLineIdx || lyrics.trackId !== renderedTrackId) {
        renderedLineIdx = idx;
        renderedTrackId = lyrics.trackId;
        renderLineDom(idx);
      }

      if (idx >= 0 && wordEls.length > 0) {
        const words = lyrics.lines[idx].words;
        for (let i = 0; i < wordEls.length; i++) {
          const p = wordSweepProgress(words[i], effectivePosMs);
          const el = wordEls[i];
          const active = p > 0.01 && p < 0.99;
          el.style.setProperty("--p", `${(p * 100).toFixed(1)}%`);
          el.style.setProperty("--lift", active ? `${(-2.2 * Math.sin(p * Math.PI)).toFixed(2)}px` : "0px");
          el.style.setProperty("--sc", active ? (1 + 0.055 * Math.sin(p * Math.PI)).toFixed(3) : "1");
          el.style.setProperty("--glow", active ? (0.42 + beat * 0.35).toFixed(2) : p >= 1 ? "0.18" : "0");
        }
      }
    } else if ((lyrics?.trackId ?? "") !== renderedTrackId || renderedLineIdx !== -2) {
      renderedTrackId = lyrics?.trackId ?? "";
      renderedLineIdx = -2;
      renderLineDom(-1);
    }

    requestAnimationFrame(frameTick);
  };
  requestAnimationFrame(frameTick);

  const nudgeOffset = async (deltaMs: number) => {
    const next = { ...config, offsetMs: config.offsetMs + deltaMs };
    config = next;
    try {
      config = await invoke<LyricsConfig>("set_lyrics_config", { config: next });
    } catch {
      // ignore non-fatal IPC error
    }
  };

  offsetBackBtn.onclick = () => nudgeOffset(-250);
  offsetFwdBtn.onclick = () => nudgeOffset(250);
  closeBtn.onclick = async () => {
    const next = { ...config, enabled: false };
    config = next;
    await invoke("set_lyrics_config", { config: next }).catch(() => {});
  };

  try {
    const channel = new Channel<AudioFrame>();
    channel.onmessage = (frame) => {
      lastFramePosMs = frame.positionMs;
      lastFramePerf = performance.now();
      isPlaying = frame.isPlaying;
      beat = frame.beat;
    };
    await invoke("subscribe_lyrics_frames", { channel });
  } catch (err) {
    console.error("subscribe_lyrics_frames failed:", err);
  }

  try {
    config = await invoke<LyricsConfig>("get_lyrics_config");
    applyConfigStyles();
    applyPalette(await invoke<ColorPalette>("get_current_palette"));
    lyrics = await invoke<LyricsTrack | null>("get_current_lyrics");
    const snap = await invoke<{ positionMs: number; isPlaying: boolean }>("get_playback_state");
    lastFramePosMs = snap.positionMs;
    lastFramePerf = performance.now();
    isPlaying = snap.isPlaying;
    renderLineDom(lyrics ? findActiveLineIndex(lyrics.lines, lastFramePosMs + config.offsetMs) : -1);
  } catch (err) {
    console.error("lyrics initial fetch failed:", err);
  }

  await listen<LyricsTrack>("sonido://lyrics", (e) => {
    lyrics = e.payload;
    renderedLineIdx = -99;
  });
  await listen<LyricsConfig>("sonido://lyrics-config", (e) => {
    config = e.payload;
    applyConfigStyles();
  });
  await listen<ColorPalette>("sonido://palette", (e) => {
    applyPalette(e.payload);
  });
}

boot();
