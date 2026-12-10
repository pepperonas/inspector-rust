import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  AppWindow,
  Crosshair,
  Pencil,
  Play,
  Plus,
  ShieldAlert,
  Square,
  Trash2,
  Workflow,
} from "lucide-react";
import { useTauriEvent } from "../hooks/useTauriEvent";
import { isTyping, keyOrigin } from "../lib/panel-keys";
import { listActionHotkeys, aiTasksState } from "../lib/ipc";
import {
  STEP_KINDS,
  activates,
  anchoredApp,
  automationDelete,
  automationList,
  automationPickPoint,
  automationRun,
  automationSave,
  automationStop,
  automationSummary,
  draftProblem,
  emptyAutomation,
  emptyStep,
  findByName,
  insertPlaceholder,
  keywordProblemText,
  moveStep,
  pointFromPick,
  pointText,
  progressText,
  reasonText,
  type Automation,
  type AutomationView,
  type Button,
  type Outcome,
  type PickedPoint,
  type Progress,
  type ScreenPoint,
  type Step,
  type StepKind,
  type WindowAnchor,
  withActivation,
} from "../lib/automation";
import { AppSearch } from "./AppScope";
import { ActionPicker, type ActionChoices } from "./ActionPicker";
import { ConfirmButton } from "./ConfirmButton";
import { HotkeyCapture } from "./HotkeyCapture";
import { useT, type MessageKey } from "../lib/i18n";
import { MAX_KEYWORD_CHARS, TEXT_PLACEHOLDER } from "../lib/automation-keyword";

const field =
  "rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px] outline-none focus:border-[var(--color-accent)]";
const btn =
  "flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px] hover:bg-[var(--color-surface)] disabled:opacity-40";
const primary =
  "flex items-center gap-1 rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40";
const iconBtn = "rounded p-1 text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-fg)] disabled:opacity-30";

/**
 * The `auto` panel: stored automations, the step editor, and the running run.
 *
 * A point is picked with the loupe (`automation_pick_point`): the popup hides,
 * the click takes the pointer position, and `point-picked` brings the popup
 * back with the point filled in. The editor state survives because the popup
 * is only hidden, not reset.
 */
