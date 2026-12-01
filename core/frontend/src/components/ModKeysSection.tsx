import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Check, Pencil, Plus, Trash2, X } from "lucide-react";
import { aiTasksState, listActionHotkeys, modkeysGet, modkeysSet, type ModKeysView } from "../lib/ipc";
import { actionLabel, scriptTexts, type ActionContext } from "../lib/gesture-bindings";
import { MOD_KEYS, modLabel, type RuleMods } from "../lib/mouse-rules";
import {
  MAX_TAP_RULES,
  MOD_TAP_KEYS,
  comboLabel,
  conflictingTapIds,
  dragProblem,
  newTapRule,
  tapLabel,
  tapRuleMissing,
  type ModKey,
  type ModKeysConfig,
  type ModTapRule,
} from "../lib/modkeys";
import { ActionPicker } from "./ActionPicker";
import { AppScope } from "./AppScope";
import { UnapprovedScript } from "./UnapprovedScript";
import { t, useT } from "../lib/i18n";

function ModChecks({ value, onChange, label }: { value: RuleMods; onChange: (m: RuleMods) => void; label: string }) {
  return (
    <span className="flex flex-wrap items-center gap-2" role="group" aria-label={label}>
      {MOD_KEYS.map((m) => (
        <label key={m} className="flex items-center gap-1">
          <input
            type="checkbox"
            aria-label={`${label}: ${t(`mouse.mod.${m}`)}`}
            checked={value[m]}
            onChange={() => onChange({ ...value, [m]: !value[m] })}
            className="accent-[var(--color-accent)]"
          />
          <span title={t(`mouse.mod.${m}`)}>{modLabel(m)}</span>
        </label>
      ))}
    </span>
  );
}

/**
 * Settings → Modifier keys: double-tap a modifier, the hyper key (Caps
 * Lock), and moving windows with modifiers + mouse (macOS).
 */
