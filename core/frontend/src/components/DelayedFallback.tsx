import { useEffect, useState } from "react";

/**
 * Delayed Suspense fallback: stays invisible for `delayMs` (120 ms) so instant
 * local chunk loads never flash a spinner, then shows a subtle pulsing indicator
 * instead of an empty blank pane on heavier lazy chunks (`SettingsPanel`,
 * `RecordEditor`, `TimesheetPanel`).
 */
export function DelayedFallback({ delayMs = 120 }: { delayMs?: number }) {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const id = window.setTimeout(() => setShown(true), delayMs);
    return () => window.clearTimeout(id);
  }, [delayMs]);
  if (!shown) return null;
  return (
    <div
      className="flex h-full w-full items-center justify-center p-6"
      aria-busy="true"
    >
      <div className="h-5 w-5 animate-spin rounded-full border-2 border-[var(--color-border)] border-t-[var(--color-accent)]" />
    </div>
  );
}
