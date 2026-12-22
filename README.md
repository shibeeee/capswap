<img src="assets/icon.svg" width="72" alt="">

# Capswap

Turn any key or mouse button into another, only in the apps you choose.

<a href="https://github.com/shibeeee/remap-with-AHK/raw/main/downloads/Capswap.exe"><img src="docs/download.svg" alt="Download for Windows"></a>

One file for Windows 10 and 11. There's nothing to install, just open it.

Windows may say it protected your PC, because the file isn't signed by a paid certificate. Click **More info**, then **Run anyway**. If you'd rather not, you can [build it yourself](#build-it).

![Capswap with a profile that turns E into right click](docs/window.png)

## Use it

1. Pick a profile on the left, or make one with **New profile**.
2. Click **Choose apps** and tick your game. With nothing ticked, the profile works in every app.
3. Click **Add key**, press the key you want to use, then press what it should send.
4. Turn the profile on.

`F8` turns remapping on and off, `F9` opens the window. Closing the window keeps Capswap running next to the clock. To quit, right click its icon there.

<img src="docs/edit-key.png" width="640" alt="Editing a key">

- **Hold** keeps the new key down for as long as you hold yours.
- **Tap** sends one quick press.
- **Toggle** presses it down, and lets go when you press again.
- **Repeat** presses it over and over while you hold.

Your original key is blocked unless you tick **Also send the key I pressed**. Anything still held is let go when you switch to another app.

## Included profiles

They're all off until you turn them on.

| Profile | What it does |
|---|---|
| Arrow keys as WASD | For games that only read WASD |
| Block the Windows key | No more leaving the game by accident |
| Caps Lock to Ctrl | Caps Lock acts as Ctrl |
| Clicks on the keyboard | Right `Alt` right clicks, right `Ctrl` middle clicks |
| Mouse copy and paste | The two side buttons copy and paste |
| Trackpad gaming | `E` right clicks, `Q` left clicks |

## If a game ignores it

If the game runs as administrator, use **Restart as administrator** in Settings. Some online games don't allow remapping tools, so check the rules before you play.

If the trackpad freezes while you hold a key, that's Windows ignoring your palm. Raise the touchpad sensitivity in Windows Settings.

## Profile files

Profiles are text files in `%APPDATA%\Capswap\profiles`. Edits show up within a couple of seconds. To keep everything next to the exe instead, make a folder called `profiles` there.

```ini
[profile]
name        = Trackpad gaming
description = Click with E and Q.
enabled     = yes
match       = game.exe

[keys]
e = RButton
q = LButton, off         ; Notes go here
```

`match` is a list of apps separated by commas. `*` matches anything, and text that doesn't end in `.exe` is looked for in the window title.

After the key it sends, a line can have `tap`, `toggle`, `repeat 60` (milliseconds), `pass` (also send the original key) or `off`. Use `none` to block a key, and `Ctrl+c` for a combination.

## Build it

Install [Rust](https://rustup.rs) and run `cargo build --release`. The exe is in `target\release`.

Every change is tested on Windows by pressing real keys into a test window.

## License

[GPL-3.0](LICENSE)