export function ModKeysSection() {
  useT();
  const [view, setView] = useState<ModKeysView | null>(null);
  const [ctx, setCtx] = useState<ActionContext>({});
  const [hotkeys, setHotkeys] = useState<{ id: string; label: string }[]>([]);
  const [tasks, setTasks] = useState<{ id: number; name: string; approved: boolean }[]>([]);
  const [editing, setEditing] = useState<number | null>(null);
  const [draft, setDraft] = useState<ModTapRule | null>(null);
  const [combos, setCombos] = useState<Pick<ModKeysConfig, "drag_mods" | "resize_mods"> | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [armedDelete, setArmedDelete] = useState<string | null>(null);

  useEffect(() => {
    modkeysGet()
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

  const cfg = view?.config ?? null;
  const conflicts = useMemo(() => conflictingTapIds(cfg?.taps ?? []), [cfg]);

  const persist = async (next: ModKeysConfig): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      setView(await modkeysSet(next));
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  };

  if (!view || !cfg) {
    return <p className="text-[12px] text-[var(--color-muted)]">{error ?? t("common.loading")}</p>;
  }
  if (!view.supported) {
    return <p className="text-[12px] text-[var(--color-muted)]">{t("modkeys.unsupported")}</p>;
  }

  const shownCombos = combos ?? { drag_mods: cfg.drag_mods, resize_mods: cfg.resize_mods };
  const comboProblem = dragProblem(shownCombos);
  const setCombo = (patch: Partial<typeof shownCombos>) => {
    const next = { ...shownCombos, ...patch };
    setCombos(next);
    if (!dragProblem(next)) void persist({ ...cfg, ...next }).then((ok) => ok && setCombos(null));
  };

  const startEdit = (i: number) => {
    setEditing(i);
    setDraft(i < cfg.taps.length ? structuredClone(cfg.taps[i]) : newTapRule());
    setError(null);
  };
  const cancelEdit = () => {
    setEditing(null);
    setDraft(null);
  };
  const saveDraft = async () => {
    if (!draft || editing === null) return;
    const taps = editing < cfg.taps.length ? cfg.taps.map((r, i) => (i === editing ? draft : r)) : [...cfg.taps, draft];
    if (await persist({ ...cfg, taps })) cancelEdit();
  };
  const remove = (id: string) => {
    if (armedDelete !== id) {
      setArmedDelete(id);
      return;
    }
    setArmedDelete(null);
    void persist({ ...cfg, taps: cfg.taps.filter((r) => r.id !== id) });
  };
  const missing = draft ? tapRuleMissing(draft) : null;

  return (
    <div data-testid="modkeys" className="flex flex-col gap-4 text-[12px]">
      {!view.accessibility && cfg && (cfg.hyper || cfg.drag || cfg.taps.some((r) => r.enabled)) && (
        <p className="flex items-start gap-1 text-[11px] text-amber-500">
          <AlertTriangle size={11} className="mt-0.5 shrink-0" />
          {t("modkeys.no_tap")}
        </p>
      )}

      <div>
        <div className="mb-1 font-medium">{t("modkeys.taps.title")}</div>
        <p className="mb-2 text-[11px] text-[var(--color-muted)]">{t("modkeys.taps.intro")}</p>
        <ul className="flex flex-col gap-1.5">
          {cfg.taps.map((r, i) => (
            <li
              key={r.id}
              className={`flex items-center gap-2 rounded-md border px-2.5 py-1.5 ${
                conflicts.has(r.id) ? "border-amber-500/60" : "border-[var(--color-border)]"
              } ${r.enabled ? "" : "opacity-60"}`}
            >
              <input
                type="checkbox"
                aria-label={t("modkeys.row_active", { keys: tapLabel(r.key) })}
                checked={r.enabled}
                disabled={busy}
                onChange={() => void persist({ ...cfg, taps: cfg.taps.map((x, j) => (j === i ? { ...x, enabled: !x.enabled } : x)) })}
                className="accent-[var(--color-accent)]"
              />
              <span className="min-w-0 flex-1">
                <span className="font-medium">{tapLabel(r.key)}</span>
                <span className="text-[var(--color-muted)]"> → </span>
                <span>{actionLabel(r.action, ctx)}</span>
                <span className="ml-1.5 rounded bg-[var(--color-surface)] px-1.5 py-0.5 text-[10px] text-[var(--color-muted)]">
                  {r.app ? t("gesture.only_in", { app: r.app_name ?? r.app }) : t("keys.everywhere")}
                </span>
                {view.unapproved.includes(r.id) && (
                  <UnapprovedScript
                    scope="modkeys"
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
                className={`md3-press rounded p-1 ${armedDelete === r.id ? "bg-red-500/15 text-red-500" : "text-[var(--color-muted)] hover:text-red-500"}`}
              >
                {armedDelete === r.id ? <Check size={12} /> : <Trash2 size={12} />}
              </button>
            </li>
          ))}
          {cfg.taps.length === 0 && <li className="text-[var(--color-muted)]">{t("modkeys.taps.empty")}</li>}
        </ul>
        {editing !== null && draft && (
          <div className="mt-3 rounded-md border border-[var(--color-accent)]/40 p-3" data-testid="modtap-editor">
            <div className="mb-1 font-medium">{t("modkeys.field.key")}</div>
            <select
              aria-label={t("modkeys.field.key")}
              value={draft.key}
              onChange={(e) => setDraft({ ...draft, key: e.target.value as ModKey })}
              className="rounded-md border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1"
            >
              {MOD_TAP_KEYS.map((k) => (
                <option key={k} value={k}>
                  {tapLabel(k)} — {t(`mouse.mod.${k}`)}
                </option>
              ))}
            </select>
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
              <button type="button" onClick={cancelEdit} className="md3-press flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2.5 py-1 text-[11px]">
                <X size={11} /> {t("common.cancel")}
              </button>
              {missing && <span className="text-[11px] text-[var(--color-muted)]">{missing}</span>}
            </div>
          </div>
        )}
        {editing === null && cfg.taps.length < MAX_TAP_RULES && (
          <button
            type="button"
            disabled={busy}
            onClick={() => startEdit(cfg.taps.length)}
            className="md3-press mt-2 flex items-center gap-1 rounded-md bg-[var(--color-accent)] px-2.5 py-1 text-[11px] font-medium text-[var(--color-accent-fg)] disabled:opacity-40"
          >
            <Plus size={11} /> {t("keys.new")}
          </button>
        )}
      </div>

      <div>
        <label className="flex items-center gap-2 font-medium">
          <input
            type="checkbox"
            checked={cfg.hyper}
            disabled={busy}
            onChange={() => void persist({ ...cfg, hyper: !cfg.hyper })}
            className="accent-[var(--color-accent)]"
          />
          {t("modkeys.hyper.title")}
        </label>
        <p className="mt-1 text-[11px] text-[var(--color-muted)]">{t("modkeys.hyper.intro")}</p>
        {cfg.hyper && (
          <label className="mt-1 flex items-center gap-2">
            <input
              type="checkbox"
              checked={cfg.hyper_escape}
              disabled={busy}
              onChange={() => void persist({ ...cfg, hyper_escape: !cfg.hyper_escape })}
              className="accent-[var(--color-accent)]"
            />
            {t("modkeys.hyper.escape")}
          </label>
        )}
      </div>

      <div>
        <label className="flex items-center gap-2 font-medium">
          <input
            type="checkbox"
            checked={cfg.drag}
            disabled={busy}
            onChange={() => void persist({ ...cfg, drag: !cfg.drag })}
            className="accent-[var(--color-accent)]"
          />
          {t("modkeys.drag.title")}
        </label>
        <p className="mt-1 text-[11px] text-[var(--color-muted)]">
          {t("modkeys.drag.intro", { move: comboLabel(shownCombos.drag_mods), resize: comboLabel(shownCombos.resize_mods) })}
        </p>
        {cfg.drag && (
          <div className="mt-1 flex flex-col gap-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[var(--color-muted)]" style={{ width: "6rem" }}>{t("modkeys.drag.move")}</span>
              <ModChecks label={t("modkeys.drag.move")} value={shownCombos.drag_mods} onChange={(m) => setCombo({ drag_mods: m })} />
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[var(--color-muted)]" style={{ width: "6rem" }}>{t("modkeys.drag.resize")}</span>
              <ModChecks label={t("modkeys.drag.resize")} value={shownCombos.resize_mods} onChange={(m) => setCombo({ resize_mods: m })} />
            </div>
            {comboProblem && <p className="text-[11px] text-amber-500">{comboProblem}</p>}
          </div>
        )}
      </div>

      {error && <p className="text-[11px] text-red-500">{error}</p>}
    </div>
  );
}
