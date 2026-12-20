<p align="center">
  <img src="assets/preview.png" alt="Stillpad: Simple &amp; Calm. The editor in its Everforest dark theme, with three tabs open" width="760">
</p>

<p align="center">
  <a href="https://github.com/Hoyle95/stillpad/releases/latest"><img src="https://img.shields.io/github/v/release/Hoyle95/stillpad?label=release&color=4a4f56" alt="Latest release"></a>
  <a href="https://github.com/microsoft/winget-pkgs/tree/master/manifests/h/Hoyle95/Stillpad"><img src="https://img.shields.io/winget/v/Hoyle95.Stillpad?label=winget&color=6b717a" alt="Version on winget"></a>
</p>

<p align="center">
  <a href="CHANGELOG.md">Changelog</a> · <a href="NOTICE.md">Licence</a>
</p>

<details>
<summary><b>See all eight themes</b></summary>
<br>
<p align="center">
  <img src="assets/screenshot.png" alt="Stillpad in all eight themes: Windows, Everforest, Solarized, Gruvbox, Catppuccin and Rosé Pine in dark and light, then Nord and Dracula" width="760">
</p>
</details>

> [!WARNING]
> Stillpad is in beta. Please don't use it yet for important documents, and keep a copy of anything you can't lose.

## Install

### Windows

Download `Stillpad-installer-0.3.0.exe` from the [latest release](https://github.com/Hoyle95/stillpad/releases/latest) and run it, or use winget:

```
winget install stillpad
```

It installs just for you, with no admin needed. Windows may say "Windows protected your PC", because the installer isn't signed yet: click **More info**, then **Run anyway**.

The installer adds Stillpad to your PATH, so `stillpad notes.txt` works in a new terminal (you can untick this). It can also make Stillpad your default for text files, or replace Notepad everywhere. Both are optional.

Replace Notepad is best on a PC only you use. It points Windows' Notepad at the copy of Stillpad in your own folder, so a program running as you could swap that file and gain admin rights the next time Notepad is started as admin.

### Windows portable

Prefer not to install anything? Download `Stillpad-portable-0.3.0.exe` from the same release, put it in a folder of its own, and run it.

- It's one file: nothing to unpack, nothing installed
- Your tabs and settings stay beside it, in a `Stillpad data` folder
- Nothing is written anywhere else on the PC, so it works from a USB stick
- It updates itself, like the installed version
- To remove it, delete the folder

### Mac

Download `Stillpad-mac-0.3.0.zip` from the latest release, open it, and drag Stillpad into Applications. It runs on Apple silicon and Intel Macs, macOS 11 or later.

It isn't signed by Apple yet, so the first time macOS won't open it. Go to **System Settings**, then **Privacy & Security**, and click **Open Anyway** next to Stillpad. After that it opens normally.

### Linux

Download `Stillpad-linux-x86_64-0.3.0.tar.gz` from the latest release, unpack it, and run `./stillpad` from the folder. To add it to your apps menu:

```
cp stillpad ~/.local/bin/
cp stillpad.png ~/.local/share/icons/
cp stillpad.desktop ~/.local/share/applications/
```

On Mac and Linux, Stillpad tells you when there's an update and opens the download page. It doesn't install the update itself.

## Features

- Tabs: open, close, switch, drag to reorder, and drag files onto the window
- Your tabs come back when you reopen it, unsaved text included, even after a crash
- Asks before saving over a file another program has changed
- Asks before closing a tab with unsaved changes
- Keeps each file's line endings
- Find, with every match highlighted, and Go to line
- Light and dark, following Windows or your choice
- No title bar, and one small menu: just your text. A status bar is there if you want one

## Settings

Click the stones at the top left. The same menu also has New tab, Open, Save, Save as, Find and Go to line.

- **Line numbers**: off by default
- **Line wrap**: on by default
- **Show whitespace**: off by default; marks spaces with dots and tabs with arrows
- **Status bar**: off by default; shows the line and column, words and characters, text size, line endings and encoding. Click the line and column to go to a line
- **Auto save**: off by default; saves a file a second after you stop typing. Untitled tabs aren't saved to disk, but they still come back when you reopen Stillpad
- **Theme**: Windows (the default), Everforest, Solarized, Gruvbox, Catppuccin, Rosé Pine, Nord or Dracula
- **Mode**: Match Windows (the default), Light or Dark. Nord and Dracula are dark only
- **Text size**: 15 by default, from 8 to 40
- **Tab size**: how wide a tab looks, 4 spaces by default, from 1 to 8
- **Check for updates daily**: asked on first start; it only asks GitHub whether there's a newer version

Settings and open files are both remembered between sessions.

## Shortcuts

| Keys | Does |
|---|---|
| Ctrl+N or Ctrl+T | New tab |
| Ctrl+O | Open |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save as |
| Ctrl+F | Find |
| F3, Shift+F3 | Next or previous match |
| Ctrl+G | Go to line |
| Ctrl+W | Close tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Next or previous tab |
| Ctrl+Plus, Ctrl+Minus, Ctrl+scroll wheel | Bigger or smaller text |
| Ctrl+0 | Text size back to 15 |

## Get in touch

Ideas or bugs: [open an issue](https://github.com/Hoyle95/stillpad/issues), or contact me through [my website](https://matthoyle.me/#contact).

If Stillpad is useful to you and you'd like to support it, you can donate through [my website](https://matthoyle.me/) too.
