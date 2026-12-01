import { useState } from "react";
import { ShieldAlert } from "lucide-react";
import { actionsApprove } from "../lib/ipc";
import { confirmDialog } from "../lib/confirm";
import { useT } from "../lib/i18n";

/**
 * A rule whose script was not written on this Mac (device sync, backup): it
 * does not run until the user has read it and allowed it here. The approval
 * goes to what is STORED under `id` — never to text from this component.
 */
export function UnapprovedScript({
  scope,
  id,
  scripts,
  onApproved,
}: {
  scope: "gesture" | "logi" | "keys" | "mouse" | "modkeys";
  id: string;
  scripts: string[];
  onApproved: () => void;
}) {
  const t = useT();
  const [error, setError] = useState<string | null>(null);
  const approve = async () => {
    const ok = await confirmDialog(t("act.approve_question", { script: scripts.join("\n\n———\n\n") }), t("act.approve_title"));
    if (!ok) return;
    try {
      await actionsApprove(scope, id, scripts);
      setError(null);
      onApproved();
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <span className="flex flex-wrap items-center gap-1.5 text-[11px] text-amber-500" data-testid="unapproved-script">
      <ShieldAlert size={12} className="shrink-0" />
      {t("act.unapproved")}
      <button
        type="button"
        className="rounded border border-amber-500/60 px-1.5 py-0.5 text-[var(--color-fg)] hover:bg-amber-500/20"
        onClick={() => void approve()}
      >
        {t("act.approve")}
      </button>
      {error && <span role="alert">{error}</span>}
    </span>
  );
}
