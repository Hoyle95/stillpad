# Changelog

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
