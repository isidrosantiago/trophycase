<img src="docs/logo.png" alt="Trophycase logo" width="96">

# Trophycase

An achievement tracker for GTA VI on VODKA: a pop-up when you unlock one, and a list in game of what you have
done and what is left.

**Status: early.** It keeps your progress and shows a pop-up for each unlock. Secret achievements stay hidden until you
unlock them. The pop-up, the list, the themes, the settings and the controller work in the running game, also next to
Steadyscope and Slopcast and with frame generation. The platinum and the Mythic achievement were not seen there yet, as
they need all 54.

## Install

For game version 1.0.2.1 only. On any other version the mod stays off.

1. Download the zip from this repository's releases and unzip it.
2. Close the game.
3. Put `trophycase.dll` in VODKA's `mods` folder, usually `%LOCALAPPDATA%\VODKA\mods`.
4. Start the game, load your save and press **F3**.

The game reports what you already have in the first minutes after the start, so the list fills by itself. To update,
replace the DLL with the game closed. To remove the mod, delete the DLL; your progress, settings and log are in
`mods/trophycase`, so delete that too if you do not want to keep them.

## Use

**F3** opens and closes the list, a panel at the right. It starts with what is closest to done; Left and Right change
the tab, Up, Down, PgUp, PgDn, Home and End scroll, Esc closes it too. The gear at the end of
the tabs has the settings. The game keeps running and does not get those keys while the list is open.

With a controller, hold **View** and press **Y** (on PlayStation, the touchpad and Triangle) to open and close it. The
D-pad moves and changes the tab, so do LB and RB, A selects and B closes. The game does not get those buttons while the
list is open, but still the sticks, triggers and all others. It does get the View pressed before Y, so the camera may
change. Every controller that works in VODKA works here.

The last line of the list shows the buttons of what you used last: the keyboard, an Xbox or a PlayStation controller. A
PlayStation one that Steam or DS4Windows turns into an Xbox one shows as Xbox.

## Notice: 4 names are not confirmed yet

The game reports an achievement by its number only, never its name. The names and goals here come from public guides,
not from Xbox. 50 of the 54 are matched to their numbers with the game's own data. These 4 are a good guess, and two of
them could be swapped:

| ID | Shown as |
|---|---|
| 32 | Hot Together |
| 38 | Sneakthief |
| 40 | A Classic Blitz Play |
| 48 | A secret one |

If one of them unlocks, note what you had just done. The mod marks these with `(name not confirmed)` in its log and
keeps a copy in `mods/trophycase/to-confirm.log`. If the name does not fit what you did, please report that line and
what you did. Your progress is kept by number, so a corrected name does not lose anything.

## Settings

Go to the gear with Left or Right, choose a line with Up or Down, and press Enter.

- **Theme:** Trophycase (black and white, all square), PlayStation (as on the PS5, with trophies from bronze to platinum) or Xbox (as in its guide, with
  Gamerscore). It changes at once, also for the pop-up.
  PlayStation has the platinum trophy, Vice Got a Price!, and Xbox its Mythic achievement, both for all 54. The game does
  not report them; the mod gives them when the 54 are done, also if that was before. Real ones it cannot give.
  The PlayStation and Xbox logos belong to Sony and Microsoft, who have nothing to do with this mod.
- **Key:** press Enter, then the new key: F1 to F24, a letter, a number, Insert or Delete. The game still gets a key that
  opens the list, so take one it does not use. VODKA uses F5 to F11, Steadyscope F12, and the
  menus of ViceHook and VISE F4 (VISE also Insert).

They are kept in `mods/trophycase/trophycase.ini`, which can be edited too. The controller buttons that open the list are
only there: `list_buttons = View+Y`, or others, or `none`.

## Pictures

The list and the pop-up show a picture for each achievement if there is one in `mods/trophycase/icons`, named by its
number: `50.png` (or `.jpg`) for Ten Pin. Square ones fit best; of others the middle is used. Without a file there is a
plain cup, and secrets show a lock until unlocked.

The mod does not come with pictures: the official ones belong to Rockstar Games. Do not add them to this repository or
to a release.

## Build

Needs [Rust](https://rustup.rs) on Windows, and a resource compiler for the DLL's version details: `rc` from the
Windows SDK, or `windres` from MinGW with Rust's GNU toolchain.

Build it with `cargo build --release` and put `target/release/trophycase.dll` in VODKA's `mods` folder. The log
and your progress are in `mods/trophycase`. `cargo test -- --ignored` checks the addresses against the game
image in VODKA's cache.

## Privacy and license

Local only: it sends nothing to Xbox Live and never touches the game's saves.

Free software under the GNU General Public License, version 3 or later; see [LICENSE](LICENSE).

Unofficial, for single player. Not made or endorsed by Rockstar Games, Microsoft, Sony or the VODKA
team.
