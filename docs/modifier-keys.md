# Modifier keys

Settings → Modifier keys (`settings sondertasten`), macOS. Three independent parts; each is off until switched on, and the event tap they share exists only while one is on.

## Tap a modifier twice

⌘, ⌥, ⌃ or ⇧ tapped twice quickly runs an action from the shared list — everywhere or only in one app (an app rule beats a global one).

- The first press must be released within 300 ms and the second come within 350 ms of that release.
- Alone: holding another modifier, or any other key or click in between, does not count — so ⌘C, ⌘⌘ held for a shortcut, or ⌥ + letter never trigger it.
- The action runs on the second press. A third quick tap starts a new pair.
- Shell commands, AppleScript, pasted text and menu clicks must be approved on each Mac.

## Caps Lock as hyper key

While Caps Lock is held, every key arrives with ⌃⌥⇧⌘ — a modifier no app uses, so `Hyper+K` can be a keyboard rule of its own.

- Caps Lock is remapped to F18 with `hidutil` (user level, no admin rights). Other key mappings stay as they are; a Caps Lock mapping set by another tool is not touched when this is switched off.
- Switching the option off, or quitting the app, removes the mapping. After a crash it stays until the next login or the next start of the app (which removes it when the option is off).
- Optionally Caps Lock pressed alone sends Esc.
- While this is on, Caps Lock no longer locks capitals.

## Move windows with modifiers

Hold the move combination (default ⌃⌘) and move the mouse — no click — to move the window under the pointer. Hold the resize combination (default ⌃⌥) to resize it from its bottom-right corner (at least 160 × 100 points).

- Each combination needs Ctrl, Alt or Cmd; the two must differ.
- Releasing a key or clicking ends the drag.
- Uses the Accessibility interface like the window palette; windows that refuse moving or resizing (some fixed-size dialogs) stay where they are.

## Requirements

The Accessibility permission (System Settings → Privacy & Security → Accessibility).
