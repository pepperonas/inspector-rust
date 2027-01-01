// Inline-help trigger parsing (v0.84.273).
//
// A trailing `?` on the search query asks for help. The whole subtlety is
// telling a HELP request apart from a `?` that's a literal character — inside a
// template/quote (`faker tpl "warum? {name}"`), a glob/regex (`a?b`), a URL
// (`…?id=1`), or an argument (`bruno hallo?`). The rule, kept deliberately
// narrow, is: help triggers ONLY for a bare command (or command-prefix) token
// immediately followed — with at most one space — by a lone trailing `?`, plus
// `?` on its own for the global index. Anything with an argument between the
// command and the `?`, or a non-command-shaped token, is treated as literal.
//
// Pure + exhaustively unit-tested. It resolves to the concrete CommandDoc (or
// the index sentinel) so the caller is a one-liner.

import { COMMAND_DOCS, lookupDoc, type CommandDoc } from "./commandDocs";
export { lookupDoc };
import { commandSuggestions, fuzzyScore } from "./commands";
import { stripInlineMarkup } from "./inline-md";

export type HelpTarget =
  | { kind: "index"; filter: string } // `?` [+ search term] → the cheat-sheet
  | { kind: "doc"; doc: CommandDoc };

// `?` alone (whitespace-tolerant).
const INDEX_RE = /^\s*\?\s*$/;
// `? <term>` — a LEADING `?` followed by a search term filters the index by
// full-text search over the docs. Unambiguous: no history search or command
// starts with `?`, and every literal-`?` collision (URLs, globs, templates,
// trailing-arg forms) has the `?` later in the string.
const INDEX_SEARCH_RE = /^\s*\?\s+(.+)$/;
// A single command-shaped token, then optional single-space, then a lone `?`.
// Command keywords are all lowercase alnum, so this shape rejects URLs (`:/.`),
// paths, and quoted/templated args — the whole collision class — because none
// of those reduce to a single `[a-z0-9]+` token before the trailing `?`.
const TOKEN_HELP_RE = /^\s*([a-z0-9]+)\s?\?\s*$/i;
// A LEADING `?` immediately followed by a single command token, no space:
// `?snitch` → snitch's doc (v0.98.2). A leading `?` is unambiguously a help
// request (no history search or command starts with `?`; every literal-`?`
// collision has the `?` LATER in the string), so this can resolve straight to
// the doc. `? <term>` (WITH a space) stays the full-text index search below.
const LEADING_TOKEN_HELP_RE = /^\s*\?([a-z0-9]+)\s*$/i;

/**
 * Parse a raw search query into a help request, or `null` when a trailing `?`
 * (if any) is a literal character rather than a help trigger.
 *
 * - `?`                    → the command index
 * - `<command>?` / `<command> ?` → that command's doc (aliases resolve too)
 * - `<prefix>?`            → the doc of the top autocomplete match for `<prefix>`
 * - everything else        → `null` (literal `?`, or no matching command)
 */
export function parseHelpQuery(query: string): HelpTarget | null {
  if (INDEX_RE.test(query)) return { kind: "index", filter: "" };

  // `?snitch` (leading `?`, no space) → resolve straight to that command's doc,
  // exactly like `snitch?`. Anything that ISN'T an exact command/alias filters
  // the index instead (v0.133.0): `?re` now behaves like `? re` — the space
  // after the `?` must not change what you get. Resolving a PREFIX to the top
  // match's doc (the pre-0.133 behaviour) hid the other candidates; the
  // filtered list shows them all AND renders the selected one's doc live in
  // the preview, so nothing is lost.
  //
  // ⚠️ The TRAILING form keeps its prefix resolution (`sni?` → snitch's doc):
  // there the `?` hangs off a command token — "help for THIS command" — while
  // a LEADING `?` reads as "search the docs for…".
  const lead = LEADING_TOKEN_HELP_RE.exec(query);
  if (lead) {
    const t = lead[1].toLowerCase();
    const exact = lookupDoc(t);
    if (exact) return { kind: "doc", doc: exact };
    return { kind: "index", filter: t };
  }

  const search = INDEX_SEARCH_RE.exec(query);
  if (search) return { kind: "index", filter: search[1].trim() };

  const m = TOKEN_HELP_RE.exec(query);
  if (!m) return null;
  const token = m[1].toLowerCase();

  // Exact command or alias (incl. hidden aliases like `cal`, `nmap`).
  const exact = lookupDoc(token);
  if (exact) return { kind: "doc", doc: exact };

  // A prefix/fuzzy partial → resolve to the top autocomplete match's doc.
  // Every non-hidden command has a doc (enforced by commandDocs.test.ts), so a
  // non-empty suggestion list always yields one.
  const top = commandSuggestions(token)[0];
  if (top) {
    const doc = lookupDoc(top.keyword);
    if (doc) return { kind: "doc", doc };
  }
  return null;
}

/** True when the query is any kind of help request (index or a command doc). */
export function isHelpQuery(query: string): boolean {
  return parseHelpQuery(query) !== null;
}

/** The full doc list for the `?` index, in registry order. */
export function allDocs(): readonly CommandDoc[] {
  return COMMAND_DOCS;
}

/**
 * Full-text fuzzy search over the docs for `? <term>`. Ranking (best first):
 * keyword/alias fuzzy match (exact > prefix > subsequence, via the shared
 * command scorer) → tagline substring → description/tips substring.
 * Alphabetical by command name breaks ties; an empty term returns every doc
 * sorted alphabetically. Pure — unit-tested.
 */
export function searchDocs(term: string): CommandDoc[] {
  const q = term.trim().toLowerCase();
  // Bare `?` → the full index, sorted alphabetically by command name.
  if (!q) return [...COMMAND_DOCS].sort((a, b) => a.command.localeCompare(b.command));

  const scored: { doc: CommandDoc; score: number }[] = [];
  for (const doc of COMMAND_DOCS) {
    let best: number | null = null;
    for (const name of [doc.command, ...doc.aliases]) {
      const s = fuzzyScore(name.toLowerCase(), q);
      if (s !== null && (best === null || s < best)) best = s;
    }
    // Name matches rank above content matches (content scores start at 1000).
    // ⚠️ Match the STRIPPED text (v0.131.0): the doc strings carry inline
    // Markdown, so searching the raw value made a query spanning a marker
    // ("info — live") miss a doc whose text reads `**Info** — live`.
    const plain = (t: string) => stripInlineMarkup(t).toLowerCase();
    if (
      best === null &&
      (plain(doc.tagline).includes(q) || (doc.tagline_de && plain(doc.tagline_de).includes(q)))
    ) {
      best = 1000;
    }
    if (
      best === null &&
      (plain(doc.description).includes(q) ||
        doc.tips.some((t) => plain(t).includes(q)) ||
        plain(doc.synopsis).includes(q))
    ) {
      best = 2000;
    }
    if (best !== null) scored.push({ doc, score: best });
  }
  // Best score first; alphabetical by command name breaks ties (was registry
  // order) so the `? <text>` results read predictably too.
  scored.sort((a, b) => a.score - b.score || a.doc.command.localeCompare(b.doc.command));
  return scored.map((x) => x.doc);
}
