# Changelog

## v1.2.0

- Everything new uses the game's own UI: its aim-menu lines, its list menu (the one a fridge opens) and its "Press"
  prompts.
- LOADOUT: lock on to a guard and press F (a line of the game's menu) to pick that guard's weapons: Default (the menu's
  weapon), one of the game's four weapon sets, or any weapon by class. Each guard keeps its own, saved across loads.
- Car orders: aim at a car with guards along for ORDERS.
  - STEAL IT: a guard pulls the driver out (or gets into a parked car the game's way) and brings the car to you if you
    are far, then opens the door for you.
  - DRIVE ME TO THE WAYPOINT: a guard takes the wheel, you get in as a passenger, and it drives you there carefully.
    While it drives, the DRIVER prompt gives FASTER, SLOWER, STOP / GO ON and NEW WAYPOINT.
  - FOLLOW ME IN THIS CAR: one guard drives that car after you, on foot or driving; the rest stay with you. GET OUT
    (GET OFF on a bike) on its driver or the car ends it.
  - On someone sitting in a car, ORDERS and TAKEDOWN are their lines of the game's menu.
- A small blue dot on the map and minimap for each guard.
- MARK and TAKEDOWN on bartenders and shop staff are added to their own menu lines instead of drawn above them.
- POST (C) is a game line on a posted guard you sent off.
- Fixed: Lucia and the guards could still fight each other; any such fight is now stopped at once.
- Fixed: guards no longer get MARK or TAKEDOWN lines.

## v1.1.2

- Friendly fire off now really protects your guards from you: a guard your aim is on (aim assist too) can't be hurt
  while you aim at it, and for a moment after.
- MARK only shows when you have bodyguards, and never on Jason or Lucia when they're with you as a companion (they
  were only recognised by their usual model before).
- On a guard you greeted, the game's GOODBYE line reads STAY / FOLLOW too (looked up by its likely names; if the game
  names it differently, GOODBYE stays as it is).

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
