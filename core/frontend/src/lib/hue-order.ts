/**
 * Pure helpers + localStorage persistence for custom Philips Hue lamp order.
 *
 * Lamps are identified by their Hue bridge ID (string). The "All lamps" master
 * row is always pinned at the top by the UI and is never part of this list.
 */

export const HUE_ORDER_STORAGE_KEY = "ir.hue.order.v1";

/** Parse a raw JSON string from localStorage into a deduplicated list of IDs. */
export function parseLampOrder(raw: string | null): string[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const seen = new Set<string>();
    const out: string[] = [];
    for (const item of parsed) {
      if (typeof item === "string" && item.length > 0 && !seen.has(item)) {
        seen.add(item);
        out.push(item);
      }
    }
    return out;
  } catch {
    return [];
  }
}

/** Read the persisted lamp order from localStorage (best-effort). */
export function loadLampOrder(): string[] {
  try {
    return parseLampOrder(window.localStorage.getItem(HUE_ORDER_STORAGE_KEY));
  } catch {
    return [];
  }
}

/** Persist the lamp order to localStorage (best-effort). */
export function saveLampOrder(ids: readonly string[]): void {
  try {
    window.localStorage.setItem(HUE_ORDER_STORAGE_KEY, JSON.stringify(ids));
  } catch {
    // localStorage unavailable — order just won't persist across sessions.
  }
}

/**
 * Sort `lights` according to `order`.
 *
 * - Lamps whose IDs appear in `order` come first, in that exact order.
 * - Any newly discovered lamps not yet in `order` are appended in their
 *   original bridge order.
 * - Stale IDs in `order` that no longer exist on the bridge are ignored.
 */
export function applyLampOrder<T extends { id: string }>(
  lights: readonly T[],
  order: readonly string[],
): T[] {
  if (order.length === 0 || lights.length <= 1) return [...lights];
  const rank = new Map<string, number>();
  order.forEach((id, idx) => {
    if (!rank.has(id)) rank.set(id, idx);
  });
  return lights
    .map((light, origIdx) => ({ light, origIdx }))
    .sort((a, b) => {
      const ra = rank.get(a.light.id);
      const rb = rank.get(b.light.id);
      if (ra !== undefined && rb !== undefined) return ra - rb;
      if (ra !== undefined) return -1;
      if (rb !== undefined) return 1;
      return a.origIdx - b.origIdx;
    })
    .map((entry) => entry.light);
}

/**
 * Return a new array with the element at `fromIndex` moved to `toIndex`.
 * Out-of-bounds indices are clamped; returns a shallow copy if unchanged.
 */
export function moveLamp<T>(items: readonly T[], fromIndex: number, toIndex: number): T[] {
  const n = items.length;
  if (n <= 1 || fromIndex < 0 || fromIndex >= n) return [...items];
  const target = Math.max(0, Math.min(n - 1, toIndex));
  if (fromIndex === target) return [...items];
  const next = [...items];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(target, 0, moved);
  return next;
}
