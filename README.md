<p align="center"><img src="art/bodyguard-logo.png" width="520" alt="Persistent Bodyguard"></p>

<p align="center"><b>Bodyguards that stay with you in GTA VI: hired, posted and remembered across loads.</b></p>

---

## What it does

- **Hire up to 7 bodyguards** from 8 types (private security, coast guard, penthouse security, bouncers, Guardia,
  hitman, Valentina's bodyguard, female security). They follow you in formation, get into your car, fight anyone who
  attacks you or them, catch up after a teleport, and never turn on you.
- **Guard posts.** Stand somewhere, face the way you want, and post a guard there. Posted guards stand guard (arms
  crossed, or holding their weapon when armed), tell off anyone who walks up and fight them if they don't leave, move
  freely in a fight, then walk back to their spot.
- **Persistent.** Your bodyguards and posts come back every time you load the game. Guards already standing in the world
  are taken back instead of being spawned twice.
- **Orders by aiming.** Lock on to one of your guards and its orders appear above the game's own GREET and TAUNT:
  Stay, Follow, Holster or Arm, and Back to post.
- **One small menu** (F3), and every key can be changed.


## Requirements

- GTA VI (Xbox Series build 1.0.2.1) running on PC through **larp** (or another VIctory-based layer).
- **[ViceHook](https://github.com/0x000NULL/vicehook/releases/latest)**, installed in the layer's `mods` folder. For
  larp, also put ViceHook's loader (`xinput1_4.dll` from `bin\larp` in the ViceHook release) next to `larp.exe`.

## Install

1. Download `PersistentBodyguard-v1.0.2.zip` from [Releases](../../releases).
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

Menu rows: Hire a bodyguard · Model · Post a guard here · Remove nearest post · Dismiss all.

While locked on to one of your guards:

| Key | Order |
|---|---|
| **T** | Stay here |
| **G** | Follow me |
| **Y** | Holster / arm |
| **H** | Back to post (a posted guard you sent off) |

## Changing keys

Edit `PersistentBodyguards\PersistentBodyguards.ini` (written the first time the mod runs). Use a letter, a digit,
F1 to F12, or ENTER BKSP SPACE TAB ESC UP DOWN LEFT RIGHT INS DEL HOME END PGUP PGDN NUM0 to NUM9. The key caps on
screen follow what you set. If two actions share a key, both go back to their defaults.

F3 is the default because larp uses F7, F9 and F10, ViceMenu F4, Kerosene F4, F5, F8, F11 and F12, and Menyoo F6
and F7. Updating from v1.0.1 or older: your ini keeps F6; set `menu = F3` there to match.

## Files

| File | What's in it |
|---|---|
| `PersistentBodyguards\bodyguards.txt` | Your hired bodyguards |
| `PersistentBodyguards\guard-posts.txt` | Your guard posts (model, position, facing) |
| `PersistentBodyguards.log` | What the mod did, for bug reports |

## Known issues

- Loading a save from the pause menu crashed once during testing; this is being investigated. Saving and quitting,
  then starting the game again, is safe.
- Built for game build 1.0.2.1 only. On any other build the mod turns itself off.

## Credits

- Bodyguard behaviour is partly based on **Kerosene** by ACDevkit and contributors (MIT License; see `NOTICE.txt`).
- Runs on **[ViceHook](https://github.com/0x000NULL/vicehook)** (MIT License).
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
from it must stay under the GPL with its source and this credit. Parts adapted from Kerosene and gta6master keep their
MIT licenses (see `NOTICE.txt`).
