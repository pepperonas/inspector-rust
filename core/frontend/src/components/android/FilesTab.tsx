/** Files tab of the Android-Werkbank (v0.287.0). */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUp,
  Download,
  ExternalLink,
  File,
  Folder,
  FolderPlus,
  Link2,
  Pencil,
  RefreshCw,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  crumbs,
  EVENT_TRANSFER,
  FILE_ERRORS,
  filesCancel,
  filesDelete,
  filesDownload,
  filesList,
  filesMkdir,
  filesRename,
  filesRoot,
  filesUpload,
  filterEntries,
  joinPath,
  lastPath,
  linkTarget,
  parentPath,
  QUICK,
  rememberPath,
  sizeText,
  transferShare,
  type FileEntry,
  type Listing,
  type TransferProgress,
} from "../../lib/adb-files";
import { t, useT, type MessageKey } from "../../lib/i18n";
import { ConfirmButton } from "../ConfirmButton";

const ROW_H = 26;

function errText(e: unknown): string {
  const s = String(e);
  const key = FILE_ERRORS[s];
  return key ? t(key as MessageKey) : s;
}

export function FilesTab({ serial }: { serial: string | null }) {
  useT();
  const [path, setPath] = useState<string | null>(null);
  const [listing, setListing] = useState<Listing | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [cursor, setCursor] = useState(0);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [hidden, setHidden] = useState(false);
  const [rootAvail, setRootAvail] = useState(false);
  const [root, setRoot] = useState(false);
  const [renaming, setRenaming] = useState<{ from: string; draft: string } | null>(null);
  const [newDir, setNewDir] = useState<string | null>(null);
  const [transfer, setTransfer] = useState<TransferProgress | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const load = useCallback(
    (p: string, focusName?: string) => {
      if (!serial) return;
      setLoading(true);
      setError(null);
      filesList(serial, p, root)
        .then((l) => {
          setListing(l);
          setPath(l.path);
          rememberPath(serial, l.path);
          setSel(new Set());
          const shown = filterEntries(l.entries, "", hidden);
          const i = focusName ? shown.findIndex((e) => e.name === focusName) : 0;
          setCursor(Math.max(0, i));
          setQuery("");
        })
        .catch((e) => setError(errText(e)))
        .finally(() => setLoading(false));
    },
    [serial, root, hidden],
  );

  // A new phone: its last folder (or shared storage).
  useEffect(() => {
    setListing(null);
    setRootAvail(false);
    setRoot(false);
    if (!serial) return;
    load(lastPath(serial));
    filesRoot(serial).then(setRootAvail).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only when the phone changes
  }, [serial]);

  const shown = useMemo(() => filterEntries(listing?.entries ?? [], query, hidden), [listing, query, hidden]);
  const current = shown[cursor] ?? null;
  const picked = useMemo(() => {
    const named = shown.filter((e) => sel.has(e.name));
    return named.length > 0 ? named : current ? [current] : [];
  }, [shown, sel, current]);

  const pathRef = useRef(path);
  const loadRef = useRef(load);
  useEffect(() => {
    pathRef.current = path;
    loadRef.current = load;
  }, [path, load]);

  // Transfers: progress line; an upload refreshes the folder.
  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    void listen<TransferProgress>(EVENT_TRANSFER, (e) => {
      const p = e.payload;
      setTransfer(p.phase === "running" ? p : null);
      if (p.phase === "done") {
        setNote(
          p.kind === "upload"
            ? t("adb.fs.uploaded", { n: p.paths.length })
            : p.kind === "open"
              ? null
              : t("adb.fs.downloaded", { n: p.paths.length }),
        );
        if (p.kind === "upload" && pathRef.current) loadRef.current(pathRef.current);
      } else if (p.phase === "failed") setNote(t("adb.fs.transfer_failed", { error: errText(p.error ?? "") }));
      else if (p.phase === "cancelled") setNote(t("adb.fs.cancelled"));
    }).then((u) => (alive ? (off = u) : u()));
    return () => {
      alive = false;
      off?.();
    };
  }, []);

  const upload = useCallback(
    (locals: string[]) => {
      if (!serial || !pathRef.current || locals.length === 0) return;
      setNote(null);
      filesUpload(serial, locals, pathRef.current).catch((e) => setNote(errText(e)));
    },
    [serial],
  );

  // Files dropped from Finder go into the folder on screen.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") setDragOver(true);
        else if (p.type === "leave") setDragOver(false);
        else if (p.type === "drop") {
          setDragOver(false);
          upload(p.paths);
        }
      })
      .then((u) => (cancelled ? u() : (unlisten = u)));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [upload]);

  const v = useVirtualizer({
    count: shown.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_H,
    overscan: 20,
  });

  const enter = (e: FileEntry) => {
    if (!path || !serial) return;
    if (e.kind === "dir") load(joinPath(path, e.name));
    else if (e.kind === "link") load(e.target ? linkTarget(path, e.target) : joinPath(path, e.name));
    else download([e], true);
  };
  const up = () => {
    if (path && path !== "/") load(parentPath(path), path.split("/").pop());
  };
  const download = (items: FileEntry[], open: boolean) => {
    if (!serial || !path || items.length === 0) return;
    setNote(null);
    filesDownload(
      serial,
      items.map((e) => ({ path: joinPath(path, e.name), kind: e.kind, size: e.size })),
      root,
      open,
    ).catch((err) => setNote(errText(err)));
  };
  const remove = () => {
    if (!serial || !path || picked.length === 0) return;
    filesDelete(serial, picked.map((e) => joinPath(path, e.name)), root)
      .then(() => {
        setNote(t("adb.fs.deleted", { n: picked.length }));
        load(path);
      })
      .catch((e) => setNote(errText(e)));
  };
  const commitRename = () => {
    if (!renaming || !serial || !path) return;
    const draft = renaming.draft.trim();
    if (!draft || draft === renaming.from) return setRenaming(null);
    filesRename(serial, joinPath(path, renaming.from), draft, root)
      .then(() => {
        setRenaming(null);
        load(path, draft);
      })
      .catch((e) => setNote(errText(e)));
  };
  const commitNewDir = () => {
    if (newDir === null || !serial || !path) return;
    const name = newDir.trim();
    if (!name) return setNewDir(null);
    filesMkdir(serial, path, name, root)
      .then(() => {
        setNewDir(null);
        load(path, name);
      })
      .catch((e) => setNote(errText(e)));
  };
  const pickUpload = async () => {
    const r = await openDialog({ multiple: true });
    upload(Array.isArray(r) ? r : r ? [r] : []);
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (renaming || newDir !== null) return;
    const max = shown.length - 1;
    const go = (i: number) => {
      const n = Math.max(0, Math.min(max, i));
      setCursor(n);
      v.scrollToIndex(n);
    };
    if (e.key === "ArrowDown") go(cursor + 1);
    else if (e.key === "ArrowUp") go(cursor - 1);
    else if (e.key === "PageDown") go(cursor + 15);
    else if (e.key === "PageUp") go(cursor - 15);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(max);
    else if (e.key === "Enter" && current) enter(current);
    else if ((e.key === "Backspace" && !e.metaKey) || (e.key === "ArrowUp" && e.metaKey)) up();
    else if (e.key === " " && current) {
      setSel((s) => {
        const n = new Set(s);
        if (n.has(current.name)) n.delete(current.name);
        else n.add(current.name);
        return n;
      });
      go(cursor + 1);
    } else if (e.key === "a" && e.metaKey) setSel(new Set(shown.map((x) => x.name)));
    else if (e.key === "F2" && current) setRenaming({ from: current.name, draft: current.name });
    else if (e.key === "Escape" && sel.size > 0) setSel(new Set());
    else return;
    e.preventDefault();
  };

  if (!serial) return <p className="p-3 text-[12px] text-[var(--color-muted)]">{t("adb.no_device_connected")}</p>;

  const share = transfer ? transferShare(transfer) : null;

  return (
    <div className="relative flex h-full flex-col text-[12px]">
      <div className="flex flex-wrap items-center gap-1.5 border-b border-[var(--color-border)] px-3 py-2">
        <IconBtn label={t("adb.fs.up")} onClick={up} disabled={!path || path === "/"}>
          <ArrowUp size={13} />
        </IconBtn>
        <IconBtn label={t("adb.fs.refresh")} onClick={() => path && load(path)}>
          <RefreshCw size={13} className={loading ? "animate-spin" : ""} />
        </IconBtn>
        <nav className="flex min-w-0 flex-1 flex-wrap items-center font-[var(--font-mono)] text-[11px]" aria-label={t("adb.fs.path")}>
          {path &&
            crumbs(path).map((c, i) => (
              <span key={c.path} className="flex items-center">
                {i > 1 && <span className="text-[var(--color-muted)]">/</span>}
                <button type="button" onClick={() => load(c.path)} className="rounded px-1 hover:bg-[var(--color-surface)]">
                  {c.label}
                </button>
              </span>
            ))}
        </nav>
        <input
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setCursor(0);
          }}
          placeholder={t("adb.fs.filter")}
          aria-label={t("adb.fs.filter")}
          className="w-32 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5"
        />
        <label className="flex items-center gap-1 text-[11px]">
          <input type="checkbox" checked={hidden} onChange={(e) => setHidden(e.target.checked)} className="accent-[var(--color-accent)]" />
          {t("adb.fs.hidden")}
        </label>
        {rootAvail && (
          <label className="flex items-center gap-1 text-[11px]" title={t("adb.fs.root_hint")}>
            <input
              type="checkbox"
              checked={root}
              onChange={(e) => setRoot(e.target.checked)}
              className="accent-[var(--color-accent)]"
            />
            root
          </label>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-1.5 border-b border-[var(--color-border)] px-3 py-1.5">
        {QUICK.map((q) => (
          <button
            key={q.path}
            type="button"
            onClick={() => load(q.path)}
            className={
              "rounded-full border px-2 py-0.5 text-[11px] " +
              (path === q.path ? "border-[var(--color-accent)] text-[var(--color-accent)]" : "border-[var(--color-border)] hover:text-[var(--color-accent)]")
            }
          >
            {t(q.key)}
          </button>
        ))}
        <span className="mx-1 h-4 w-px bg-[var(--color-border)]" />
        <Act icon={<Download size={12} />} label={t("adb.fs.download")} disabled={picked.length === 0 || !!transfer} onClick={() => download(picked, false)} />
        <Act
          icon={<ExternalLink size={12} />}
          label={t("adb.fs.open")}
          disabled={picked.length !== 1 || picked[0].kind === "dir" || !!transfer}
          onClick={() => download(picked, true)}
        />
        <Act icon={<Upload size={12} />} label={t("adb.fs.upload")} disabled={!!transfer} onClick={() => void pickUpload()} />
        <Act icon={<FolderPlus size={12} />} label={t("adb.fs.new_folder")} onClick={() => setNewDir("")} />
        <Act
          icon={<Pencil size={12} />}
          label={t("adb.fs.rename")}
          disabled={picked.length !== 1}
          onClick={() => picked[0] && setRenaming({ from: picked[0].name, draft: picked[0].name })}
        />
        <ConfirmButton
          onConfirm={remove}
          title={t("adb.fs.delete_hint", { n: picked.length })}
          armedLabel={t("adb.fs.delete_confirm", { n: picked.length })}
          className="flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] hover:text-red-400 disabled:opacity-40"
          armedClassName="flex items-center gap-1 rounded-md border border-red-400 bg-red-400/10 px-2 py-0.5 text-[11px] text-red-400"
        >
          <Trash2 size={12} /> {t("adb.fs.delete")}
        </ConfirmButton>
        {sel.size > 0 && <span className="text-[11px] text-[var(--color-muted)]">{t("adb.fs.selected", { n: sel.size })}</span>}
      </div>

      {newDir !== null && (
        <div className="flex items-center gap-2 border-b border-[var(--color-border)] px-3 py-1.5">
          <FolderPlus size={13} className="text-[var(--color-accent)]" />
          <input
            autoFocus
            value={newDir}
            onChange={(e) => setNewDir(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") commitNewDir();
              if (e.key === "Escape") setNewDir(null);
            }}
            placeholder={t("adb.fs.new_folder_name")}
            aria-label={t("adb.fs.new_folder_name")}
            className="w-64 rounded border border-[var(--color-border)] bg-[var(--color-bg)] px-1.5 py-0.5"
          />
        </div>
      )}

      {error && <p className="px-3 py-2 text-amber-500">{error}</p>}
      {note && <p className="px-3 pt-1 text-[11px] text-[var(--color-muted)]">{note}</p>}

      <div
        ref={(el) => {
          scroller.current = el;
          listRef.current = el;
        }}
        tabIndex={0}
        onKeyDown={onKey}
        className="min-h-0 flex-1 overflow-auto outline-none"
        data-testid="fs-list"
        aria-label={t("adb.fs.list")}
      >
        {listing && shown.length === 0 && !error && <p className="p-3 text-[var(--color-muted)]">{t("adb.fs.empty")}</p>}
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          {v.getVirtualItems().map((r) => {
            const e = shown[r.index];
            const isCur = r.index === cursor;
            const isSel = sel.has(e.name);
            const Icon = e.kind === "dir" ? Folder : e.kind === "link" ? Link2 : File;
            return (
              <div
                key={e.name}
                role="row"
                aria-selected={isSel || isCur}
                onClick={(ev) => {
                  setCursor(r.index);
                  if (ev.metaKey)
                    setSel((s) => {
                      const n = new Set(s);
                      if (n.has(e.name)) n.delete(e.name);
                      else n.add(e.name);
                      return n;
                    });
                  else setSel(new Set());
                  listRef.current?.focus();
                }}
                onDoubleClick={() => enter(e)}
                className={
                  "absolute left-0 flex w-full cursor-default items-center gap-2 px-3 " +
                  (isSel ? "bg-[var(--color-accent)]/20 " : "") +
                  (isCur ? "outline outline-1 -outline-offset-1 outline-[var(--color-accent)]" : "")
                }
                style={{ top: r.start, height: ROW_H }}
              >
                <Icon size={13} className={e.kind === "dir" ? "shrink-0 text-[var(--color-accent)]" : "shrink-0 text-[var(--color-muted)]"} />
                {renaming && renaming.from === e.name ? (
                  <input
                    autoFocus
                    value={renaming.draft}
                    onChange={(ev) => setRenaming({ ...renaming, draft: ev.target.value })}
                    onKeyDown={(ev) => {
                      ev.stopPropagation();
                      if (ev.key === "Enter") commitRename();
                      if (ev.key === "Escape") setRenaming(null);
                    }}
                    onBlur={() => setRenaming(null)}
                    aria-label={t("adb.fs.rename")}
                    className="flex-1 rounded border border-[var(--color-accent)] bg-[var(--color-bg)] px-1"
                  />
                ) : (
                  <span className="min-w-0 flex-1 truncate" title={e.target ? `${e.name} → ${e.target}` : e.name}>
                    {e.name}
                    {e.target && <span className="text-[var(--color-muted)]"> → {e.target}</span>}
                  </span>
                )}
                <span className="w-20 shrink-0 text-right tabular-nums text-[var(--color-muted)]">{e.kind === "file" ? sizeText(e.size) : ""}</span>
                <span className="w-32 shrink-0 text-right tabular-nums text-[var(--color-muted)]">{e.modified}</span>
              </div>
            );
          })}
        </div>
      </div>

      {transfer && (
        <div className="flex items-center gap-2 border-t border-[var(--color-border)] px-3 py-1.5 text-[11px]" data-testid="fs-transfer">
          {transfer.kind === "upload" ? <Upload size={12} /> : <Download size={12} />}
          <span className="max-w-[40%] truncate">
            {transfer.count > 1 ? `${transfer.index + 1}/${transfer.count} · ` : ""}
            {transfer.item}
          </span>
          <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[var(--color-surface)]">
            <div
              className={"h-full bg-[var(--color-accent)] " + (share === null ? "w-1/3 animate-pulse" : "")}
              style={share === null ? undefined : { width: `${share * 100}%` }}
            />
          </div>
          <span className="tabular-nums text-[var(--color-muted)]">
            {sizeText(transfer.done)}
            {transfer.total > 0 ? ` / ${sizeText(transfer.total)}` : ""}
          </span>
          <button type="button" aria-label={t("adb.fs.cancel")} onClick={() => void filesCancel()} className="rounded p-0.5 hover:text-red-400">
            <X size={12} />
          </button>
        </div>
      )}

      {dragOver && (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center border-2 border-dashed border-[var(--color-accent)] bg-[var(--color-bg)]/80 text-[13px]">
          {t("adb.fs.drop", { path: path ?? "" })}
        </div>
      )}
      <p className="border-t border-[var(--color-border)] px-3 py-1 text-[10px] text-[var(--color-muted)]">{t("adb.fs.keys")}</p>
    </div>
  );
}

function IconBtn({ label, onClick, disabled, children }: { label: string; onClick: () => void; disabled?: boolean; children: React.ReactNode }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      disabled={disabled}
      className="rounded p-1 hover:bg-[var(--color-surface)] disabled:opacity-40"
    >
      {children}
    </button>
  );
}

function Act({ icon, label, onClick, disabled }: { icon: React.ReactNode; label: string; onClick: () => void; disabled?: boolean }) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className="flex items-center gap-1 rounded-md border border-[var(--color-border)] px-2 py-0.5 text-[11px] hover:text-[var(--color-accent)] disabled:opacity-40"
    >
      {icon} {label}
    </button>
  );
}
