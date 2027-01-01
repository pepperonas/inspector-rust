/**
 * Zero-dependency syntax probe for `?` inline-help queries.
 *
 * Kept separate from `commandHelp.ts` so `App.tsx` does NOT statically import
 * `commandDocs.ts` (172 KB) in the startup bundle. Only when `looksLikeHelpQuery`
 * returns true does `App.tsx` dynamically `import("./lib/commandHelp")`.
 */

const INDEX_RE = /^\s*\?\s*$/;
const INDEX_SEARCH_RE = /^\s*\?\s+(.+)$/;
const TOKEN_HELP_RE = /^\s*([a-z0-9]+)\s?\?\s*$/i;
const LEADING_TOKEN_HELP_RE = /^\s*\?([a-z0-9]+)\s*$/i;

/** True when `query` has the syntactic shape of a `?` help query. */
export function looksLikeHelpQuery(query: string): boolean {
  if (!query.includes("?")) return false;
  return (
    INDEX_RE.test(query) ||
    LEADING_TOKEN_HELP_RE.test(query) ||
    INDEX_SEARCH_RE.test(query) ||
    TOKEN_HELP_RE.test(query)
  );
}
