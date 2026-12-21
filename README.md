# Remap

Press one key, your program receives another. Remap is a single
[AutoHotkey v2](https://www.autohotkey.com/) script you can read before you run
it, with a window for setting it up and small text files for storing it.

It started as a fix for playing **Hotline Miami** on a laptop, where throwing is
on right click and right clicking a trackpad is painful. That fix is included
and on by default: **press `E` in the game and the game gets a right click.**

## Start

1. Install AutoHotkey **v2** from [autohotkey.com](https://www.autohotkey.com/).
2. Download [`Remap.ahk`](Remap.ahk) into a folder of its own and double click it.
   It creates its `profiles` folder there.
3. Play. The window opens on the first run, and after that:

| Key | Does |
| --- | --- |
| `F9` | Opens the window (or click the tray icon) |
| `F8` | Turns remapping on and off |

Both can be changed or removed in **Options**, which also has **Start with Windows**.

## Profiles

A profile is a set of remapped keys and the programs they work in. Tick it to
turn it on. It only acts while you are tabbed into one of its programs.

| Included | On | Does |
| --- | --- | --- |
| Hotline Miami | yes | `E` is right click. `Q` for left click and the arrow keys for WASD are there too, switched off |
| Laptop trackpad | no | Right `Alt` is right click, everywhere |
| Caps Lock to Ctrl | no | Caps Lock acts as Ctrl |
| Arrow keys as WASD | no | Walk with the arrow keys. Choose your game first |
| No Windows key | no | Stops the Windows key from minimising your game |

**Choose programs** lists what is running. Or press **Click on a window** and
click the one you want.

If two profiles use the same key, the one made for the program you are in beats
one that works everywhere. The window says so next to the key that loses.

## Keys

Press **Add key**, then **Press it**, and press the key instead of typing its name.

| How | Does |
| --- | --- |
| Hold | Down for as long as you hold it. The default |
| Tap | One quick press |
| Toggle | Press for on, press again for off |
| Turbo | Repeats while you hold it |

The key you press is blocked, so `E` does not also reach the game as an `E`.
Tick **Also send the key I pressed** if you want both.

## Files

Each profile is a file in `profiles`. Edit them by hand if you prefer: Remap
picks up changes within a couple of seconds, and keeps your comments when it saves.

```ini
[profile]
name        = Hotline Miami
description = Throw and pick up with E instead of right click.
enabled     = yes
match       = Hotline*.exe

[keys]
e     = RButton          ; throw / pick up
q     = LButton, off     ; attack with Q as well
```

- **`match`**: programs, separated by commas. `*` matches anything. Text that does
  not end in `.exe` is looked for in the window title. Empty means every program.
- **`[keys]`**: `key you press = what the program gets, options`
- **Options**: `tap`, `toggle`, `turbo 60` (milliseconds), `pass` (also send the
  original key), `off` (keep the line, do nothing).
- **Targets**: any [AutoHotkey key name](https://www.autohotkey.com/docs/v2/KeyList.htm),
  a combination such as `Ctrl+c`, or `none` to block the key.
- `;` `=` `,` `+` and `[` mean something in the file, so write `Semicolon`,
  `Equals`, `Comma`, `Plus` and `LeftBracket`.

## If something is wrong

- **Nothing happens in the game.** The window shows which profiles are active in
  its top right corner. If yours is not, use **Choose programs**, then **Click on
  a window**, and click the game.
- **Still nothing.** If the game runs as administrator, Windows hides its keys
  from Remap. Right click `Remap.ahk` and run it as administrator too.
- **The trackpad stops while you hold a key.** That is Windows ignoring your palm,
  not Remap. Look for touchpad sensitivity in Windows Settings, under Bluetooth &
  devices, Touchpad, and choose the most sensitive option. Not every laptop has it.
- **Online games.** Some anti-cheat systems do not allow AutoHotkey. Check first.

## Tests

`tests\test.ahk` checks the file format and presses real keys into a fake game
window. GitHub runs it on Windows for every change.

## Licence

[GPL-3.0](LICENSE)
