# Changelog

## 0.7.0 (not released yet)

- Spell check: misspelled words get a red squiggle. It's on by default: press Shift+F7, or use the stones menu, to switch it off and on. It uses the dictionaries already on your computer, and nothing you type is sent anywhere. The word you are typing isn't marked until you finish it.
- Spelling follows your computer's languages. To choose for yourself, tick one or more under "Spelling" in the stones menu. "Get more languages…" shows you where to add one, and it appears in the list without restarting. Words in an alphabet that none of them use aren't marked.
- Right-click a marked word to pick the right spelling, or to add it to your dictionary. Added words are kept in Stillpad's own data folder.
- Right-click the text for Cut, Copy and Paste. With something highlighted, there's Find too.
- Find works across more than one line. Its box grows with what you put in it, and Ctrl+Enter adds a line. Drag its left side, top or corner to choose a size, or double-click there to let it size itself again.
- With line numbers and line wrap on, a thin line joins each number to the rest of its wrapped line.
- The window is flat: the thin lines around its edge and along the top are gone.
- The same small gap everywhere: around the highlight behind the stones, above the tabs, and between sides next to each other. The tabs are a little taller and start further left.
- Fixed an empty window that could open if a tab was closed at the same moment as it was dragged out.
- Fixed a crash when dragging a tab while its window had almost no size.
- Fixed Stillpad not starting on a Windows PC without Microsoft's Visual C++ files. They are now built in, so the portable copy really is one file that runs by itself.

## 0.6.0 (2026-12-22)

- Split the window: drag a tab onto the text, and it opens on the half you drop it on, left, right, top or bottom. Drop more tabs to split a side again. Each side has its own tabs above it: drag tabs between them, and a side closes when its last tab does. Drag the edge between sides to resize them, or double-click it for equal halves; a line shows when the mouse is over it.
- More than one window: drag a tab outside the window to give it a window of its own, or drop it into another Stillpad window to move it there. Esc cancels a drag.
- When there are more tabs than fit, arrows at each end of the tabs move them along one at a time, and + stays in view. Hold a dragged tab over an arrow to carry it further along.
- When more than one tab is Untitled, they are numbered: Untitled 1, Untitled 2 and so on. Each keeps its number, even after you close and reopen Stillpad.
- Line numbers are always the same size as the text. Their column lines up with the first tab, and widens for longer files, moving the tabs along.
- The text area has rounded corners, except where it touches the edge of the window, and with line numbers off there is a small gap between sides next to each other.
- The tabs now reach the window buttons. Drag anything that isn't a tab or the text to move the window: the stones, the line numbers, the status bar or any empty space.
- Fixed resizing the window freezing the whole PC for seconds at a time on some Windows PCs with Intel graphics. On Intel graphics the window now redraws less often while it is being resized.
- Stillpad now has one way of drawing on each system: OpenGL on Windows and Linux, Metal on Mac. If that can't start, it says so instead of trying another.
- The Windows program is about half the size it was.
- Text typed just before an Open or Save box appears is now always kept first, even if an earlier copy of your tabs is still being written.
- Fixed auto save switching you to the tab it had just saved, if you had moved to another tab since typing in it.
- Fixed Stillpad sometimes showing a different tab at start, when a file that was open last time had been deleted or moved.
- Closing any window closes them all, and they all come back next time, with their tabs, panes, sizes and places. To close just one window, close its last tab.

## 0.5.0 (2026-12-21)

