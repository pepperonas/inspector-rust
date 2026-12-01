import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Check, Pencil, Plus, Trash2, X } from "lucide-react";
import { aiTasksState, listActionHotkeys, mouseRulesGet, mouseRulesSet, type MouseRulesView } from "../lib/ipc";
import { actionLabel, scriptTexts, type ActionContext } from "../lib/gesture-bindings";
import {
  MAX_MOUSE_RULES,
  MOD_KEYS,
  OFFERED_BUTTONS,
  WHEEL_DIRS,
  conflictingMouseRuleIds,
  modLabel,
  mouseRuleMissing,
  needsModifier,
  newMouseRule,
  ruleLabel,
  triggerFromKey,
  triggerKey,
  triggerLabel,
  type MouseRule,
  type MouseTrigger,
} from "../lib/mouse-rules";
import { ActionPicker } from "./ActionPicker";
import { AppScope } from "./AppScope";
import { UnapprovedScript } from "./UnapprovedScript";
import { t, useT } from "../lib/i18n";

const TRIGGERS: MouseTrigger[] = [
  ...OFFERED_BUTTONS.map((button): MouseTrigger => ({ type: "button", button })),
  ...WHEEL_DIRS.map((dir): MouseTrigger => ({ type: "wheel", dir })),
];

/**
 * Settings → Mouse rules: a mouse button or a wheel step — alone or with
 * modifier keys — runs an action, everywhere or only while one app is in
 * front. Works with any mouse.
 */
