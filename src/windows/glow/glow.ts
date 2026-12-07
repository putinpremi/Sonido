import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AudioFrame } from "../../lib/types";

interface ColorPalette {
  primary: [number, number, number];
  secondary: [number, number, number];
  accent: [number, number, number];
  glow: [number, number, number];
}

interface GlowConfig {
  enabled: boolean;
  intensity: number;
  thickness: number;
  blur: number;
  colorMode: "album" | "custom";
  customColor1: string;
  customColor2: string;
  reactMode: "pulse" | "spectrum" | "breathe" | "orbit";
  monitorIndex: number;
}

function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

function lerpVec3(
  cur: [number, number, number],
  target: [number, number, number],
  t: number,
): [number, number, number] {
  return [lerp(cur[0], target[0], t), lerp(cur[1], target[1], t), lerp(cur[2], target[2], t)];
}

function parseHexRgb(hex: string, fallback: [number, number, number]): [number, number, number] {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length !== 6) return fallback;
  const num = Number.parseInt(clean, 16);
  if (Number.isNaN(num)) return fallback;
  return [((num >> 16) & 255) / 255, ((num >> 8) & 255) / 255, (num & 255) / 255];
}

function rgba(rgb: [number, number, number], alpha: number): string {
  const r = Math.round(Math.min(1, Math.max(0, rgb[0])) * 255);
  const g = Math.round(Math.min(1, Math.max(0, rgb[1])) * 255);
  const b = Math.round(Math.min(1, Math.max(0, rgb[2])) * 255);
  return `rgba(${r}, ${g}, ${b}, ${Math.min(1, Math.max(0, alpha)).toFixed(3)})`;
}

/**
 * Builds a seamless 360-degree perimeter alpha mask using 45-degree corner miters
 * (zero corner double-blending) plus a crisp neon LED outer rim (`rimPx`) and
 * exponential inward bloom falloff (`bloomPx`), matching Lumn's border aesthetic.
 */
function buildPerimeterMask(
  maskCanvas: HTMLCanvasElement,
  w: number,
  h: number,
  rimPx: number,
  bloomPx: number,
) {
  maskCanvas.width = w;
  maskCanvas.height = h;
  const mctx = maskCanvas.getContext("2d");
  if (!mctx) return;

  mctx.clearRect(0, 0, w, h);

  const b = Math.max(8, Math.min(bloomPx, Math.floor(Math.min(w, h) * 0.45)));

  const drawMiteredStrip = (
    pts: [number, number][],
    gx0: number,
    gy0: number,
    gx1: number,
    gy1: number,
  ) => {
    mctx.save();
    mctx.beginPath();
    mctx.moveTo(pts[0][0], pts[0][1]);
    for (let i = 1; i < pts.length; i++) {
      mctx.lineTo(pts[i][0], pts[i][1]);
    }
    mctx.closePath();
    mctx.clip();

    const g = mctx.createLinearGradient(gx0, gy0, gx1, gy1);
    g.addColorStop(0.0, "rgba(255,255,255,1.0)");
    g.addColorStop(0.08, "rgba(255,255,255,0.72)");
    g.addColorStop(0.24, "rgba(255,255,255,0.34)");
    g.addColorStop(0.55, "rgba(255,255,255,0.09)");
    g.addColorStop(1.0, "rgba(255,255,255,0.0)");
    mctx.fillStyle = g;
    mctx.fillRect(0, 0, w, h);
    mctx.restore();
  };

  // Top edge
  drawMiteredStrip(
    [
      [0, 0],
      [w, 0],
      [w - b, b],
      [b, b],
    ],
    0,
    0,
    0,
    b,
  );
  // Bottom edge
  drawMiteredStrip(
    [
      [0, h],
      [w, h],
      [w - b, h - b],
      [b, h - b],
    ],
    0,
    h,
    0,
    h - b,
  );
  // Left edge
  drawMiteredStrip(
    [
      [0, 0],
      [0, h],
      [b, h - b],
      [b, b],
    ],
    0,
    0,
    b,
    0,
  );
  // Right edge
  drawMiteredStrip(
    [
      [w, 0],
      [w, h],
      [w - b, h - b],
      [w - b, b],
    ],
    w,
    0,
    w - b,
    0,
  );

  // Crisp luminous outer LED bezel strip right on the screen frame
  mctx.strokeStyle = "rgba(255,255,255,1.0)";
  mctx.lineWidth = Math.max(2, rimPx * 2);
  mctx.strokeRect(0, 0, w, h);
}

