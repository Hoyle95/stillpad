# Changelog

## Next

- An Auto save setting under the stones: when it's on, a file saves itself a second after you stop typing. Off by default.
- Unsaved tabs are now kept every couple of seconds, and straight away when you switch to another program, not only when you close the window. A crash or power cut no longer loses them. This also works while Stillpad is minimised.
- Opening a file while Stillpad is already open adds a tab to that window, even when it's minimised, instead of opening a second window that could overwrite your tabs.
- Saving is safer: Stillpad writes a new copy, checks it, then swaps it in. A failed save leaves the old file as it was. Hidden files now save.
- If another program changes a file you have open, Stillpad asks before saving over it. Tabs with no unsaved changes update by themselves.
- If a file you have open is deleted or moved, its tab is marked unsaved so the text is kept. If a different file later appears with that name, Stillpad keeps your text and asks before saving over it.
- Saving a file that has other names (a hard link) updates every name.
- Files in ANSI (Windows-1252), UTF-16 and UTF-8 with a BOM now open properly and save back the same way. Files that aren't text are refused.
- An ANSI file only becomes UTF-8 if you say so. Auto save never changes it.
- Stillpad tells you when a file mixes Windows and Unix line endings.
- If a kept tab's file has gone, Stillpad says which one instead of dropping it quietly.
- Several messages no longer replace each other: each one is shown in turn.
- The open and save boxes now belong to the Stillpad window.
- Long tab names end in a proper "…".
- New files on Mac and Linux use their normal line endings. Saving there refuses read-only files, and the kept tabs are private to you.

## 0.3.0 (2026-12-20)

- Stillpad now runs on Mac (`Stillpad-mac-0.3.0.zip`) and Linux (`Stillpad-linux-x86_64-0.3.0.tar.gz`). On both, Stillpad tells you about updates and opens the download page.
- `stillpad --version` (or `-v`) prints the version.
- A Show whitespace setting under the stones: faint dots for spaces and arrows for tabs.
- A Tab size setting under the stones: how wide a tab looks, from 1 to 8 spaces (4 by default).
- Seven colour themes: Everforest (now the default), Solarized, Gruvbox, Catppuccin, Rosé Pine, Nord and Dracula. The original colours are the Windows theme. The old Theme setting is now called Mode.
- The installer adds Stillpad to your PATH, so you can type `stillpad` in a terminal. It's ticked by default, winget included, and can be unticked.

## 0.2.0 (2026-12-20)

- A Theme setting under the stones: Match Windows (the default), Light or Dark.
- The stones menu shows the version you're on.
- Line numbers sit on a slightly darker strip.
- A little more space between lines.
- A Text size setting under the stones, from 8 to 40 (15 by default), and Ctrl+Plus, Ctrl+Minus and Ctrl+0 to change or reset it.
- A portable version: one file, `Stillpad-portable-x.y.z.exe`, with no installer. It keeps your tabs and settings in a `Stillpad data` folder beside it, and updates itself.
- The installer is now called `Stillpad-installer-x.y.z.exe`.
- Installing or upgrading with winget no longer opens Stillpad afterwards. Updating from the stones menu still reopens it with your tabs.

## 0.1.0 (2026-12-20)

The first release.

- Tabs, remembered between sessions, unsaved text included
- Asks before closing a tab with unsaved changes
- Keeps each file's line endings
- Light and dark, following Windows
- Settings under the stones: line numbers, line wrap, and a daily check for updates
- Install update from the stones menu when a new version is out
- An installer, just for you, with no admin needed
- Optional: make Stillpad your default for text files, or replace Notepad everywhere
