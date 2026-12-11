import type { TrackInfo } from "./types";

export type RepeatMode = "off" | "all" | "one";

export function cycleRepeatMode(mode: RepeatMode): RepeatMode {
  if (mode === "off") return "all";
  if (mode === "all") return "one";
  return "off";
}

function shuffleArray<T>(items: T[]): T[] {
  const arr = [...items];
  for (let i = arr.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [arr[i], arr[j]] = [arr[j], arr[i]];
  }
  return arr;
}

/**
 * Build a Fisher-Yates shuffled list of track IDs, keeping `anchorId` (typically
 * the currently playing track) at index 0 when present so active playback continues smoothly.
 */
export function buildShuffleOrder(
  trackIds: string[],
  anchorId?: string | null,
  avoidFirstId?: string | null,
): string[] {
  if (trackIds.length <= 1) return [...trackIds];

  if (anchorId && trackIds.includes(anchorId)) {
    const rest = shuffleArray(trackIds.filter((id) => id !== anchorId));
    return [anchorId, ...rest];
  }

  const shuffled = shuffleArray(trackIds);
  if (avoidFirstId && shuffled.length > 1 && shuffled[0] === avoidFirstId) {
    const swapIdx = 1 + Math.floor(Math.random() * (shuffled.length - 1));
    [shuffled[0], shuffled[swapIdx]] = [shuffled[swapIdx], shuffled[0]];
  }
  return shuffled;
}

/**
 * Reconcile an existing shuffle ID order after queue additions or "Play Next" insertions
 * without scrambling already-ordered unplayed tracks.
 */
export function syncShuffleOrder(
  currentOrder: string[],
  queueIds: string[],
  anchorId?: string | null,
  insertNextId?: string | null,
): string[] {
  const queueSet = new Set(queueIds);
  const kept = currentOrder.filter((id) => queueSet.has(id));
  const keptSet = new Set(kept);
  const missing = shuffleArray(queueIds.filter((id) => !keptSet.has(id)));

  let result = [...kept];

  for (const id of missing) {
    if (insertNextId && id === insertNextId) {
      const anchorPos = anchorId ? result.indexOf(anchorId) : -1;
      const insertPos = anchorPos >= 0 ? anchorPos + 1 : 0;
      result.splice(insertPos, 0, id);
      continue;
    }

    const anchorPos = anchorId ? result.indexOf(anchorId) : -1;
    const minPos = anchorPos >= 0 ? anchorPos + 1 : 0;
    const span = Math.max(1, result.length - minPos + 1);
    const randomPos = minPos + Math.floor(Math.random() * span);
    result.splice(randomPos, 0, id);
  }

  if (insertNextId && queueSet.has(insertNextId)) {
    const anchorPos = anchorId ? result.indexOf(anchorId) : -1;
    const nextPos = result.indexOf(insertNextId);
    if (anchorPos >= 0 && nextPos >= 0 && nextPos !== anchorPos + 1 && insertNextId !== anchorId) {
      result.splice(nextPos, 1);
      const updatedAnchorPos = result.indexOf(anchorId!);
      result.splice(updatedAnchorPos + 1, 0, insertNextId);
    }
  }

  return result;
}

export function resolveOrderIndices(
  queue: TrackInfo[],
  shuffleEnabled: boolean,
  shuffleOrder: string[],
): number[] {
  if (queue.length === 0) return [];
  if (!shuffleEnabled) {
    return queue.map((_, idx) => idx);
  }

  const indexById = new Map<string, number>();
  for (let i = 0; i < queue.length; i++) {
    indexById.set(queue[i].id, i);
  }

  const seen = new Set<number>();
  const ordered: number[] = [];
  for (const id of shuffleOrder) {
    const idx = indexById.get(id);
    if (idx !== undefined && !seen.has(idx)) {
      seen.add(idx);
      ordered.push(idx);
    }
  }
  for (let i = 0; i < queue.length; i++) {
    if (!seen.has(i)) ordered.push(i);
  }
  return ordered;
}

export function getNextTrackIndex(params: {
  queueLength: number;
  currentIndex: number;
  order: number[];
  repeatMode: RepeatMode;
  reason: "auto" | "manual";
}): { nextIndex: number | null; wrapPass: boolean } {
  const { queueLength, currentIndex, order, repeatMode, reason } = params;
  if (queueLength === 0 || order.length === 0) {
    return { nextIndex: null, wrapPass: false };
  }

  if (reason === "auto" && repeatMode === "one") {
    const stayIdx = currentIndex >= 0 && currentIndex < queueLength ? currentIndex : order[0];
    return { nextIndex: stayIdx, wrapPass: false };
  }

  const pos = order.indexOf(currentIndex);
  if (pos < 0) {
    return { nextIndex: order[0], wrapPass: false };
  }

  if (pos + 1 < order.length) {
    return { nextIndex: order[pos + 1], wrapPass: false };
  }

  if (reason === "auto" && repeatMode === "off") {
    return { nextIndex: null, wrapPass: false };
  }

  return { nextIndex: order[0], wrapPass: true };
}

export function getPrevTrackIndex(order: number[], currentIndex: number): number | null {
  if (order.length === 0) return null;
  const pos = order.indexOf(currentIndex);
  if (pos <= 0) {
    return order[order.length - 1];
  }
  return order[pos - 1];
}

export function countUpcomingTracks(order: number[], currentIndex: number): number {
  if (order.length === 0) return 0;
  const pos = order.indexOf(currentIndex);
  if (pos < 0) return order.length;
  return Math.max(0, order.length - 1 - pos);
}

export function normalizeSongKey(title: string, artist: string): string {
  const clean = (s: string) =>
    s
      .toLowerCase()
      .replace(/[^a-z0-9 ]+/g, "")
      .trim()
      .replace(/\s+/g, " ");
  return `${clean(title)}|${clean(artist)}`;
}