async function boot() {
  const canvas = document.getElementById("glow-canvas") as HTMLCanvasElement;
  const ctx = canvas.getContext("2d", { alpha: true });
  if (!ctx) return;

  const maskCanvas = document.createElement("canvas");
  let lastMaskW = 0;
  let lastMaskH = 0;
  let lastMaskRim = -1;
  let lastMaskBloom = -1;

  let config: GlowConfig = {
    enabled: true,
    intensity: 0.85,
    thickness: 0.38,
    blur: 0.42,
    colorMode: "album",
    customColor1: "#ff3b30",
    customColor2: "#ff9500",
    reactMode: "pulse",
    monitorIndex: 0,
  };

  let albumPalette: ColorPalette = {
    primary: [0.91, 0.36, 1.0],
    secondary: [0.36, 0.88, 1.0],
    accent: [0.49, 0.36, 1.0],
    glow: [0.68, 0.32, 0.98],
  };
  let curPalette: ColorPalette = {
    primary: [...albumPalette.primary],
    secondary: [...albumPalette.secondary],
    accent: [...albumPalette.accent],
    glow: [...albumPalette.glow],
  };

  let bass = 0;
  let mid = 0;
  let high = 0;
  let beat = 0;
  let energy = 0;
  let isPlaying = false;
  let activeFade = 0.58;
  let orbitAngle = 0;

  const resize = () => {
    const w = Math.max(1, window.innerWidth);
    const h = Math.max(1, window.innerHeight);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
  };
  window.addEventListener("resize", resize);
  resize();

  const startMs = performance.now();
  let lastMs = startMs;

  const render = (now: number) => {
    const dt = Math.min(0.05, Math.max(0.001, (now - lastMs) * 0.001));
    lastMs = now;
    resize();

    let goalPrimary = albumPalette.primary;
    let goalSecondary = albumPalette.secondary;
    let goalAccent = albumPalette.accent;
    let goalGlow = albumPalette.glow;

    if (config.colorMode === "custom") {
      const c1 = parseHexRgb(config.customColor1, [1.0, 0.23, 0.19]);
      const c2 = parseHexRgb(config.customColor2, [1.0, 0.58, 0.0]);
      goalPrimary = c1;
      goalSecondary = c2;
      goalAccent = lerpVec3(c1, c2, 0.35);
      goalGlow = lerpVec3(c1, c2, 0.68);
    }

    curPalette.primary = lerpVec3(curPalette.primary, goalPrimary, 0.08);
    curPalette.secondary = lerpVec3(curPalette.secondary, goalSecondary, 0.08);
    curPalette.accent = lerpVec3(curPalette.accent, goalAccent, 0.08);
    curPalette.glow = lerpVec3(curPalette.glow, goalGlow, 0.08);

    const targetActive = isPlaying ? 1.0 : 0.6;
    activeFade = lerp(activeFade, targetActive, 0.07);
    if (!isPlaying) {
      bass *= 0.92;
      mid *= 0.92;
      high *= 0.92;
      beat *= 0.88;
      energy *= 0.92;
    }

    const t = (now - startMs) * 0.001;
    const w = canvas.width;
    const h = canvas.height;
    const minDim = Math.min(w, h);

    ctx.clearRect(0, 0, w, h);

    let drive = 0;
    if (config.reactMode === "spectrum") {
      drive = bass * 0.65 + mid * 0.45 + high * 0.35 + beat * 0.4;
    } else if (config.reactMode === "breathe") {
      drive = 0.24 + 0.2 * Math.sin(t * 0.95) + energy * 0.35;
    } else if (config.reactMode === "orbit") {
      drive = bass * 0.6 + beat * 0.65 + energy * 0.35;
    } else {
      drive = bass * 0.72 + beat * 0.68 + energy * 0.28;
    }

    // Lumn-style Size (core bezel strip) & Blur (inward atmospheric bloom)
    const rimPx = (1.6 + config.thickness * 10.5) * (0.9 + drive * 0.25);
    const bloomPx = Math.round(
      Math.max(
        rimPx * 2.5,
        minDim * (0.012 + config.blur * 0.145) * (0.88 + drive * 0.35),
      ),
    );

    if (
      w !== lastMaskW ||
      h !== lastMaskH ||
      Math.abs(rimPx - lastMaskRim) >= 0.4 ||
      Math.abs(bloomPx - lastMaskBloom) >= 3
    ) {
      buildPerimeterMask(maskCanvas, w, h, rimPx, bloomPx);
      lastMaskW = w;
      lastMaskH = h;
      lastMaskRim = rimPx;
      lastMaskBloom = bloomPx;
    }

    const bright = Math.min(1.0, config.intensity * (0.64 + drive * 0.48) * activeFade);

    let grad: CanvasGradient;
    if (config.reactMode === "orbit") {
      const angVel = isPlaying ? 1.2 + energy * 2.5 + beat * 1.9 : 0.72;
      orbitAngle = (orbitAngle + dt * angVel) % (Math.PI * 2);
      const tail = Math.min(0.42, bright * 0.26);

      grad = ctx.createConicGradient(orbitAngle, w * 0.5, h * 0.5);
      grad.addColorStop(0.0, rgba(curPalette.primary, bright));
      grad.addColorStop(0.11, rgba(curPalette.secondary, bright * 0.92));
      grad.addColorStop(0.24, rgba(curPalette.accent, tail));
      grad.addColorStop(0.4, rgba(curPalette.glow, tail * 0.45));
      grad.addColorStop(0.5, rgba(curPalette.secondary, bright * 0.9));
      grad.addColorStop(0.62, rgba(curPalette.primary, bright * 0.78));
      grad.addColorStop(0.76, rgba(curPalette.accent, tail));
      grad.addColorStop(0.9, rgba(curPalette.glow, tail * 0.48));
      grad.addColorStop(1.0, rgba(curPalette.primary, bright));
    } else if (config.reactMode === "spectrum") {
      const topA = Math.min(1.0, bright * (0.72 + high * 0.65 + beat * 0.25));
      const sideA = Math.min(1.0, bright * (0.72 + mid * 0.65));
      const botA = Math.min(1.0, bright * (0.72 + bass * 0.75 + beat * 0.3));
      const flow = (t * 0.28) % (Math.PI * 2);
      grad = ctx.createConicGradient(flow, w * 0.5, h * 0.5);
      grad.addColorStop(0.0, rgba(curPalette.secondary, sideA));
      grad.addColorStop(0.25, rgba(curPalette.accent, botA));
      grad.addColorStop(0.5, rgba(curPalette.glow, sideA));
      grad.addColorStop(0.75, rgba(curPalette.primary, topA));
      grad.addColorStop(1.0, rgba(curPalette.secondary, sideA));
    } else {
      const flow = (t * 0.35) % (Math.PI * 2);
      grad = ctx.createConicGradient(flow, w * 0.5, h * 0.5);
      grad.addColorStop(0.0, rgba(curPalette.primary, bright));
      grad.addColorStop(0.28, rgba(curPalette.secondary, bright * 0.94));
      grad.addColorStop(0.55, rgba(curPalette.accent, bright * 0.9));
      grad.addColorStop(0.8, rgba(curPalette.glow, bright * 0.95));
      grad.addColorStop(1.0, rgba(curPalette.primary, bright));
    }

    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    ctx.globalCompositeOperation = "destination-in";
    ctx.drawImage(maskCanvas, 0, 0);
    ctx.restore();

    // Hot white-core LED inner edge along the bezel so edges read crisp like Lumn
    const hotWidth = Math.max(1.5, rimPx * 0.72);
    const hotAlpha = Math.min(0.95, bright * 0.58);
    if (hotAlpha > 0.04) {
      const cRim = lerpVec3(curPalette.primary, [1, 1, 1], 0.38);
      const cRim2 = lerpVec3(curPalette.secondary, [1, 1, 1], 0.38);
      const rimGrad = ctx.createConicGradient(
        config.reactMode === "orbit" ? orbitAngle : (t * 0.35) % (Math.PI * 2),
        w * 0.5,
        h * 0.5,
      );
      rimGrad.addColorStop(0.0, rgba(cRim, hotAlpha));
      rimGrad.addColorStop(0.5, rgba(cRim2, hotAlpha * (config.reactMode === "orbit" ? 0.9 : 0.85)));
      rimGrad.addColorStop(1.0, rgba(cRim, hotAlpha));
      ctx.save();
      ctx.strokeStyle = rimGrad;
      ctx.lineWidth = hotWidth * 2;
      ctx.strokeRect(0, 0, w, h);
      ctx.restore();
    }

    requestAnimationFrame(render);
  };
  requestAnimationFrame(render);

  try {
    const channel = new Channel<AudioFrame>();
    channel.onmessage = (frame) => {
      isPlaying = frame.isPlaying;
      bass = frame.bass;
      mid = frame.mid;
      high = frame.high;
      beat = frame.beat;
      energy = frame.energy;
    };
    await invoke("subscribe_glow_frames", { channel });
  } catch (err) {
    console.error("subscribe_glow_frames failed:", err);
  }

  try {
    config = await invoke<GlowConfig>("get_glow_config");
    albumPalette = await invoke<ColorPalette>("get_current_palette");
    const snap = await invoke<{ isPlaying: boolean }>("get_playback_state");
    isPlaying = snap.isPlaying;
  } catch (err) {
    console.error("glow initial state fetch failed:", err);
  }

  await listen<ColorPalette>("sonido://palette", (e) => {
    albumPalette = e.payload;
  });
  await listen<GlowConfig>("sonido://glow-config", (e) => {
    config = e.payload;
  });
}

boot();
