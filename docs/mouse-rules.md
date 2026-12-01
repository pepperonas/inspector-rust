# Mouse rules

A mouse button or a wheel step — alone or with modifier keys — runs an action, everywhere or only while one app is in front. Works with any mouse. macOS only.

Settings → Mouse rules (`settings mouse rules`).

## What a rule consists of

| Part | Choices |
|---|---|
| Trigger | Left, right, middle button, buttons 4 to 8, wheel up / down / left / right |
| While holding | any of Ctrl, Alt, Shift, Cmd — exactly these, no others |
| Action | the shared action list (windows, media, app functions, shortcuts, scripts, text, sequences) |
| Where | everywhere, or one app |

A rule for the app in front wins over a rule that applies everywhere.

## Limits that protect everyday use

- The left and right button and the vertical wheel need Ctrl, Alt or Cmd. Shift alone is not enough (Shift+click selects, Shift+wheel scrolls sideways).
- Two active rules cannot share trigger, modifiers and place.
- At most 64 rules.

## How it behaves

- A press that belongs to a rule does not reach the app, and neither does its release.
- A wheel rule runs at most about eleven times a second; steps in between are swallowed. While the rule is on, that wheel step no longer scrolls.
- Only a real wheel counts. Scrolling on a trackpad or a Magic Mouse never runs a rule.
- Wheel left / right is what a thumb wheel sends. The direction is the one the system reports, so "natural scrolling" for the mouse turns it round.
- Clicks the app sends itself (the "click" action, back / forward) never run a rule.
- Shell commands, AppleScript, pasted text and menu clicks must be approved on each Mac, as for gestures and keyboard rules.

## Requirements

The Accessibility permission (System Settings → Privacy & Security → Accessibility). Without it the rules do nothing and the settings say so. The event tap only exists while at least one rule is on.

## Logitech mice

Buttons that the Logitech section has taken over (back, forward, gesture button) are handled there and send no ordinary button press, so a mouse rule does not see them. Switch the button off there to use it here.
