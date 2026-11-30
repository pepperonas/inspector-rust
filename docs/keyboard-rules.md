# Keyboard rules

Settings → **Keyboard rules** (`settings key rules`): a shortcut of your own runs an action.

A rule is a shortcut, an action and a place:

- **Shortcut** — recorded in the field. It needs Ctrl, Alt or Cmd; function keys (F1, F13 …) work alone.
- **Action** — the same list gestures and mouse buttons use: window layouts, system and media, app functions, send a shortcut, open something, run a script, paste text, a sequence.
- **Where** — everywhere, or only while one app is in front (macOS).

Remapping is a rule whose action is "send a shortcut": `Ctrl+J` in iTerm → `ArrowDown`.

## How it works

- A rule that applies everywhere is registered as a global shortcut. The keys no longer reach other apps.
- A rule for one app is matched in the app's keyboard tap and swallowed only while that app is in front; everywhere else the keys work as before. This needs the Accessibility permission. Holding the keys does not repeat the action.
- With the same shortcut once everywhere and once for an app, the app's rule wins there.

## What is refused when saving

- A shortcut another function of the app already uses (popup, expander, built-in shortcuts). Those fields refuse the shortcut of a rule the same way.
- Two active rules on one shortcut in the same place.
- A rule that sends the shortcut of a rule (itself included). Rules cannot trigger each other, so they cannot loop.
- A shortcut without Ctrl, Alt or Cmd that is not a function key.

A shortcut another program has registered system-wide cannot be seen in advance; such a rule is saved and marked "not registered".

## Scripts, pasted text, menu clicks

As for gestures and mouse buttons: what you enter here is approved on this Mac by saving it. A rule that arrived through device sync or a backup shows "Approve…" and does nothing until you have read and approved it.

## Limits

- At most 64 rules.
- Alt plus a character key types a special character on macOS (Alt+L is @ on a German layout). A rule on such keys takes that character away while it is on; the editor says so.
- Rules for a single app exist on macOS only.
- Actions that paste (text, snippet) wait until the rule's modifier keys are released, at most 0.6 s.

Code: `core/rust-lib/src/keys.rs`, `core/frontend/src/components/KeyRulesSection.tsx`, `core/frontend/src/lib/key-rules.ts`.
