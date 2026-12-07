/** Small building blocks shared by the `adb` views. */
import { useEffect, useState, type ReactNode } from "react";
import { ChevronDown } from "lucide-react";
import { CONFIRM_ARM_MS } from "../ConfirmButton";

export function Card({ children, className = "" }: { children: ReactNode; className?: string }) {
  return <div className={"rounded-xl border border-[var(--color-border)] p-3 [contain:content] " + className}>{children}</div>;
}

/** A card whose body folds away; the open state is remembered per id. */
export function Group({ id, title, children, defaultOpen = false, badge }: {
  id: string;
  title: string;
  children: ReactNode;
  defaultOpen?: boolean;
  badge?: ReactNode;
}) {
  const key = `ir.adb.group.${id}`;
  const [open, setOpen] = useState(() => {
    const v = localStorage.getItem(key);
    return v === null ? defaultOpen : v === "1";
  });
  return (
    <div className="rounded-xl border border-[var(--color-border)] [contain:content]" data-testid={`adb-group-${id}`}>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
          localStorage.setItem(key, open ? "0" : "1");
        }}
        className="flex w-full items-center gap-1.5 px-3 py-2 text-left text-[11px] font-medium"
      >
        <ChevronDown size={12} className={"transition-transform duration-(--duration-fast) " + (open ? "" : "-rotate-90")} />
        <span className="flex-1">{title}</span>
        {badge}
      </button>
      {open && <div className="flex flex-col gap-2 px-3 pb-3">{children}</div>}
    </div>
  );
}

export function SetupCard({ title, body, children }: { title: string; body: string; children?: ReactNode }) {
  return (
    <Card>
      <p className="text-[12px] font-medium">{title}</p>
      <p className="mt-1 text-[11px] leading-snug text-[var(--color-muted)]">{body}</p>
      {children}
    </Card>
  );
}

export function MiniBar({ pct, color }: { pct: number; color?: string }) {
  const p = Math.max(0, Math.min(100, pct));
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--color-border)]">
      <div className="h-full rounded-full" style={{ width: `${p}%`, backgroundColor: color ?? "var(--color-accent)" }} />
    </div>
  );
}

export function Btn({ icon, label, onClick, danger, disabled, title, primary }: {
  icon?: ReactNode;
  label?: string;
  onClick: () => void;
  danger?: boolean;
  disabled?: boolean;
  title?: string;
  primary?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      aria-label={title ?? label}
      className={
        "flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11px] disabled:opacity-40 " +
        (primary
          ? "bg-[var(--color-accent)] font-medium text-[var(--color-accent-fg)]"
          : danger
            ? "border border-red-500/60 text-red-500 hover:bg-red-500/10"
            : "border border-[var(--color-border)] hover:text-[var(--color-accent)]")
      }
    >
      {icon} {label}
    </button>
  );
}

/** Destructive action: the first click arms (red, with `armed` text), the
 *  second runs it. Disarms after a few seconds or when the pointer leaves. */
export function TwoStep({ icon, label, armed: armedText, onConfirm, testId }: {
  icon?: ReactNode;
  label: string;
  armed: string;
  onConfirm: () => void;
  testId?: string;
}) {
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return;
    const id = window.setTimeout(() => setArmed(false), CONFIRM_ARM_MS);
    return () => window.clearTimeout(id);
  }, [armed]);
  return (
    <button
      type="button"
      data-testid={testId}
      data-armed={armed || undefined}
      onClick={() => {
        if (!armed) return setArmed(true);
        setArmed(false);
        onConfirm();
      }}
      onMouseLeave={() => setArmed(false)}
      onBlur={() => setArmed(false)}
      className={
        "flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-[11px] " +
        (armed ? "border-red-500 bg-red-500 text-white" : "border-red-500/60 text-red-500 hover:bg-red-500/10")
      }
    >
      {icon} {armed ? armedText : label}
    </button>
  );
}

/** On/off switch that shows the phone's reported state; `null` = unknown. */
export function Switch({ label, icon, value, onChange, busy, hint }: {
  label: string;
  icon?: ReactNode;
  value: boolean | null;
  onChange: (v: boolean) => void;
  busy?: boolean;
  hint?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={value === true}
      title={hint}
      disabled={busy}
      onClick={() => onChange(!value)}
      className="flex items-center justify-between gap-2 rounded-md border border-[var(--color-border)] px-2 py-1 text-left text-[11px] disabled:opacity-60"
    >
      <span className="flex min-w-0 items-center gap-1.5 truncate">
        {icon} {label}
      </span>
      <span
        className={
          "relative h-3.5 w-6 shrink-0 rounded-full transition-colors duration-(--duration-fast) " +
          (value === true ? "bg-[var(--color-accent)]" : value === false ? "bg-[var(--color-border)]" : "bg-[var(--color-border)] opacity-40")
        }
      >
        <span
          className={
            "absolute top-0.5 h-2.5 w-2.5 rounded-full bg-white transition-transform duration-(--duration-fast) " +
            (value === true ? "translate-x-3" : "translate-x-0.5")
          }
        />
      </span>
    </button>
  );
}

/** A row of choice chips. */
export function Chips<T extends string | number>({ options, value, onPick, label, render }: {
  options: T[];
  value: T | null;
  onPick: (v: T) => void;
  label: string;
  render: (v: T) => string;
}) {
  return (
    <div className="flex flex-wrap items-center gap-1 text-[11px]" role="radiogroup" aria-label={label}>
      <span className="mr-1 text-[var(--color-muted)]">{label}</span>
      {options.map((o) => (
        <button
          key={String(o)}
          type="button"
          role="radio"
          aria-checked={value === o}
          onClick={() => onPick(o)}
          className={
            "rounded-full px-2 py-0.5 " +
            (value === o
              ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]"
              : "border border-[var(--color-border)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
          }
        >
          {render(o)}
        </button>
      ))}
    </div>
  );
}

export function NumIn({ v, set, label, wide }: { v: number; set: (n: number) => void; label: string; wide?: boolean }) {
  return (
    <label className="flex items-center gap-1 text-[var(--color-muted)]">
      {label}
      <input
        type="number"
        value={v}
        onChange={(e) => set(Number(e.target.value))}
        onKeyDown={(e) => e.stopPropagation()}
        className={
          (wide ? "w-16" : "w-14") +
          " rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1 py-0.5 text-[11px] text-[var(--color-fg)] tabular-nums"
        }
      />
    </label>
  );
}

export const inputCls =
  "w-full rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px] outline-none focus:border-[var(--color-accent)]";