export function AutomationPanel({
  arg,
  focused,
  runSignal,
  draft,
  onDraftConsumed,
  onExit,
}: {
  arg: string;
  focused: boolean;
  /** Bumped on every Enter on the `auto` row: `auto <name>` runs it. */
  runSignal: number;
  /** A prepared automation (from the preview's "Automate…") to open in the editor. */
  draft: Automation | null;
  onDraftConsumed: () => void;
  onExit: () => void;
}) {
  const t = useT();
  const [view, setView] = useState<AutomationView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState<Automation | null>(null);
  const [sel, setSel] = useState(0);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [last, setLast] = useState<Outcome | null>(null);
  const [choices, setChoices] = useState<ActionChoices>({ hotkeys: [], tasks: [] });
  /** The step waiting for a picked point. */
  const picking = useRef<number | null>(null);
  const handledRun = useRef(runSignal);

  const refresh = useCallback(() => {
    automationList()
      .then((v) => {
        setView(v);
        setProgress(v.status.running ? v.status.progress : null);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    refresh();
    listActionHotkeys()
      .then((h) => setChoices((c) => ({ ...c, hotkeys: h.map((x) => ({ id: x.id, label: x.label })) })))
      .catch(() => {});
    aiTasksState()
      .then((s) => setChoices((c) => ({ ...c, tasks: s.tasks.map((x) => ({ id: x.id, name: x.name, approved: x.approved })) })))
      .catch(() => {});
  }, [refresh]);

  // A prepared draft from the preview opens the editor once.
  useEffect(() => {
    if (!draft) return;
    setEditing(draft);
    onDraftConsumed();
  }, [draft, onDraftConsumed]);

  useTauriEvent<Progress>("automation-progress", (e) => setProgress(e.payload), []);
  useTauriEvent<Outcome>(
    "automation-done",
    (e) => {
      setProgress(null);
      setLast(e.payload);
    },
    [],
  );
  useTauriEvent<PickedPoint | null>(
    "point-picked",
    (e) => {
      const i = picking.current;
      picking.current = null;
      if (i === null || !e.payload) return;
      // Pinned to the window under the point by default.
      const at = pointFromPick(e.payload, true);
      setEditing((cur) => {
        if (!cur) return cur;
        const steps = cur.steps.map((s, k) =>
          k === i && (s.type === "click_at" || s.type === "move_to") ? { ...s, at } : s,
        );
        return { ...cur, steps };
      });
    },
    [],
  );

  const list = useMemo(() => view?.list ?? [], [view]);
  const running = progress !== null;

  const run = useCallback(
    (a: Automation) => {
      setLast(null);
      setError(null);
      automationRun(a.id).catch((e) => setError(String(e)));
    },
    [],
  );

  // `auto <name>` + Enter runs it; a bare `auto` + Enter only focuses.
  useEffect(() => {
    if (runSignal === handledRun.current) return;
    handledRun.current = runSignal;
    const hit = findByName(list, arg);
    if (hit && !running) run(hit);
  }, [runSignal, arg, list, running, run]);

  // Keys while the list has the focus.
  useEffect(() => {
    if (!focused) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (e.key === "Escape") {
        e.preventDefault();
        if (editing) {
          if (keyOrigin(e.target) === "field") (e.target as HTMLElement).blur();
          else setEditing(null);
        } else onExit();
        return;
      }
      if (editing || isTyping(e)) return;
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => Math.min(s + 1, Math.max(list.length - 1, 0)));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => Math.max(s - 1, 0));
      } else if (e.key === "Enter" && list[sel] && !running) {
        e.preventDefault();
        run(list[sel]);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [focused, editing, list, sel, running, run, onExit]);

  const save = () => {
    if (!editing) return;
    automationSave(editing)
      .then((v) => {
        setView(v);
        setEditing(null);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  };

  if (editing) {
    return (
      <Editor
        value={editing}
        onChange={setEditing}
        onCancel={() => setEditing(null)}
        onSave={save}
        onPick={(i) => {
          picking.current = i;
          automationPickPoint().catch((e) => {
            picking.current = null;
            setError(String(e));
          });
        }}
        error={error}
        choices={choices}
        list={list}
      />
    );
  }

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-2">
        <Workflow size={14} className="text-[var(--color-accent)]" />
        <span className="font-medium">{t("auto.title")}</span>
        <span className="flex-1" />
        <button className={primary} onClick={() => setEditing(emptyAutomation())}>
          <Plus size={11} /> {t("auto.new")}
        </button>
      </div>
      {running && progress && (
        <div className="flex items-center gap-2 border-b border-[var(--color-border)] bg-[var(--color-accent)]/10 px-3 py-2 text-[12px]">
          <span className="h-2 w-2 animate-pulse rounded-full bg-[var(--color-accent)]" />
          <span className="min-w-0 flex-1 truncate">
            {t("auto.running", { name: progress.name, count: progressText(progress) })}
          </span>
          <button className={btn} onClick={() => void automationStop()}>
            <Square size={10} /> {t("auto.stop")}
          </button>
        </div>
      )}
      {last && !running && (
        <div className="border-b border-[var(--color-border)] px-3 py-2 text-[11px] text-[var(--color-muted)]" role="status">
          {t("auto.last", { name: last.name, reason: reasonText(last.reason), n: last.runs })}
        </div>
      )}
      {error && <div className="px-3 py-2 text-[11px] text-red-400">{error}</div>}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {view && list.length === 0 ? (
          <div className="flex flex-col items-center gap-3 px-6 py-10 text-center text-[var(--color-muted)]">
            <Workflow size={22} className="text-[var(--color-accent)]" />
            <p>{t("auto.empty")}</p>
            <button className={primary} onClick={() => setEditing(emptyAutomation())}>
              <Plus size={11} /> {t("auto.create_first")}
            </button>
          </div>
        ) : (
          <ul className="divide-y divide-[var(--color-border)]">
            {list.map((a, i) => {
              const unapproved = view?.unapproved.includes(a.id);
              return (
                <li
                  key={a.id}
                  className={`flex items-center gap-2 px-3 py-2 ${i === sel && focused ? "bg-[var(--color-surface)]" : ""}`}
                  onMouseEnter={() => setSel(i)}
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1 truncate font-medium">
                      {unapproved && <ShieldAlert size={11} className="shrink-0 text-amber-500" />}
                      {a.name}
                      {a.keyword && (
                        <span className="shrink-0 rounded bg-rose-500/15 px-1 font-mono text-[10px] text-rose-500">{a.keyword}</span>
                      )}
                    </div>
                    <div className="truncate text-[11px] text-[var(--color-muted)]">{automationSummary(a)}</div>
                  </div>
                  <button
                    className={iconBtn}
                    title={t("auto.run")}
                    aria-label={t("auto.run")}
                    disabled={running || unapproved}
                    onClick={() => run(a)}
                  >
                    <Play size={13} />
                  </button>
                  <button className={iconBtn} title={t("auto.edit")} aria-label={t("auto.edit")} onClick={() => setEditing(a)}>
                    <Pencil size={13} />
                  </button>
                  <ConfirmButton
                    title={t("auto.delete")}
                    className={iconBtn}
                    onConfirm={() =>
                      void automationDelete(a.id)
                        .then(setView)
                        .catch((e) => setError(String(e)))
                    }
                  >
                    <Trash2 size={13} />
                  </ConfirmButton>
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <div className="border-t border-[var(--color-border)] px-3 py-1.5 text-[10px] text-[var(--color-muted)]">
        {t("auto.footer")}
      </div>
    </div>
  );
}

function Editor({
  value,
  onChange,
  onCancel,
  onSave,
  onPick,
  error,
  choices,
  list,
}: {
  value: Automation;
  onChange: (a: Automation) => void;
  onCancel: () => void;
  onSave: () => void;
  onPick: (stepIndex: number) => void;
  error: string | null;
  choices: ActionChoices;
  /** The stored automations — the keyword must not repeat one of theirs. */
  list: readonly Automation[];
}) {
  const t = useT();
  const problem = draftProblem(value, list);
  const keywordProblem = keywordProblemText(value, list);
  const setStep = (i: number, s: Step) => onChange({ ...value, steps: value.steps.map((x, k) => (k === i ? s : x)) });
  const endless = value.repeat.times === null;
  const target = anchoredApp(value.steps);
  const offerActivate = target !== null && !activates(value.steps, target.app);
  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-2">
        <button className={iconBtn} aria-label={t("auto.back")} onClick={onCancel}>
          <ArrowLeft size={13} />
        </button>
        <input
          aria-label={t("auto.name")}
          placeholder={t("auto.name")}
          value={value.name}
          onChange={(e) => onChange({ ...value, name: e.target.value })}
          className={`${field} min-w-0 flex-1`}
        />
        <button className={primary} disabled={!!problem} title={problem ?? ""} onClick={onSave}>
          {t("auto.save")}
        </button>
      </div>
      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto px-3 py-3 text-[12px]">
        <section className="space-y-1">
          <label className="flex items-center gap-2">
            <span className="text-[11px] font-medium uppercase tracking-wide text-[var(--color-muted)]">{t("auto.keyword")}</span>
            <input
              aria-label={t("auto.keyword")}
              data-testid="auto-keyword"
              placeholder={t("auto.keyword_placeholder")}
              value={value.keyword ?? ""}
              maxLength={MAX_KEYWORD_CHARS + 4}
              spellCheck={false}
              aria-invalid={!!keywordProblem}
              onChange={(e) => onChange({ ...value, keyword: e.target.value.replace(/\s+/g, "").toLowerCase() })}
              className={`${field} w-28 font-mono ${keywordProblem ? "border-amber-500" : ""}`}
            />
          </label>
          <p className={`text-[11px] ${keywordProblem ? "text-amber-500" : "text-[var(--color-muted)]"}`} data-testid="auto-keyword-note">
            {keywordProblem ?? (value.keyword?.trim() ? t("auto.keyword_hint", { ph: TEXT_PLACEHOLDER }) : t("auto.keyword_none"))}
          </p>
        </section>
        <section>
          <div className="mb-1 text-[11px] font-medium uppercase tracking-wide text-[var(--color-muted)]">{t("auto.steps")}</div>
          <ol className="space-y-1.5">
            {value.steps.map((s, i) => (
              <li key={i} className="rounded-md border border-[var(--color-border)] p-2">
                <div className="flex items-center gap-1.5">
                  <span className="w-4 text-right text-[10px] text-[var(--color-muted)]">{i + 1}</span>
                  <span className="min-w-0 flex-1 truncate font-medium">{t(`auto.step.${s.type}` as MessageKey)}</span>
                  <button className={iconBtn} aria-label={t("auto.up")} disabled={i === 0} onClick={() => onChange({ ...value, steps: moveStep(value.steps, i, -1) })}>
                    <ArrowUp size={11} />
                  </button>
                  <button
                    className={iconBtn}
                    aria-label={t("auto.down")}
                    disabled={i === value.steps.length - 1}
                    onClick={() => onChange({ ...value, steps: moveStep(value.steps, i, 1) })}
                  >
                    <ArrowDown size={11} />
                  </button>
                  <button
                    className={iconBtn}
                    aria-label={t("auto.remove_step")}
                    onClick={() => onChange({ ...value, steps: value.steps.filter((_, k) => k !== i) })}
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
                <div className="mt-1.5 pl-5">
                  <StepFields step={s} onChange={(n) => setStep(i, n)} onPick={() => onPick(i)} choices={choices} />
                </div>
              </li>
            ))}
          </ol>
          {offerActivate && target && (
            <div className="mt-2 flex items-center gap-2 rounded-md border border-[var(--color-accent)]/40 bg-[var(--color-accent)]/10 px-2 py-1.5">
              <AppWindow size={13} className="shrink-0 text-[var(--color-accent)]" />
              <span className="min-w-0 flex-1 text-[11px] text-[var(--color-muted)]">{t("auto.activate.offer_hint")}</span>
              <button
                className={btn}
                onClick={() => onChange({ ...value, steps: withActivation(value.steps, target.app, target.name) })}
              >
                <Plus size={10} /> {t("auto.activate.offer", { app: target.name || target.app })}
              </button>
            </div>
          )}
          <div className="mt-2 flex flex-wrap gap-1">
            {STEP_KINDS.map((k: StepKind) => (
              <button key={k} className={btn} onClick={() => onChange({ ...value, steps: [...value.steps, emptyStep(k)] })}>
                <Plus size={10} /> {t(`auto.step.${k}` as MessageKey)}
              </button>
            ))}
          </div>
        </section>

        <section className="space-y-1.5">
          <div className="text-[11px] font-medium uppercase tracking-wide text-[var(--color-muted)]">{t("auto.repeat")}</div>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={endless}
              onChange={(e) => onChange({ ...value, repeat: { ...value.repeat, times: e.target.checked ? null : 1 } })}
            />
            {t("auto.endless")}
          </label>
          {!endless && (
            <label className="flex items-center gap-2">
              {t("auto.times")}
              <input
                type="number"
                min={1}
                value={value.repeat.times ?? 1}
                onChange={(e) => onChange({ ...value, repeat: { ...value.repeat, times: Math.max(1, Number(e.target.value) || 1) } })}
                className={`${field} w-20`}
              />
            </label>
          )}
          <label className="flex items-center gap-2">
            {t("auto.interval")}
            <input
              type="number"
              min={0.2}
              step={0.1}
              value={value.repeat.interval_ms / 1000}
              onChange={(e) =>
                onChange({ ...value, repeat: { ...value.repeat, interval_ms: Math.round((Number(e.target.value) || 0) * 1000) } })
              }
              className={`${field} w-20`}
            />
            {t("auto.seconds")}
          </label>
        </section>

        <section className="space-y-1.5">
          <div className="text-[11px] font-medium uppercase tracking-wide text-[var(--color-muted)]">{t("auto.stop_when")}</div>
          <div className="flex items-center gap-2 text-[var(--color-muted)]">
            <input type="checkbox" checked disabled /> {t("auto.stop_esc")}
          </div>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={value.stop.on_mouse_move}
              onChange={(e) => onChange({ ...value, stop: { ...value.stop, on_mouse_move: e.target.checked } })}
            />
            {t("auto.stop_mouse")}
          </label>
          <label className="flex items-center gap-2">
            {t("auto.stop_after")}
            <input
              type="number"
              min={0}
              value={value.stop.max_duration_s ?? 0}
              onChange={(e) => {
                const n = Math.max(0, Math.round(Number(e.target.value) || 0));
                onChange({ ...value, stop: { ...value.stop, max_duration_s: n > 0 ? n : null } });
              }}
              className={`${field} w-20`}
            />
            {t("auto.seconds_zero_off")}
          </label>
        </section>

        <GuardSection value={value} onChange={onChange} suggest={target} />

        {problem && <div className="text-[11px] text-amber-500">{problem}</div>}
        {error && <div className="text-[11px] text-red-400">{error}</div>}
      </div>
    </div>
  );
}

function StepFields({
  step,
  onChange,
  onPick,
  choices,
}: {
  step: Step;
  onChange: (s: Step) => void;
  onPick: () => void;
  choices: ActionChoices;
}) {
  const t = useT();
  switch (step.type) {
    case "click_at":
    case "move_to":
      return (
        <div className="flex flex-wrap items-center gap-1.5">
          <button className={btn} onClick={onPick}>
            <Crosshair size={11} /> {t("auto.pick_point")}
          </button>
          <span className={`font-mono text-[11px] ${step.at ? "" : "text-amber-500"}`}>{pointText(step.at)}</span>
          <PinToggle at={step.at} onChange={(at) => onChange({ ...step, at })} />
          {step.type === "click_at" && (
            <>
              <select
                aria-label={t("auto.button")}
                value={step.button}
                onChange={(e) => onChange({ ...step, button: e.target.value as Button })}
                className={field}
              >
                <option value="left">{t("auto.button.left")}</option>
                <option value="right">{t("auto.button.right")}</option>
                <option value="middle">{t("auto.button.middle")}</option>
              </select>
              <select
                aria-label={t("auto.clicks")}
                value={step.clicks}
                onChange={(e) => onChange({ ...step, clicks: Number(e.target.value) })}
                className={field}
              >
                <option value={1}>{t("auto.click_single")}</option>
                <option value={2}>{t("auto.click_double")}</option>
                <option value={3}>{t("auto.click_triple")}</option>
              </select>
            </>
          )}
        </div>
      );
    case "paste":
      return <PasteField step={step} onChange={onChange} />;
    case "key":
      return (
        <div className="flex flex-wrap items-center gap-1.5">
          <HotkeyCapture value={step.keys} onChange={(keys) => onChange({ ...step, keys })} />
          {["Enter", "Tab", "Meta+Enter"].map((k) => (
            <button key={k} className={btn} onClick={() => onChange({ ...step, keys: k })}>
              {k}
            </button>
          ))}
        </div>
      );
    case "wait":
      return (
        <label className="flex items-center gap-2">
          <input
            type="number"
            min={0.05}
            step={0.1}
            value={step.ms / 1000}
            onChange={(e) => onChange({ ...step, ms: Math.max(1, Math.round((Number(e.target.value) || 0) * 1000)) })}
            className={`${field} w-24`}
          />
          {t("auto.seconds")}
        </label>
      );
    case "activate_app":
      return (
        <div>
          <span className={step.app ? "" : "text-amber-500"}>
            {step.app ? (
              <>
                {step.name || step.app} <span className="font-mono text-[10px] text-[var(--color-muted)]">({step.app})</span>
              </>
            ) : (
              t("auto.app.none")
            )}
          </span>
          <AppSearch autoFocus={!step.app} onPick={(app, name) => onChange({ ...step, app, name })} />
        </div>
      );
    case "action":
      return (
        <ActionPicker
          value={step.action}
          onChange={(action) => onChange({ ...step, action })}
          noneLabel={t("auto.choose_action")}
          label={t("auto.step.action")}
          choices={choices}
        />
      );
  }
}


/** Anchors taken off a point, so switching the pin back on restores them. */
const unpinned = new WeakMap<ScreenPoint, WindowAnchor>();

/** "Pin to the WhatsApp window" — only when the pick found a window. */
function PinToggle({ at, onChange }: { at: ScreenPoint | null; onChange: (at: ScreenPoint) => void }) {
  const t = useT();
  if (!at) return null;
  const anchor = at.window ?? unpinned.get(at) ?? null;
  if (!anchor) return null;
  const pinned = !!at.window;
  return (
    <div className="w-full text-[11px]">
      <label className="flex items-center gap-1.5">
        <input
          type="checkbox"
          checked={pinned}
          onChange={(e) => {
            if (e.target.checked) {
              onChange({ ...at, window: anchor });
            } else {
              const next = { ...at, window: null };
              unpinned.set(next, anchor);
              onChange(next);
            }
          }}
        />
        {t("auto.point.pin", { app: anchor.app_name || anchor.app })}
      </label>
      <div className={`pl-5 ${pinned ? "text-[var(--color-muted)]" : "text-amber-500"}`}>
        {pinned ? t("auto.point.pin_hint") : t("auto.point.unpinned")}
      </div>
    </div>
  );
}

/** "Only while this app is in front" — off, or one app (suggested from the points). */
function GuardSection({
  value,
  onChange,
  suggest,
}: {
  value: Automation;
  onChange: (a: Automation) => void;
  suggest: { app: string; name: string | null } | null;
}) {
  const t = useT();
  const guard = value.guard;
  const on = guard !== null;
  const set = (bundle_id: string, name: string | null) => onChange({ ...value, guard: { bundle_id, name } });
  return (
    <section className="space-y-1.5">
      <label className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-wide text-[var(--color-muted)]">
        <input
          type="checkbox"
          checked={on}
          onChange={(e) =>
            onChange({
              ...value,
              guard: e.target.checked ? (suggest ? { bundle_id: suggest.app, name: suggest.name } : { bundle_id: "", name: null }) : null,
            })
          }
        />
        {t("auto.guard.title")}
      </label>
      {on && guard && (
        <div className="pl-5">
          <span className={guard.bundle_id ? "" : "text-amber-500"}>
            {guard.bundle_id ? (
              <>
                {guard.name || guard.bundle_id}{" "}
                <span className="font-mono text-[10px] text-[var(--color-muted)]">({guard.bundle_id})</span>
              </>
            ) : (
              t("auto.app.none")
            )}
          </span>
          {suggest && suggest.app !== guard.bundle_id && (
            <button className={`${btn} mt-1`} onClick={() => set(suggest.app, suggest.name)}>
              {suggest.name || suggest.app}
            </button>
          )}
          <AppSearch onPick={(app, name) => set(app, name)} />
          <p className="mt-1 text-[11px] text-[var(--color-muted)]">{t("auto.guard.hint")}</p>
        </div>
      )}
    </section>
  );
}

/** The paste text plus "Insert {text}" (at the caret). */
function PasteField({
  step,
  onChange,
}: {
  step: Extract<Step, { type: "paste" }>;
  onChange: (s: Step) => void;
}) {
  const t = useT();
  const ref = useRef<HTMLTextAreaElement>(null);
  return (
    <div className="space-y-1">
      <textarea
        ref={ref}
        aria-label={t("auto.step.paste")}
        value={step.text}
        rows={Math.min(6, Math.max(2, step.text.split("\n").length))}
        placeholder={t("auto.text_placeholder")}
        onChange={(e) => onChange({ ...step, text: e.target.value })}
        className={`${field} w-full resize-y font-mono`}
      />
      <button
        className={btn}
        title={t("auto.insert_text_title")}
        // Keep the caret in the text, so the placeholder lands where it is.
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => {
          const el = ref.current;
          const at = el && document.activeElement === el ? el.selectionStart : null;
          onChange({ ...step, text: insertPlaceholder(step.text, at) });
        }}
      >
        <Plus size={10} /> {t("auto.insert_text", { ph: TEXT_PLACEHOLDER })}
      </button>
    </div>
  );
}
