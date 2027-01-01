import { useEffect, useMemo, useRef, useState } from "react";
import { ConfirmButton } from "./ConfirmButton";
import { useVirtualizer } from "@tanstack/react-virtual";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ArrowDown,
  ArrowUp,
  Check,
  Download,
  FolderCog,
  Plus,
  RotateCcw,
  Trash2,
  Upload,
  X,
  Zap,
} from "lucide-react";
import {
  createSnippetCategory,
  deleteSnippet,
  deleteSnippetCategory,
  exportSnippetsToFile,
  importSnippetsFromFile,
  renameSnippetCategory,
  reorderSnippetCategories,
  restoreDefaultPrompts,
  setSuppressHide,
  type ImportResult,
  type SnippetCategory,
} from "../lib/ipc";
import type { Snippet } from "../lib/types";
import { SnippetEditor } from "./SnippetEditor";
import { t, tn, useT } from "../lib/i18n";
import { InlineMd } from "./InlineMd";

interface Props {
  snippets: Snippet[];
  categories: SnippetCategory[];
  onRefresh: () => void;
  /** Text for a new snippet (from the macOS service); a new nonce opens the
   *  editor with it again. */
  prefill?: { body: string; nonce: number } | null;
}

interface FormState {
  id: number | null;
  abbreviation: string;
  title: string;
  body: string;
  categoryId: number | null;
  version?: number;
}

/** null = "All", -1 = "Ungrouped", positive = a specific group id. */
type Filter = null | -1 | number;

const EMPTY_FORM: FormState = { id: null, abbreviation: "", title: "", body: "", categoryId: null };

