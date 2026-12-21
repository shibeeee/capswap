# Remap

Press one key, your game gets another. Made for playing Hotline Miami on a laptop, works in any program.

<a href="https://www.autohotkey.com/"><img src="docs/get-autohotkey.svg" alt="1. Get AutoHotkey"></a>&nbsp;
<a href="https://github.com/shibeeee/remap-with-AHK/archive/refs/heads/main.zip"><img src="docs/get-remap.svg" alt="2. Get Remap"></a>

You need both. Then follow the [install steps](#install).

**No exe.** Remap is one [AutoHotkey](https://www.autohotkey.com/) script. You can open it in Notepad and read all of it before you run it.

![You press E, the game gets a right click](docs/press-e.svg)

Throwing in Hotline Miami is on right click, and right clicking a trackpad mid-fight is painful. So `E` does it instead. That profile is included and already on.

> **Playing online?** Some anti-cheat systems don't allow AutoHotkey. Check your game's rules first.

## What it does

- **Only where you want it.** Each profile works in the programs you choose and does nothing anywhere else.
- **No typing key names.** Click **Press it**, then press the key, mouse button or combination.
- **Your old key is blocked.** `E` doesn't also reach the game as an `E`, unless you ask for both.
- **Nothing gets stuck.** Tab away while holding a key and it's let go for you.
- **Plain text files.** Every profile is a small file you can read, edit and share.

![The Remap window: profiles on the left, the selected profile's keys on the right](docs/window.png)

## Install

You need Windows and AutoHotkey **v2**. Version 1 won't work.

1. Install [AutoHotkey v2](https://www.autohotkey.com/).
2. Download [Remap](https://github.com/shibeeee/remap-with-AHK/archive/refs/heads/main.zip) and unzip it.
3. Double click `Remap.ahk`. The window opens the first time.
4. Start the game and press `E`.

`F9` opens the window again and `F8` turns remapping on and off. You can change both in **Options**, where you can also have it start with Windows.

To uninstall, untick **Start with Windows** if you turned it on, exit Remap from its tray icon and delete the folder.

## Included profiles

| Profile | On | What it does |
|---|---|---|
| Hotline Miami | Yes | `E` is right click. `Q` as left click and arrow keys as WASD are in there too, switched off |
| Laptop trackpad | No | Right `Alt` is right click, everywhere |
| Caps Lock to Ctrl | No | Caps Lock acts as Ctrl |
| Arrow keys as WASD | No | Walk with the arrow keys. Choose your game before you turn it on |
| No Windows key | No | Stops the Windows key from minimising your game |

Tick a profile to turn it on. If two use the same key, the one made for the program you're in wins.

## Add your own

<img src="docs/edit-key.png" width="448" alt="Editing a key: E sends RButton, which is right click">

| How | What happens |
|---|---|
| Hold | Down for as long as you hold it |
| Tap | One quick press |
| Toggle | Press for on, press again for off |
| Turbo | Repeats while you hold it |

## If nothing happens

1. Press `F9`, pick the profile, then **Choose programs**, **Click on a window**, and click the game.
2. If the game runs as administrator, right click `Remap.ahk` and run it as administrator too.

If the trackpad stops moving while you hold a key, that's Windows ignoring your palm. Try the most sensitive setting under Settings, Bluetooth & devices, Touchpad. Not every laptop has it.

## Profile files

They're in the `profiles` folder. Remap picks up your edits within a couple of seconds and keeps your comments.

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

- **`match`** lists programs, separated by commas. `*` matches anything. Text that doesn't end in `.exe` is looked for in the window title. Empty means every program.
- **`[keys]`** is `key you press = what the program gets, options`.
- **Options** are `tap`, `toggle`, `turbo 60` (milliseconds), `pass` (also send the original key) and `off` (keep the line, do nothing).
- **Targets** are any [AutoHotkey key name](https://www.autohotkey.com/docs/v2/KeyList.htm), a combination such as `Ctrl+c`, or `none` to block the key.
- Write `;` `=` `,` `+` `[` as `Semicolon`, `Equals`, `Comma`, `Plus`, `LeftBracket`.

## Tests

`tests/test.ahk` checks the file format and presses real keys into a stand-in game window. GitHub runs it on Windows for every change, and takes the screenshots above. It hasn't been tested in Hotline Miami itself yet.

## License

[GPL-3.0](LICENSE). Not affiliated with Hotline Miami, its makers or AutoHotkey.
