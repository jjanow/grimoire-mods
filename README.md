# grimoire-mods

A mod loader and mods for **Grimoire: Heralds of the Winged Exemplar** (Golden Era Games, Steam app 650670), for
Windows and for Linux (Proton).

Status: **in development.** Nothing is ready to install yet.

## What is planned

- **Loader**: a small proxy DLL dropped next to `Grimoire.exe`. It loads mods from a `mods/` folder and checks that
  the game build matches before it patches anything. It doesn't change any game file on disk.
- **First mods**:
  - **Music/mouse fix**: makes the game playable under Proton/Wine (see below).
  - **Skip intro**: removes the splash screen shown at every launch.
  - **Inventory and UI fixes**, starting with the long row of icons you have to scroll through to find an action.
  - More quality-of-life fixes, picked from what players have asked for over the years.

## Installing, and the manager app

[docs/install.md](docs/install.md) covers installing on Windows and on Linux / Steam Deck (Proton), updating and
uninstalling. In short: copy `version.dll` into the game folder; on Linux also set one launch option in Steam.

The **manager** (`grimoire-mods`, for Windows x64 and Linux x64, on the Releases page) does this for you. It finds
the game in your Steam libraries, installs and uninstalls the loader (keeping your settings), switches mods and
changes their settings, sets the Proton launch option, and checks for a new release each time it starts. Updates
are verified against the release's `SHA256SUMS` before anything is replaced. Every action also works from the
command line (`grimoire-mods --help`), for example `grimoire-mods update --check`.

## Known issue: mouse and menus crawl under Proton/Wine

On Linux (Proton) the mouse lags seconds to minutes behind, and the game can't be quit normally.
The cause isn't the mouse or the GPU. Every frame, the game asks DirectMusic whether its music is still playing.
Under Wine's built-in DirectMusic the game takes the "not playing" branch every time, so it restarts the track and
then sleeps 200 ms. That leaves about four frames a second, each handling one queued mouse move.

**Workaround until the fix mod exists (no music, sound effects still work):** in Steam, open the game's
Properties → General → Launch Options and enter

```
WINEDLLOVERRIDES="dmime,dmusic,dmloader,dmsynth,dmband,dmstyle,dmcompos=d" %command%
```

## Supported build

Only the current Steam build is targeted: `Grimoire.exe` version 3.0.0.0-R, sha256
`85889efb06fe23671e9abccc746686bea69023e012fbb68746d1019366e516e8` (Steam build 4388404). The loader refuses to
patch any other build.

## What this repo doesn't contain

No game files, extracted assets or game text. Tools read them from your own install.

## License

MIT, see [LICENSE](LICENSE).
