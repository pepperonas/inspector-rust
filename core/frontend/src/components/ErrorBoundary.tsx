import React from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";
import { t } from "../lib/i18n";

interface Props {
  children: React.ReactNode;
  /** Optional reset callback (e.g. return to history tab / clear query). */
  onReset?: () => void;
  /** Compact inline style for preview/pane boundaries vs full-window. */
  compact?: boolean;
}

interface State {
  error: Error | null;
}

/**
 * React error boundary so a render failure or failed lazy chunk import never
 * takes down the whole popup into a blank window. Offers one-click recovery.
 */
export class ErrorBoundary extends React.Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo): void {
    console.error("[ErrorBoundary]", error, info.componentStack);
  }

  private reset = () => {
    this.setState({ error: null });
    this.props.onReset?.();
  };

  render(): React.ReactNode {
    if (!this.state.error) return this.props.children;
    const msg = this.state.error.message || String(this.state.error);
    return (
      <div
        role="alert"
        className={
          "flex h-full w-full flex-col items-center justify-center gap-3 p-6 text-center " +
          (this.props.compact ? "text-[12px]" : "min-h-[240px] bg-[var(--color-bg)] text-[13px]")
        }
      >
        <AlertTriangle size={24} className="text-amber-400" />
        <div className="font-semibold text-[var(--color-fg)]">
          {t("err.boundary_title")}
        </div>
        <div className="max-w-md break-words font-mono text-[11px] text-[var(--color-muted)]">
          {msg}
        </div>
        <div className="flex items-center gap-2 pt-1">
          <button
            type="button"
            onClick={this.reset}
            className="inline-flex items-center gap-1.5 rounded-md bg-[var(--color-accent)] px-3 py-1.5 text-[12px] font-medium text-white hover:opacity-90"
          >
            <RotateCcw size={13} />
            {t("err.boundary_retry")}
          </button>
          <button
            type="button"
            onClick={() => window.location.reload()}
            className="rounded-md border border-[var(--color-border)] px-3 py-1.5 text-[12px] text-[var(--color-muted)] hover:text-[var(--color-fg)]"
          >
            {t("err.boundary_reload")}
          </button>
        </div>
      </div>
    );
  }
}
