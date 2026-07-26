# BetterScript

BetterScript is the text form of a BetterM913 software macro. It is intentionally small: each line describes one action, and a few block and variable features help combine those actions without making the macro editor difficult to understand.

BetterScript runs on Windows while BetterM913 is open. It does not change the mouse firmware or create a hardware-stored macro. The script is compiled into the same safe macro actions used by the visual editor and is subject to the same validation rules.

## Quick start

1. Open a button assignment and choose a software macro.
2. Choose an F13–F24 trigger.
3. Add a **BetterScript** action.
4. Enter one command per line.
5. Use **Test** to run the sequence once.
6. Use **Save macro** to keep the complete sequence in the saved macro library.

Example:

```text
key CTRL+SHIFT+S
delay 100ms
text "Saved from BetterM913"
```

## Commands

| Command | Example | Meaning |
| --- | --- | --- |
| `key` / `press` | `key CTRL+SHIFT+S` | Sends a keyboard shortcut. Separate keys with `+`. |
| `text` / `type` | `text "Hello world"` | Types text. Quoted text may contain spaces. |
| `delay` / `sleep` / `wait` | `delay 250ms` | Waits before the next action. A number without a suffix is milliseconds; `s` means seconds. |
| `click` | `click left 2` | Clicks `left`, `right`, `middle`, `x1`/`back` or `x2`/`forward`. The count is optional. |
| `wheel` | `wheel horizontal -120` | Scrolls vertically by default, or horizontally when `horizontal` is specified. |
| `mouse click` | `mouse click right` | Longer alias for `click`. |
| `mouse wheel` | `mouse wheel vertical 120` | Longer alias for `wheel`. |
| `launch` | `launch "notepad.exe"` | Starts a program. Following tokens are passed as arguments. |
| `profile` | `profile "default"` | Activates a profile by its stored profile ID. |
| `disabled` / `noop` | `noop` | Adds no action. Useful as a temporary placeholder. |

Arguments that contain spaces should be enclosed in double quotes. Inside quoted strings, `\n`, `\r` and `\t` create newline, carriage-return and tab characters. A backslash before another character keeps that character literal.

## Variables

Use `let` or `set` to define a text value. Reference it with `${name}`:

```text
let shortcut = CTRL+S
let message = "Document saved"
key ${shortcut}
delay 100ms
text "${message}"
```

Variable names start with a letter or `_` and may contain letters, digits and `_`. Values are text; the language does not perform arithmetic.

## Conditions

An `if` block accepts a boolean value or a text comparison using `==` or `!=`:

```text
let enabled = true
if enabled == true {
    key CTRL+ALT+M
    text "Macro enabled"
}
```

Boolean values are `true`, `false`, `yes`, `no`, `on`, `off`, `1` and `0`. An `if` block that evaluates to false contributes no actions.

## Repetition

Use `repeat` or `loop` with a count and a braced block:

```text
repeat 3 {
    click left
    delay 50ms
}
```

Blocks may be nested. Variables defined inside a block are available to actions compiled from that block and do not unexpectedly change the surrounding script.

## Comments and formatting

Blank lines are ignored. A `#` starts a comment; a `//` line is also accepted:

```text
# Open the search box and type a query
key CTRL+F
text "better mouse software"
```

Commands are case-insensitive. Keep one command per line so validation errors point to the correct line.

## Safety limits

The compiler rejects invalid commands and reports the source line. It limits scripts to 100,000 bytes, 16 nested block levels, 1,000 repetitions per block and 2,048 expanded actions. A single delay may be at most 24 hours and a mouse click action may contain at most 10 clicks.

## Reusing scripts

The saved macro library stores the entire action sequence, including BetterScript source. Select a saved macro in another button assignment to reuse it, then save again if the sequence changes. Exported configuration files include the library.
