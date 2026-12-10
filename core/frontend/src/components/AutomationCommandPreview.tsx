import { Workflow } from "lucide-react";
import { automationSummary, stepSummary, type Automation, type Step } from "../lib/automation";
import { renderText, usesText } from "../lib/automation-keyword";
import { useT } from "../lib/i18n";

/** The steps as they will run: `{text}` filled in, a copy of each step. */
export function renderedSteps(a: Automation, text: string): Step[] {
  return a.steps.map((s) => (s.type === "paste" ? { ...s, text: renderText(s.text, text) } : s));
}

/**
 * Preview of an automation started by its own keyword (`wa hello world`):
 * what it is, the text that will be pasted, and its steps read-only with the
 * typed text filled in. Lazy — only loads when such a row is selected.
 */
export function AutomationCommandPreview({
  automation,
  text,
}: {
  automation: Automation;
  text: string;
}) {
  const t = useT();
  const needsText = usesText(automation);
  const steps = renderedSteps(automation, text);
  const missing = needsText && !text;
  return (
    <div className="flex h-full flex-col gap-3 overflow-hidden p-4" data-testid="automation-command-preview">
      <div className="flex items-center gap-2 text-[11px] uppercase tracking-wide text-[var(--color-muted)]">
        <Workflow size={12} className="text-rose-500" />
        <span>{t("auto.preview.title")}</span>
        {automation.keyword && <span className="font-mono normal-case text-rose-500">{automation.keyword}</span>}
      </div>
      <div>
        <p className="text-[15px] font-medium">{automation.name}</p>
        <p className="text-[11px] text-[var(--color-muted)]">{automationSummary(automation)}</p>
      </div>
      <div className="rounded-md border border-[var(--color-border)] p-2">
        <div className="mb-1 text-[10px] uppercase tracking-wide text-[var(--color-muted)]">{t("auto.preview.text")}</div>
        {missing ? (
          <p className="text-[12px] text-amber-500" data-testid="automation-needs-text">
            {t("auto.preview.needs_text", { kw: automation.keyword ?? "" })}
          </p>
        ) : needsText ? (
          <p className="whitespace-pre-wrap break-words text-[13px]" data-testid="automation-text">{text}</p>
        ) : (
          <p className="text-[12px] text-[var(--color-muted)]">{t("auto.preview.fixed")}</p>
        )}
      </div>
      <ol className="min-h-0 flex-1 space-y-1 overflow-y-auto text-[12px]" data-testid="automation-steps">
        {steps.map((s, i) => (
          <li key={i} className="flex gap-2 rounded px-1 py-0.5">
            <span className="w-4 shrink-0 text-right text-[10px] text-[var(--color-muted)]">{i + 1}</span>
            <span className="min-w-0 flex-1 truncate">{stepSummary(s)}</span>
          </li>
        ))}
      </ol>
      <p className="text-[11px] text-[var(--color-muted)]">{t("auto.preview.enter")}</p>
    </div>
  );
}