export function SnippetsPanel({ snippets, categories, onRefresh, prefill }: Props) {
  useT();
  const [form, setForm] = useState<FormState | null>(null);
  const prefillNonce = prefill?.nonce;
  useEffect(() => {
    if (prefill) setForm({ ...EMPTY_FORM, body: prefill.body });
    // Keyed on the nonce: the same text handed over twice opens twice.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [prefillNonce]);
  const [filter, setFilter] = useState<Filter>(null);
  const [searchText, setSearchText] = useState("");
  const [managing, setManaging] = useState(false);
  const [importStatus, setImportStatus] = useState<
    // `exported` re-uses the same banner for the export confirmation
    // (`result.imported` then carries the number of snippets written).
    | { kind: "ok"; result: ImportResult; exported?: boolean }
    | { kind: "err"; message: string }
    | null
  >(null);
  const [importing, setImporting] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const [confirmingRestore, setConfirmingRestore] = useState(false);

  // Map category id → name for showing a chip on each snippet row.
  const catName = useMemo(() => {
    const m = new Map<number, string>();
    for (const c of categories) m.set(c.id, c.name);
    return m;
  }, [categories]);

  const ungroupedCount = useMemo(
    () => snippets.filter((s) => s.category == null).length,
    [snippets],
  );

  const visible = useMemo(() => {
    let base = snippets;
    if (filter === -1) base = base.filter((s) => s.category == null);
    else if (filter !== null) {
      const name = catName.get(filter);
      base = base.filter((s) => s.category === name);
    }
    const q = searchText.trim().toLowerCase();
    if (!q) return base;
    return base.filter(
      (s) =>
        s.abbreviation.toLowerCase().includes(q) ||
        s.title.toLowerCase().includes(q) ||
        s.body.toLowerCase().includes(q),
    );
  }, [snippets, filter, catName, searchText]);

  // Virtualise the list so thousands of snippets scroll smoothly (there is no
  // cap on how many you can store). Dynamic measurement handles the ~2-line
  // rows without a hard-coded height.
  const listRef = useRef<HTMLDivElement>(null);
  const rowVirtualizer = useVirtualizer({
    count: visible.length,
    getScrollElement: () => listRef.current,
    estimateSize: () => 46,
    overscan: 10,
  });

  const openNew = () => {
    // Pre-fill the group from the current filter for a fast "add to this group".
    const preset = typeof filter === "number" && filter > 0 ? filter : null;
    setForm({ ...EMPTY_FORM, categoryId: preset });
  };

  const openEdit = (s: Snippet) => {
    const cid = s.category
      ? categories.find((c) => c.name === s.category)?.id ?? null
      : null;
    setForm({ id: s.id, abbreviation: s.abbreviation, title: s.title, body: s.body, categoryId: cid, version: s.version });
  };

  const cancel = () => setForm(null);

  const [removeError, setRemoveError] = useState<string | null>(null);
  const remove = async (id: number) => {
    try {
      await deleteSnippet(id);
      setRemoveError(null);
      if (form?.id === id) setForm(null);
      await onRefresh();
    } catch (e) {
      setRemoveError(String(e));
    }
  };

  const onRestoreDefaults = async () => {
    setImportStatus(null);
    setImporting(true);
    try {
      const result = await restoreDefaultPrompts();
      setImportStatus({ kind: "ok", result });
      await onRefresh();
    } catch (err) {
      setImportStatus({ kind: "err", message: String(err) });
    } finally {
      setImporting(false);
    }
  };

  /** Shared by the file picker and the drop target. */
  const importPath = async (path: string) => {
    setImportStatus(null);
    setImporting(true);
    try {
      const result = await importSnippetsFromFile(path);
      setImportStatus({ kind: "ok", result });
      await onRefresh();
    } catch (err) {
      setImportStatus({ kind: "err", message: String(err) });
    } finally {
      setImporting(false);
    }
  };

  const onPickFile = async () => {
    await setSuppressHide(true).catch(() => {});
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: "JSON", extensions: ["json"] }],
        title: t("snip.select_snippets_json_file"),
      });
      if (!selected) return;
      await importPath(selected);
    } catch (err) {
      setImportStatus({ kind: "err", message: String(err) });
    } finally {
      await setSuppressHide(false).catch(() => {});
    }
  };

  const onExport = async () => {
    setImportStatus(null);
    await setSuppressHide(true).catch(() => {});
    try {
      const target = await saveDialog({
        title: t("snip.export_snippets"),
        defaultPath: `ir-snippets-${new Date().toISOString().slice(0, 10)}.json`,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!target) return;
      const count = await exportSnippetsToFile(target);
      setImportStatus({
        kind: "ok",
        result: { imported: count, skipped: 0, errors: [] },
        exported: true,
      });
    } catch (err) {
      setImportStatus({ kind: "err", message: String(err) });
    } finally {
      await setSuppressHide(false).catch(() => {});
    }
  };

  // Drag-and-drop import: drop a snippets/backup JSON anywhere on the tab.
  // The popup hides on focus-loss, and dragging from Finder steals focus — so
  // pin it open for the whole drag (same reason TotpOverlay does).
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          void setSuppressHide(true).catch(() => {});
          setDragOver(true);
        } else if (p.type === "leave") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => {});
        } else if (p.type === "drop") {
          setDragOver(false);
          void setSuppressHide(false).catch(() => {});
          const path = p.paths[0];
          if (path) void importPath(path);
        }
      })
      .then((un) => {
        if (cancelled) un();
        else unlisten = un;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
      void setSuppressHide(false).catch(() => {});
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="relative flex min-h-0 flex-1">
      {dragOver && (
        <div className="md3-overlay-in absolute inset-0 z-20 flex items-center justify-center bg-[var(--color-bg)]/85">
          <div className="md3-pop-in flex flex-col items-center gap-2 rounded-xl border-2 border-dashed border-[var(--color-accent)] px-8 py-6">
            <Upload size={22} className="text-[var(--color-accent)]" />
            <div className="text-[13px] font-semibold text-[var(--color-fg)]">{t("snip.drop_to_import_snippets")}</div>
            <div className="text-[11px] text-[var(--color-muted)]">
              {t("snip.snippet_json_or_an_inspector")}
            </div>
          </div>
        </div>
      )}
      {/* Left: group filter + snippet list */}
      <div className="flex w-2/5 flex-col border-r border-[var(--color-border)]">
        <div className="flex h-10 items-center justify-between border-b border-[var(--color-border)] px-2">
          {confirmingRestore ? (
            <div className="flex w-full items-center gap-1 text-[11px]">
              <span className="text-red-400">{t("snip.restore_defaults")}</span>
              <button
                onClick={() => {
                  setConfirmingRestore(false);
                  void onRestoreDefaults();
                }}
                className="ml-auto rounded px-2 py-0.5 text-red-400 hover:bg-red-400/10"
              >
                {t("common.yes")}
              </button>
              <button
                onClick={() => setConfirmingRestore(false)}
                className="rounded px-2 py-0.5 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
              >
                {t("common.cancel")}
              </button>
            </div>
          ) : (
            <>
              <button
                onClick={openNew}
                title={t("snip.new_snippet")}
                className="flex h-7 w-7 items-center justify-center rounded text-[var(--color-accent)] hover:bg-[var(--color-surface)]"
                aria-label={t("snip.new_snippet")}
              >
                <Plus size={14} />
              </button>
              <button
                onClick={() => {
                  setManaging((m) => !m);
                  setForm(null);
                }}
                title={t("snip.manage_groups_create_rename_reorder")}
                className={
                  "flex h-7 w-7 items-center justify-center rounded hover:bg-[var(--color-surface)] " +
                  (managing ? "text-[var(--color-accent)]" : "text-[var(--color-muted)] hover:text-[var(--color-accent)]")
                }
                aria-label={t("snip.manage_groups")}
              >
                <FolderCog size={14} />
              </button>
              <button
                onClick={() => void onPickFile()}
                disabled={importing}
                title={importing ? t("snip.importing") : t("snip.import_snippets_from_json_file")}
                className="flex h-7 w-7 items-center justify-center rounded text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-accent)] disabled:opacity-50"
                aria-label={t("snip.import_snippets")}
              >
                <Upload size={14} />
              </button>
              <button
                onClick={() => void onExport()}
                disabled={importing}
                title={t("snip.export_all_snippets_groups_to")}
                className="flex h-7 w-7 items-center justify-center rounded text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-accent)] disabled:opacity-50"
                aria-label={t("snip.export_snippets")}
              >
                <Download size={14} />
              </button>
              <button
                onClick={() => setConfirmingRestore(true)}
                disabled={importing}
                title={t("snip.restore_default_snippets_re_imports")}
                className="flex h-7 w-7 items-center justify-center rounded text-[var(--color-muted)] hover:bg-[var(--color-surface)] hover:text-[var(--color-accent)] disabled:opacity-50"
                aria-label={t("snip.restore_default_snippets")}
              >
                <RotateCcw size={14} />
              </button>
            </>
          )}
        </div>

        {/* Text search */}
        <div className="border-b border-[var(--color-border)] px-2 py-1.5">
          <input
            type="search"
            value={searchText}
            onChange={(e) => setSearchText(e.target.value)}
            placeholder={t("snip.search_placeholder")}
            aria-label={t("snip.search_placeholder")}
            className="w-full rounded border border-[var(--color-border)] bg-[var(--color-surface)] px-2 py-1 text-[11px] text-[var(--color-fg)] placeholder:text-[var(--color-muted)] focus:border-[var(--color-accent)] focus:outline-none"
          />
        </div>

        {/* Group filter chips */}
        <div className="flex items-center gap-1 overflow-x-auto border-b border-[var(--color-border)] px-2 py-1.5">
          <GroupChip active={filter === null} label={t("snip.all")} count={snippets.length} onClick={() => setFilter(null)} />
          {categories.map((c) => (
            <GroupChip
              key={c.id}
              active={filter === c.id}
              label={c.name}
              count={c.count}
              onClick={() => setFilter(c.id)}
            />
          ))}
          {ungroupedCount > 0 && (
            <GroupChip
              active={filter === -1}
              label={t("snip.ungrouped")}
              count={ungroupedCount}
              onClick={() => setFilter(-1)}
            />
          )}
        </div>

        {importStatus && (
          <div
            className={
              "border-b border-[var(--color-border)] px-3 py-1.5 text-[11px] " +
              (importStatus.kind === "ok" ? "text-[var(--color-muted)]" : "text-red-400")
            }
          >
            {importStatus.kind === "ok" && importStatus.exported ? (
              <>
                <InlineMd text={tn("snip.exported", importStatus.result.imported)} />
              </>
            ) : importStatus.kind === "ok" ? (
              <>
                <InlineMd text={t("snip.imported", { n: importStatus.result.imported })} />
                {importStatus.result.skipped > 0 && (
                  <InlineMd text={t("snip.skipped", { n: importStatus.result.skipped })} />
                )}
                {importStatus.result.errors.length > 0 && (
                  <>
                    {" — "}
                    <span className="text-red-400">
                      {importStatus.result.errors[0]}
                      {importStatus.result.errors.length > 1 &&
                        ` ${t("snip.more_errors", { n: importStatus.result.errors.length - 1 })}`}
                    </span>
                  </>
                )}
              </>
            ) : (
              <>{t("snip.import_failed", { msg: importStatus.message })}</>
            )}
          </div>
        )}

        {removeError && (
          <div role="alert" className="px-3 py-1 text-[11px] text-red-400">
            {removeError}
          </div>
        )}

        <div ref={listRef} className="flex-1 overflow-auto">
          {visible.length === 0 ? (
            <div className="flex h-full items-center justify-center text-[12px] text-[var(--color-muted)]">
              {snippets.length === 0 ? t("snip.no_snippets_yet") : t("snip.no_snippets_in_this_group")}
            </div>
          ) : (
            <div
              style={{ height: rowVirtualizer.getTotalSize(), width: "100%", position: "relative" }}
            >
              {rowVirtualizer.getVirtualItems().map((vr) => {
                const s = visible[vr.index];
                const isActive = form?.id === s.id;
                return (
                  <div
                    key={s.id}
                    data-index={vr.index}
                    ref={rowVirtualizer.measureElement}
                    onClick={() => openEdit(s)}
                    style={{
                      position: "absolute",
                      top: 0,
                      left: 0,
                      width: "100%",
                      transform: `translateY(${vr.start}px)`,
                    }}
                    className={
                      "group flex cursor-pointer items-start gap-2 px-3 py-2 text-[12px] " +
                      (isActive
                        ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]"
                        : "hover:bg-[var(--color-surface)]")
                    }
                  >
                    <Zap
                      size={12}
                      className={"mt-0.5 shrink-0 " + (isActive ? "text-white/80" : "text-[var(--color-accent)]")}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-[var(--font-mono)] font-medium">{s.abbreviation}</div>
                      <div
                        className={
                          "truncate text-[11px] " + (isActive ? "text-white/70" : "text-[var(--color-muted)]")
                        }
                      >
                        {s.title || s.body.split("\n")[0]}
                      </div>
                    </div>
                    {/* Group badge — only when viewing "All" so it's not redundant. */}
                    {s.category && filter === null && (
                      <span
                        className={
                          "mt-0.5 shrink-0 rounded-full px-1.5 py-0.5 text-[9px] " +
                          (isActive ? "bg-white/20 text-white/90" : "bg-[var(--color-surface)] text-[var(--color-muted)]")
                        }
                      >
                        {s.category}
                      </span>
                    )}
                    {/* Version badge (cue-compatible content revision). */}
                    <span
                      className={
                        "mt-0.5 shrink-0 font-[var(--font-mono)] text-[9px] tabular-nums " +
                        (isActive ? "text-white/60" : "text-[var(--color-muted)]/70")
                      }
                      title={t("snip.version", { n: s.version ?? 1 })}
                    >
                      v{s.version ?? 1}
                    </span>
                    <ConfirmButton
                      onConfirm={() => void remove(s.id)}
                      className={
                        "shrink-0 rounded p-0.5 opacity-0 group-hover:opacity-100 " +
                        (isActive
                          ? "text-white/80 hover:bg-white/20"
                          : "text-[var(--color-muted)] hover:bg-[var(--color-border)] hover:text-red-400")
                      }
                      title={t("snip.delete_snippet")}
                    >
                      <Trash2 size={12} />
                    </ConfirmButton>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Right: manage-groups OR edit form OR empty state */}
      <div className="flex w-3/5 flex-col p-4">
        {managing ? (
          <div key="manage" className="panel-enter flex h-full flex-col">
            <ManageGroups categories={categories} onRefresh={onRefresh} onClose={() => setManaging(false)} />
          </div>
        ) : form === null ? (
          <div
            key="empty"
            className="panel-enter flex h-full flex-col items-center justify-center gap-2 text-[12px] text-[var(--color-muted)]"
          >
            <Zap size={24} className="opacity-30" />
            <span>
              <InlineMd text={t("snip.select_hint")} />
            </span>
          </div>
        ) : (
          // Remount on a different snippet so the draft state resets; the
          // wrapper carries the same key so each switch plays panel-enter.
          <div key={form.id ?? "new"} className="panel-enter flex h-full flex-col">
            <SnippetEditor
              initial={form}
              categories={categories}
              onSaved={async () => {
                await onRefresh();
                setForm(null);
              }}
              onCancel={cancel}
            />
          </div>
        )}
      </div>
    </div>
  );
}

// ── Group-filter chip ─────────────────────────────────────────────────────────

function GroupChip({
  active,
  label,
  count,
  onClick,
}: {
  active: boolean;
  label: string;
  count: number;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={
        "flex shrink-0 items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] transition-colors " +
        (active
          ? "bg-[var(--color-accent)] text-[var(--color-accent-fg)]"
          : "bg-[var(--color-surface)] text-[var(--color-muted)] hover:text-[var(--color-fg)]")
      }
      title={label}
    >
      <span className="max-w-[9rem] truncate">{label}</span>
      <span className={active ? "opacity-80" : "opacity-60"}>{count}</span>
    </button>
  );
}

// ── Manage-groups sub-view (create / rename / reorder / delete) ────────────────

function ManageGroups({
  categories,
  onRefresh,
  onClose,
}: {
  categories: SnippetCategory[];
  onRefresh: () => void;
  onClose: () => void;
}) {
  const [newName, setNewName] = useState("");
  const [editing, setEditing] = useState<{ id: number; name: string } | null>(null);
  const [confirmDel, setConfirmDel] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);

  const create = async () => {
    const n = newName.trim();
    if (!n || busy) return;
    setBusy(true);
    try {
      await createSnippetCategory(n);
      setNewName("");
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const commitRename = async () => {
    if (!editing) return;
    const n = editing.name.trim();
    if (n) {
      setBusy(true);
      try {
        await renameSnippetCategory(editing.id, n);
        await onRefresh();
      } finally {
        setBusy(false);
      }
    }
    setEditing(null);
  };

  const move = async (idx: number, dir: -1 | 1) => {
    const to = idx + dir;
    if (to < 0 || to >= categories.length || busy) return;
    const ids = categories.map((c) => c.id);
    [ids[idx], ids[to]] = [ids[to], ids[idx]];
    setBusy(true);
    try {
      await reorderSnippetCategories(ids);
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  const del = async (id: number) => {
    setBusy(true);
    try {
      await deleteSnippetCategory(id);
      await onRefresh();
    } finally {
      setBusy(false);
      setConfirmDel(null);
    }
  };

  return (
    <div className="flex h-full flex-col gap-3">
      <div className="flex items-center justify-between">
        <div className="text-[11px] font-semibold uppercase tracking-wide text-[var(--color-muted)]">
          {t("snip.manage_groups")}
        </div>
        <button
          onClick={onClose}
          className="rounded px-2 py-0.5 text-[11px] text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
        >
          {t("snip.done")}
        </button>
      </div>

      {/* Create */}
      <div className="flex items-center gap-2">
        <input
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          placeholder={t("snip.new_group_name")}
          className="flex-1 rounded border border-[var(--color-border)] bg-[var(--color-surface)] px-2 py-1 text-[13px] outline-none focus:border-[var(--color-accent)]"
          onKeyDown={(e) => {
            if (e.key === "Enter") void create();
          }}
        />
        <button
          onClick={() => void create()}
          disabled={busy || !newName.trim()}
          className="flex items-center gap-1 rounded bg-[var(--color-accent)] px-2.5 py-1 text-[12px] text-[var(--color-accent-fg)] hover:opacity-90 disabled:opacity-40"
        >
          <Plus size={13} /> {t("snip.add")}
        </button>
      </div>

      {/* List */}
      <div className="flex-1 overflow-auto">
        {categories.length === 0 ? (
          <div className="flex h-full items-center justify-center text-[12px] text-[var(--color-muted)]">
            {t("snip.no_groups_yet_add_one")}
          </div>
        ) : (
          <div className="flex flex-col">
            {categories.map((c, idx) => (
              <div
                key={c.id}
                className="flex items-center gap-1.5 border-b border-[var(--color-border)] py-1.5"
              >
                <div className="flex flex-col">
                  <button
                    onClick={() => void move(idx, -1)}
                    disabled={idx === 0 || busy}
                    className="text-[var(--color-muted)] hover:text-[var(--color-fg)] disabled:opacity-25"
                    title={t("snip.move_up")}
                  >
                    <ArrowUp size={12} />
                  </button>
                  <button
                    onClick={() => void move(idx, 1)}
                    disabled={idx === categories.length - 1 || busy}
                    className="text-[var(--color-muted)] hover:text-[var(--color-fg)] disabled:opacity-25"
                    title={t("snip.move_down")}
                  >
                    <ArrowDown size={12} />
                  </button>
                </div>

                {editing?.id === c.id ? (
                  <input
                    autoFocus
                    value={editing.name}
                    onChange={(e) => setEditing({ id: c.id, name: e.target.value })}
                    onBlur={() => void commitRename()}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void commitRename();
                      if (e.key === "Escape") setEditing(null);
                    }}
                    className="flex-1 rounded border border-[var(--color-accent)] bg-[var(--color-surface)] px-2 py-0.5 text-[13px] outline-none"
                  />
                ) : (
                  <button
                    onClick={() => setEditing({ id: c.id, name: c.name })}
                    className="flex-1 truncate text-left text-[13px] hover:text-[var(--color-accent)]"
                    title={t("snip.click_to_rename")}
                  >
                    {c.name}
                  </button>
                )}

                <span className="shrink-0 text-[10px] text-[var(--color-muted)]">
                  {tn("snip.count", c.count)}
                </span>

                {confirmDel === c.id ? (
                  <div className="flex shrink-0 items-center gap-0.5">
                    <button
                      onClick={() => void del(c.id)}
                      title={t("snip.delete_group_snippets_are_kept")}
                      className="rounded p-1 text-red-400 hover:bg-red-400/10"
                    >
                      <Check size={13} />
                    </button>
                    <button
                      onClick={() => setConfirmDel(null)}
                      title={t("common.cancel")}
                      className="rounded p-1 text-[var(--color-muted)] hover:bg-[var(--color-surface)]"
                    >
                      <X size={13} />
                    </button>
                  </div>
                ) : (
                  <button
                    onClick={() => setConfirmDel(c.id)}
                    title={t("snip.delete_group_its_snippets_are")}
                    className="shrink-0 rounded p-1 text-[var(--color-muted)] hover:bg-[var(--color-border)] hover:text-red-400"
                  >
                    <Trash2 size={12} />
                  </button>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      <p className="text-[10px] leading-snug text-[var(--color-muted)]">
        <InlineMd text={t("snip.groups_note")} />
      </p>
    </div>
  );
}
