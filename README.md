<p align="center">
  <img src="assets/preview.png" alt="Stillpad: Simple &amp; Calm. The editor in its Everforest dark theme, with three tabs open and a thin line joining a wrapped line to its number" width="760">
</p>

<p align="center">
  <a href="https://github.com/Hoyle95/stillpad/releases/latest"><img src="https://img.shields.io/github/v/release/Hoyle95/stillpad?label=release&color=4a4f56" alt="Latest release"></a>
  <a href="https://github.com/microsoft/winget-pkgs/tree/master/manifests/h/Hoyle95/Stillpad"><img src="https://img.shields.io/winget/v/Hoyle95.Stillpad?label=winget&color=6b717a" alt="Version on winget"></a>
</p>

<p align="center">
  <a href="CHANGELOG.md">Changelog</a> · <a href="NOTICE.md">Licence</a>
</p>

<details>
<summary><b>See all twelve themes</b></summary>
<br>
<p align="center">
  <img src="assets/screenshot.png" alt="Stillpad in all twelve themes: Windows, Everforest, Solarized, Gruvbox, Catppuccin, Rosé Pine, Pink Candy and Hello Kathy in dark and light, then Nord, Dracula, Fairy Floss and Soft Era" width="760">
</p>
</details>

> [!WARNING]
> Stillpad is in beta. It has only been heavily tested on Windows, so it may be buggy on other platforms.

## Install

### Windows

Download `Stillpad-installer-0.7.0.exe` from the [latest release](https://github.com/Hoyle95/stillpad/releases/latest) and run it, or run `winget install stillpad`. It installs just for you, with no admin needed. The installer isn't signed yet, so if Windows says "Windows protected your PC", click **More info**, then **Run anyway**.

The installer adds Stillpad to your PATH, so `stillpad notes.txt` works in a new terminal (you can untick this). It can also make Stillpad your default for text files, or replace Notepad everywhere. Replace Notepad is best on a PC only you use: it points Windows' Notepad at Stillpad in your own folder, so a program running as you could swap that file and gain admin rights the next time Notepad is started as admin.

### Windows portable

Download `Stillpad-portable-0.7.0.exe`, put it in a folder of its own, and run it. It's one file and installs nothing. Your tabs and settings stay beside it in a `Stillpad data` folder, and nothing is written anywhere else, so it works from a USB stick. It updates itself, and deleting the folder removes it.

### Mac

For Apple silicon or Intel Macs, macOS 11 or later. Download `Stillpad-mac-0.7.0.zip`, open it, and drag Stillpad into Applications. It isn't signed by Apple yet, so the first time, go to **System Settings**, then **Privacy & Security**, and click **Open Anyway** next to Stillpad.

### Linux

Download `Stillpad-linux-x86_64-0.7.0.tar.gz`, unpack it, and run `./stillpad`. To add it to your apps menu:

```
cp stillpad ~/.local/bin/
cp stillpad.png ~/.local/share/icons/
cp stillpad.desktop ~/.local/share/applications/
```

On Mac and Linux, Stillpad tells you when there's an update and opens the download page, but doesn't install it itself.

## Features

- Tabs: drag them to reorder, scroll over them to switch, or drag files onto the window
- Split the window: drag a tab onto the text to put files side by side or one above the other, as many times as you like
- Several windows: drag a tab outside to give it its own window, or into another window to move it. Closing one closes them all, and they all come back
- Your tabs come back when you reopen it, unsaved text included, even after a crash
- Asks before closing unsaved work, or saving over a file another program has changed
- A file changed by another program updates by itself, unless you have unsaved changes in it
- Opens where you left it, at the same size
- Keeps each file's line endings
- Find, with every match highlighted, across more than one line if you like, and Go to line
- Right-click the text to cut, copy or paste, or to find what you have highlighted
- Spell check, with a red squiggle under words that look wrong. Right-click one for suggestions, or to add it to your dictionary. It uses the dictionaries already on your computer, and nothing you type is sent anywhere
- Twelve themes, light and dark
- No title bar and one small menu: just your text

## Settings

Click the stones at the top left. The same menu has New tab, Open, Save, Save as, Find and Go to line. Settings and open tabs are remembered.

| Setting | Default | |
|---|---|---|
| Line numbers | Off | |
| Line wrap | On | |
| Show whitespace | Off | Dots for spaces, arrows for tabs |
| Spell check | On | Marks misspelled words. Skips web addresses, file paths, words in capitals and words with numbers in them. On Linux it needs a Hunspell dictionary, which most desktops already have |
| Spelling | Match Windows (or system) | The languages to check. It follows your computer's languages, or you can tick one or more yourself: a word is right if any of them knows it. The list shows the dictionaries on your computer. "Get more languages…" opens your computer's settings to add one, or on Linux says what to install |
| Status bar | Off | Line and column, words and characters, text size, line endings and encoding. Click the line and column to go to a line |
| Auto save | Off | Saves a file a second after you stop typing. Untitled tabs aren't saved to disk, but still come back when you reopen Stillpad |
| Last tab closes Stillpad | Off | Off: closing the last tab leaves a new blank one. On: closing the last tab closes Stillpad, and it opens empty next time. With several windows open, closing a window's last tab always closes just that window |
| Theme | Windows | Or Everforest, Solarized, Gruvbox, Catppuccin, Rosé Pine, Pink Candy, Hello Kathy, Nord, Dracula, Fairy Floss or Soft Era |
| Mode | Match Windows | Or Light or Dark. Nord, Dracula and Fairy Floss are dark only; Soft Era is light only |
| Text size | 15 | 8 to 40 |
| Tab size | 4 | How wide a tab looks, 1 to 8 spaces |
| Check for updates daily | Asked on first start | Only asks GitHub whether there's a newer version |

## Shortcuts

| Windows and Linux | Mac | Does |
|---|---|---|
| Ctrl+N or Ctrl+T | Cmd+N or Cmd+T | New tab |
| Ctrl+O | Cmd+O | Open |
| Ctrl+S | Cmd+S | Save |
| Ctrl+Shift+S | Cmd+Shift+S | Save as |
| Ctrl+F | Cmd+F | Find. Enter goes to the next match, Ctrl+Enter (Cmd+Enter on Mac) adds a line |
| F3, Shift+F3 | F3, Shift+F3 | Next or previous match |
| Ctrl+G | Cmd+G | Go to line |
| Shift+F7 | Shift+F7 | Spell check on or off |
| Ctrl+W | Cmd+W | Close tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Ctrl+Tab, Ctrl+Shift+Tab | Next or previous tab |
| Scroll wheel over the tabs | Scroll over the tabs | Next or previous tab |
| Ctrl+Plus, Ctrl+Minus | Cmd+Plus, Cmd+Minus | Bigger or smaller text |
| Ctrl+scroll wheel | Cmd+scroll | Bigger or smaller text |
| Ctrl+0 | Cmd+0 | Text size back to 15 |

## Licence

The code is open source, under the [GNU General Public License, version 3](LICENSE). **The Stillpad name, logo and other branding aren't included.** You're welcome to share your own version, but share its code under the same licence, and give it a different name and logo. Details are in the [notice](NOTICE.md).

## Get in touch

Ideas or bugs: [open an issue](https://github.com/Hoyle95/stillpad/issues), or contact me through [my website](https://matthoyle.me/#contact).

If Stillpad is useful to you and you'd like to support it, you can donate through [my website](https://matthoyle.me/) too.
