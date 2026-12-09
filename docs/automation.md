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

## Notes

- Automations are stored in the setting `automation.list` and are **not**
  synced to other Macs (screen points belong to this Mac's displays).
- Shell and AppleScript actions run only after they were saved on this Mac
  (the same approval the gesture and key editors use).

## For developers

- `core/rust-lib/src/automation/mod.rs` — model, `validate`, `next_decision`
  (pure, tested with a virtual clock).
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