export function MouseRulesSection() {
  useT();
  const [view, setView] = useState<MouseRulesView | null>(null);
  const [ctx, setCtx] = useState<ActionContext>({});
  const [hotkeys, setHotkeys] = useState<{ id: string; label: string }[]>([]);
  const [tasks, setTasks] = useState<{ id: number; name: string; approved: boolean }[]>([]);
  /** Index being edited; `rules.length` = a new row. */
  const [editing, setEditing] = useState<number | null>(null);
  const [draft, setDraft] = useState<MouseRule | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [armedDelete, setArmedDelete] = useState<string | null>(null);

  useEffect(() => {
    mouseRulesGet()
      .then(setView)
      .catch((e) => setError(String(e)));
    listActionHotkeys()
      .then((h) => {
        const usable = h.filter((x) => x.id !== "gestureunintended");
        setHotkeys(usable.map((x) => ({ id: x.id, label: x.label })));
        setCtx((c) => ({ ...c, hotkeys: Object.fromEntries(usable.map((x) => [x.id, x.label])) }));
      })
      .catch(() => {});
    aiTasksState()
      .then((s) => {
        setTasks(s.tasks.map((x) => ({ id: x.id, name: x.name, approved: x.approved })));
        setCtx((c) => ({ ...c, tasks: Object.fromEntries(s.tasks.map((x) => [x.id, x.name])) }));
      })
      .catch(() => {});
  }, []);

  const rules = view?.rules ?? null;
  const conflicts = useMemo(() => conflictingMouseRuleIds(rules ?? []), [rules]);

  const persist = async (next: MouseRule[]): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      setView(await mouseRulesSet(next));
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const startEdit = (i: number) => {
    if (!rules) return;
    setEditing(i);
    setDraft(i < rules.length ? structuredClone(rules[i]) : newMouseRule());
    setError(null);
  };

  const cancelEdit = () => {
    setEditing(null);
    setDraft(null);
  };

  const saveDraft = async () => {
    if (!rules || !draft || editing === null) return;
    const next = editing < rules.length ? rules.map((r, i) => (i === editing ? draft : r)) : [...rules, draft];
    if (await persist(next)) cancelEdit();
  };

  const remove = (id: string) => {
    if (!rules) return;
    if (armedDelete !== id) {
      setArmedDelete(id);
      return;
    }
    setArmedDelete(null);
    void persist(rules.filter((r) => r.id !== id));
  };

  if (!view || !rules) {
    return <p className="text-[12px] text-[var(--color-muted)]">{error ?? t("common.loading")}</p>;
  }
  if (!view.supported) {
    return <p className="text-[12px] text-[var(--color-muted)]">{t("mouse.unsupported")}</p>;
  }

  const missing = draft ? mouseRuleMissing(draft) : null;

  return (
    <div data-testid="mouse-rules">
      <ul className="flex flex-col gap-1.5">
        {rules.map((r, i) => (
          <li
            key={r.id}
            className={`flex items-center gap-2 rounded-md border px-2.5 py-1.5 text-[12px] ${
              conflicts.has(r.id) ? "border-amber-500/60" : "border-[var(--color-border)]"
            } ${r.enabled ? "" : "opacity-60"}`}
          >
            <input
              type="checkbox"
              aria-label={t("mouse.row_active", { trigger: ruleLabel(r) })}
              checked={r.enabled}
              disabled={busy}
              onChange={() => void persist(rules.map((x, j) => (j === i ? { ...x, enabled: !x.enabled } : x)))}
              className="accent-[var(--color-accent)]"
            />
            <span className="min-w-0 flex-1">
              <span className="font-medium">{ruleLabel(r)}</span>
              <span className="text-[var(--color-muted)]"> → </span>
              <span>{actionLabel(r.action, ctx)}</span>
              <span className="ml-1.5 rounded bg-[var(--color-surface)] px-1.5 py-0.5 text-[10px] text-[var(--color-muted)]">
                {r.app ? t("gesture.only_in", { app: r.app_name ?? r.app }) : t("keys.everywhere")}
              </span>
              {view.unapproved.includes(r.id) && (
                <UnapprovedScript
                  scope="mouse"
                  id={r.id}
                  scripts={scriptTexts(r.action)}
                  onApproved={() => setView((v) => (v ? { ...v, unapproved: v.unapproved.filter((x) => x !== r.id) } : v))}
                />
              )}
            </span>
            <button
              type="button"
              title={t("common.edit")}
              aria-label={t("common.edit")}
              disabled={busy}
              onClick={() => startEdit(i)}
              className="md3-press rounded p-1 text-[var(--color-muted)] hover:text-[var(--color-fg)]"
            >
              <Pencil size={12} />
            </button>
            <button
              type="button"
              title={armedDelete === r.id ? t("common.really_delete") : t("common.delete")}
              aria-label={armedDelete === r.id ? t("common.really_delete") : t("common.delete")}
              disabled={busy}
              onClick={() => remove(r.id)}
              onBlur={() => setArmedDelete((a) => (a === r.id ? null : a))}
              className={`md3-press rounded p-1 ${
                armedDelete === r.id ? "bg-red-500/15 text-red-500" : "text-[var(--color-muted)] hover:text-red-500"
              }`}
            >
              {armedDelete === r.id ? <Check size={12} /> : <Trash2 size={12} />}
            </button>
          </li>
        ))}
        {rules.length === 0 && <li className="text-[12px] text-[var(--color-muted)]">{t("mouse.empty")}</li>}
      </ul>

      {conflicts.size > 0 && (
        <p className="mt-2 flex items-start gap-1 text-[11px] text-amber-500">
          <AlertTriangle size={11} className="mt-0.5 shrink-0" />
          {t("mouse.conflict")}
        </p>
      )}
      {!view.accessibility && rules.some((r) => r.enabled) && (
        <p className="mt-2 flex items-start gap-1 text-[11px] text-amber-500">
          <AlertTriangle size={11} className="mt-0.5 shrink-0" />
          {t("mouse.no_tap")}
        </p>
      )}

      {editing !== null && draft && (
        <div className="mt-3 rounded-md border border-[var(--color-accent)]/40 p-3 text-[12px]" data-testid="mouse-rule-editor">
          <div className="mb-1 font-medium">{t("mouse.field.trigger")}</div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label={t("mouse.field.trigger")}
              value={triggerKey(draft.trigger)}
              onChange={(e) => {
                const trigger = triggerFromKey(e.target.value);
                if (trigger) setDraft({ ...draft, trigger });
              }}
              className="rounded-md border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px]"
            >
              {TRIGGERS.map((tr) => (
                <option key={triggerKey(tr)} value={triggerKey(tr)}>
                  {triggerLabel(tr)}
                </option>
              ))}
            </select>
            <span className="text-[var(--color-muted)]">{t("mouse.field.with")}</span>
            {MOD_KEYS.map((m) => (
              <label key={m} className="flex items-center gap-1">
                <input
                  type="checkbox"
                  aria-label={t(`mouse.mod.${m}`)}
                  checked={draft.mods[m]}
                  onChange={() => setDraft({ ...draft, mods: { ...draft.mods, [m]: !draft.mods[m] } })}
                  className="accent-[var(--color-accent)]"
                />
                <span title={t(`mouse.mod.${m}`)}>{modLabel(m)}</span>
              </label>
            ))}
          </div>
          {needsModifier(draft.trigger) && <p className="mt-1 text-[11px] text-[var(--color-muted)]">{t("mouse.needs_modifier")}</p>}
          {draft.trigger.type === "wheel" && <p className="mt-1 text-[11px] text-[var(--color-muted)]">{t("mouse.wheel_note")}</p>}

          <div className="mb-1 mt-3 font-medium">{t("gesture.field.action")}</div>
          <ActionPicker
            required
            value={draft.action}
            noneLabel=""
            label={t("gesture.field.action")}
            choices={{ hotkeys, tasks }}
            onChange={(next) => next && setDraft({ ...draft, action: next })}
          />

          <div className="mb-1 mt-3 font-medium">{t("gesture.field.where")}</div>
          <AppScope app={draft.app} appName={draft.app_name} onChange={(app, app_name) => setDraft({ ...draft, app, app_name })} />

          <div className="mt-3 flex items-center gap-2">
            <button
              type="button"
              disabled={busy || missing !== null}
              onClick={() => void saveDraft()}
              className="md3-press flex items-center gap-1 rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
            >
              <Check size={11} /> {t("common.save")}
            </button>
            <button
              type="button"
              onClick={cancelEdit}
              className="md3-press flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px]"
            >
              <X size={11} /> {t("common.cancel")}
            </button>
            {missing && <span className="text-[11px] text-[var(--color-muted)]">{missing}</span>}
          </div>
        </div>
      )}

      {error && <p className="mt-2 text-[11px] text-red-500">{error}</p>}

      {editing === null && rules.length < MAX_MOUSE_RULES && (
        <button
          type="button"
          disabled={busy}
          onClick={() => startEdit(rules.length)}
          className="md3-press mt-3 flex items-center gap-1 rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
        >
          <Plus size={11} /> {t("mouse.new")}
        </button>
      )}
    </div>
  );
}
