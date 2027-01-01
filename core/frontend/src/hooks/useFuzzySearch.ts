import { useMemo } from "react";
import type { ClipEntry } from "../lib/types";

const URL_RE = /https?:\/\/\S+/i;

/**
 * Filter clipboard history by case-insensitive multi-word AND substring
 * matching across BOTH `content_text` and `note`, plus optional filter tokens:
 *   - `type:image` / `type:img` / `type:text` / `type:html` / `type:rtf` / `type:files` / `type:link`
 *   - `has:note`
 *   - `is:pinned`
 *
 * Prefix matches on the full query (or first text token) rank first; within a
 * tier the backend's pinned/recency order is preserved. Still strictly
 * substring-based per token (no loose subsequence fuzzy matching).
 */
export function useFuzzySearch(entries: ClipEntry[], query: string): ClipEntry[] {
  // Lowercase once per clip-list change, not once per keystroke.
  const lowered = useMemo(
    () =>
      entries.map((e) => ({
        text: (e.content_text ?? "").toLowerCase(),
        note: (e.note ?? "").toLowerCase(),
      })),
    [entries],
  );
  return useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries;

    const rawTokens = q.split(/\s+/);
    let typeFilter: string | null = null;
    let onlyNoted = false;
    let onlyPinned = false;
    const textTokens: string[] = [];

    for (const tok of rawTokens) {
      if (tok.startsWith("type:") && tok.length > 5) {
        typeFilter = tok.slice(5);
      } else if (tok === "has:note") {
        onlyNoted = true;
      } else if (tok === "is:pinned") {
        onlyPinned = true;
      } else {
        textTokens.push(tok);
      }
    }

    const prefix: ClipEntry[] = [];
    const infix: ClipEntry[] = [];
    const firstToken = textTokens[0] ?? "";

    for (let i = 0; i < entries.length; i++) {
      const entry = entries[i];
      if (onlyPinned && !entry.pinned) continue;
      if (onlyNoted && !entry.note) continue;
      if (typeFilter) {
        if (typeFilter === "link" || typeFilter === "url") {
          if (!URL_RE.test(entry.content_text ?? "")) continue;
        } else if (typeFilter === "img") {
          if (entry.content_type !== "image") continue;
        } else if (entry.content_type !== typeFilter) {
          continue;
        }
      }
      if (textTokens.length === 0) {
        prefix.push(entry);
        continue;
      }
      const { text, note } = lowered[i];
      if (!text && !note) continue;
      let allMatch = true;
      for (let t = 0; t < textTokens.length; t++) {
        const needle = textTokens[t];
        if (!text.includes(needle) && !note.includes(needle)) {
          allMatch = false;
          break;
        }
      }
      if (!allMatch) continue;
      if (text.startsWith(q) || (firstToken && text.startsWith(firstToken))) {
        prefix.push(entry);
      } else {
        infix.push(entry);
      }
    }
    return [...prefix, ...infix];
  }, [entries, lowered, query]);
}
