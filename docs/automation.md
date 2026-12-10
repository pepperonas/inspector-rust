# Automations (`auto`)

Small, repeatable step lists: paste a text at a point on the screen, then press
Enter or click — once, N times, or until you stop it. macOS only; needs the
Accessibility permission (the same one the text expander uses).

## Using it

- `auto` shows your automations. ↑↓ choose, Enter runs, the pencil edits, the
  bin deletes (two clicks).
- `auto <name>` + Enter starts that automation directly.
- Under a text clip (or typed text next to an app hit) **Automatisieren…**
  opens the editor prepared with: click into the field, paste the text, press
  Enter. Pick the point and save.

### Steps

| Step | What it does |
|---|---|
| Bring app to front | Launches or activates an app (`open -b`) and waits up to 8 s until it is in front |
| Click at | Moves the pointer to the point and clicks (left/right/middle, single/double/triple) |
| Move pointer to | Moves the pointer there |
| Paste text | Pastes through the clipboard; your clipboard is put back afterwards and nothing lands in the history |
| Press key | A key or chord (`Enter`, `Tab`, `Meta+Enter`, …) |
| Wait | Pauses (Escape still works during the pause) |
| Action | Any action of the library — shortcut, menu item, snippet, window layout, script … |

### Picking a point

**Pick point** hides the popup and opens the loupe on the display under the
pointer. Click where the step should act; the popup comes back with the point.
Esc cancels. The point is stored in global screen points together with the
display it is on.

When the point lies in another app's window, it is **pinned to that window**:
the step remembers the app (bundle id), the window corner nearest to the
point and the offset from it. At run time the app's front window (focused,
else main) is looked up and the point is computed from that corner — a message
field at the bottom of a chat window stays at the bottom when the window grows.
A window that is closed, or too small for the point, ends the run
(`window_gone`). Untick **Pin to the … window** for a fixed screen point.

As soon as the points live in one app, the editor offers **Bring … to the
front first**, which puts an activation step at the start.

### App guard

**Only while this app is in front** stops the run when another app comes to the
front. If the steps bring that same app to the front themselves, the guard only
protects the steps after the activation — between runs you can use other apps,
and the next run brings the app back.

### Repeating and stopping

- Repeat N times, or until stopped, with a pause between runs (≥ 200 ms).
- **Esc** always ends a run. It is swallowed while a run is active, so it never
  reaches the app being typed into.
- **Moving the mouse yourself** ends the run (on by default). The run knows
  where it left the pointer; more than 8 pt away counts as you.
- Optional time limit.
- A point on a display that is no longer connected ends the run instead of
  clicking somewhere else.

A toast shows the progress (`2/5 · Esc bricht ab`) and the reason the run ended.

## Keywords (v0.291.0)

An automation can carry its own search-bar keyword (editor field
**Kurzbefehl / Keyword**). Typing it starts that automation like a built-in
command:

- `wa hello world` shows a red command row above app hits and, in the preview,
  the steps with the text filled in. Enter runs it.
- The text after the keyword replaces `{text}` in every Paste step (button
  **{text} einsetzen** inserts the placeholder at the caret). This happens in a
  copy for that run; the stored automation never changes.
- A Paste step without `{text}` stays fixed — the typed text does not replace
  it. `{{` and `}}` give literal `{` and `}`.
- An automation with `{text}` does not start without a text (the row and the
  preview say so). `auto <name>` + Enter on such an automation reports the same.
- Rules for a keyword: 1–16 lower-case letters or digits; never a built-in
  command, alias or hidden trigger (`2fa`, `bpm`, `eq`…); never one another
  automation already has. The editor checks while you type, Rust checks again
  on save (form, duplicates, and the built-in list the frontend sends).
- Built-in commands always win: a keyword that a later update makes a built-in
  command stops matching.
- A partly typed keyword (`wh` → `whatsapp`) is suggested like other commands;
  Enter or Tab fills it.

## Reordering in the preview (v0.292.0)

The preview of an automation's keyword row (`wa hello`) and of `auto <name>`
lists its steps with a handle per row.

- **Drag** a handle to move a step; a line marks where it lands, the list
  scrolls near its edges. Pointer events with the move/up listeners on the
  window (not HTML5 drag and drop, which a Tauri file drop would swallow; a row
  that changes place in the DOM loses pointer capture).
- **⌥↑ / ⌥↓** move the selected step — also while the search field has the
  focus, because a chord is never typing (`lib/panel-keys.ts`). Plain ↑/↓
  choose a step only when the preview itself has the focus (Tab or a click);
  otherwise they stay with the result list.
- Each move is saved once, ~300 ms after the last one (a run of ⌥↓ presses or
  a whole drag is one save, never one per pointer move). A failed save shows
  its error and the stored order again.
- **⌘Z** undoes the last move (one step). **Open in the editor** opens the
  automation, with the order on screen, in the `auto` editor.
- **Enter** runs the automation in the new order: `automationRun` first writes
  a save that is still waiting (`flushPendingSave`). Leaving the preview writes
  a waiting save too.
- Moved rows glide into place (FLIP on `transform`, `--duration-fast`); the
  animation stage Reduced/Off makes it instant.

## Notes

- Automations are stored in the setting `automation.list` and are **not**
  synced to other Macs (screen points belong to this Mac's displays).
- Shell and AppleScript actions run only after they were saved on this Mac
  (the same approval the gesture and key editors use).

## For developers

- `core/rust-lib/src/automation/mod.rs` — model, `validate`, `next_decision`
  (pure, tested with a virtual clock); keywords: `valid_keyword`,
  `keyword_problem`, `render_text`, `uses_text`, `render` (copy with `{text}`
  filled in). IPC `automation_run(id, text)`, `automation_save(automation,
  builtins)`; save/delete emit `automation-changed`.
- `core/frontend/src/lib/automation-keyword.ts` — matching for the search bar
  (`matchAutomationKeyword`: exact first word, built-ins win;
  `suggestAutomationKeywords`), the built-in keyword list and the TS mirror of
  `render_text`. Imported statically by `App.tsx`; the editor module stays lazy.
- `components/AutomationCommandPreview.tsx` — lazy preview of the
  `automation-run` row and of `auto <name>`; reorders steps (drag, ⌥↑/⌥↓,
  ⌘Z) and saves through `automationSave`. Pure order rule:
  `lib/automation.ts::reorderSteps(steps, from, to)` (same array back for a
  no-op or an invalid index); `setPendingSave` / `flushPendingSave` let a run
  write a waiting save first.
- `automation/runner.rs` — the loop behind an `Executor` trait; tested with a
  fake executor (order, Esc mid-pause, mouse guard, app guard, time limit,
  missing display).
- `automation/macos.rs` — pointer, clicks, paste, keys, app activation
  (`open -b`), front-window frame (AX) and `anchor_at` (window under a point,
  used by the point pick after the loupe is gone).
- `esc_watch.rs` — `arm_automation` / `disarm_automation` (Escape → cancel,
  swallowed).
- Loupe point mode: `automation_pick_point` → `color_loupe_pick_point` →
  event `point-picked`.

**Adding a step or condition:** one variant in `automation/mod.rs` (`Step` /
`Condition`), one arm in `runner::run_step`, one entry in
`lib/automation.ts` (`STEP_KINDS`, `emptyStep`, the editor field in
`AutomationPanel`) and `auto.step.<kind>` in both locale files. The test
`every_kind_is_known_to_the_runner_the_editor_and_the_labels` fails when one of
them is missing. Planned: conditions (OCR text appears/disappears, an app in
front, pixel colour) and triggers (hotkey, gesture, schedule).
