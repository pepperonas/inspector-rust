import { useEffect, useRef } from "react";
import { Check, Coffee, MonitorUp, Moon } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ForeignCause, SleepKind, WakeMode, WakeOption } from "../lib/sleep-indicator";
import { t, useT } from "../lib/i18n";
import { InlineMd } from "./InlineMd";

const KIND_ICON: Record<SleepKind, LucideIcon> = { normal: Moon, awake: Coffee, display: MonitorUp };

interface Props {
  options: WakeOption[];
  causes: ForeignCause[];
  onSelect: (mode: WakeMode) => void;
  /** Close the menu; `refocus` returns focus to the footer button (Esc). */
  onClose: (refocus: boolean) => void;
  /** The trigger + menu wrapper: a mousedown inside it is not "outside". */
  anchor: React.RefObject<HTMLElement | null>;
}

/**
 * The sleep menu (v0.294.1), opened from the footer's sleep button. Three
 * radio rows — ticked is THIS APP's wake mode — and, only when something else
 * keeps the Mac awake, the "Also kept awake by" block, which the options do
 * not switch off. Lazy: loads on the first open (the App chunk is at budget).
 */
export function SleepMenu({ options, causes, onSelect, onClose, anchor }: Props) {
  useT();
  const itemsRef = useRef<(HTMLButtonElement | null)[]>([]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (!anchor.current?.contains(e.target as Node)) onClose(false);
    };
    document.addEventListener("mousedown", onDown);
    // Focus the ticked row so the arrows work at once.
    const idx = Math.max(0, options.findIndex((o) => o.checked));
    itemsRef.current[idx]?.focus();
    return () => document.removeEventListener("mousedown", onDown);
    // Only on open — a status poll must not yank focus back.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const onKey = (e: React.KeyboardEvent) => {
    // ⚠️ Stop here: the list navigation and the global Esc-closes-the-popup
    // fallback both listen on window — Esc must close only this menu, Enter
    // must not paste the selected clip.
    const items = itemsRef.current.filter((b): b is HTMLButtonElement => !!b);
    const at = items.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose(true);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      const step = e.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    } else if (e.key === "Enter" || e.key === " ") {
      e.stopPropagation();
    }
  };

  return (
    <div
      role="menu"
      data-testid="sleep-menu"
      aria-label={t("sleep.menu.label")}
      onKeyDown={onKey}
      className="pop-enter absolute bottom-full left-0 z-50 mb-1.5 w-[270px] overflow-hidden rounded-lg border border-[var(--color-border)] bg-[var(--color-bg)] py-1 text-[11px] shadow-lg"
      style={{ transformOrigin: "bottom left" }}
    >
      <div className="px-3 pb-1 pt-0.5 text-[10px] uppercase tracking-wider text-[var(--color-muted)]">
        {t("sleep.menu.heading")}
      </div>
      {options.map((o, i) => {
        const Icon = KIND_ICON[o.kind];
        return (
          <button
            key={o.mode}
            ref={(el) => {
              itemsRef.current[i] = el;
            }}
            type="button"
            role="menuitemradio"
            aria-checked={o.checked}
            data-mode={o.mode}
            onClick={() => {
              onClose(true);
              if (!o.checked) onSelect(o.mode);
            }}
            className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-[var(--color-fg)] outline-none hover:bg-[var(--color-surface)] focus-visible:bg-[var(--color-surface)]"
          >
            <Icon size={13} aria-hidden className="shrink-0 text-[var(--color-muted)]" />
            <span className="min-w-0 flex-1">
              {o.title}
              <span className="block text-[10px] text-[var(--color-muted)]">{o.desc}</span>
            </span>
            {o.checked && <Check size={12} aria-hidden className="shrink-0 text-[var(--color-accent)]" />}
          </button>
        );
      })}
      {causes.length > 0 && (
        <div data-testid="sleep-causes">
          <div className="my-1 border-t border-[var(--color-border)]" />
          <div className="px-3 pb-1 pt-0.5 text-[10px] uppercase tracking-wider text-[var(--color-muted)]">
            {t("sleep.also.heading")}
          </div>
          {causes.map((c) => {
            const Icon = KIND_ICON[c.kind];
            return (
              <div key={c.id} data-cause={c.id} className="flex items-start gap-2 px-3 py-1 text-[var(--color-fg)]">
                <Icon size={12} aria-hidden className="mt-px shrink-0 text-[var(--color-muted)]" />
                <span className="min-w-0 flex-1">
                  <InlineMd text={c.text} />
                  {c.hint && (
                    <span className="block text-[10px] text-[var(--color-muted)]">
                      <InlineMd text={c.hint} />
                    </span>
                  )}
                </span>
              </div>
            );
          })}
          <div className="px-3 pb-1 pt-0.5 text-[10px] text-[var(--color-muted)]">{t("sleep.also.note")}</div>
        </div>
      )}
    </div>
  );
}
