grimoire-mods loader
====================

A mod loader for Grimoire: Heralds of the Winged Exemplar (Steam).

Install
-------
1. In Steam, right-click the game > Manage > Browse local files. That opens the
   folder with Grimoire.exe.
2. Copy version.dll from this zip into that folder.
3. Linux / Steam Deck (Proton) only: in Steam, open the game's Properties >
   General > Launch Options and enter
       WINEDLLOVERRIDES="version=n,b" %command%
   Windows needs no launch option.
4. Mac (CrossOver, Whisky, Wineskin) only: the launch option doesn't work
   there. Instead open the bottle's Wine configuration (winecfg), and on the
   Libraries tab add "version" and set it to "Native then Builtin".
   Not tested on a Mac; see install.md (link below) for details.

On the first start the loader creates a "mods" folder next to Grimoire.exe with
your settings (mods\grimoire-mods.toml) and a log (mods\loader.log).

grimoire-mods.toml in this zip is a copy of the default settings, for reference.
You don't need to copy it anywhere.

Settings
--------
Edit mods\grimoire-mods.toml with any text editor while the game is closed.
Each mod has its own section; "enabled = true" or "false" switches it on or off.
Delete the file to get the defaults back.

Uninstall
---------
Delete version.dll from the game folder, and the "mods" folder if you don't
want to keep your settings. On Linux, also remove the launch option (on a
Mac, the bottle's "version" override); both do nothing without the loader.

The grimoire-mods manager app does all of this for you, and updates the loader.
Full instructions: https://github.com/jjanow/grimoire-mods/blob/main/docs/install.md
