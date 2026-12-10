/**
 * Automation keywords: an automation may carry its own search-bar keyword
 * (`wa`), so `wa hello world` + Enter runs it with `hello world` as `{text}`.
 *
 * Kept apart from `lib/automation.ts` on purpose: App.tsx imports this module
 * statically (it decides the list rows on every keystroke), while the editor
 * module — with its IPC and labels — stays lazy.
 *
 * The rules mirror `core/rust-lib/src/automation/mod.rs` (`valid_keyword`,
 * `render_text`, `uses_text`); `automation-keyword.test.ts` pins the shared
 * constants against the Rust source.
 */
import { COMMANDS, fuzzyScore } from "./commands";

/** Mirrors `automation::MAX_KEYWORD_CHARS`. */
export const MAX_KEYWORD_CHARS = 16;
/** Mirrors `automation::TEXT_PLACEHOLDER`. */
export const TEXT_PLACEHOLDER = "{text}";

/** The minimum an automation needs for matching (a structural subset of
 *  `lib/automation.ts::Automation`, so this module needs no import of it). */
export interface KeywordAutomation {
  id: string;
  name: string;
  keyword?: string | null;
  steps: ReadonlyArray<{ type: string; text?: string }>;
}

/**
 * Words the search bar already owns besides the `COMMANDS` catalogue:
 * hidden triggers (games, visualizers, 2FA) that `App.tsx` detects itself.
 * `equalizer` also answers to every prefix of 2+ letters (`isEqualizerTrigger`).
 */
export const HIDDEN_KEYWORDS: readonly string[] = [
  "getshaky",
  "rockthebox",
  "rockthabox",
  "spacer",
  "learningtofly",
  "opener",
  "bpm",
  "equalizer",
  "2fa",
  "otp",
];

/** Every built-in keyword (catalogue keywords + aliases + hidden triggers). */
export function builtinKeywords(): string[] {
  const set = new Set<string>(COMMANDS.map((c) => c.keyword.toLowerCase()));
  for (const h of HIDDEN_KEYWORDS) set.add(h);
  for (let n = 2; n < "equalizer".length; n++) set.add("equalizer".slice(0, n));
  return [...set].sort();
}

/** Is `kw` a built-in keyword (incl. the `equalizer` prefixes)? */
export function isBuiltinKeyword(kw: string): boolean {
  const k = kw.toLowerCase();
  if (k.length >= 2 && "equalizer".startsWith(k)) return true;
  return COMMANDS.some((c) => c.keyword.toLowerCase() === k) || HIDDEN_KEYWORDS.includes(k);
}

/** Mirrors `automation::valid_keyword`: 1–16 of `a`–`z`, `0`–`9`. */
export function validKeywordForm(kw: string): boolean {
  return kw.length >= 1 && kw.length <= MAX_KEYWORD_CHARS && /^[a-z0-9]+$/.test(kw);
}

export type KeywordProblem =
  | { code: "form" }
  | { code: "builtin" }
  | { code: "taken"; name: string };

/** What is wrong with `raw` as the keyword of automation `selfId`, or null.
 *  A blank keyword is fine (no keyword). */
export function keywordProblem(
  raw: string,
  list: readonly KeywordAutomation[],
  selfId: string,
): KeywordProblem | null {
  const kw = raw.trim().toLowerCase();
  if (!kw) return null;
  if (!validKeywordForm(kw)) return { code: "form" };
  if (isBuiltinKeyword(kw)) return { code: "builtin" };
  const other = list.find((a) => a.id !== selfId && a.keyword === kw);
  return other ? { code: "taken", name: other.name } : null;
}

/** One pass: `{text}` → `arg`, `{{` → `{`, `}}` → `}` (mirrors Rust). */
function scan(template: string, arg: string): { out: string; found: boolean } {
  let out = "";
  let found = false;
  let i = 0;
  while (i < template.length) {
    if (template.startsWith("{{", i)) {
      out += "{";
      i += 2;
    } else if (template.startsWith("}}", i)) {
      out += "}";
      i += 2;
    } else if (template.startsWith(TEXT_PLACEHOLDER, i)) {
      out += arg;
      found = true;
      i += TEXT_PLACEHOLDER.length;
    } else {
      out += template[i];
      i += 1;
    }
  }
  return { out, found };
}

/** The paste text with `{text}` filled in; a text without it stays fixed. */
export function renderText(template: string, arg: string): string {
  return scan(template, arg).out;
}

/** Does any paste step take the typed text? */
export function usesText(a: KeywordAutomation): boolean {
  return a.steps.some((s) => s.type === "paste" && typeof s.text === "string" && scan(s.text, "").found);
}

export interface KeywordMatch<A extends KeywordAutomation = KeywordAutomation> {
  automation: A;
  /** The text after the keyword, trimmed ("" when none). */
  text: string;
}

/**
 * `wa hello world` → the automation whose keyword is exactly `wa`, plus
 * `hello world`. Exact and case-insensitive — never a prefix (`w` does not
 * run `wa`). A built-in keyword always wins, even if an older stored
 * automation claims the same word.
 */
export function matchAutomationKeyword<A extends KeywordAutomation>(
  query: string,
  list: readonly A[],
): KeywordMatch<A> | null {
  const q = query.replace(/^\s+/, "");
  const m = /^(\S+)(?:\s+([\s\S]*))?$/.exec(q);
  if (!m) return null;
  const word = m[1].toLowerCase();
  if (isBuiltinKeyword(word)) return null;
  const automation = list.find((a) => !!a.keyword && a.keyword === word);
  if (!automation) return null;
  return { automation, text: (m[2] ?? "").trim() };
}

/**
 * Keywords the user is still typing: one word of 2+ letters (no space yet)
 * that starts or fuzzy-matches an automation keyword without being it.
 * Best first, at most `max`.
 */
export function suggestAutomationKeywords<A extends KeywordAutomation>(
  query: string,
  list: readonly A[],
  max = 3,
): A[] {
  const q = query.trim().toLowerCase();
  if (q.length < 2 || /\s/.test(q)) return [];
  const scored: { a: A; s: number }[] = [];
  for (const a of list) {
    if (!a.keyword || a.keyword === q || isBuiltinKeyword(a.keyword)) continue;
    const s = fuzzyScore(a.keyword, q);
    if (s !== null) scored.push({ a, s });
  }
  scored.sort((x, y) => x.s - y.s);
  return scored.slice(0, max).map((x) => x.a);
}

/** `auto <name>`: the automation whose name matches, exact first, then the
 *  first whose name starts with it. */
export function findByName<T extends { name: string }>(list: readonly T[], name: string): T | null {
  const q = name.trim().toLowerCase();
  if (!q) return null;
  return list.find((a) => a.name.toLowerCase() === q) ?? list.find((a) => a.name.toLowerCase().startsWith(q)) ?? null;
}
