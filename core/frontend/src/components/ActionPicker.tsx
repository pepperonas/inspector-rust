import {
  ACTION_GROUPS,
  ACTION_TYPES,
  APP_ACTIONS,
  CLICK_BUTTONS,
  MAX_PAUSE_MS,
  MAX_SCRIPT_CHARS,
  MAX_SEQUENCE_STEPS,
  SYSTEM_ACTIONS,
  WINDOW_LAYOUTS,
  emptyAction,
  isScript,
  type BindingAction,
  type BindingActionType,
} from "../lib/gesture-bindings";
import { HotkeyCapture } from "./HotkeyCapture";
import { useT, type MessageKey } from "../lib/i18n";

const input =
  "rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-2 py-1 text-[12px] text-[var(--color-fg)]";

export interface ActionChoices {
  hotkeys: { id: string; label: string }[];
  tasks: { id: number; name: string; approved: boolean }[];
}

/**
 * One action, or none: every action type, grouped, plus a "nothing" entry
 * whose wording the caller picks (left out with `required`). A type that
 * needs details (a layout, a shortcut, a script) shows its field next to the
 * select. Used for gestures, mouse buttons and keyboard shortcuts alike.
 */
export function ActionPicker({
  value,
  onChange,
  noneLabel,
  label,
  choices,
  required = false,
  nested = false,
}: {
  value: BindingAction | null;
  onChange: (next: BindingAction | null) => void;
  noneLabel: string;
  /** Accessible name of the select. */
  label: string;
  choices: ActionChoices;
  /** No "nothing" entry: the caller always has an action. */
  required?: boolean;
  /** A step of a sequence: sequences cannot be nested. */
  nested?: boolean;
}) {
  const t = useT();
  const types = ACTION_TYPES.filter((a) => !(nested && a.type === "sequence"));
  const options = (keys: readonly string[], prefix: string) =>
    keys.map((k) => (
      <option key={k} value={k}>
        {t(`${prefix}.${k}` as MessageKey)}
      </option>
    ));
  const area = `${input} w-full min-w-0 font-mono`;
  return (
    <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
      <select
        aria-label={label}
        value={value?.type ?? ""}
        onChange={(e) => onChange(e.target.value ? emptyAction(e.target.value as BindingActionType) : null)}
        className={input}
      >
        {!required && <option value="">{noneLabel}</option>}
        {ACTION_GROUPS.map((g) => (
          <optgroup key={g} label={t(`act.group.${g}` as MessageKey)}>
            {types
              .filter((a) => a.group === g)
              .map((at) => (
                <option key={at.type} value={at.type}>
                  {at.label}
                </option>
              ))}
          </optgroup>
        ))}
      </select>
      {value?.type === "hotkey" && (
        <select
          aria-label={t("gesture.action.hotkey")}
          value={value.action}
          onChange={(e) => onChange({ type: "hotkey", action: e.target.value })}
          className={input}
        >
          <option value="">{t("common.choose_dash")}</option>
          {choices.hotkeys.map((h) => (
            <option key={h.id} value={h.id}>
              {h.label}
            </option>
          ))}
        </select>
      )}
      {value?.type === "shortcut" && (
        <HotkeyCapture value={value.keys} onChange={(keys) => onChange({ type: "shortcut", keys })} />
      )}
      {value?.type === "open" && (
        <input
          aria-label={t("gesture.field.target")}
          value={value.target}
          spellCheck={false}
          placeholder={t("gesture.field.target_placeholder")}
          onChange={(e) => onChange({ type: "open", target: e.target.value })}
          className={`${input} min-w-0 flex-1 font-mono`}
        />
      )}
      {value?.type === "task" && (
        <select
          aria-label={t("gesture.field.task")}
          value={value.id}
          onChange={(e) => onChange({ type: "task", id: Number(e.target.value) })}
          className={input}
        >
          <option value={0}>{t("common.choose_dash")}</option>
          {choices.tasks.map((task) => (
            <option key={task.id} value={task.id} disabled={!task.approved}>
              {task.name}
              {task.approved ? "" : ` ${t("gesture.task_unapproved")}`}
            </option>
          ))}
        </select>
      )}
      {value?.type === "window" && (
        <select
          aria-label={t("act.field.layout")}
          value={value.layout}
          onChange={(e) => onChange({ type: "window", layout: e.target.value as (typeof WINDOW_LAYOUTS)[number] })}
          className={input}
        >
          {options(WINDOW_LAYOUTS, "act.window")}
        </select>
      )}
      {value?.type === "system" && (
        <select
          aria-label={t("act.field.system")}
          value={value.what}
          onChange={(e) => onChange({ type: "system", what: e.target.value as (typeof SYSTEM_ACTIONS)[number] })}
          className={input}
        >
          {options(SYSTEM_ACTIONS, "act.system")}
        </select>
      )}
      {value?.type === "click" && (
        <select
          aria-label={t("act.field.button")}
          value={value.button}
          onChange={(e) => onChange({ type: "click", button: e.target.value as (typeof CLICK_BUTTONS)[number] })}
          className={input}
        >
          {options(CLICK_BUTTONS, "act.click")}
        </select>
      )}
      {value?.type === "app" && (
        <select
          aria-label={t("act.field.app")}
          value={value.what}
          onChange={(e) => onChange({ type: "app", what: e.target.value as (typeof APP_ACTIONS)[number] })}
          className={input}
        >
          {options(APP_ACTIONS, "act.app")}
        </select>
      )}
      {value?.type === "menu" && (
        <input
          aria-label={t("act.field.menu")}
          value={value.path}
          spellCheck={false}
          placeholder={t("act.field.menu_placeholder")}
          onChange={(e) => onChange({ type: "menu", path: e.target.value })}
          className={`${input} min-w-0 flex-1`}
        />
      )}
      {value?.type === "snippet" && (
        <input
          aria-label={t("act.field.snippet")}
          value={value.abbreviation}
          spellCheck={false}
          placeholder={t("act.field.snippet_placeholder")}
          onChange={(e) => onChange({ type: "snippet", abbreviation: e.target.value })}
          className={`${input} min-w-0 flex-1 font-mono`}
        />
      )}
      {value?.type === "shell" && (
        <textarea
          rows={2}
          aria-label={t("act.field.shell")}
          value={value.command}
          spellCheck={false}
          maxLength={MAX_SCRIPT_CHARS}
          placeholder={t("act.field.shell_placeholder")}
          onChange={(e) => onChange({ type: "shell", command: e.target.value })}
          className={area}
        />
      )}
      {value?.type === "applescript" && (
        <textarea
          rows={2}
          aria-label={t("act.field.applescript")}
          value={value.script}
          spellCheck={false}
          maxLength={MAX_SCRIPT_CHARS}
          placeholder={t("act.field.applescript_placeholder")}
          onChange={(e) => onChange({ type: "applescript", script: e.target.value })}
          className={area}
        />
      )}
      {value?.type === "text" && (
        <textarea
          rows={2}
          aria-label={t("act.field.text")}
          value={value.text}
          maxLength={MAX_SCRIPT_CHARS}
          placeholder={t("act.field.text_placeholder")}
          onChange={(e) => onChange({ type: "text", text: e.target.value })}
          className={`${input} w-full min-w-0`}
        />
      )}
      {value?.type === "sequence" && (
        <div className="flex w-full min-w-0 flex-col gap-1.5 border-l border-[var(--color-border)] pl-2">
          {value.steps.map((step, i) => (
            <div key={i} className="flex min-w-0 items-start gap-1.5">
              <span className="mt-1 w-4 shrink-0 text-right font-mono text-[11px] text-[var(--color-muted)]">{i + 1}</span>
              <ActionPicker
                nested
                required
                value={step}
                noneLabel=""
                label={t("act.step_n", { n: i + 1 })}
                choices={choices}
                onChange={(next) =>
                  next && onChange({ ...value, steps: value.steps.map((s, j) => (j === i ? next : s)) })
                }
              />
              <button
                type="button"
                aria-label={t("act.step_remove", { n: i + 1 })}
                className="mt-0.5 shrink-0 rounded px-1.5 py-0.5 text-[11px] text-[var(--color-muted)] hover:text-rose-500"
                onClick={() => onChange({ ...value, steps: value.steps.filter((_, j) => j !== i) })}
              >
                ×
              </button>
            </div>
          ))}
          <div className="flex flex-wrap items-center gap-2 text-[11px] text-[var(--color-muted)]">
            <button
              type="button"
              disabled={value.steps.length >= MAX_SEQUENCE_STEPS}
              className="rounded border border-[var(--color-border)] px-2 py-0.5 text-[var(--color-fg)] disabled:opacity-50"
              onClick={() => onChange({ ...value, steps: [...value.steps, emptyAction("shortcut")] })}
            >
              {t("act.step_add")}
            </button>
            <label className="flex items-center gap-1">
              {t("act.pause")}
              <input
                type="number"
                min={0}
                max={MAX_PAUSE_MS}
                step={50}
                aria-label={t("act.pause")}
                value={value.pause_ms}
                onChange={(e) => {
                  const n = Number(e.target.value);
                  onChange({ ...value, pause_ms: Number.isFinite(n) ? Math.max(0, Math.min(MAX_PAUSE_MS, Math.round(n))) : 0 });
                }}
                className={input}
                style={{ width: "4.5rem" }}
              />
              ms
            </label>
          </div>
        </div>
      )}
      {value && isScript(value) && !nested && (
        <p className="w-full text-[11px] text-amber-500">{t("act.script_note")}</p>
      )}
      {value?.type === "menu" && <p className="w-full text-[11px] text-[var(--color-muted)]">{t("act.menu_note")}</p>}
    </div>
  );
}