- A new text area, written for Stillpad. It lays out only what is on screen, so files of hundreds of megabytes open in seconds and stay quick to scroll and type in. There is no size limit; a file too big for the free memory gets a message instead of a crash.
- Undo now keeps each change, not a copy of the whole text, and joins quick typing into one step. Page Up and Page Down work.
- The copy of unsaved tabs is written in the background, so a big unsaved file no longer pauses typing.
- Stillpad starts more than twice as fast on Windows and uses far less memory: about 70 MB instead of 420 MB. On Windows and Linux it now draws with OpenGL, and goes back to the old way by itself on a PC where that doesn't work.
- If something goes wrong inside Stillpad, it keeps your tabs, unsaved text included, and restarts. If that happens several times in a row, it opens empty and leaves the unsaved text in a folder it tells you about.
- If another program empties a file you have open, Stillpad keeps the text and marks it unsaved, instead of showing an empty tab.
- If Stillpad or the computer stops at the exact moment a file is being saved, Stillpad finishes that save the next time it starts, so the file never goes missing.
- Letters typed just before closing the window are always kept, and letters and shortcuts pressed in quick succession always happen in the order you pressed them, even if the computer is busy.
- Saving an ANSI file now asks first if its new text would read back as something else when opened again.
- Unsaved text is kept every second instead of every two.
- Saving a big file no longer needs several times its size in memory. A change too big for the free memory gets a message, and your text stays as it was.
- Closing a tab straight after its file was deleted or moved now asks first, instead of closing without a question.
- Tabs grow in when they open and shrink away when they close, and the other tabs slide to make room. Turned off if Windows' animation effects are off.
- Closing the last tab now leaves a new blank tab, and Stillpad stays open. To have it close Stillpad as before, tick Last tab closes Stillpad in the stones menu.
- When another program changes a file you have open, Stillpad shows the new version within a second, even while you're in another window. Tabs with unsaved changes are never replaced: saving them still asks first.
- Stillpad opens where you left it, at the same size, and maximised if it was. If that place is no longer on a screen, it opens on the nearest one.
- Fixed a crash when Find was open and you closed another tab with unsaved changes.
- Undo can no longer bring back an older version of a file that another program has changed, so it can't be saved over the newer one without asking.
- Changes made by other programs are noticed even on USB sticks and SD cards, where file times only move every 2 seconds.
- If Stillpad can't read its settings when it starts, it now leaves the settings file alone instead of replacing it with the defaults.
- A file that is replaced by a folder of the same name now counts as unsaved, so closing its tab asks first.
- Very large files that keep changing no longer slow Stillpad down.

## 0.4.0 (2026-12-20)

- A new logo: the same three stones, now shaded. The small stones at the top left, and the icons in the taskbar and Alt+Tab, are drawn smoothly at any display scaling.
- New installs start with the Windows theme. If you already use Stillpad, your theme stays as it is.
- New tab, Open, Save and Save as are now at the top of the stones menu, with their shortcuts beside them.
- Find: press Ctrl+F, or pick Find in the stones menu. Every match is highlighted and counted, Enter or F3 goes to the next one, Shift+Enter or Shift+F3 to the one before, and Escape closes it. Capitals don't matter. Any text you had selected is looked for straight away. The Aa button matches capitals exactly.
- Go to line: press Ctrl+G, or pick it in the stones menu, type a line number and press Enter.
- A status bar, off by default: turn it on in the stones menu. It shows the line and column, how much is selected, words and characters, text size, line endings and encoding. Click the line and column to go to a line.
- Drag tabs to put them in a different order. The order is kept for next time.
- Turn the mouse wheel over the tabs to switch between them.
- Four new themes: Pink Candy (light and dark), Fairy Floss (dark), Soft Era (light), and Hello Kathy, a pastel pink theme made for Stillpad (light and dark).
- The line number strip is now the same colour as the tab bar.
- Checkboxes, buttons, dividers and hover highlights now use each theme's own colours, instead of plain grey.
- The word Theme in the menu no longer disappears when you point at it.
- The stones menu scrolls when it's taller than the window, so nothing at the bottom is cut off.
- Hold Ctrl and turn the mouse wheel to make the text bigger or smaller.
- On a Mac, Ctrl+Tab and Ctrl+Shift+Tab now switch tabs. They used to need Cmd+Tab, which macOS keeps for switching apps.
- The installer shows the stones in both light and dark mode, instead of Inno Setup's own pictures.
- Replace Notepad now also works on newer Windows 11, where Windows was sending Notepad to its own Store version first. If you already use it, run the installer once by hand to get this: updates never ask for admin.
- The installer handles Windows account names with &, ^ or % in them, says when Notepad couldn't be replaced, and won't uninstall if that would leave Notepad unable to open.
- A silent update that closes Stillpad opens it again afterwards.
- Ctrl+H, Ctrl+K and Ctrl+U no longer delete text, and Escape no longer takes the cursor out of your text.
- A key pressed just as a question appears no longer types into your text, and a message that appears while you type isn't closed by your next key press.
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
- Your tabs are still kept while an Open or Save box is showing, and while another program holds Stillpad's backup copy open.
- A file deleted or moved while Stillpad is in the background is noticed within a few seconds, so its text is kept even if the PC then shuts down.
- Files dated before 1970 are now watched for changes like any other.
- If Stillpad can't read its kept tabs, it opens the copy from just before and tells you where the unreadable one is.
- Tabs kept by 0.3.0 keep their file's encoding when you first save them.
- Text from a save cut short by a crash is put in the Recovered folder, and Stillpad tells you on the next start.
- If auto save can't save a file, the message says auto save has stopped for that file until you press Ctrl+S.
- Choosing Overwrite after closing a tab with Save now closes the tab.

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
