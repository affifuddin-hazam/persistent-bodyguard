<p align="center"><img src="art/bodyguard-logo.png" width="520" alt="Persistent Bodyguard"></p>

<p align="center"><b>Bodyguards that stay with you in GTA VI: hired, posted and remembered across loads.</b></p>

---

## What it does

- **Hire up to 7 bodyguards** from 32 types: security, police, gangs, bikers, mafia, cartel and more. They follow you,
  walk to your car and get in, fight anyone who attacks you or them, and never turn on you. If your car is full or
  they fall far behind, they get a car like yours and drive after you.
- **Guard posts.** Stand somewhere, face the way you want, and post a guard there. Posted guards stand guard (arms
  crossed, or holding their weapon when armed), tell off anyone who walks up and fight them if they don't leave, move
  freely in a fight, then walk back to their spot.
- **Persistent.** Your bodyguards and posts come back every time you load the game. Guards already standing in the world
  are taken back instead of being spawned twice.
- **Orders in the game's own menu.** Lock on to one of your guards and the game's menu reads STAY / FOLLOW and
  HOLSTER / ARM instead of GREET and TAUNT.
- **Mark and take down.** With bodyguards hired, lock on to anyone else: MARK adds them to a list (a pink marker on the map), TAKEDOWN sends
  your guards after them, or after everyone you marked. On most people both are lines of the game's own menu.
- **Loadouts.** Lock on to a guard and press LOADOUT to pick its weapons in the game's own list: one of the game's
  weapon sets or any weapon by class. Each guard keeps its own, also after a reload.
- **Car orders.** Aim at a car for ORDERS: **STEAL IT** (a guard takes it and brings it to you), **DRIVE ME TO THE
  WAYPOINT** (a guard drives, you ride; FASTER, SLOWER, STOP and NEW WAYPOINT while you ride) and **FOLLOW ME IN THIS
  CAR** (one guard drives it after you).
- **Map dots.** Every guard has a small blue dot on the map and minimap.
- **Guard options** in the menu: any weapon for your guards, godmode, and friendly fire (off: you can't hurt your
  guards, even when aim assist locks on to one).
- **Lucia and Jason** are always on your side: guards never attack them and they can't be marked.
- **One small menu** (F3), and every key can be changed.


## Screenshots

<p align="center">
  <img src="art/shot-car-orders.jpg" width="720" alt="ORDERS on a car: STEAL IT, DRIVE ME TO THE WAYPOINT, FOLLOW ME IN THIS CAR"><br>
  <img src="art/shot-loadout.jpg" width="720" alt="A guard's LOADOUT in the game's own list"><br>
  <img src="art/shot-follow-car.jpg" width="720" alt="A guard following on a police bike"><br>
  <img src="art/shot-orders.jpg" width="720" alt="Orders in the game's own menu: STAY and HOLSTER on a guard"><br>
  <img src="art/shot-partners.jpg" width="720" alt="A guard covering Lucia and Jason"><br>
  <img src="art/shot-guard.jpg" width="400" alt="A bodyguard with a rifle">
  <img src="art/shot-mark-takedown.png" width="200" alt="MARK and TAKEDOWN above the game's own lines">
</p>

## Requirements

- GTA VI (Xbox Series build 1.0.2.1) running on PC through **VODKA** or **larp** (VIctory-based layers). v1.2.0 was
  tested on VODKA 0.8.1.
- **[ViceHook](https://github.com/0x000NULL/vicehook/releases/latest) 0.10 or newer**, installed in the layer's `mods` folder. For
  larp, also put ViceHook's loader (`xinput1_4.dll` from `bin\larp` in the ViceHook release) next to `larp.exe`.

## Install

1. Download `PersistentBodyguard-v1.2.0.zip` from [Releases](../../releases).
2. Copy what's in its `mods` folder (`PersistentBodyguards.asi` and the `PersistentBodyguards` folder) into your
   layer's `mods` folder, next to `ViceHook.dll`.
3. Start the game. A small banner shows top left when the mod has loaded.

## Controls

| Key | What it does |
|---|---|
| **F3** | Open / close the menu |
| **Up / Down** | Move in the menu |
| **Left / Right** | Change the bodyguard model |
| **Enter** | Choose |
| **Backspace** | Close |

Menu rows: Hire a bodyguard · Model · Weapon · Godmode · Friendly fire · Post a guard here · Remove nearest post ·
Dismiss all. Left / Right changes the model, weapon or setting on its row.

While locked on to one of your guards, use the game's own menu lines (STAY / FOLLOW, HOLSTER / ARM, LOADOUT on F,
POST on C for a posted guard you sent off), or:

| Key | Order |
|---|---|
| **T** | Stay here |
| **G** | Follow me |
| **Y** | Holster / arm |
| **H** | Back to post (a posted guard you sent off) |

