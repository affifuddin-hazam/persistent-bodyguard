# Changelog

## v1.1.1

- MARK and TAKEDOWN stay lines of the game's own menu while you hold a weapon (v1.1.0 drew them on the overlay then).

## v1.1.0

- Guard orders use the game's own aim menu: locked on to a guard, GREET and TAUNT read STAY / FOLLOW and
  HOLSTER / ARM.
- MARK and TAKEDOWN: mark people (pink map marker), then send your guards after one or all of them. On most people
  they are lines of the game's own menu (F and C); on shop staff and bartenders they sit above their own lines.
- New menu rows: any weapon for your guards, godmode, and friendly fire (saved in `options.txt`).
- 32 guard models, up from 8, among them police, gangs, bikers, mafia and cartel.
- Guards walk to your car and get in instead of appearing in their seats. When your car is full or they fall far
  behind, they get a car like yours and drive after you.
- Lucia and Jason are always allies: guards never attack them.
- Protected people (shop staff and the like) can be taken down, and takedown targets no longer stay alive wounded.
- Clearer messages ("Guard staying here", "Marked. Targets: 2").
- Needs ViceHook 0.10 or newer.

## v1.0.2

- Open source under the GPL-3.0: the full source is in this repository (see README, "Build from source").
- The menu opens with F3 by default (F6 clashed with Menyoo). An existing `PersistentBodyguards.ini` keeps its key.
- Every bodyguard fights now: before, each attacker got one guard and the others stood still.
- A posted guard you tell to stay somewhere else stays there; it no longer disappears and comes back on its post.

## v1.0.1

- The order prompts (Stay/Follow, Holster/Arm, Back to post) now line up with the game's own GREET and TAUNT at any
  window size or screen shape. They were off by about 26 px in fullscreen 16:9.

## v1.0.0

- First release.
