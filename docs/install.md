# Installing grimoire-mods

grimoire-mods is a mod loader for **Grimoire: Heralds of the Winged Exemplar** (the Steam version). It is one file,
`version.dll`, placed next to `Grimoire.exe`. It changes nothing in the game's own files; take it out and the game
is exactly as before.

It works only with the current Steam build of the game. On any other build the loader starts but loads no mods.

Everything is on the [Releases page](https://github.com/jjanow/grimoire-mods/releases):

| File | What it is |
|---|---|
| `grimoire-mods-loader-windows-x86.zip` | the loader (`version.dll`), a copy of the default settings and a short readme |
| `grimoire-mods-windows-x64.exe` | the manager app for Windows |
| `grimoire-mods-linux-x64.tar.gz` | the manager app for Linux and Steam Deck |
| `grimoire-mods-macos-arm64.tar.gz` | the manager app for Macs with Apple silicon (not tested on a Mac, see below) |
| `SHA256SUMS` | checksums of the files above |

You can install by hand or let the manager do it. The manager also changes mod settings and keeps everything up
to date.

## Finding the game folder

In Steam, right-click Grimoire > **Manage** > **Browse local files**. The folder that opens has `Grimoire.exe` in
it. That is the game folder. For a GOG copy, see "GOG copies" below.

## Windows

**With the manager:** download `grimoire-mods-windows-x64.exe` and double-click it. It finds the game, then click
**Install**. Windows may warn that the app is from an unknown publisher; choose "More info" > "Run anyway".

**By hand:** download `grimoire-mods-loader-windows-x86.zip`, open it and copy `version.dll` into the game folder.
That's all; start the game from Steam as usual.

## Linux and Steam Deck (Proton)

The same as Windows, plus one Steam setting: Proton has its own `version.dll` and needs to be told to use the one in
the game folder.

**With the manager:** download `grimoire-mods-linux-x64.tar.gz`, unpack it and start `grimoire-mods`:

```
tar xzf grimoire-mods-linux-x64.tar.gz
./grimoire-mods
```

Click **Install**. The manager then shows the launch option; it can set it for you while Steam is closed ("Set it
in Steam for me"), or you can copy it into Steam yourself. On the command line:
`./grimoire-mods install --set-launch-option` (with Steam closed).

**By hand:** copy `version.dll` from the loader zip into the game folder. Then in Steam open Grimoire >
**Properties** > **General** > **Launch Options** and enter:

```
WINEDLLOVERRIDES="version=n,b" %command%
```

**Music under Proton.** The game's music needs Microsoft's General MIDI instruments (`gm.dls`), which Windows has
and a Proton prefix doesn't, so under Proton the music is silent. On Linux the manager's **Install** also puts that
file into the game's Proton prefix (it downloads Microsoft's DirectX redistributable of April 2006 once, 54 MB, the
same file winetricks uses, checks it and unpacks `gm.dls` from it); the loader's music-fix then makes Wine load the
instruments. The prefix exists only after the game has run once under Proton: if Install says so, start the game
once, quit, and run `./grimoire-mods music` (or click **Install music instruments**). By hand, the same file comes
from `protontricks 650670 gmdls`. A `gm.dls` that is already there is left alone. Updating from a release before
1.7.0 with `grimoire-mods update` doesn't add it (the old manager does the update): run `./grimoire-mods music`
once afterwards.

The no-music workaround (`WINEDLLOVERRIDES="dmime,dmusic,...=d" %command%`) is no longer needed with the loader:
music-fix fixes the slow mouse it was for, and with it the music is off. If you still want it, put both into one
setting, separated by a semicolon:

```
WINEDLLOVERRIDES="dmime,dmusic,dmloader,dmsynth,dmband,dmstyle,dmcompos=d;version=n,b" %command%
```

The manager does this merge for you.

## GOG copies

The GOG version of Grimoire is the same game files as Steam's, so the mods work on it unchanged. The manager finds
a GOG copy by itself: on Windows through the registry entry GOG Galaxy and the GOG installer leave (and the usual
`GOG Games` and `GOG Galaxy\Games` folders); on Linux in Heroic (native or Flatpak) and Lutris, and in Wine
prefixes and bottles that hold a `GOG Games` or `GOG Galaxy` folder. If it doesn't find yours, click **Browse…** and
pick the folder with `Grimoire.exe`.

On Windows nothing else is needed. On Linux and in a Wine wrapper, Wine must be told to use the game folder's
`version.dll`. When the manager knows the game's Wine prefix (Heroic and Lutris name it), **Install** offers **Set
it in the bottle for me**, which adds the setting for `Grimoire.exe` only (backing up the prefix's registry file);
quit the launcher's game first. Otherwise, in the game's settings in Heroic or Lutris add the environment variable
`WINEDLLOVERRIDES` with the value `version=n,b`. The music instruments (`gm.dls`, see "Music under Proton") go into
the same prefix.

## macOS (CrossOver, Whisky, Wineskin)

**Not tested on a Mac.** Nobody working on grimoire-mods has one. The steps below follow how Wine works and were
checked with plain Wine on Linux, not in CrossOver, Whisky or Wineskin. If you try it, please report what happened
(see the end of this page), whether it worked or not.

Grimoire has no Mac version. On a Mac you run the Windows game in a Wine wrapper: you install the Windows Steam
into a bottle, and the game into that Steam. grimoire-mods then works as on Linux, with one difference: the
setting that makes Wine use the game folder's `version.dll` goes into the bottle, not into Steam. The Proton launch
option from the Linux section is for the Linux Steam client: don't set it in the bottle's Steam (it isn't expected
to work there, and may stop the game from starting).

The game folder is inside the bottle:

```
<bottle>/drive_c/Program Files (x86)/Steam/steamapps/common/Grimoire_Heralds_of_the_Winged_Exemplar
```

The usual bottle folders are (not checked on a Mac):

- CrossOver: `~/Library/Application Support/CrossOver/Bottles/<bottle name>`
- Whisky: `~/Library/Containers/com.isaacmarovitz.Whisky/Bottles/<bottle id>`
- Wineskin: `~/Applications/Wineskin/<name>.app/Contents/SharedSupport/prefix`

In a file dialog, press Cmd+Shift+G and paste the path to reach the hidden `Library` folder.

**With the manager:** the Mac manager is for Apple silicon (M1 and later) only. Download
`grimoire-mods-macos-arm64.tar.gz` and double-click it to unpack `grimoire-mods`. The app isn't signed by Apple, so
macOS blocks it the first time. Then either open **System Settings** > **Privacy & Security** and click **Open
Anyway**, or run this once in Terminal, in the folder that holds it:

```
xattr -d com.apple.quarantine grimoire-mods
./grimoire-mods
```

The manager looks for the game in CrossOver, Whisky and Wineskin bottles. If it doesn't find it, click **Browse…**
and pick the game folder. Quit the bottle's Steam (and every other program running in a bottle), then click
**Install** and **Set it in the bottle for me**. That adds the setting for `Grimoire.exe` only and backs up the
bottle's registry file first. **Install** also puts the music instruments (`gm.dls`, see "Music under Proton"
above) into the bottle. On the command line, use
`./grimoire-mods install --game "<game folder>" --set-launch-option`.

**By hand:** copy `version.dll` from the loader zip into the game folder. Then open the bottle's Wine configuration
(winecfg). Under **Libraries**, type `version` into "New override for library", click **Add**, then **Edit** and
choose **Native then Builtin**. To find the Wine configuration:

- CrossOver: select the bottle, then **Wine Configuration** in its control panels.
- Whisky: open the bottle, then **Wine Configuration** (in the bottle's configuration).
- Wineskin: open the wrapper app with **Advanced** (or the `Wineskin.app` inside it), then **Tools** >
  **Config Utility (winecfg)**.
- Plain Wine: `WINEPREFIX=<bottle> winecfg`.

These menu names are not checked against the wrappers and may differ in your version. Without this setting Wine
uses its own `version.dll`: the game runs as before, but no mod loads and there is no `mods` folder.

## Checking that it works

After the first start of the game there is a `mods` folder in the game folder with two files:

- `mods/grimoire-mods.toml`: your settings.
- `mods/loader.log`: what the loader did. It lists each mod as on or off, or says why it didn't load one. The two
  runs before are kept as `loader.1.log` and `loader.2.log`; older logs are deleted, and one run writes at most
  1 MB (since v1.10.0).

No `mods` folder after starting the game means the loader didn't run: check that `version.dll` is in the same
folder as `Grimoire.exe`, on Linux that the launch option is set, and on a Mac that the bottle's DLL override is
set.

## Settings

Each mod has a section in `mods/grimoire-mods.toml`. `enabled = true` or `false` switches the mod on or off; the
other lines are its settings. Change them while the game is closed. Delete the file to get the defaults back.

In the manager, **Setup** (top left) has the install and the launch option, and every mod below it has a page:
its on/off switch, and each setting with what it does, a list to pick from where a setting has fixed values (such
as fit-screen's `filter`), and **Reset to default** once changed. The search box finds a setting by any word of its
description. Changes are saved at once and apply the next time the game starts. On the command line:

```
grimoire-mods status                       # game build, loader, launch option (or bottle override), mods
grimoire-mods enable <mod>                 # or disable <mod>
grimoire-mods config <mod>                 # list a mod's settings
grimoire-mods config <mod> <key> <value>   # change one
```

## Updating

The manager checks for a new release each time it starts and asks before it changes anything. It then updates
itself and the loader in the game folder. Every download is checked against the release's `SHA256SUMS`; a file
that doesn't match is not used. On the command line:

```
grimoire-mods update --check   # only show what's new
grimoire-mods update           # update (asks first)
```

By hand: download the new loader zip and copy its `version.dll` over the old one. Your settings are kept.

Quit the game before updating: files can't be replaced while it runs.

## Uninstalling

**Items on inventory pages** (the character mod's pages past the game's 100 slots) live in your saves and only
the mod shows them. Before uninstalling, run `grimoire-mods pages-back` (or the manager's button) to move them back
into each save's free slots, as far as there is room; the manager warns you at uninstall if any are left.

**With the manager:** click **Uninstall**, or run `grimoire-mods uninstall`. It removes the loader and its log and
keeps your settings file, in case you come back. `grimoire-mods uninstall --purge` removes the settings too. On Linux
and macOS it also removes the `gm.dls` it put into the game's Wine prefix (unless it changed since).

**By hand:** delete `version.dll` from the game folder, and the `mods` folder if you don't want to keep your
settings.

On Linux, also remove the launch option in Steam (or leave it; it does nothing without the loader). On a Mac the
bottle's `version` override can stay too, or remove it in the bottle's Wine configuration.

## Translating the game's text

`grimoire-mods export-text` (or **Export game text** under Translate in the manager) writes the game's text, read
from your own copy, into UTF-8 gettext files (`.po`, one per text file of the game, the NPC dialogue in `npc/`) in
`mods/translation/export` in the game folder (`--output DIR` for another, empty folder): the text files, the NPC
dialogue in `npc/`, the topics NPCs answer to (`NPCWORDS.MLB.po`) and the labels built into the exe (`EXE.po`).
Each string has a fixed id, the English, and an empty translation to fill in with any PO editor (Poedit, Lokalize,
Weblate) or a text editor; strings the game uses as labels are marked "DO NOT TRANSLATE". A `README.txt` in that
folder explains the format and the line lengths. Translate in a copy outside the game folder: the next export
rewrites the export folder (it stops if a file there holds translations), and `uninstall --purge` clears `mods`.

To play a translation, put its `.po` files in `mods/translation/<language>/` (e.g. `mods/translation/Deutsch/`) and
pick the language on the **translation** mod's page (setting `language`). The game then shows the translated text,
messages wrapped again to their boxes, translated topic words and password answers accepted beside the English
ones; letters the game's fonts lack (accents, Cyrillic, Greek, Chinese, Japanese, Korean, Hebrew, Arabic ...) are
drawn in a font of Windows or of the Proton prefix (setting `font`, Georgia by default, with fallbacks for other
scripts). `grimoire-mods check-text FOLDER` shows what a translation folder changes, what is still untranslated and
which `[codes]` differ from the English, without starting the game; the loader log lists the same when it loads.

## Reporting a problem

`grimoire-mods report` (or **Save bug report** in the manager) writes one text file with the game build, the loader's
state, your mods and their settings, the game's own settings, your system (Windows or Linux version, the Proton version
for a Steam copy, processor and memory) and the logs of the last three runs, with your home folder name hidden.
**Copy bug report** puts the same text on the clipboard, to paste into a forum post or a chat. Attach or paste it
in an issue on [GitHub](https://github.com/jjanow/grimoire-mods/issues).

Since v3.11.0 the loader writes a crash into `mods\loader.log` before the game closes: a `CRASH:` block (what went
wrong, where, and which mod was running) or a `PANIC` line for an error inside a mod. The report picks these up
from the last three runs, so send it even when the game just vanished.