While locked on to anyone else (a bodyguard following you):

| Key | What it does |
|---|---|
| **F** (game line) or **O** | Mark / unmark them |
| **C** (game line) or **U** | Take them down; on someone marked, take down everyone marked |
| **U** (aiming at nobody) | Take down everyone marked |

On bartenders, shop staff and other people with menu lines of their own, MARK and TAKEDOWN are added to their lines.

### Car orders

With a bodyguard along, aim at a car: the game's prompt **ORDERS** shows (on someone sitting in it, ORDERS is a line of
the game's menu on F). It opens a list:

| Row | What happens |
|---|---|
| **STEAL IT** | The nearest guard pulls the driver out, or gets into a parked car the game's way. If you are far, it drives the car to you. It gets out and leaves the driver's door open for you. |
| **DRIVE ME TO THE WAYPOINT** | A guard takes the wheel. Press F near the car to get in as a passenger. With a waypoint set it drives you there carefully. |
| **FOLLOW ME IN THIS CAR** | One guard drives that car after you, on foot or driving. The rest stay with you. |

While a guard drives you, the prompt **DRIVER** opens FASTER, SLOWER, STOP / GO ON and NEW WAYPOINT. On the follow car
and on its driver, **GET OUT** (GET OFF on a bike) brings that guard back on foot.

## Changing keys

Edit `PersistentBodyguards\PersistentBodyguards.ini` (written the first time the mod runs). Use a letter, a digit,
F1 to F12, or ENTER BKSP SPACE TAB ESC UP DOWN LEFT RIGHT INS DEL HOME END PGUP PGDN NUM0 to NUM9. The key caps on
screen follow what you set. If two actions share a key, both go back to their defaults.

F3 is the default because larp uses F7, F9 and F10, ViceMenu F4, Kerosene F4, F5, F8, F11 and F12, and Menyoo F6
and F7. Updating from v1.0.1 or older: your ini keeps F6; set `menu = F3` there to match.

## Files

| File | What's in it |
|---|---|
| `PersistentBodyguards\bodyguards.txt` | Your hired bodyguards and each one's own weapon |
| `PersistentBodyguards\guard-posts.txt` | Your guard posts (model, position, facing, weapon) |
| `PersistentBodyguards\options.txt` | Guard weapon, godmode and friendly fire |
| `PersistentBodyguards.log` | What the mod did, for bug reports |

## Known issues

- Loading a save from the pause menu crashed once during testing; this is being investigated. Saving and quitting,
  then starting the game again, is safe.
- Built for game build 1.0.2.1 only. On any other build the mod turns itself off.
- With a controller, the TAKEDOWN menu line doesn't work yet; use U.
- MARK and TAKEDOWN can't sit next to each other in the game's menu: the game sorts its lines by type.
- Right after reloading the mod in game (Insert), a bartender's own lines may be replaced until you walk away and
  come back. Starting the game normally is not affected.
- The game picks the keys of its own prompts (ORDERS, DRIVER); the key shows on the prompt.
- A guard's weapon set only adds weapons: the guard may keep holding the gun it had. Picking a weapon works fully.
- Lines are greyed while the person is talking to you; they still work.
- The F3 menu and the short messages are still drawn by the mod, not the game.

## Credits

- Bodyguard behaviour is partly based on **Kerosene** by ACDevkit and contributors (MIT License; see `NOTICE.txt`).
- Runs on **[ViceHook](https://github.com/0x000NULL/vicehook)** (MIT License).
- The game text and menu-line hooks, the game's prompts and its list menu are adapted from
  **[VISE](https://github.com/letilav0/VISE)** by letilav0 (MIT License; see `NOTICE.txt`).
- Lettering: **Barlow Condensed** (SIL Open Font License).
- Menu sounds from Freesound, both CC0: "Click 01_Minimal UI Sounds" by cabled_mess and "sfx_rpg_ui_confirm" by
  MATUSTRM.

## Build from source

Needs Rust (the version in `rust-toolchain.toml` is installed by rustup on first build) and Visual Studio 2022's
C++ build tools.

1. Open an "x64 Native Tools Command Prompt for VS 2022" in this folder (or set `VCVARS` to your `vcvars64.bat`).
2. Run `build.cmd`. It writes `target\release\PersistentBodyguards.asi`.
3. Copy it, and the `data\PersistentBodyguards` folder, into your layer's `mods` folder next to `ViceHook.dll`.

`cargo test --release` runs the unit tests (no game needed).

## License

Copyright (c) 2026 Apiz Pudin. Persistent Bodyguard is free software under the
[GNU General Public License v3.0](LICENSE): you can use, change and share it, and anything you share that is built
from it must stay under the GPL with its source and this credit. Parts adapted from Kerosene, gta6master and VISE keep
their MIT licenses (see `NOTICE.txt`).
