//! Bodyguards and guard posts. Ported from Kerosene 0.9.2
//! (`src/npc.cpp`, `src/bodyguards.cpp`; MIT License, Copyright (c) 2026 ACDevkit and the Kerosene contributors):
//! the natives and their neutral task arguments are its, the bodyguard is a small part of its watchdog (one
//! relationship group with you, your ped group, stand-and-fight combat settings).

use std::time::{Duration, Instant};

use super::natives::{self, Guid, Vec3, native};
use super::{exists, player};
use crate::vh;

/// The most bodyguards at once (Kerosene's: one per formation slot).
pub(super) const MOST_GUARDS: usize = 7;

/// Kerosene's combat settings for "stand and fight" (build 1.0.2.1 ids, `src/builds/b1794606036.h`).
const PROFESSIONAL: i32 = 2;

/// The game's cheat loadouts, in the order of Basic, Gunslinger, Heavy, Stealth.
const WEAPON_SETS: [&str; 4] =
    ["LOADOUT_CHEAT_BASIC_WEAPONS", "LOADOUT_CHEAT_GUNSLINGER_WEAPONS", "LOADOUT_CHEAT_HEAVY_WEAPONS", "LOADOUT_CHEAT_STEALTH_WEAPONS"];

pub(super) fn joaat(text: &str) -> u32 {
    let mut h: u32 = 0;
    for b in text.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// Makes a ped of `model` at `at`, facing `heading`, through ViceHook's `spawnPed` (it waits for the game's async
/// create). Loaded first, let go after; the ped is made the script's so it stays.
pub(super) fn spawn(model: u64, at: Vec3, heading: f32) -> Result<Guid, String> {
    let hook = vh::get().ok_or("ViceHook is not there")?;
    let spawn = hook.spawn_ped.ok_or("This ViceHook cannot spawn peds")?;
    let valid: bool = native!(natives::IS_MODEL_VALID, model);
    let is_ped: bool = native!(natives::IS_MODEL_A_PED, model);
    if !valid || !is_ped {
        return Err("Not a ped in this game".into());
    }
    let () = native!(natives::REQUEST_MODEL, model);
    for _ in 0..200 {
        let loaded: bool = native!(natives::HAS_MODEL_LOADED, model);
        if loaded {
            break;
        }
        (hook.wait)(0);
    }
    let mut out = [0u64; 2];
    let made = spawn(model, vh::Vector3::new(at.x, at.y, at.z), heading, &mut out) != 0;
    let () = native!(natives::RELEASE_MODEL, model);
    let ped = Guid { low: out[0], high: out[1] };
    tracing::info!(model = format_args!("{model:#018x}"), made, "mod menu: ped spawn");
    if !made || ped.some().is_none() {
        return Err("The game didn't make the guard".into());
    }
    let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, ped, true, true);
    // A ped from spawnPed starts hidden (Kerosene's createPed shows each one): shown.
    let () = native!(natives::SET_ENTITY_VISIBLE, ped, true);
    Ok(ped)
}

/// Keeps the task given next from being cancelled by the ped's own reactions.
fn hold(npc: Guid) {
    let () = native!(natives::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, npc, true);
    let () = native!(natives::SET_PED_KEEP_TASK, npc, true);
}

/// The weapon classes the menu's Weapon row offers, in the weapons list's order (after DEFAULT: the loadout only).
/// tools/ui_art.py draws the row's names from the same classes in the same order.
pub(super) const WEAPON_CLASSES: [&str; 11] = [
    "Pistols",
    "Revolvers",
    "SMGs",
    "Shotguns",
    "Assault rifles",
    "Tactical rifles",
    "Sniper rifles",
    "Machine guns",
    "Launchers",
    "Special",
    "Melee",
];

/// The Weapon row's choices: (name, key), DEFAULT (key 0) first.
pub(super) fn weapon_choices() -> Vec<(&'static str, u32)> {
    let mut all = vec![("Default", 0)];
    for name in WEAPON_CLASSES {
        if let Some(class) = crate::menu::catalog::WEAPONS.iter().find(|c| c.name == name) {
            all.extend(class.names.iter().copied().zip(class.keys.iter().copied()));
        }
    }
    all
}

/// The menu's friendly fire (you and your guards can hurt each other), for [`make_ours`] and `sides`.
static FRIENDLY_FIRE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn friendly_fire() -> bool {
    FRIENDLY_FIRE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The menu's weapon (0: none), for [`arm`].
static CHOSEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Guards with their own weapon from the LOADOUT list (2026-12-21): ped -> weapon (0: its weapon set only). The others
/// follow the menu's Weapon row.
static OWN: std::sync::Mutex<Vec<(Guid, u32)>> = std::sync::Mutex::new(Vec::new());

fn own_weapon(p: Guid) -> Option<u32> {
    OWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(q, _)| *q == p).map(|(_, w)| *w)
}

fn set_own(p: Guid, own: Option<u32>) {
    let mut all = OWN.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(q, _)| *q != p);
    if let Some(w) = own {
        all.push((p, w));
    }
}

/// The weapon `p` is handed: its own, else the menu's (0: none).
fn chosen_for(p: Guid) -> u32 {
    own_weapon(p).unwrap_or_else(|| CHOSEN.load(std::sync::atomic::Ordering::Relaxed))
}

/// The weapon sets offered by the LOADOUT list, by name (WEAPON_SETS' order).
pub(super) const WEAPON_SET_NAMES: [&str; 4] = ["Basic", "Gunslinger", "Heavy", "Stealth"];

/// A pick in a guard's LOADOUT list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Loadout {
    /// The menu's Weapon row, as every guard.
    Default,
    /// One of the game's weapon sets (index in WEAPON_SETS), no other weapon handed.
    Set(usize),
    /// This weapon.
    Weapon(u32),
}

/// The menu's guard options (2026-12-16, GitHub issue #1): the weapon every guard is handed (0: the loadout only),
/// and godmode. Saved in `PersistentBodyguards\options.txt`.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Options {
    pub(super) weapon: u32,
    pub(super) godmode: bool,
    pub(super) friendly_fire: bool,
}

fn options_file() -> std::path::PathBuf {
    crate::data_dir().join("options.txt")
}

pub(super) fn load_options() -> Options {
    let text = std::fs::read_to_string(options_file()).unwrap_or_default();
    let mut o = Options::default();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        match (w.next(), w.next()) {
            (Some("weapon"), Some(v)) => o.weapon = u32::from_str_radix(v.trim_start_matches("0x"), 16).unwrap_or(0),
            (Some("godmode"), Some(v)) => o.godmode = v == "1",
            (Some("friendly_fire"), Some(v)) => o.friendly_fire = v == "1",
            _ => {}
        }
    }
    o
}

fn save_options(o: Options) {
    let text = format!(
        "weapon {:#010x}\ngodmode {}\nfriendly_fire {}\n",
        o.weapon,
        u8::from(o.godmode),
        u8::from(o.friendly_fire)
    );
    if let Err(e) = std::fs::write(options_file(), text) {
        tracing::warn!(%e, "persistent bodyguards: options not saved");
    }
}

pub(super) fn give_weapon_set(ped: Guid, set: usize) {
    let set = WEAPON_SETS[set.min(WEAPON_SETS.len() - 1)];
    let () = native!(natives::GIVE_WEAPON_COLLECTION_TO_PED, ped, joaat(set), joaat("loadout"));
}

/// Kerosene's "stand and fight" combat attributes for build 1.0.2.1: on, then off.
const FIGHT_ON: [i32; 13] = [7, 43, 38, 42, 48, 50, 54, 23, 115, 75, 61, 127, 113];
const FIGHT_OFF: [i32; 20] = [8, 15, 16, 17, 19, 25, 64, 65, 76, 78, 80, 90, 96, 102, 122, 123, 124, 144, 145, 13];
/// Its combat floats: last-man flee, bullet reaction, stumble, disarm, minimum distance, start stand-and-fire
/// distance, most shooting distance, charge times.
const FIGHT_FLOATS: [(i32, f32); 9] =
    [(8, 0.0), (7, 0.0), (69, 0.0), (12, 0.0), (44, 0.0), (55, 250.0), (30, 100.0), (61, 100_000.0), (62, 100_000.0)];
const STATIONARY: i32 = 0;
const WILL_ADVANCE: i32 = 2;
const USE_COVER: i32 = 102;
const VERY_FAR: i32 = 3;
const NEVER_LOSE_TARGET: i32 = 1;
/// Relationship levels (0..=5 in 1.0.2.1, as horizonteam2026-dev/persistent-bodyguard-vn reads them): companion.
const REL_COMPANION: i32 = 0;
/// The name the guards' own relationship group is made under.
const GUARD_GROUP_NAME: &str = "PB_BODYGUARDS";
/// A TAKEDOWN target is fought until down, gone or this far from you.
const TAKEDOWN_RANGE: f32 = 120.0;
/// A guard further than this from a TAKEDOWN target runs after it, until within [`CHASE_TO`].
const CHASE_FROM: f32 = 22.0;
const CHASE_TO: f32 = 12.0;
/// Their health (Kerosene's "Tough").
const GUARD_HEALTH: i32 = 400;
/// A ped at or under this health is down (peds are left at 6-10 health, not flagged dead).
const DOWN_HEALTH: i32 = 20;
/// Threats looked for within this of you; a guard further than [`CATCH_UP`] is put back beside you.
const THREAT_RADIUS: f32 = 70.0;
const CATCH_UP: f32 = 30.0;
/// A foe calm for this long is forgotten.
const FORGET: Duration = Duration::from_secs(8);
/// The pose a staying guard stands in: the scenario "Arms Crossed (Female, Male) #1" (Kerosene's scenario list).
const ARMS_CROSSED: u32 = 0x03F4_C5C7;
// The Fleeca bank guard's own scenario is 0xCE7F7450 (read off the Key Lento guard, 2026-12-09), but like every
// scenario it puts the weapon away, so an armed guard stands still with its weapon instead.
/// A post's guard is made when you come within this of it, and let go beyond [`POST_LEAVE`].
const POST_NEAR: f32 = 120.0;
const POST_LEAVE: f32 = 250.0;

/// Stands `p` still on guard (snapped into it, no intro): the police guard pose armed, arms crossed when not.
fn stand_guard(p: Guid, armed: bool) {
    let before: bool = native!(natives::IS_PED_ARMED, p, 6i32);
    let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, p, false, false);
    // Weapon in hand or away first, always (2026-12-09: a holstered guard kept the gun it drew in the fight).
    arm(p, armed);
    if armed {
        // A scenario puts the weapon away (Arm while staying showed nothing in hand, the bank guard's pose too):
        // armed, it stands still holding its weapon instead.
        let () = native!(natives::TASK_STAND_STILL, p, -1i32);
    } else {
        let () = native!(natives::TASK_START_SCENARIO_IN_PLACE_HASH, p, ARMS_CROSSED, -1i32, false, 0u32, -1.0f32, false);
    }
    let after: bool = native!(natives::IS_PED_ARMED, p, 6i32);
    tracing::info!(armed, before, after, "mod menu: bodyguard: stands guard");
}

/// A guard post: where a guard always stands (`PersistentBodyguards\guard-posts.txt`: model x y z heading weapon-set).
#[derive(Clone, Copy)]
struct Post {
    model: u64,
    at: Vec3,
    heading: f32,
    weapons: usize,
    /// Its own weapon from the LOADOUT list (2026-12-21); None: the menu's Weapon row.
    own: Option<u32>,
}

/// An own weapon as saved: `-` for none, else hex.
fn own_text(own: Option<u32>) -> String {
    own.map_or_else(|| "-".into(), |w| format!("{w:#010x}"))
}

fn own_parse(w: Option<&&str>) -> Option<u32> {
    w.filter(|x| **x != "-").and_then(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok())
}

fn posts_file() -> std::path::PathBuf {
    crate::data_dir().join("guard-posts.txt")
}

fn load_posts() -> Vec<Post> {
    std::fs::read_to_string(posts_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let f = |i: usize| w.get(i)?.parse::<f32>().ok();
            Some(Post {
                model: u64::from_str_radix(w.first()?.trim_start_matches("0x"), 16).ok()?,
                at: Vec3::new(f(1)?, f(2)?, f(3)?),
                heading: f(4)?,
                weapons: w.get(5).and_then(|x| x.parse().ok()).unwrap_or(1),
                own: own_parse(w.get(6)),
            })
        })
        .collect()
}

fn save_posts(posts: &[Post]) {
    let text: String = posts
        .iter()
        .map(|p| {
            format!("{:#018x} {:.2} {:.2} {:.2} {:.3} {} {}\n", p.model, p.at.x, p.at.y, p.at.z, p.heading, p.weapons, own_text(p.own))
        })
        .collect();
    let path = posts_file();
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
    let _ = std::fs::write(path, text);
}

/// Formation slots around you: x right, y forward (metres).
const SLOTS: [(f32, f32); MOST_GUARDS] = [(-1.4, -1.2), (1.4, -1.2), (-2.4, -2.6), (2.4, -2.6), (0.0, -3.0), (-3.4, -0.2), (3.4, -0.2)];

pub(super) fn coords(e: Guid) -> Vec3 {
    native!(natives::GET_ENTITY_COORDS, e, true)
}
fn offset(e: Guid, x: f32, y: f32) -> Vec3 {
    native!(natives::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS, e, Vec3::new(x, y, 0.0))
}
fn speed(e: Guid) -> f32 {
    native!(natives::GET_ENTITY_SPEED, e)
}
fn vehicle(p: Guid) -> Option<Guid> {
    let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, p, false);
    v.some()
}
/// The two story protagonists' models (player_story000_00 Lucia, _01 Jason; Menyoo's ped list).
const PARTNERS: [u64; 2] = [0x6B13_B6B4_3F95_9856, 0xFBF1_DAE4_1545_B75D];

/// Lucia or Jason (whoever you aren't): never a foe, a mark or a takedown target (2026-12-16: guards attacked Lucia,
/// and she killed one).
pub(super) fn is_partner(p: Guid) -> bool {
    let model: u64 = native!(natives::GET_ENTITY_MODEL, p);
    PARTNERS.contains(&model)
}

/// A takedown target that is down but not dead (wounded on the ground: 2026-12-16 "shot, just not completely
/// lifeless") is finished: health to 0.
fn finish(p: Guid) {
    if !exists(p) {
        return;
    }
    let dead: bool = native!(natives::IS_ENTITY_DEAD, p);
    if dead {
        return;
    }
    let () = native!(natives::SET_ENTITY_HEALTH, p, 0i32, Guid::default(), false, 0i32);
    let now_dead: bool = native!(natives::IS_ENTITY_DEAD, p);
    tracing::info!(now_dead, "mod menu: bodyguards: takedown target finished");
}

pub(super) fn down(p: Guid) -> bool {
    if !exists(p) {
        return true;
    }
    let dead: bool = native!(natives::IS_ENTITY_DEAD, p);
    let health: i32 = native!(natives::GET_ENTITY_HEALTH, p);
    dead || health <= DOWN_HEALTH
}
fn in_combat(p: Guid, with: Guid) -> bool {
    native!(natives::IS_PED_IN_COMBAT, p, with)
}

/// Whether `n` bytes at `at` can be read.
fn readable(at: u64, n: usize) -> bool {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery};
    if at < 0x10000 || at.checked_add(n as u64).is_none() {
        return false;
    }
    let mut page = at & !0xFFF;
    while page < at + n as u64 {
        // SAFETY: a query about our own address space.
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        let got = unsafe { VirtualQuery(page as *const _, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
        if got == 0 || info.State != MEM_COMMIT || info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0 || info.Protect & 0xEE == 0 {
            return false;
        }
        page += 0x1000;
    }
    true
}

/// The peds the game knows are around `me` (GET_PED_NEARBY_PEDS writes a pointer to its own array: {type, ?,
/// count, ?, element type, then 16-byte references}; Kerosene's reading, seen in game 2026-12-02).
pub(super) fn nearby_peds(me: Guid) -> Vec<Guid> {
    let mut buf = [0u64; 8];
    let () = native!(natives::GET_PED_NEARBY_PEDS, me, buf.as_mut_ptr(), -1i32);
    let array = buf[0];
    if !readable(array, 0x30) {
        return Vec::new();
    }
    // SAFETY: checked readable just above.
    let count = unsafe { *((array + 16) as *const u64) };
    if count == 0 || count > 512 || !readable(array + 0x28, count as usize * 16) {
        return Vec::new();
    }
    (0..count)
        .map(|i| {
            // SAFETY: inside the range checked above.
            let at = (array + 0x28 + i * 16) as *const u64;
            unsafe { Guid { low: *at, high: *at.add(1) } }
        })
        .filter(|g| g.some().is_some())
        .collect()
}

/// One bodyguard and what it is doing.
struct Guard {
    ped: Guid,
    /// Who it was told to fight.
    target: Option<Guid>,
    /// The pace of its follow task (1 walk, 2 run, 3 sprint); 0: none.
    pace: u8,
    tasked: Option<Instant>,
    stuck: Option<Instant>,
    leashed: Option<Instant>,
    last_distance: f32,
    ride: Option<Guid>,
    seat_since: Option<Instant>,
    exit_since: Option<Instant>,
    dead_at: Option<Instant>,
    /// Checks in a row the game said it was fighting you.
    fighting_you: u8,
    /// Told to stay (aim at it, T): stands where it is, still fights.
    stay: bool,
    /// The guard post it stands at (index in the posts).
    post: Option<usize>,
    /// A posted guard you gave an order (stay or follow): not put back on its post until it is let go far away.
    free: bool,
    /// Weapon in hand (Y toggles).
    armed: bool,
    /// A posted guard walking back to its post after a fight: since when.
    returning: Option<Instant>,
    /// Aim diagnostic (2026-12-14): last time this guard's aim was logged.
    aim_logged: Option<Instant>,
    /// Running after a TAKEDOWN target that is too far to shoot.
    chasing: bool,
    /// When it was last told to walk to your car and get in.
    enter_told: Option<Instant>,
    /// The menu's weapon this guard was last handed (tried once each: a refusal is not tried again and again).
    given: u32,
}

/// An order to the bodyguard you aim at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Order {
    Stay,
    Follow,
    Arm,
    /// A posted guard you sent off goes back to its post.
    Post,
}

/// The pistol a guard with no gun at all is handed (Klose K17, VISE's example key; in the weapons list).
const FALLBACK_GUN: u32 = 0x5875_B5DC;

/// A guard with no gun at all (2026-12-16 log: two guards taken back after a reload had none, `weapon=0`, and stood
/// still on TAKEDOWN): the loadout again, then the menu's weapon or a pistol through ViceHook's giveWeapon (which waits
/// a few frames). The gun it has now, or 0.
fn rearm(p: Guid, chosen: u32) -> u32 {
    // Once in 30 s a guard: a fight is ordered again and again, and giveWeapon waits frames each time.
    static TRIED: std::sync::Mutex<Vec<(Guid, Instant)>> = std::sync::Mutex::new(Vec::new());
    {
        let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        tried.retain(|(_, at)| now - *at < Duration::from_secs(30));
        if tried.iter().any(|(q, _)| *q == p) {
            return 0;
        }
        tried.push((p, now));
    }
    give_weapon_set(p, 0);
    if let Some(gun) = first_gun(p) {
        tracing::info!(gun = format_args!("{gun:#010x}"), "mod menu: bodyguard: had no gun: loadout given again");
        return gun;
    }
    let key = if chosen != 0 { chosen } else { FALLBACK_GUN };
    let got = vh::get()
        .and_then(|h| h.give_weapon)
        .is_some_and(|give| give(vh::Entity { a: p.low, b: p.high }, key) != 0);
    let has: bool = native!(natives::HAS_PED_WEAPON, p, key, 0i32, false);
    tracing::info!(weapon = format_args!("{key:#010x}"), got, has, "mod menu: bodyguard: had no gun: handed one");
    if got || has { key } else { 0 }
}

/// Puts a weapon in `p`'s hand (its best), or puts it away.
fn arm(p: Guid, armed: bool) {
    let weapon: u32 = if armed {
        let best: u32 = native!(natives::GET_BEST_PED_WEAPON, p, false, false);
        // GET_BEST_PED_WEAPON says 0 for our guards (2026-12-09 log): the first gun it has, rifles first.
        // The menu's weapon first, when the guard has it (2026-12-16).
        let chosen = chosen_for(p);
        let has_chosen: bool = chosen != 0 && native!(natives::HAS_PED_WEAPON, p, chosen, 0i32, false);
        if has_chosen {
            chosen
        } else if best != 0 {
            best
        } else {
            first_gun(p).unwrap_or_else(|| rearm(p, chosen))
        }
    } else {
        let unarmed: u32 = native!(natives::GET_DEFAULT_UNARMED_WEAPON_HASH, p);
        if unarmed != 0 { unarmed } else { joaat("weapon_unarmed") }
    };
    if weapon != 0 {
        let () = native!(natives::SET_CURRENT_PED_WEAPON, p, weapon, true, 0i32, false, false, 0i32);
    }
    tracing::info!(armed, weapon = format_args!("{weapon:#010x}"), "mod menu: bodyguard: weapon set");
}

/// The first gun `p` has, from the weapons list: assault and tactical rifles, SMGs, shotguns, pistols, revolvers.
fn first_gun(p: Guid) -> Option<u32> {
    const ORDER: [&str; 6] = ["Assault rifles", "Tactical rifles", "SMGs", "Shotguns", "Pistols", "Revolvers"];
    ORDER.iter().find_map(|name| {
        let class = crate::menu::catalog::WEAPONS.iter().find(|c| c.name == *name)?;
        class.keys.iter().copied().find(|w| {
            let has: bool = native!(natives::HAS_PED_WEAPON, p, *w, 0i32, false);
            has
        })
    })
}

/// Within this of a post, anyone but you and your side is an intruder: told off, then fought.
const POST_GUARDS: f32 = 6.0;
const INTRUDER_GRACE: Duration = Duration::from_secs(6);

impl Guard {
    fn new(ped: Guid) -> Guard {
        Guard {
            ped,
            target: None,
            pace: 0,
            tasked: None,
            stuck: None,
            leashed: None,
            last_distance: 0.0,
            ride: None,
            seat_since: None,
            exit_since: None,
            dead_at: None,
            fighting_you: 0,
            aim_logged: None,
            chasing: false,
            given: 0,
            enter_told: None,
            stay: false,
            post: None,
            free: false,
            armed: true,
            returning: None,
        }
    }
    fn since(t: Option<Instant>, now: Instant) -> Duration {
        t.map_or(Duration::MAX, |t| now - t)
    }
}

/// Your bodyguards: they follow you in formation, ride with you, fight anyone who attacks you or them, catch up
/// after a teleport and never turn on you (Kerosene's watchdog, run every 300 ms).
#[derive(Default)]
pub(super) struct Guards {
    list: Vec<Guard>,
    foes: Vec<(Guid, Instant)>,
    /// Foes that are only someone who would not leave a post, with that post's guard: only it fights them, until they
    /// attack you or hurt a guard (2026-12-12: one such person drew all eleven guards off their posts).
    intruders: Vec<(Guid, Guid)>,
    next: Option<Instant>,
    /// What was logged last: peds the game listed around you, foes (logged when they change).
    logged: (usize, usize),
    /// Story allies guarded at the last scan (logged when it changes).
    logged_allies: usize,
    next_regroup: Option<Instant>,
    next_register: Option<Instant>,
    /// The group we made you leader of (the game had none for you).
    group: Option<Guid>,
    /// Stay here (the menu's toggle): no following, riding or catching up; they still fight.
    stay: bool,
    /// Guard posts (loaded on first use), and when they were last looked at.
    posts: Option<Vec<Post>>,
    next_posts: Option<Instant>,
    /// People told off at a post, and when; the next look for intruders.
    warned: Vec<(Guid, Instant)>,
    next_watch: Option<Instant>,
    /// Your bodyguards as saved (`PersistentBodyguards\bodyguards.txt`): made again after a restart, taken back after a reload.
    roster: Option<Vec<Member>>,
    next_roster: Option<Instant>,
    first_tick: Option<Instant>,
    /// The guards' own relationship group (made once a run).
    guard_group: Option<u32>,
    /// People you told the guards to take down (TAKEDOWN): foes until down, gone or far.
    marked: Vec<Guid>,
    /// The driver's seat number last logged.
    logged_driver_seat: Option<i32>,
    /// Your health last tick (the hit watch).
    my_health: i32,
    /// The second car the guards your car has no seat for ride in (2026-12-16).
    convoy: Option<Guid>,
    /// MARK (2026-12-16): people you marked, each with its map marker (ViceHook's id, 0: none); TAKEDOWN with nobody
    /// aimed at sends the guards after all of them.
    /// Each with its model: a despawned person's handle can be given to someone new (2026-12-16: guards chased "the
    /// wrong marker"), so a mark whose handle now holds another model is dropped.
    to_mark: Vec<(Guid, i32, u64)>,
    /// The menu's guard options (weapon, godmode), and when they are next applied.
    options: Option<Options>,
    next_options: Option<Instant>,
    /// A car order one guard is carrying out (2026-12-21): the guard, and the errand.
    errand: Option<(Guid, Errand)>,
    /// FOLLOW ME IN THIS CAR: the car, and the one guard who drives it after you (v4: the rest stay with you).
    chosen_car: Option<Guid>,
    chosen_driver: Option<Guid>,
    /// A small blue dot on the map and minimap for each guard (2026-12-21): guard, ViceHook's marker id (0: none made).
    dots: Vec<(Guid, i32)>,
    /// The DRIVE ME driver is back in your group (you got in): the regroup keeps it there.
    driver_rejoined: bool,
}

/// ViceHook's VH_MARKER_FRIENDLY: BLIP_STYLE_FRIENDLY, a small blue dot (seen drawn on map and minimap).
const DOT_STYLE: u32 = 0xFAAB_68A9;

/// A car order from the ORDERS list on a car you aim at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CarOrder {
    /// Take it (the driver pulled out), bring it to you if you are far, park, get out, the driver's door left open.
    Steal,
    /// Take the wheel; once you are in, drive to the waypoint, careful.
    DriveMe,
    /// Guards your car has no seat for ride in this one after you.
    Follow,
    /// The follow car's driver gets out and follows you on foot again.
    Release,
}

/// An order to the guard driving you (the DRIVER list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DriverOrder {
    Faster,
    Slower,
    Stop,
    Go,
    NewWaypoint,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Errand {
    /// Getting to the car's wheel (`then`: what to do once there), since when, last told when, driver told out.
    /// `pulled`: the driver told out, and whether it was sent running yet (once out: a flee given in the car drives off).
    Board { car: Guid, then: CarOrder, since: Instant, told: Option<Instant>, pulled: Option<(Guid, bool)> },
    /// Bringing the car to you: last told when, since when.
    Bring { car: Guid, told: Option<Instant>, since: Instant },
    /// Stopped beside you: getting out once the car is still (since when).
    Park { car: Guid, since: Instant },
    /// Waiting for you to get in, or driving you: where to (None: no waypoint yet), the speed step, stopped, last told.
    /// `boarding`: since when it waits for the other guards to get in (v2: it drove off without them).
    Drive { car: Guid, to: Option<Vec3>, step: usize, stopped: bool, told: Option<Instant>, rode: bool, boarding: Option<Instant> },
}

impl Errand {
    fn car(&self) -> Guid {
        match *self {
            Errand::Board { car, .. } | Errand::Bring { car, .. } | Errand::Park { car, .. } | Errand::Drive { car, .. } => car,
        }
    }
}

/// The driver's seat (as GTA V; the player's own seat read -1 in game, `driver_seat` log).
const DRIVER_SEAT: i32 = -1;
/// Driving you: speed steps (m/s), starting at the second; careful style (GTA V's "normal": stops at lights).
const SPEEDS: [f32; 5] = [8.0, 13.0, 18.0, 25.0, 34.0];
const CAREFUL: i32 = 786_603;
/// TASK_ENTER_VEHICLE's flags: 0, walking to the door (2026-12-21: 8, GTA V's JackAnyone, put the guard straight in
/// the seat from 6 m in VI). The driver is made to get out and run once the guard is at the door.
const WALK_IN: i32 = 0;

fn waypoint() -> Option<Vec3> {
    if !natives::has(natives::IS_WAYPOINT_ACTIVE) || !natives::has(natives::GET_WAYPOINT_COORDS) {
        return None;
    }
    let set: bool = native!(natives::IS_WAYPOINT_ACTIVE);
    let to: Vec3 = native!(natives::GET_WAYPOINT_COORDS);
    (set && to.finite()).then_some(to)
}

pub(super) fn on_bike(p: Guid) -> bool {
    natives::has(natives::IS_PED_ON_ANY_BIKE) && native!(natives::IS_PED_ON_ANY_BIKE, p)
}

/// The first free passenger seat of `car` (0, the front one, first).
pub(super) fn passenger_seat(car: Guid) -> i32 {
    free_seat(car, &[]).unwrap_or(0)
}

fn flat(a: Vec3, b: Vec3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

fn driver_of(car: Guid) -> Option<Guid> {
    if !natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
        return None;
    }
    let d: Guid = native!(natives::GET_PED_IN_VEHICLE_SEAT, car, DRIVER_SEAT);
    d.some().filter(|d| exists(*d))
}

fn drive_to(g: Guid, car: Guid, to: Vec3, pace: f32, stop: f32) {
    let () = native!(natives::TASK_VEHICLE_DRIVE_TO_COORD, g, car, to, pace, 1i32, 0u32, CAREFUL, stop, -1.0f32);
}

/// A saved bodyguard: its model and weapon set, and the ped it is this run (with the game process it was made in).
#[derive(Clone, Copy)]
struct Member {
    model: u64,
    weapons: usize,
    pid: u32,
    ped: Guid,
    /// Its own weapon from the LOADOUT list (2026-12-21); None: the menu's Weapon row.
    own: Option<u32>,
}

fn roster_file() -> std::path::PathBuf {
    crate::data_dir().join("bodyguards.txt")
}

fn load_roster() -> Vec<Member> {
    std::fs::read_to_string(roster_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let hex = |i: usize| u64::from_str_radix(w.get(i)?.trim_start_matches("0x"), 16).ok();
            Some(Member {
                model: hex(0)?,
                weapons: w.get(1)?.parse().ok()?,
                pid: w.get(2).and_then(|x| x.parse().ok()).unwrap_or(0),
                ped: Guid { low: hex(3).unwrap_or(0), high: hex(4).unwrap_or(0) },
                own: own_parse(w.get(5)),
            })
        })
        .collect()
}

fn save_roster(roster: &[Member]) {
    let text: String = roster
        .iter()
        .map(|m| format!("{:#018x} {} {} {:016x} {:016x} {}\n", m.model, m.weapons, m.pid, m.ped.low, m.ped.high, own_text(m.own)))
        .collect();
    let path = roster_file();
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
    let _ = std::fs::write(path, text);
}

/// No fear: only our tasks (follow, or fight), stand-and-fight combat.
fn harden(p: Guid) {
    hold(p);
    let () = native!(natives::SET_PED_ACCURACY, p, 100i32);
    let () = native!(natives::SET_PED_SHOOT_RATE, p, 400i32);
    let () = native!(natives::SET_PED_COMBAT_ABILITY, p, PROFESSIONAL);
    let () = native!(natives::SET_PED_COMBAT_MOVEMENT, p, STATIONARY);
    let () = native!(natives::SET_PED_COMBAT_RANGE, p, VERY_FAR);
    let () = native!(natives::SET_PED_TARGET_LOSS_RESPONSE, p, NEVER_LOSE_TARGET);
    for id in FIGHT_ON {
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, p, id, true);
    }
    for id in FIGHT_OFF {
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, p, id, false);
    }
    for (id, value) in FIGHT_FLOATS {
        let () = native!(natives::SET_COMBAT_FLOAT, p, id, value);
    }
}

/// On your side, kept there (the game puts a ped back in its model's group now and then), and you can't hurt it.
/// Degrees between `g`'s facing and the line from it to `to` (flat).
fn off_aim(ped: Guid, at: Vec3, to: Vec3) -> f32 {
    let ahead = offset(ped, 0.0, 1.0);
    let (fx, fy) = (ahead.x - at.x, ahead.y - at.y);
    let (tx, ty) = (to.x - at.x, to.y - at.y);
    let (fl, tl) = ((fx * fx + fy * fy).sqrt(), (tx * tx + ty * ty).sqrt());
    if fl < 1e-3 || tl < 1e-3 {
        return 180.0;
    }
    ((fx * tx + fy * ty) / (fl * tl)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Logs (once a second at most per guard) a guard that shoots, or faces you within 15 degrees while armed:
/// angle to you, to its target and to the foe nearest its line, so a foe behind you shows up.
#[allow(dead_code)]
fn aim_check(g: &mut Guard, me: Guid, here: Vec3, at: Vec3, foes: &[Guid], group: u32, now: Instant) {
    if g.aim_logged.is_some_and(|t| now - t < Duration::from_secs(1)) {
        return;
    }
    let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
    let armed: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    let to_you = off_aim(g.ped, at, here);
    let you_m = at.far(here);
    if !shooting && !(armed && to_you < 15.0 && you_m > 1.5) {
        return;
    }
    g.aim_logged = Some(now);
    let to_target = g.target.map_or(-1.0, |t| off_aim(g.ped, at, coords(t)));
    let target_m = g.target.map_or(-1.0, |t| at.far(coords(t)));
    // The foe nearest its facing line.
    let (line_foe_deg, line_foe_m) = foes
        .iter()
        .map(|f| {
            let c = coords(*f);
            (off_aim(g.ped, at, c), at.far(c))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((-1.0, -1.0));
    let guard_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, g.ped);
    let hit_you: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, me, g.ped, true, false);
    tracing::info!(
        shooting,
        to_you = format_args!("{to_you:.0}"),
        you_m = format_args!("{you_m:.1}"),
        to_target = format_args!("{to_target:.0}"),
        target_m = format_args!("{target_m:.1}"),
        line_foe_deg = format_args!("{line_foe_deg:.0}"),
        line_foe_m = format_args!("{line_foe_m:.1}"),
        foes = foes.len(),
        in_combat_you = in_combat(g.ped, me),
        own_group = guard_side == group,
        hit_you,
        "mod menu: bodyguard aim"
    );
}

/// In the guards' own group (`guard_side`; your group when there is none), companions with you both ways; you can't
/// hurt it. 2026-12-16: guards in your own group still shot you (2026-12-15 log: same group, to_you 4 degrees);
/// the VN fork's way: a group of their own, and you can't be hurt by it ([`Guards::sides`]).
/// Each guard's own relationship group before it was made ours (its gang, for gang models), for the betrayal log.
static ORIGINAL_SIDE: std::sync::Mutex<Vec<(Guid, u32)>> = std::sync::Mutex::new(Vec::new());

fn original_side(p: Guid) -> u32 {
    ORIGINAL_SIDE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(q, _)| *q == p).map_or(0, |(_, s)| *s)
}

fn make_ours(p: Guid, my_side: u32, guard_side: u32) {
    {
        let before: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
        let mut all = ORIGINAL_SIDE.lock().unwrap_or_else(|e| e.into_inner());
        if before != guard_side && before != my_side && !all.iter().any(|(q, _)| *q == p) {
            all.push((p, before));
        }
    }
    // Not the law (2026-12-14): a security model acts like a cop on a wanted player and aims at you.
    let () = native!(natives::SET_PED_LAW_BEHAVIOUR, p, false);
    let side = if guard_side != 0 { guard_side } else { my_side };
    if side == 0 {
        return;
    }
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_HASH, p, side);
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH, p, side);
    if my_side != 0 {
        // Friendly fire on (the menu): you can hurt your guards. Guards never hurt each other.
        let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, p, friendly_fire(), my_side);
    }
    let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, p, false, side);
}

fn follow(p: Guid, me: Guid, slot: usize, pace: u8) {
    let (x, y) = SLOTS[slot % MOST_GUARDS];
    let () = native!(natives::TASK_FOLLOW_TO_OFFSET_OF_ENTITY, p, me, Vec3::new(x, y, 0.0), f32::from(pace), -1i32, 0.75f32, true, false, false, false, false);
}

fn fight(g: &mut Guard, target: Guid, now: Instant) {
    // A gun in hand first: a ped holding nothing stands there with a combat task (2026-12-09: told to fight, never
    // fired). Any weapon (7: melee, explosives or guns).
    let armed: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
    let best: u32 = native!(natives::GET_BEST_PED_WEAPON, g.ped, false, false);
    if !armed {
        // GET_BEST_PED_WEAPON says 0 for our guards: [`arm`] falls back to the first gun it has (2026-12-16 log: a
        // guard told to fight again and again stood there with no weapon, best=0).
        arm(g.ped, true);
        g.armed = true;
    }
    let armed_now: bool = native!(natives::IS_PED_ARMED, g.ped, 6i32);
    tracing::info!(
        lost = g.target != Some(target),
        armed,
        armed_now,
        shooting,
        best = format_args!("{best:#010x}"),
        "mod menu: bodyguard: told to fight"
    );
    g.target = Some(target);
    g.pace = 0;
    g.tasked = Some(now);
    let () = native!(natives::TASK_COMBAT_PED, g.ped, target, 0u32, 0i32, 0i32, 0i32);
    // The task loads the profile's own settings: "stand here, never flee" put back.
    harden(g.ped);
    if g.post.is_some() {
        // A posted guard moves freely in a fight (advances, takes cover), then walks back to its post.
        g.returning = None;
        let () = native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
        let () = native!(natives::SET_PED_COMBAT_ATTRIBUTES, g.ped, USE_COVER, true);
    }
}

impl Guards {
    fn is_guard(&self, p: Guid) -> bool {
        self.list.iter().any(|g| g.ped == p)
    }

    /// (your group, the guards' group): the guards' made once a run (companions with yours both ways), and you
    /// can't be hurt by it (set each call: you may be another character now). The guards' group is yours when it
    /// could not be made.
    fn sides(&mut self, me: Guid) -> (u32, u32) {
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        if self.guard_group.is_none() && my_side != 0 {
            let mut made: u32 = 0;
            let ok: bool = native!(natives::ADD_RELATIONSHIP_GROUP, joaat(GUARD_GROUP_NAME), &raw mut made);
            tracing::info!(ok, group = format_args!("{made:#010x}"), your_side = format_args!("{my_side:#010x}"), "mod menu: bodyguards: own group");
            if made != 0 && made != my_side {
                self.guard_group = Some(made);
            } else {
                // Not made (or no answer): don't ask every tick.
                self.guard_group = Some(0);
            }
        }
        let guard_side = match self.guard_group {
            Some(g) if g != 0 => g,
            _ => my_side,
        };
        if guard_side != my_side && my_side != 0 {
            let () = native!(natives::SET_RELATIONSHIP_BETWEEN_GROUPS, REL_COMPANION, guard_side, my_side);
            let () = native!(natives::SET_RELATIONSHIP_BETWEEN_GROUPS, REL_COMPANION, my_side, guard_side);
            let () = native!(natives::SET_RELATIONSHIP_BETWEEN_GROUPS, REL_COMPANION, guard_side, guard_side);
            // Friendly fire on (the menu, 2026-12-16): the guards' shots hurt you as anyone's would.
            let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, me, friendly_fire(), guard_side);
        }
        (my_side, guard_side)
    }

    /// Whether a ped of group `side` is on your side (yours or the guards').
    fn friendly(&self, side: u32, my_side: u32) -> bool {
        side != 0 && (side == my_side || self.guard_group.is_some_and(|g| g != 0 && g == side))
    }

    /// Whether a bodyguard is following you near enough to take someone down (TAKEDOWN's prompt shows then).
    pub(super) fn can_take_down(&self, me: Guid) -> bool {
        let here = coords(me);
        self.list.iter().any(|g| g.dead_at.is_none() && (g.post.is_none() || g.free) && coords(g.ped).far(here) < 60.0)
    }

    /// TAKEDOWN: your bodyguards fight `target` (the person you aim at) until it is down; what to say.
    /// MARK: marks `target` (a map marker on it) or unmarks it; what to say.
    pub(super) fn mark(&mut self, target: Guid, me: Guid) -> String {
        if self.is_guard(target) || target == me || down(target) || is_partner(target) {
            return "Can't mark them".into();
        }
        let hook = vh::get();
        if let Some(i) = self.to_mark.iter().position(|(p, _, _)| *p == target) {
            let (_, marker, _) = self.to_mark.remove(i);
            if marker != 0 && let Some(remove) = hook.and_then(|h| h.marker_remove) {
                remove(marker);
            }
            tracing::info!(left = self.to_mark.len(), "mod menu: bodyguards: unmarked");
            return format!("Unmarked. Targets: {}", self.to_mark.len());
        }
        // The game's objective marker (a pink dot) on the map and minimap.
        let marker = hook
            .and_then(|h| h.marker_add)
            .map_or(0, |add| add(vh::Entity { a: target.low, b: target.high }, 0x1857_A152).max(0));
        let model: u64 = native!(natives::GET_ENTITY_MODEL, target);
        self.to_mark.push((target, marker, model));
        tracing::info!(marked = self.to_mark.len(), marker, "mod menu: bodyguards: marked");
        format!("Marked. Targets: {}", self.to_mark.len())
    }

    /// Whether `p` is marked.
    pub(super) fn is_marked(&self, p: Guid) -> bool {
        self.to_mark.iter().any(|(q, _, _)| *q == p)
    }

    /// How many people are marked (still there and up).
    pub(super) fn marked_count(&self) -> usize {
        self.to_mark.len()
    }

    /// Marked people who are down or gone lose their mark and map marker (each tick).
    fn tidy_marks(&mut self) {
        let remove = vh::get().and_then(|h| h.marker_remove);
        let mut gone = Vec::new();
        self.to_mark.retain(|&(p, marker, model)| {
            let same: bool = exists(p) && {
                let now: u64 = native!(natives::GET_ENTITY_MODEL, p);
                now == model
            };
            let keep = same && !down(p);
            if same && !keep {
                finish(p);
            }
            if !keep {
                if marker != 0 && let Some(remove) = remove {
                    let removed = remove(marker) != 0;
                    tracing::info!(removed, someone_else = exists(p) && !same, "mod menu: bodyguards: mark dropped");
                }
                gone.push(p);
            }
            keep
        });
        // Not hunted any more either (the handle may be someone new now).
        if !gone.is_empty() {
            self.marked.retain(|m| !gone.contains(m));
            self.foes.retain(|(f, _)| !gone.contains(f));
            for g in self.list.iter_mut().filter(|g| g.target.is_some_and(|t| gone.contains(&t))) {
                (g.target, g.chasing, g.pace) = (None, false, 0);
            }
        }
    }

    /// TAKEDOWN with nobody aimed at: the guards share out the marked people, each going on to the next marked one when
    /// its own is down (they are all foes until then).
    pub(super) fn take_down_marked(&mut self, me: Guid) -> String {
        self.tidy_marks();
        let targets: Vec<Guid> = self.to_mark.iter().map(|(p, _, _)| *p).collect();
        if targets.is_empty() {
            return "No targets marked".into();
        }
        let now = Instant::now();
        for &t in &targets {
            self.hunt(t, now);
        }
        let mut sent = 0;
        let mine = vehicle(me);
        let mut n = 0;
        for g in self.list.iter_mut().filter(|g| g.dead_at.is_none() && (g.post.is_none() || g.free)) {
            send(g, targets[n % targets.len()], now, mine);
            n += 1;
            sent += 1;
        }
        tracing::info!(marked = targets.len(), sent, "mod menu: bodyguards: takedown of the marked");
        if sent == 0 { "No bodyguard available".into() } else { format!("Guards taking down {} target{}", targets.len(), if targets.len() == 1 { "" } else { "s" }) }
    }

    /// `target` is one to take down: a foe until down, gone or far.
    fn hunt(&mut self, target: Guid, now: Instant) {
        if !self.marked.contains(&target) {
            self.marked.push(target);
            unprotect(target, self.guard_group.unwrap_or(0));
        }
        match self.foes.iter_mut().find(|(f, _)| *f == target) {
            Some(f) => f.1 = now,
            None => self.foes.push((target, now)),
        }
        self.intruders.retain(|(i, _)| *i != target);
    }

    pub(super) fn take_down(&mut self, target: Guid, me: Guid) -> String {
        if self.is_guard(target) || target == me || down(target) || is_partner(target) {
            return "Can't take them down".into();
        }
        let now = Instant::now();
        self.hunt(target, now);
        let model: u64 = native!(natives::GET_ENTITY_MODEL, target);
        let mut sent = 0;
        let mut in_cars = 0;
        let mine = vehicle(me);
        for g in self.list.iter_mut().filter(|g| g.dead_at.is_none() && (g.post.is_none() || g.free)) {
            // 2026-12-16: "the bodyguard drove away" on TAKEDOWN: a combat task given in a vehicle is fought from it
            // (it drives). Out of any vehicle first; the fight starts once it is on foot (tick).
            if let Some(car) = vehicle(g.ped) {
                in_cars += 1;
                tracing::info!(your_car = mine == Some(car), "mod menu: bodyguards: takedown: guard in a vehicle: told to get out");
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                (g.target, g.tasked, g.pace) = (Some(target), Some(now), 0);
            } else {
                fight(g, target, now);
            }
            sent += 1;
        }
        tracing::info!(model = format_args!("{model:#018x}"), sent, in_cars, you_in_car = mine.is_some(), "mod menu: bodyguards: takedown");
        if sent == 0 { "No bodyguard available".into() } else { "Guards taking down 1 target".into() }
    }

    /// Your ped group: the game's, or one we make you leader of.
    fn group_of(&mut self, me: Guid) -> Option<Guid> {
        let group: Guid = native!(natives::GET_PED_GROUP_INDEX, me);
        if let Some(g) = group.some() {
            return Some(g);
        }
        if self.group.is_none() && natives::has(natives::CREATE_GROUP) {
            let made: Guid = native!(natives::CREATE_GROUP, 0i32);
            if let Some(made) = made.some() {
                let () = native!(natives::SET_PED_AS_GROUP_LEADER, me, made, true);
                let now: Guid = native!(natives::GET_PED_GROUP_INDEX, me);
                tracing::info!(led = now.some().is_some(), "mod menu: bodyguards: made you a group");
                self.group = Some(made);
            }
        }
        self.group
    }

    fn join(&mut self, p: Guid, me: Guid) {
        if let Some(group) = self.group_of(me) {
            let member: bool = native!(natives::IS_PED_GROUP_MEMBER, p, group, false);
            if !member {
                let () = native!(natives::SET_PED_AS_GROUP_MEMBER, p, group);
            }
            // The game's own "catch up to the leader" teleport looks like a respawn: ours does it.
            let () = native!(natives::SET_PED_CAN_TELEPORT_TO_GROUP_LEADER, p, group, false);
        }
    }

    /// A new bodyguard of `model` beside you: your side, your group, armed, standing and fighting.
    pub(super) fn add(&mut self, model: u64, me: Guid, weapon_set: usize) -> Result<String, String> {
        self.list.retain(|g| exists(g.ped));
        let slot = self.list.iter().filter(|g| g.post.is_none()).count();
        if slot >= MOST_GUARDS || self.roster.get_or_insert_with(load_roster).len() >= MOST_GUARDS {
            return Err(format!("Guard limit reached ({MOST_GUARDS})"));
        }
        let guard = self.make_follower(model, me, weapon_set, slot)?;
        let roster = self.roster.get_or_insert_with(load_roster);
        roster.push(Member { model, weapons: weapon_set, pid: std::process::id(), ped: guard, own: None });
        save_roster(roster);
        Ok(format!("Guard hired ({} of {MOST_GUARDS})", slot + 1))
    }

    /// Makes a follower of `model` at formation slot `slot` beside you, or takes `ped` back (a reload) when given.
    fn make_follower(&mut self, model: u64, me: Guid, weapon_set: usize, slot: usize) -> Result<Guid, String> {
        let heading: f32 = native!(natives::GET_ENTITY_HEADING, me);
        let (x, y) = SLOTS[slot % MOST_GUARDS];
        let to = offset(me, x, y);
        let guard = spawn(model, to, heading)?;
        self.enlist(guard, me, weapon_set, true);
        Ok(guard)
    }

    /// Makes `guard` one of your followers: your side, your group, hardened, armed (when `arm`), on the list.
    fn enlist(&mut self, guard: Guid, me: Guid, weapon_set: usize, arm: bool) {
        let () = native!(natives::SET_ENTITY_VISIBLE, guard, true);
        let (my_side, guard_side) = self.sides(me);
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, guard, true, true);
        make_ours(guard, my_side, guard_side);
        self.join(guard, me);
        harden(guard);
        let () = native!(natives::SET_ENTITY_MAX_HEALTH, guard, GUARD_HEALTH);
        let () = native!(natives::SET_ENTITY_HEALTH, guard, GUARD_HEALTH, Guid::default(), false, 0i32);
        // A ped made into gunfire is already fleeing: that task dropped before ours.
        let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, guard, false, false);
        if arm {
            give_weapon_set(guard, weapon_set);
        }
        let mut g = Guard::new(guard);
        if let Some(car) = vehicle(me) {
            seat(&mut g, car);
        }
        self.list.push(g);
        tracing::info!(group = self.group_of(me).is_some(), side = format_args!("{my_side:#010x}"), "mod menu: bodyguard added");
    }

    /// Every 3 s (from 10 s after the scripts start): each saved bodyguard that is not with you is taken back (still
    /// in this game after a reload) or made again beside you (a new game).
    fn mind_roster(&mut self, me: Guid, now: Instant) {
        if now - *self.first_tick.get_or_insert(now) < Duration::from_secs(10) || self.next_roster.is_some_and(|t| now < t) {
            return;
        }
        self.next_roster = Some(now + Duration::from_secs(3));
        let roster = self.roster.get_or_insert_with(load_roster).clone();
        let pid = std::process::id();
        let mut changed = false;
        let mut new = roster.clone();
        for (i, m) in roster.iter().enumerate() {
            if self.list.iter().any(|g| g.ped == m.ped && g.post.is_none()) {
                continue;
            }
            let model: u64 = if exists(m.ped) { native!(natives::GET_ENTITY_MODEL, m.ped) } else { 0 };
            if m.pid == pid && model == m.model && !down(m.ped) {
                tracing::info!(at = i, "mod menu: bodyguard taken back");
                self.enlist(m.ped, me, m.weapons, false);
                set_own(m.ped, m.own);
                continue;
            }
            let slot = self.list.iter().filter(|g| g.post.is_none()).count();
            match self.make_follower(m.model, me, m.weapons, slot) {
                Ok(ped) => {
                    tracing::info!(at = i, "mod menu: bodyguard made again");
                    set_own(ped, m.own);
                    new[i] = Member { pid, ped, ..*m };
                    changed = true;
                }
                Err(e) => tracing::info!(at = i, e, "mod menu: bodyguard could not be made again"),
            }
            // One a turn: spawning waits on the model.
            break;
        }
        if changed {
            save_roster(&new);
            self.roster = Some(new);
        }
    }

    /// A bodyguard that died: off the saved list.
    fn lost(&mut self, ped: Guid) {
        let roster = self.roster.get_or_insert_with(load_roster);
        let before = roster.len();
        roster.retain(|m| m.ped != ped);
        if roster.len() != before {
            save_roster(roster);
        }
    }

    /// A guard made for post `i`: on your side, armed, standing guard there.
    fn man_post(&mut self, i: usize, post: Post, me: Guid) {
        // Its guard may still be standing there (a reload: the guard stays in the game, this script forgot it), as the
        // kept cars are found again: a ped of the post's model within 3 m of it, not one of ours, is taken back, and
        // any other copy there is removed (2026-12-09: posts were doubled after reloads).
        let mut here: Vec<(f32, Guid)> = nearby_peds(me)
            .into_iter()
            .filter(|p| !self.is_guard(*p) && !down(*p))
            .filter(|p| {
                let model: u64 = native!(natives::GET_ENTITY_MODEL, *p);
                model == post.model
            })
            .map(|p| (coords(p).far(post.at), p))
            .filter(|(d, _)| *d < 3.0)
            .collect();
        here.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, copy) in here.iter().skip(1) {
            let mut handle = *copy;
            let () = native!(natives::DELETE_PED, &raw mut handle);
        }
        if here.len() > 1 {
            tracing::info!(post = i, removed = here.len() - 1, "mod menu: guard post: extra copies removed");
        }
        let found = here.first().map(|(_, p)| *p);
        let guard = match found {
            Some(p) => {
                tracing::info!(post = i, "mod menu: guard post: its guard taken back");
                p
            }
            None => match spawn(post.model, post.at, post.heading) {
                Ok(p) => p,
                Err(_) => {
                    tracing::info!(post = i, "mod menu: guard post: the game did not make its guard");
                    return;
                }
            },
        };
        let (my_side, guard_side) = self.sides(me);
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, guard, true, true);
        // Shown: a ped from the game's spawner starts hidden, and one taken back may be a spawn that finished after we
        // stopped waiting for it, never shown (2026-12-10: posted guards "missing" after a load).
        let () = native!(natives::SET_ENTITY_VISIBLE, guard, true);
        make_ours(guard, my_side, guard_side);
        harden(guard);
        let () = native!(natives::SET_ENTITY_MAX_HEALTH, guard, GUARD_HEALTH);
        let () = native!(natives::SET_ENTITY_HEALTH, guard, GUARD_HEALTH, Guid::default(), false, 0i32);
        give_weapon_set(guard, post.weapons);
        set_own(guard, post.own);
        let () = native!(natives::SET_ENTITY_HEADING, guard, post.heading);
        stand_guard(guard, true);
        let mut g = Guard::new(guard);
        (g.stay, g.post, g.pace, g.tasked) = (true, Some(i), 4, Some(Instant::now()));
        self.list.push(g);
        tracing::info!(post = i, "mod menu: guard post: manned");
    }

    /// Saves a guard post where you stand, facing where you face, and mans it.
    pub(super) fn post_here(&mut self, model: u64, me: Guid, weapons: usize) -> Result<String, String> {
        let at = coords(me);
        let heading: f32 = native!(natives::GET_ENTITY_HEADING, me);
        let posts = self.posts.get_or_insert_with(load_posts);
        // One post per spot.
        if posts.iter().any(|p| p.at.far(at) < 1.5) {
            return Err("There is a post right here already".into());
        }
        posts.push(Post { model, at, heading, weapons, own: None });
        let (i, post, n) = (posts.len() - 1, posts[posts.len() - 1], posts.len());
        save_posts(posts);
        self.man_post(i, post, me);
        Ok(format!("Guard posted here. Posts: {n}"))
    }

    /// Removes the guard post nearest you, and its guard.
    pub(super) fn remove_post(&mut self, me: Guid) -> Result<String, String> {
        let here = coords(me);
        let posts = self.posts.get_or_insert_with(load_posts);
        let i = (0..posts.len()).min_by(|a, b| posts[*a].at.far(here).total_cmp(&posts[*b].at.far(here))).ok_or("No guard posts")?;
        posts.remove(i);
        save_posts(posts);
        for g in self.list.iter_mut() {
            match g.post {
                Some(p) if p == i => {
                    let mut handle = g.ped;
                    let () = native!(natives::DELETE_PED, &raw mut handle);
                    g.dead_at = Some(Instant::now() - Duration::from_secs(60));
                }
                Some(p) if p > i => g.post = Some(p - 1),
                _ => {}
            }
        }
        self.list.retain(|g| g.dead_at.is_none_or(|d| Instant::now() - d < Duration::from_secs(30)) && exists(g.ped));
        Ok("Guard post removed".into())
    }

    /// Every second: anyone but you and your side walking up to a manned post (within [`POST_GUARDS`], on foot) is
    /// faced and sent off; one still there after [`INTRUDER_GRACE`] is fought.
    fn watch_posts(&mut self, me: Guid, now: Instant) {
        if self.next_watch.is_some_and(|t| now < t) {
            return;
        }
        self.next_watch = Some(now + Duration::from_secs(1));
        let posts = self.posts.get_or_insert_with(load_posts).clone();
        let watching: Vec<(Guid, Vec3)> = self
            .list
            .iter()
            .filter(|g| g.dead_at.is_none() && !g.free && g.target.is_none())
            .filter_map(|g| g.post.and_then(|i| posts.get(i)).map(|p| (g.ped, p.at)))
            .collect();
        self.warned.retain(|(p, t)| exists(*p) && now - *t < Duration::from_secs(60));
        if watching.is_empty() {
            return;
        }
        let (my_side, _) = self.sides(me);
        for p in nearby_peds(me) {
            if p == me || self.is_guard(p) || down(p) {
                continue;
            }
            let at = coords(p);
            let Some(&(guard, post)) = watching.iter().min_by(|a, b| a.1.far(at).total_cmp(&b.1.far(at))) else { continue };
            if post.far(at) > POST_GUARDS {
                continue;
            }
            let player: bool = native!(natives::IS_PED_A_PLAYER, p);
            let side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
            let riding: bool = native!(natives::IS_PED_IN_ANY_VEHICLE, p, false, false, false);
            // Story characters (Lucia, Jason, anyone the game names) and anyone a game script owns belong where they
            // are: never intruders (2026-12-10: the posts fought someone in the safehouse and you couldn't sleep).
            let story: u32 = native!(natives::PERSCHAR_HASH_OF_PED, p);
            let scripted: bool = native!(natives::IS_ENTITY_A_MISSION_ENTITY, p);
            if player || self.friendly(side, my_side) || riding || story != 0 || scripted {
                continue;
            }
            match self.warned.iter().find(|(w, _)| *w == p).map(|(_, t)| *t) {
                None => {
                    let model: u64 = native!(natives::GET_ENTITY_MODEL, p);
                    tracing::info!(model = format_args!("{model:#018x}"), side = format_args!("{side:#010x}"), "mod menu: guard post: someone walked up: told off");
                    let () = native!(natives::TASK_TURN_PED_TO_FACE_ENTITY, guard, p, 3000i32, 0.0f32, 0.0f32, 0.0f32);
                    hold(p);
                    let () = native!(natives::TASK_FLEE_PED, p, guard, 0i32, 0i32);
                    self.warned.push((p, now));
                    if let Some(g) = self.list.iter_mut().find(|g| g.ped == guard) {
                        // Back in its pose after the warning.
                        (g.pace, g.tasked) = (0, Some(now));
                    }
                }
                Some(t) if now - t > INTRUDER_GRACE && !self.foes.iter().any(|(f, _)| *f == p) => {
                    tracing::info!("mod menu: guard post: they would not leave: fought");
                    self.foes.push((p, now));
                    self.intruders.push((p, guard));
                }
                _ => {}
            }
        }
    }

    /// Every 3 s: posts near you get their guard, posts far away let theirs go; a guard off its post (after a fight)
    /// is put back on it once things are calm.
    fn mind_posts(&mut self, me: Guid, here: Vec3, now: Instant) {
        if self.next_posts.is_some_and(|t| now < t) {
            return;
        }
        self.next_posts = Some(now + Duration::from_secs(3));
        let posts = self.posts.get_or_insert_with(load_posts).clone();
        for (i, post) in posts.iter().enumerate() {
            let manned = self.list.iter().position(|g| g.post == Some(i) && g.dead_at.is_none());
            let far = post.at.far(here);
            match manned {
                None if far < POST_NEAR => self.man_post(i, *post, me),
                // Let go when you are far away: from its post for one on it, from the guard itself for one you told
                // to stay somewhere else (2026-12-11: measured from the post, a guard told to stay away from it was
                // let go while you stood next to it, and came back on its post: it looked teleported).
                Some(at)
                    if self.list[at].stay
                        && if self.list[at].free { coords(self.list[at].ped).far(here) > POST_LEAVE } else { far > POST_LEAVE } =>
                {
                    let mut handle = self.list[at].ped;
                    let () = native!(natives::DELETE_PED, &raw mut handle);
                    self.list.remove(at);
                }
                Some(at) if self.foes.is_empty() && self.list[at].target.is_none() && !self.list[at].free => {
                    // Calm again: it walks back to its post, then faces the saved way and stands guard (always walks).
                    let g = &mut self.list[at];
                    let off = coords(g.ped).far(post.at);
                    match g.returning {
                        _ if off <= 1.2 => {
                            if g.returning.take().is_some() || g.pace != 4 {
                                let () = native!(natives::SET_ENTITY_HEADING, g.ped, post.heading);
                                stand_guard(g.ped, g.armed);
                                (g.pace, g.tasked) = (4, Some(now));
                                tracing::info!(post = i, "mod menu: guard post: back on its post");
                            }
                        }
                        None => {
                            let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                            let () = native!(natives::TASK_GO_TO_COORD_ANY_MEANS, g.ped, post.at, 1.0f32, Guid::default(), false, 0u32, -1.0f32);
                            (g.returning, g.pace, g.tasked) = (Some(now), 5, Some(now));
                            tracing::info!(post = i, off, "mod menu: guard post: walking back");
                        }
                        Some(t) if now - t > Duration::from_secs(20) => {
                            // Still not there: told to walk again (never teleported).
                            let () = native!(natives::TASK_GO_TO_COORD_ANY_MEANS, g.ped, post.at, 1.0f32, Guid::default(), false, 0u32, -1.0f32);
                            g.returning = Some(now);
                            tracing::info!(post = i, off, "mod menu: guard post: still walking back: told again");
                        }
                        Some(_) => {}
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn any(&self) -> bool {
        !self.list.is_empty()
    }

    /// `ped`'s state if it is one of your bodyguards: (staying, weapon in hand, a posted guard away from its post on
    /// your order); `None`: not one (or down).
    pub(super) fn state(&self, ped: Guid) -> Option<(bool, bool, bool)> {
        self.list
            .iter()
            .find(|g| g.ped == ped && g.dead_at.is_none())
            .map(|g| (g.stay || (self.stay && g.post.is_none()), g.armed, g.post.is_some() && g.free))
    }

    /// An order to the bodyguard `ped` (the one you aim at).
    pub(super) fn order(&mut self, ped: Guid, order: Order) -> String {
        if order == Order::Follow && self.stay {
            // The menu's Stay here goes off: every other follower is told to stay instead, so only this one moves.
            self.stay = false;
            for g in self.list.iter_mut().filter(|g| g.post.is_none() && g.ped != ped) {
                g.stay = true;
            }
        }
        let Some(g) = self.list.iter_mut().find(|g| g.ped == ped) else { return "Not your bodyguard".into() };
        tracing::info!(?order, posted = g.post.is_some(), "mod menu: bodyguard: order");
        match order {
            Order::Arm => {
                g.armed = !g.armed;
                arm(g.ped, g.armed);
                if g.stay && g.target.is_none() {
                    stand_guard(g.ped, g.armed);
                    (g.pace, g.tasked) = (4, Some(Instant::now()));
                }
                if g.armed { "Guard armed".into() } else { "Guard holstered".into() }
            }
            Order::Stay => {
                g.stay = true;
                g.free = g.post.is_some();
                if g.target.is_none() {
                    stand_guard(g.ped, g.armed);
                    (g.pace, g.tasked) = (4, Some(Instant::now()));
                }
                let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                "Guard staying here".into()
            }
            Order::Post => {
                // Back under the post's care: it walks back (mind_posts), then stands guard there.
                g.stay = true;
                g.free = false;
                (g.pace, g.tasked, g.returning) = (0, None, None);
                let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                "Guard returning to post".into()
            }
            Order::Follow => {
                g.stay = false;
                g.free = g.post.is_some();
                (g.pace, g.tasked) = (0, None);
                let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                "Guard following you".into()
            }
        }
    }

    /// Every bodyguard leaves: out of your group, deleted.
    pub(super) fn dismiss(&mut self) -> String {
        let (posted, followers): (Vec<Guard>, Vec<Guard>) = self.list.drain(..).partition(|g| g.post.is_some());
        self.list = posted;
        let n = followers.len();
        for guard in followers.into_iter().map(|g| g.ped).filter(|g| exists(*g)) {
            let () = native!(natives::REMOVE_PED_FROM_GROUP, guard);
            if player() != Some(guard) {
                let mut handle = guard;
                let () = native!(natives::DELETE_PED, &raw mut handle);
            }
        }
        self.foes.clear();
        self.roster = Some(Vec::new());
        save_roster(&[]);
        if n == 0 { "No guards hired".into() } else { format!("Guards dismissed: {n}") }
    }

    /// Anyone fighting you, or who hurt you or a guard, or who fights a guard and isn't on your side: a foe until
    /// down, gone, out of range or calm for [`FORGET`].
    fn scan_foes(&mut self, me: Guid, here: Vec3, now: Instant) {
        let (my_side, _) = self.sides(me);
        // TAKEDOWN targets stay foes until down, gone or far (not forgotten when they stay calm).
        for &m in &self.marked {
            if down(m) {
                finish(m);
            }
        }
        self.marked.retain(|&m| !down(m) && coords(m).far(here) < TAKEDOWN_RANGE);
        for &m in &self.marked {
            match self.foes.iter_mut().find(|(f, _)| *f == m) {
                Some(f) => f.1 = now,
                None => self.foes.push((m, now)),
            }
        }
        let mut side = vec![me];
        side.extend(self.list.iter().filter(|g| g.dead_at.is_none()).map(|g| g.ped));
        // Story allies near you (Lucia or Jason, whoever you aren't): guarded like you (2026-12-14: someone
        // attacked Lucia and the guards stood by). A story character on your side or in your group only.
        let group: Guid = native!(natives::GET_PED_GROUP_INDEX, me);
        let allies: Vec<Guid> = nearby_peds(me)
            .into_iter()
            .filter(|&p| {
                if p == me || self.is_guard(p) || down(p) || coords(p).far(here) > THREAT_RADIUS {
                    return false;
                }
                if is_partner(p) {
                    return true;
                }
                let story: u32 = native!(natives::PERSCHAR_HASH_OF_PED, p);
                if story == 0 {
                    return false;
                }
                let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
                let member: bool = match group.some() {
                    Some(g) => native!(natives::IS_PED_GROUP_MEMBER, p, g, false),
                    None => false,
                };
                self.friendly(theirs, my_side) || member
            })
            .collect();
        if allies.len() != self.logged_allies {
            tracing::info!(allies = allies.len(), "mod menu: bodyguards: story allies guarded");
            self.logged_allies = allies.len();
        }
        // Your partner and the guards are friends both ways and can't hurt each other, whatever group the partner is
        // in now (split up, in a mission); a guard set on the partner drops it.
        let guard_side = self.guard_group.filter(|g| *g != 0);
        for &a in allies.iter().filter(|a| is_partner(**a)) {
            let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, a);
            if let Some(gs) = guard_side
                && theirs != 0
                && theirs != gs
            {
                let () = native!(natives::SET_RELATIONSHIP_BETWEEN_GROUPS, REL_COMPANION, gs, theirs);
                let () = native!(natives::SET_RELATIONSHIP_BETWEEN_GROUPS, REL_COMPANION, theirs, gs);
                let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, a, false, gs);
                for g in self.list.iter().filter(|g| g.dead_at.is_none()) {
                    let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, g.ped, false, theirs);
                }
            }
            // 2026-12-21 (still fighting each other, groups friendly): a fight either way is stopped at once, logged with
            // who started it.
            for g in self.list.iter_mut().filter(|g| g.dead_at.is_none()) {
                let guard_on_partner = in_combat(g.ped, a);
                let partner_on_guard = in_combat(a, g.ped);
                if guard_on_partner || partner_on_guard {
                    let gs_now: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, g.ped);
                    tracing::info!(
                        guard_on_partner,
                        partner_on_guard,
                        partner_side = format_args!("{theirs:#010x}"),
                        guard_side = format_args!("{gs_now:#010x}"),
                        "mod menu: bodyguard and your partner fighting: stopped"
                    );
                    if guard_on_partner {
                        let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                        (g.target, g.chasing, g.pace) = (None, false, 0);
                    }
                    if partner_on_guard {
                        let () = native!(natives::CLEAR_PED_TASKS, a, false, false);
                    }
                }
            }
            self.foes.retain(|(f, _)| *f != a);
            self.marked.retain(|m| *m != a);
            for g in self.list.iter_mut().filter(|g| g.target == Some(a)) {
                let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
                (g.target, g.chasing, g.pace) = (None, false, 0);
                tracing::info!("mod menu: bodyguard: was set on your partner: stood down");
            }
        }
        let guards_end = side.len();
        side.extend(allies.iter().copied());
        let hurt: Vec<Guid> = side
            .iter()
            .copied()
            .filter(|e| {
                let any: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ANY_PED, *e);
                any
            })
            .collect();
        if !hurt.is_empty() {
            tracing::info!(you = hurt.contains(&me), guards = hurt.iter().filter(|h| **h != me).count(), "mod menu: bodyguards: someone was hurt");
        }
        let around = nearby_peds(me);
        let seen = around.len();
        for p in around {
            if p == me || self.is_guard(p) || allies.contains(&p) || down(p) || coords(p).far(here) > THREAT_RADIUS {
                continue;
            }
            // "In combat with you" only while near (35 m): one that ran off stays "in combat" for minutes (2026-12-09).
            let near = coords(p).far(here) < 35.0;
            let attacks = (near && (in_combat(p, me) || allies.iter().any(|a| in_combat(p, *a))))
                || hurt.iter().any(|h| {
                    let by: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, *h, p, true, false);
                    by
                });
            let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
            let fights_guard = near && !self.friendly(theirs, my_side) && side[1..guards_end].iter().any(|g| in_combat(p, *g));
            if attacks {
                // Attacked you or hurt a guard: everyone's foe now, not just one post's.
                self.intruders.retain(|(i, _)| *i != p);
            }
            if attacks || fights_guard {
                match self.foes.iter_mut().find(|(f, _)| *f == p) {
                    Some(f) => f.1 = now,
                    None => self.foes.push((p, now)),
                }
            }
        }
        for e in hurt {
            let () = native!(natives::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, e);
        }
        let list: Vec<Guid> = self.list.iter().map(|g| g.ped).collect();
        let marked = &self.marked;
        self.foes.retain(|(f, seen)| {
            let range = if marked.contains(f) { TAKEDOWN_RANGE } else { THREAT_RADIUS * 1.5 };
            !down(*f) && !list.contains(f) && now - *seen < FORGET && coords(*f).far(here) < range
        });
        let foes = &self.foes;
        self.intruders.retain(|(i, _)| foes.iter().any(|(f, _)| f == i));
        if (seen.min(1), self.foes.len()) != (self.logged.0.min(1), self.logged.1) {
            tracing::info!(peds_around = seen, foes = self.foes.len(), "mod menu: bodyguards: threats");
            self.logged = (seen, self.foes.len());
        }
    }

    /// Hit watch (2026-12-16: "the log is wrong" — guards seen shooting you while the aim log said hit_you=false):
    /// every tick, when your health dropped, which guards the game says hurt you (two checks), and which were shooting.
    fn watch_hits(&mut self, me: Guid) {
        let health: i32 = native!(natives::GET_ENTITY_HEALTH, me);
        let before = std::mem::replace(&mut self.my_health, health);
        if before == 0 || health >= before {
            return;
        }
        let mut by = Vec::new();
        for (i, g) in self.list.iter().enumerate() {
            let any: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, me, g.ped, true, false);
            let last: bool = natives::has(natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY)
                && native!(natives::IS_ENTITY_LAST_DAMAGED_BY_ENTITY, me, g.ped, true, false);
            let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
            let fighting_you = in_combat(g.ped, me);
            if any || last || shooting || fighting_you {
                let model: u64 = native!(natives::GET_ENTITY_MODEL, g.ped);
                by.push(format!(
                    "guard{i} model={model:#x} hurt_you={any} last_hit_you={last} shooting={shooting} fighting_you={fighting_you}"
                ));
            }
        }
        tracing::info!(lost = before - health, health, guards = ?by, "mod menu: bodyguards: you were hurt");
        let () = native!(natives::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, me);
    }

    /// The menu's guard options (loaded on first use).
    pub(super) fn options(&mut self) -> Options {
        let o = *self.options.get_or_insert_with(load_options);
        CHOSEN.store(o.weapon, std::sync::atomic::Ordering::Relaxed);
        FRIENDLY_FIRE.store(o.friendly_fire, std::sync::atomic::Ordering::Relaxed);
        o
    }

    /// The menu's Friendly fire row: you and your guards can hurt each other, or not (the default).
    pub(super) fn toggle_friendly_fire(&mut self, me: Guid) -> String {
        let mut o = self.options();
        o.friendly_fire = !o.friendly_fire;
        self.options = Some(o);
        save_options(o);
        FRIENDLY_FIRE.store(o.friendly_fire, std::sync::atomic::Ordering::Relaxed);
        let (my_side, guard_side) = self.sides(me);
        for g in &self.list {
            make_ours(g.ped, my_side, guard_side);
        }
        tracing::info!(friendly_fire = o.friendly_fire, "persistent bodyguards: friendly fire");
        format!("Friendly fire: {}", if o.friendly_fire { "on" } else { "off" })
    }

    /// The menu's Weapon row: every guard is handed `key` (0: the loadout only), now and when made.
    pub(super) fn set_weapon(&mut self, key: u32, name: &str) -> String {
        let mut o = self.options();
        o.weapon = key;
        self.options = Some(o);
        save_options(o);
        CHOSEN.store(key, std::sync::atomic::Ordering::Relaxed);
        for g in &mut self.list {
            g.given = 0;
        }
        self.next_options = None;
        tracing::info!(weapon = format_args!("{key:#010x}"), name, "persistent bodyguards: guards' weapon");
        if key == 0 { "Guard weapon: default".into() } else { format!("Guard weapon: {name}") }
    }

    /// What guard `ped` carries now, for its LOADOUT list: (its weapon set, its own weapon).
    pub(super) fn loadout(&mut self, ped: Guid) -> Option<(usize, Option<u32>)> {
        let g = self.list.iter().find(|g| g.ped == ped)?;
        let set = match g.post {
            Some(i) => self.posts.get_or_insert_with(load_posts).get(i).map_or(0, |p| p.weapons),
            None => self.roster.get_or_insert_with(load_roster).iter().find(|m| m.ped == ped).map_or(0, |m| m.weapons),
        };
        Some((set, own_weapon(ped)))
    }

    /// A pick in guard `ped`'s LOADOUT list (2026-12-21): given now, saved with the guard (its roster line, or its
    /// post's), so it carries it after a reload or a restart.
    pub(super) fn set_loadout(&mut self, ped: Guid, pick: Loadout, name: &str) -> String {
        let Some(at) = self.list.iter().position(|g| g.ped == ped && g.dead_at.is_none()) else {
            return "Not your bodyguard".into();
        };
        let own = match pick {
            Loadout::Default => None,
            Loadout::Set(_) => Some(0),
            Loadout::Weapon(key) => Some(key),
        };
        set_own(ped, own);
        if let Loadout::Set(i) = pick {
            give_weapon_set(ped, i);
        }
        let post = self.list[at].post;
        self.list[at].given = 0;
        self.next_options = None;
        match post {
            Some(i) => {
                let posts = self.posts.get_or_insert_with(load_posts);
                if let Some(p) = posts.get_mut(i) {
                    p.own = own;
                    if let Loadout::Set(s) = pick {
                        p.weapons = s;
                    }
                    save_posts(posts);
                }
            }
            None => {
                let roster = self.roster.get_or_insert_with(load_roster);
                if let Some(m) = roster.iter_mut().find(|m| m.ped == ped) {
                    m.own = own;
                    if let Loadout::Set(s) = pick {
                        m.weapons = s;
                    }
                    save_roster(roster);
                }
            }
        }
        let g = &self.list[at];
        if g.armed {
            arm(g.ped, true);
        }
        tracing::info!(?pick, name, posted = post.is_some(), "persistent bodyguards: guard loadout");
        format!("Guard loadout: {name}")
    }

    /// The menu's Godmode row: on or off for every guard.
    pub(super) fn toggle_godmode(&mut self) -> String {
        let mut o = self.options();
        o.godmode = !o.godmode;
        self.options = Some(o);
        save_options(o);
        if !o.godmode {
            for g in &self.list {
                let () = native!(natives::SET_ENTITY_INVINCIBLE, g.ped, false);
            }
        }
        self.next_options = None;
        tracing::info!(godmode = o.godmode, "persistent bodyguards: guards' godmode");
        format!("Guard godmode: {}", if o.godmode { "on" } else { "off" })
    }

    /// Every second: godmode kept on (the game may undo it), and the menu's weapon handed to each guard that hasn't
    /// been handed it (ViceHook's giveWeapon, which waits a few frames for the game).
    fn mind_options(&mut self, now: Instant) {
        if self.next_options.is_some_and(|t| now < t) {
            return;
        }
        self.next_options = Some(now + Duration::from_secs(1));
        let o = self.options();
        let give = vh::get().and_then(|h| h.give_weapon);
        for g in &mut self.list {
            if g.dead_at.is_some() {
                continue;
            }
            if o.godmode {
                let () = native!(natives::SET_ENTITY_INVINCIBLE, g.ped, true);
            }
            let want = own_weapon(g.ped).unwrap_or(o.weapon);
            if want == 0 || g.given == want {
                continue;
            }
            g.given = want;
            let had: bool = native!(natives::HAS_PED_WEAPON, g.ped, want, 0i32, false);
            let got = had || give.is_some_and(|give| give(vh::Entity { a: g.ped.low, b: g.ped.high }, want) != 0);
            tracing::info!(weapon = format_args!("{want:#010x}"), had, got, can = give.is_some(), "persistent bodyguards: weapon handed");
            if got && g.armed {
                let () = native!(natives::SET_CURRENT_PED_WEAPON, g.ped, want, true, 0i32, false, false, 0i32);
            }
        }
    }

    /// Every frame: every 300 ms, what each guard should be doing.
    pub(super) fn tick(&mut self, me: Guid, now: Instant) {
        if self.next.is_some_and(|t| now < t) {
            return;
        }
        self.mind_dots();
        // The menu's options first: friendly fire decides how guards made this tick are set up.
        self.options();
        let here = coords(me);
        self.mind_posts(me, here, now);
        self.mind_roster(me, now);
        if self.list.is_empty() {
            return;
        }
        self.watch_posts(me, now);
        self.next = Some(now + Duration::from_millis(300));
        // Gone, or dead for 10 s (the body left a moment): off the list. A follower that died is off the saved list too.
        let mut died = Vec::new();
        self.list.retain_mut(|g| {
            if !exists(g.ped) {
                return false;
            }
            if g.dead_at.is_none() && down(g.ped) {
                g.dead_at = Some(now);
                if g.post.is_none() {
                    died.push(g.ped);
                }
                super::say("Guard down");
            }
            if g.dead_at.is_some_and(|d| now - d > Duration::from_secs(10)) {
                let mut handle = g.ped;
                let () = native!(natives::DELETE_PED, &raw mut handle);
                return false;
            }
            true
        });
        for ped in died {
            self.lost(ped);
        }
        self.mind_options(now);
        self.tidy_marks();
        self.watch_hits(me);
        if self.list.is_empty() {
            return;
        }
        let (my_side, guard_side) = self.sides(me);
        // Every 2 s: back on your side and in your group (game scripts reset peds); not mid-fight (the group's follow
        // task cancels combat, and resetting combat restarts the shooting).
        if self.next_regroup.is_none_or(|t| now >= t) {
            self.next_regroup = Some(now + Duration::from_secs(2));
            let peds: Vec<(Guid, bool)> = self.list.iter().filter(|g| g.dead_at.is_none()).map(|g| (g.ped, g.stay)).collect();
            // A guard on a car order or driving the follow car stays out of your group (2026-12-21: group members get
            // out of a car when you, their leader, are on foot: the DRIVE ME guard left the wheel 2 s after).
            let errand_guard = self.errand.map(|(p, _)| p).filter(|_| !self.driver_rejoined);
            let away_from_group = [errand_guard, self.chosen_driver];
            for (p, stays) in peds {
                make_ours(p, my_side, guard_side);
                if self.foes.is_empty() {
                    harden(p);
                    if !self.stay && !stays && !away_from_group.contains(&Some(p)) {
                        self.join(p, me);
                    }
                }
            }
        }
        let car = vehicle(me);
        let in_air: bool = native!(natives::IS_ENTITY_IN_AIR, me);
        self.scan_foes(me, here, now);
        let tell = self.next_register.is_none_or(|t| now >= t);
        if tell {
            self.next_register = Some(now + Duration::from_secs(2));
        }
        // Foes nearest you first; each guard keeps its own until it is down.
        let mut foes: Vec<(f32, Guid)> = self.foes.iter().map(|(f, _)| (coords(*f).far(here), *f)).collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let foe_list: Vec<Guid> = foes.iter().map(|(_, f)| *f).collect();
        let intruders = self.intruders.clone();
        let marked = self.marked.clone();
        let mut taken: Vec<Guid> = Vec::new();
        // Seats guards are walking to this tick (two guards don't head for one door).
        let mut claimed: Vec<i32> = Vec::new();
        let my_speed = speed(me);
        let group = self.group_of(me);
        let all_stay = self.stay;
        // The second car (guards your car has no seat for), and the seats guards are walking to in it this tick.
        let mut convoy = if car.is_some() { self.convoy.filter(|c| exists(*c) && Some(*c) != car) } else { None };
        if self.convoy.is_some() && convoy.is_none() {
            tracing::info!(you_in_car = car.is_some(), still_there = self.convoy.is_some_and(exists), "mod menu: bodyguards: the second car dropped");
        }
        let mut convoy_claimed: Vec<i32> = Vec::new();
        // The driver's seat number in this game: the seat you sit in while driving your car (-1 as in GTA V, or 0).
        let driver_seat = car.map_or(-1, |v| {
            if !natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
                return -1;
            }
            let at_minus: Guid = native!(natives::GET_PED_IN_VEHICLE_SEAT, v, -1i32);
            let at_zero: Guid = native!(natives::GET_PED_IN_VEHICLE_SEAT, v, 0i32);
            if at_minus == me { -1 } else if at_zero == me { 0 } else { -1 }
        });
        if car.is_some() && self.logged_driver_seat != Some(driver_seat) {
            tracing::info!(driver_seat, "mod menu: bodyguards: the driver's seat number");
            self.logged_driver_seat = Some(driver_seat);
        }
        let busy = self.errand.map(|(p, _)| p);
        // FOLLOW ME IN THIS CAR (v2, 2026-12-21): your guards get into the chosen car and follow you in it, on foot or
        // driving; you getting into it yourself ends it (they ride with you as usual).
        let driver_ok = self.chosen_driver.is_some_and(|d| self.list.iter().any(|g| g.ped == d && g.dead_at.is_none()) && exists(d) && !down(d));
        if self.chosen_car.is_some() && (self.chosen_car.is_some_and(|c| !exists(c) || car == Some(c)) || !driver_ok) {
            tracing::info!(gone = self.chosen_car.is_some_and(|c| !exists(c)), driver_ok, "persistent bodyguards: follow car: over");
            self.chosen_car = None;
            self.chosen_driver = None;
        }
        let chosen_car = self.chosen_car;
        let chosen_driver = self.chosen_driver;
        let chosen = false;
        let mut chosen_claimed: Vec<i32> = Vec::new();
        for (slot, g) in self.list.iter_mut().enumerate() {
            if g.dead_at.is_some() || Some(g.ped) == busy {
                continue;
            }
            let stay = all_stay || g.stay;
            let theirs = vehicle(g.ped);
            let at = coords(g.ped);
            let distance = at.far(here);
            // Loyal: the game says it is fighting you twice running: put back on your side, its fight dropped.
            g.fighting_you = if in_combat(g.ped, me) { g.fighting_you.saturating_add(1) } else { 0 };
            if g.fighting_you >= 2 {
                // 2026-12-14: every turn in a run fell while the player was wanted (3-4 stars), as Lucia. Log why.
                let guard_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, g.ped);
                let hit_by_you: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, g.ped, me, true, false);
                let model: u64 = native!(natives::GET_ENTITY_MODEL, g.ped);
                let foe_sides: Vec<String> = foe_list
                    .iter()
                    .map(|f| {
                        let s: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, *f);
                        format!("{s:#010x}")
                    })
                    .collect();
                tracing::info!(
                    model = format_args!("{model:#018x}"),
                    original_side = format_args!("{:#010x}", original_side(g.ped)),
                    guard_side = format_args!("{guard_side:#010x}"),
                    your_side = format_args!("{my_side:#010x}"),
                    hit_by_you,
                    foes = foe_list.len(),
                    ?foe_sides,
                    "mod menu: bodyguard turned on you: put back on your side"
                );
                let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                make_ours(g.ped, my_side, guard_side);
                let () = native!(natives::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, g.ped);
                harden(g.ped);
                g.target = None;
                g.pace = 0;
                g.fighting_you = 0;
                // Straight at a real foe, so its combat AI has someone other than you to pick.
                if let Some(&foe) = foe_list.iter().find(|f| !taken.contains(f)).or(foe_list.first()) {
                    fight(g, foe, now);
                }
            }
            if g.target.is_some_and(|t| !foe_list.contains(&t)) {
                g.target = None;
                g.chasing = false;
            }
            // The follow car's driver (it keeps following through fights).
            if let Some(c) = chosen_car
                && Some(g.ped) == chosen_driver
            {
                if follow_in(g, c, me, car, now, &mut chosen_claimed) {
                    g.last_distance = distance;
                    continue;
                }
            }
            // Ride with you: a moment for the group to walk in, then seated.
            match car.filter(|_| !stay) {
                Some(v) if theirs == Some(v) => {
                    g.seat_since = None;
                    g.enter_told = None;
                    g.ride = Some(v);
                }
                // In the second car: its driver follows yours (told again every 3 s).
                Some(v) if theirs.is_some() && theirs == convoy => {
                    g.seat_since = None;
                    g.ride = theirs;
                    let c = theirs.unwrap_or_default();
                    let driver: Guid = if natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
                        native!(natives::GET_PED_IN_VEHICLE_SEAT, c, driver_seat)
                    } else {
                        Guid::default()
                    };
                    if driver == g.ped
                        && natives::has(natives::TASK_VEHICLE_DRIVE_TO_COORD)
                        && g.enter_told.is_none_or(|t| now - t > Duration::from_secs(1))
                    {
                        // Kerosene's Auto Drive call (works in game): to 10 m behind your car, re-aimed every second,
                        // a little faster than you (15 to 50 m/s), its "Fast (avoids traffic)" style 786468, stop at
                        // 7.5 m.
                        let behind = offset(v, 0.0, -10.0);
                        let pace = (speed(v) + 6.0).clamp(15.0, 50.0);
                        if self_escort_logged(c) {
                            tracing::info!(gap = distance, pace, "mod menu: bodyguard: driving the second car after yours (drive task: calling)");
                        }
                        let () = native!(
                            natives::TASK_VEHICLE_DRIVE_TO_COORD,
                            g.ped,
                            c,
                            behind,
                            pace,
                            1i32,
                            0u32,
                            786_468i32,
                            7.5f32,
                            -1.0f32
                        );
                        g.enter_told = Some(now);
                    }
                }
                // Your car is full and the guard is left far behind (where it was put beside you before: 2026-12-16
                // "keeps teleported to me"): a car of your car's model made beside it, and it put in (driver first,
                // then passengers); out of your sight, so no walking.
                // 2026-12-17: any guard left that far behind (not only when your car is full): it was put in your car.
                Some(v) if theirs.is_none() && g.target.is_none() && distance > CATCH_UP => {
                    if convoy.is_none() {
                        convoy = car_like(v, at, native!(natives::GET_ENTITY_HEADING, me));
                    }
                    if let Some(c) = convoy {
                        let driver_free = !convoy_claimed.contains(&driver_seat) && {
                            let d: Guid = if natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
                                native!(natives::GET_PED_IN_VEHICLE_SEAT, c, driver_seat)
                            } else {
                                Guid::default()
                            };
                            d.some().is_none() || !exists(d)
                        };
                        let seat = if driver_free { Some(driver_seat) } else { free_seat(c, &convoy_claimed) };
                        if let Some(s) = seat {
                            convoy_claimed.push(s);
                            let () = native!(natives::SET_PED_INTO_VEHICLE, g.ped, c, s);
                            let inside = vehicle(g.ped) == Some(c);
                            tracing::info!(seat = s, inside, "mod menu: bodyguard: put in the second car");
                            if inside {
                                g.ride = Some(c);
                            }
                        }
                        // Not put beside you this tick either way (the catch-up below).
                        g.enter_told = Some(now);
                    }
                }
                // Your car is full: the guard takes the second car (driver first, then its passengers).
                Some(v) if (SECOND_CAR || chosen) && theirs.is_none() && g.target.is_none() && free_seat(v, &claimed).is_none() => {
                    if convoy.is_none() {
                        convoy = nearby_car(at, v);
                        tracing::info!(found = convoy.is_some(), "mod menu: bodyguards: your car is full: a second car");
                    }
                    if let Some(c) = convoy
                        && g.enter_told.is_none_or(|t| now - t > Duration::from_secs(4))
                    {
                        let driver_free = !convoy_claimed.contains(&driver_seat) && {
                            let d: Guid = if natives::has(natives::GET_PED_IN_VEHICLE_SEAT) {
                                native!(natives::GET_PED_IN_VEHICLE_SEAT, c, driver_seat)
                            } else {
                                Guid::default()
                            };
                            d.some().is_none() || !exists(d)
                        };
                        let seat = if driver_free { Some(driver_seat) } else { free_seat(c, &convoy_claimed) };
                        if let Some(s) = seat {
                            convoy_claimed.push(s);
                            let () = native!(natives::TASK_ENTER_VEHICLE, g.ped, c, 10000i32, s, 2.0f32, 0i32);
                            g.enter_told = Some(now);
                            tracing::info!(seat = s, "mod menu: bodyguard: walking to the second car");
                        }
                    }
                }
                Some(v) if theirs.is_none() && g.target.is_none() => {
                    // Near: walk to a free door and get in, as the game's own passengers do (told again every 4 s).
                    // Put in the seat only when far, or still out after 10 s (you drove off, a blocked door).
                    let since = *g.seat_since.get_or_insert(now);
                    let waited = now - since;
                    if distance < 25.0 && waited < Duration::from_secs(10) {
                        if g.enter_told.is_none_or(|t| now - t > Duration::from_secs(4))
                            && let Some(s) = free_seat(v, &claimed)
                        {
                            claimed.push(s);
                            let () = native!(natives::TASK_ENTER_VEHICLE, g.ped, v, 8000i32, s, 2.0f32, 0i32);
                            g.enter_told = Some(now);
                            tracing::info!(seat = s, distance, "mod menu: bodyguard: walking to the car");
                        }
                    } else if waited >= Duration::from_secs(10) && distance <= CATCH_UP && seat(g, v) {
                        tracing::info!(distance, waited_ms = waited.as_millis() as u64, "mod menu: bodyguard: put in the car");
                        g.seat_since = None;
                        g.enter_told = None;
                    }
                }
                _ => g.seat_since = None,
            }
            // Out when you get out.
            if car.is_none() && theirs.is_some() && theirs == g.ride {
                match g.exit_since {
                    None => {
                        g.exit_since = Some(now);
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                    }
                    Some(t) if now - t > Duration::from_secs(4) && !in_air => {
                        let (x, y) = SLOTS[slot % MOST_GUARDS];
                        super::put(g.ped, offset(me, x, y), native!(natives::GET_ENTITY_HEADING, me));
                        g.exit_since = None;
                        g.ride = None;
                    }
                    _ => {}
                }
            } else if theirs.is_none() {
                g.exit_since = None;
                if car.is_none() {
                    g.ride = None;
                }
            }
            if tell {
                for f in &foe_list {
                    let () = native!(natives::REGISTER_TARGET, g.ped, *f, true);
                }
            }
            // Fight: one combat task, kept until that target is down. Not while riding in your moving car.
            let riding = car.is_some() && theirs == car && car.is_some_and(|v| speed(v) > 3.0);
            if !foe_list.is_empty() {
                // Out of the group once (its follow task cancels combat), not every tick: each call reset the fight.
                if let Some(group) = group
                    && native!(natives::IS_PED_GROUP_MEMBER, g.ped, group, false)
                {
                    let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                    let () = native!(natives::REMOVE_PED_DEFENSIVE_AREA, g.ped, false);
                }
                if !riding {
                    // Every guard fights: its own target while that one is still a foe, else the foe the fewest guards
                    // are on (2026-12-11: one guard per foe left the rest standing still with two attackers).
                    let on = |f: &Guid| taken.iter().filter(|t| *t == f).count();
                    // A post's intruder is its guard's alone.
                    let mine = |f: &Guid| intruders.iter().find(|(i, _)| i == f).is_none_or(|(_, owner)| *owner == g.ped);
                    let best = g.target.filter(|t| foe_list.contains(t) && mine(t)).or_else(|| foe_list.iter().copied().filter(|f| mine(f)).min_by_key(|f| on(f)));
                    if let Some(best) = best {
                        taken.push(best);
                        let lost = g.target != Some(best);
                        let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
                        let quiet = Guard::since(g.tasked, now) >= Duration::from_secs(6) && !shooting && !in_combat(g.ped, best);
                        let gap = at.far(coords(best));
                        // v3 (2026-12-21): a guard in the follow car got a fight there and drove off with it: out first.
                        if (marked.contains(&best) || (theirs.is_some() && theirs == chosen_car)) && theirs.is_some() {
                            // Never fought from a vehicle (it drives off): out first.
                            if lost || Guard::since(g.tasked, now) > Duration::from_secs(3) {
                                let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
                                (g.target, g.tasked, g.pace) = (Some(best), Some(now), 0);
                            }
                        } else if marked.contains(&best) && gap > CHASE_FROM {
                            // A TAKEDOWN target running off (2026-12-16 log: the guard stood still, the target went from
                            // 25 m to 110 m and got away): run after it, then fight once close.
                            if !g.chasing || lost || Guard::since(g.tasked, now) > Duration::from_secs(2) {
                                if !g.chasing {
                                    tracing::info!(gap, "mod menu: bodyguard: chasing the takedown target");
                                }
                                let () = native!(natives::TASK_GO_TO_ENTITY, g.ped, best, -1i32, 3.0f32, CHASE_TO);
                                (g.chasing, g.target, g.tasked, g.pace) = (true, Some(best), Some(now), 0);
                            }
                        } else if lost || quiet || g.chasing {
                            g.chasing = false;
                            fight(g, best, now);
                            if marked.contains(&best) {
                                // It moves in on the target rather than standing where it is.
                                let () = native!(natives::SET_PED_COMBAT_MOVEMENT, g.ped, WILL_ADVANCE);
                            }
                        }
                    }
                }
            }
            // Keep up once the fight is over (you teleported, or it got stuck far behind).
            // Not while it walks to a car (2026-12-16: one walking to the second car was put back beside you).
            let boarding = g.enter_told.is_some_and(|t| now - t < Duration::from_secs(12));
            if !stay && !in_air && !boarding && theirs.is_none() && foe_list.is_empty() && distance > CATCH_UP && Guard::since(g.leashed, now) > Duration::from_secs(4) {
                let (x, y) = SLOTS[slot % MOST_GUARDS];
                super::put(g.ped, offset(me, x, y), native!(natives::GET_ENTITY_HEADING, me));
                g.leashed = Some(now);
                g.pace = 0;
            }
            // Follow when there is nobody to shoot, at your pace (a step up when behind).
            if theirs.is_some() || g.target.is_some() {
                g.pace = 0;
            }
            let at_post = g.post.is_some() && !g.free;
            if stay && !at_post && g.target.is_none() && g.pace == 0 && Guard::since(g.tasked, now) > Duration::from_secs(5) {
                // A fight over, or just told to stay: stand guard where they are, arms crossed.
                stand_guard(g.ped, g.armed);
                g.tasked = Some(now);
                // Standing (4): not told again until a fight or a ride resets it.
                g.pace = 4;
            }
            if !stay && g.target.is_none() && car.is_none() && theirs.is_none() {
                let own_speed = speed(g.ped);
                let bolting = g.pace == 0 && g.last_distance > 1.0 && distance > g.last_distance + 1.2 && own_speed > 3.0;
                let mut pace: u8 = if my_speed < 2.2 { 1 } else if my_speed < 5.0 { 2 } else { 3 };
                if distance > 7.0 {
                    pace = (pace + 1).min(3);
                }
                if distance > 6.0 && own_speed < 0.3 {
                    g.stuck.get_or_insert(now);
                } else {
                    g.stuck = None;
                }
                let cooled = Guard::since(g.tasked, now) > Duration::from_secs(1);
                let drifted = cooled && distance > 4.5 && own_speed < 0.4;
                let refresh = g.pace == 0
                    || drifted
                    || (bolting && cooled)
                    || (pace != g.pace && cooled)
                    || g.stuck.is_some_and(|s| now - s > Duration::from_millis(1500));
                if refresh {
                    if bolting {
                        let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                    }
                    follow(g.ped, me, slot, pace);
                    g.pace = pace;
                    g.tasked = Some(now);
                    g.stuck = None;
                }
            }
            g.last_distance = distance;
        }
        self.convoy = convoy;
        if self.chosen_car.is_some_and(|c| !exists(c)) {
            self.chosen_car = None;
        }
        self.mind_errand(me, now);
    }

    /// Each guard alive has its dot on the map (ViceHook moves it with the guard); a guard gone loses it.
    fn mind_dots(&mut self) {
        let Some(h) = vh::get() else { return };
        let (Some(add), Some(remove)) = (h.marker_add, h.marker_remove) else { return };
        let live: Vec<Guid> = self.list.iter().filter(|g| g.dead_at.is_none() && exists(g.ped)).map(|g| g.ped).collect();
        self.dots.retain(|(p, id)| {
            let keep = live.contains(p);
            if !keep && *id != 0 {
                remove(*id);
            }
            keep
        });
        for p in live {
            if !self.dots.iter().any(|(q, _)| *q == p) {
                let id = add(vh::Entity { a: p.low, b: p.high }, DOT_STYLE).max(0);
                tracing::info!(id, "persistent bodyguards: guard dot on the map");
                self.dots.push((p, id));
            }
        }
    }

    /// A car order from the ORDERS list on `car` (2026-12-21).
    pub(super) fn car_order(&mut self, car: Guid, order: CarOrder, me: Guid) -> String {
        if order == CarOrder::Release {
            let d = self.chosen_driver.take();
            self.chosen_car = None;
            if let Some(d) = d {
                if vehicle(d).is_some() {
                    let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, d, 0i32, 0i32);
                }
                if let Some(g) = self.list.iter_mut().find(|g| g.ped == d) {
                    (g.pace, g.tasked, g.enter_told, g.ride) = (0, None, None, None);
                }
            }
            tracing::info!("persistent bodyguards: car order: follow car released");
            return "Guard getting out".into();
        }
        // FOLLOW ME IN THIS CAR on a car someone drives (2026-12-21: the guard was put in its seat and the driver
        // popped out): the guard gets the wheel as STEAL IT does first, then follows.
        if order == CarOrder::Follow && driver_of(car).is_some_and(|d| d != me && !self.is_guard(d)) {
            self.chosen_car = None;
            self.chosen_driver = None;
            return self.board_for(car, order, me, "Guard taking that car, then following you");
        }
        if order == CarOrder::Follow {
            let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, car, true, true);
            self.chosen_car = Some(car);
            tracing::info!("persistent bodyguards: car order: follow in this car");
            let at = coords(car);
            let Some(d) = self
                .list
                .iter_mut()
                .filter(|g| g.dead_at.is_none() && g.post.is_none())
                .min_by(|a, b| coords(a.ped).far(at).total_cmp(&coords(b.ped).far(at)))
            else {
                self.chosen_car = None;
                return "No free guard for that".into();
            };
            (d.enter_told, d.target, d.pace) = (None, None, 0);
            let () = native!(natives::CLEAR_PED_TASKS, d.ped, false, false);
            let () = native!(natives::REMOVE_PED_FROM_GROUP, d.ped);
            self.chosen_driver = Some(d.ped);
            return "A guard will follow you in this car".into();
        }
        let words = match order {
            CarOrder::Steal => "Guard taking that car",
            _ => "Guard taking the wheel. Get in",
        };
        self.board_for(car, order, me, words)
    }

    /// The nearest free guard (the follow car's own driver for that car) is sent to `car`'s wheel for `order`.
    fn board_for(&mut self, car: Guid, order: CarOrder, me: Guid, words: &str) -> String {
        let at = coords(car);
        // The follow car's own driver drives you (it is no longer the follow car).
        let follow_driver = if self.chosen_car == Some(car) {
            self.chosen_car = None;
            self.chosen_driver.take()
        } else {
            None
        };
        let Some(g) = follow_driver.or_else(|| {
            self.list
                .iter()
                .filter(|g| g.dead_at.is_none() && g.post.is_none() && g.target.is_none())
                .min_by(|a, b| coords(a.ped).far(at).total_cmp(&coords(b.ped).far(at)))
                .map(|g| g.ped)
        }) else {
            return "No free guard for that".into();
        };
        if let Some((old, _)) = self.errand.take() {
            let () = native!(natives::CLEAR_PED_TASKS, old, false, false);
        }
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, car, true, true);
        // Out of your group while on the order (it rejoins after: end_errand).
        let () = native!(natives::REMOVE_PED_FROM_GROUP, g);
        // Unlocked (1, as GTA V), so the guard isn't stuck at a locked door.
        if natives::has(natives::SET_VEHICLE_DOORS_LOCKED) {
            let () = native!(natives::SET_VEHICLE_DOORS_LOCKED, car, 1i32);
        }
        let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
        self.errand = Some((g, Errand::Board { car, then: order, since: Instant::now(), told: None, pulled: None }));
        tracing::info!(?order, distance = coords(g).far(at), you = coords(me).far(at), "persistent bodyguards: car order");
        words.into()
    }

    /// The DRIVE ME driver back in your group (you are getting in: as its leader you get in as a friend).
    pub(super) fn rejoin_driver(&mut self, me: Guid) {
        if let Some((g, Errand::Drive { .. })) = self.errand {
            self.join(g, me);
            self.driver_rejoined = true;
            tracing::info!("persistent bodyguards: car order: driver back in your group");
        }
        // Getting into the follow car: it is over, its driver yours again (out of your group it fought you too).
        if let Some(d) = self.chosen_driver
            && let Some(c) = self.chosen_car
            && coords(me).far(coords(c)) < 8.0
        {
            self.chosen_car = None;
            self.chosen_driver = None;
            self.join(d, me);
            tracing::info!("persistent bodyguards: follow car: you're getting in: its driver back in your group");
        }
    }

    /// The car a guard waits at the wheel of for you to get in (DRIVE ME), when you are on foot within 8 m of it.
    pub(super) fn waiting_for_you(&self, me: Guid) -> Option<Guid> {
        if vehicle(me).is_some() {
            return None;
        }
        if let Some((g, Errand::Drive { car, rode: false, .. })) = self.errand {
            return (vehicle(g) == Some(car) && coords(me).far(coords(car)) < 8.0).then_some(car);
        }
        // The follow car with its driver at the wheel, too.
        let (c, d) = (self.chosen_car?, self.chosen_driver?);
        (vehicle(d) == Some(c) && coords(me).far(coords(c)) < 8.0).then_some(c)
    }

    /// Whether the follow car's driver is on a bike (GET OFF then).
    pub(super) fn follow_on_bike(&self) -> bool {
        self.chosen_driver.is_some_and(on_bike)
    }

    /// Whether `car` is the follow car (its ORDERS list offers GET OUT).
    pub(super) fn is_follow_car(&self, car: Guid) -> bool {
        self.chosen_car == Some(car)
    }

    /// Whether a guard is driving the car you sit in (the DRIVER list is offered).
    pub(super) fn driving_you(&self, me: Guid) -> bool {
        matches!(self.errand, Some((_, Errand::Drive { car, .. })) if vehicle(me) == Some(car))
    }

    /// Whether the guard driving you is stopped (the list reads GO ON then).
    pub(super) fn driver_stopped(&self) -> bool {
        matches!(self.errand, Some((_, Errand::Drive { stopped: true, .. })))
    }

    /// An order from the DRIVER list.
    pub(super) fn driver_order(&mut self, order: DriverOrder) -> String {
        let Some((_, Errand::Drive { to, step, stopped, told, .. })) = self.errand.as_mut() else {
            return "Nobody is driving you".into();
        };
        let words = match order {
            DriverOrder::Faster => {
                *step = (*step + 1).min(SPEEDS.len() - 1);
                *stopped = false;
                "Faster"
            }
            DriverOrder::Slower => {
                *step = step.saturating_sub(1);
                *stopped = false;
                "Slower"
            }
            DriverOrder::Stop => {
                *stopped = true;
                "Stopping"
            }
            DriverOrder::Go => {
                *stopped = false;
                "Going on"
            }
            DriverOrder::NewWaypoint => match waypoint() {
                Some(w) => {
                    *to = Some(w);
                    *stopped = false;
                    "Heading to the waypoint"
                }
                None => "Set a waypoint on the map first",
            },
        };
        // Told again on the next tick.
        *told = None;
        tracing::info!(?order, "persistent bodyguards: driver order");
        words.into()
    }

    /// Every tick: the guard on a car order, a step at a time; it goes back to following when done or stuck.
    fn mind_errand(&mut self, me: Guid, now: Instant) {
        let Some((g, errand)) = self.errand else { return };
        let car = errand.car();
        let alive = exists(g) && !down(g) && self.list.iter().any(|x| x.ped == g && x.dead_at.is_none());
        if !alive || !exists(car) {
            tracing::info!(alive, car = exists(car), "persistent bodyguards: car order: dropped");
            self.end_errand(g, me, None);
            say_later("Car order dropped");
            return;
        }
        let theirs = vehicle(g);
        let mine = vehicle(me);
        let at_wheel = theirs == Some(car) && driver_of(car) == Some(g);
        match errand {
            Errand::Board { then, since, told, pulled, .. } => {
                // You took the wheel yourself before the guard got there: nothing left to do.
                if mine == Some(car) && driver_of(car) == Some(me) {
                    tracing::info!(?then, "persistent bodyguards: car order: you're at the wheel: dropped");
                    self.end_errand(g, me, Some(car));
                    say_later("You're driving");
                    return;
                }
                // The pulled-out driver runs once out of the car.
                if let Some((d, false)) = pulled
                    && exists(d)
                    && vehicle(d).is_none()
                {
                    let () = native!(natives::TASK_FLEE_PED, d, g, 0i32, 0i32);
                    self.errand = Some((g, Errand::Board { car, then, since, told, pulled: Some((d, true)) }));
                    return;
                }
                if at_wheel {
                    tracing::info!(?then, secs = (now - since).as_secs(), "persistent bodyguards: car order: at the wheel");
                    if then == CarOrder::Follow {
                        self.errand = None;
                        self.chosen_car = Some(car);
                        self.chosen_driver = Some(g);
                        if let Some(x) = self.list.iter_mut().find(|x| x.ped == g) {
                            (x.pace, x.tasked, x.enter_told, x.ride) = (0, None, None, None);
                        }
                        say_later("Following you in this car");
                        return;
                    }
                    self.errand = Some((g, match then {
                        CarOrder::Steal => Errand::Bring { car, told: None, since: now },
                        _ => Errand::Drive { car, to: None, step: 1, stopped: true, told: None, rode: false, boarding: None },
                    }));
                    if then == CarOrder::DriveMe {
                        say_later("Get in. Set a waypoint and I'll drive");
                    }
                    return;
                }
                // STEAL IT with you near (v3): once the driver is out, the door is opened for you; nobody gets in.
                let near = flat(coords(car), coords(me)) < 15.0;
                let empty = driver_of(car).is_none_or(|d| d == g);
                // v4: only a car someone was pulled out of; an empty (parked) car is got into the game's way (its door, or
                // breaking in when locked), then the guard steps out beside you (Park, below).
                if then == CarOrder::Steal && near && empty && pulled.is_some() {
                    if theirs.is_none() {
                        let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
                    }
                    if natives::has(natives::SET_VEHICLE_DOOR_OPEN) {
                        let () = native!(natives::SET_VEHICLE_DOOR_OPEN, car, 0i32, false, false);
                    }
                    tracing::info!(inside = theirs.is_some(), "persistent bodyguards: car order: you're near: door opened for you");
                    self.end_errand(g, me, None);
                    say_later("Your car");
                    return;
                }
                if now - since > Duration::from_secs(45) {
                    tracing::info!("persistent bodyguards: car order: could not get to the wheel");
                    self.end_errand(g, me, None);
                    say_later("The guard couldn't get to the wheel");
                    return;
                }
                // Someone else at the wheel once the guard is at the door (or after 10 s): out, and running from it.
                let at_door = coords(g).far(coords(car)) < 3.5;
                if pulled.is_none()
                    && (at_door || now - since > Duration::from_secs(10))
                    && let Some(d) = driver_of(car).filter(|d| *d != g && *d != me)
                {
                    let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, d, 0i32, 0i32);
                    tracing::info!(at_door, "persistent bodyguards: car order: the driver pulled out");
                    self.errand = Some((g, Errand::Board { car, then, since, told, pulled: Some((d, false)) }));
                    return;
                }
                if told.is_none_or(|t| now - t > Duration::from_secs(6)) {
                    let () = native!(natives::TASK_ENTER_VEHICLE, g, car, 20000i32, DRIVER_SEAT, 2.0f32, WALK_IN);
                    self.errand = Some((g, Errand::Board { car, then, since, told: Some(now), pulled }));
                }
            }
            Errand::Bring { told, since, .. } => {
                let gap = flat(coords(car), coords(me));
                if gap < 15.0 || mine.is_some() {
                    self.errand = Some((g, Errand::Park { car, since: now }));
                    return;
                }
                if !at_wheel || now - since > Duration::from_secs(240) {
                    tracing::info!(at_wheel, "persistent bodyguards: car order: bringing the car stopped");
                    self.end_errand(g, me, None);
                    return;
                }
                if told.is_none_or(|t| now - t > Duration::from_secs(3)) {
                    drive_to(g, car, coords(me), SPEEDS[2], 8.0);
                    self.errand = Some((g, Errand::Bring { car, told: Some(now), since }));
                }
            }
            Errand::Park { since, .. } => {
                if theirs.is_none() {
                    if natives::has(natives::SET_VEHICLE_DOOR_OPEN) {
                        let () = native!(natives::SET_VEHICLE_DOOR_OPEN, car, 0i32, false, false);
                    }
                    tracing::info!("persistent bodyguards: car order: car brought, door open");
                    self.end_errand(g, me, None);
                    say_later("Your car is here");
                    return;
                }
                // Out once the car is still (or after 6 s).
                if speed(car) < 0.6 || now - since > Duration::from_secs(6) {
                    if now - since > Duration::from_secs(1) {
                        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g, 0i32, 0i32);
                    }
                } else {
                    drive_to(g, car, coords(car), 0.0, 50.0);
                }
            }
            Errand::Drive { to, step, stopped, told, rode, boarding, .. } => {
                let inside = mine == Some(car);
                // Never a fight with you (2026-12-21: the driver fought you getting in).
                if in_combat(g, me) {
                    let () = native!(natives::CLEAR_PED_TASKS, g, false, false);
                    self.join(g, me);
                    self.driver_rejoined = true;
                    tracing::info!(inside, "persistent bodyguards: car order: the driver was fighting you: stopped");
                    return;
                }
                // In the car with you: in your group (riding as a friend).
                if inside && !self.driver_rejoined {
                    self.join(g, me);
                    self.driver_rejoined = true;
                }
                // You got out after riding: the drive is over (the guard gets out with you, as usual).
                if rode && !inside {
                    tracing::info!("persistent bodyguards: car order: you got out: drive over");
                    self.end_errand(g, me, Some(car));
                    return;
                }
                if !at_wheel {
                    tracing::info!("persistent bodyguards: car order: the driver left the wheel");
                    self.end_errand(g, me, theirs);
                    return;
                }
                let mut to = to;
                let mut stopped = stopped;
                let mut told = told;
                // You're in: first the other guards with you get in (10 s at most), held still meanwhile.
                let mut boarding = boarding;
                // Off (2026-12-21, user: the previous way was better): the guards are not waited for.
                let _ = boarding;
                let mut rode = rode;
                if let Some(since) = boarding {
                    let waiting = self.list.iter().any(|x| {
                        x.ped != g
                            && x.dead_at.is_none()
                            && x.post.is_none()
                            && !x.stay
                            && exists(x.ped)
                            && vehicle(x.ped) != Some(car)
                            && coords(x.ped).far(coords(car)) < 30.0
                    });
                    if waiting && now - since < Duration::from_secs(10) {
                        if told.is_none_or(|t| now - t > Duration::from_secs(2)) {
                            drive_to(g, car, coords(car), 0.0, 50.0);
                            told = Some(now);
                        }
                        self.errand = Some((g, Errand::Drive { car, to, step, stopped, told, rode: true, boarding }));
                        return;
                    }
                    tracing::info!(all_in = !waiting, secs = (now - since).as_secs(), "persistent bodyguards: car order: guards in, driving");
                    boarding = None;
                    rode = false;
                }
                if inside && !rode {
                    // You're in: off to the waypoint (or waiting for one).
                    to = waypoint();
                    stopped = to.is_none();
                    told = None;
                    if to.is_none() {
                        say_later("Set a waypoint, then DRIVER > NEW WAYPOINT");
                    }
                }
                if let Some(dest) = to
                    && !stopped
                    && flat(coords(car), dest) < 25.0
                {
                    tracing::info!("persistent bodyguards: car order: at the waypoint");
                    say_later("We're here");
                    stopped = true;
                    told = None;
                }
                // Waiting for you: a drive task holding it where it is (2026-12-21: idle at the wheel, the game pulled the
                // guard out for you; the follow car's driver, always on a drive task, let you in as a passenger).
                if !inside && told.is_none_or(|t| now - t > Duration::from_secs(2)) {
                    drive_to(g, car, coords(car), 0.0, 50.0);
                    told = Some(now);
                }
                if inside && told.is_none_or(|t| now - t > Duration::from_secs(8)) {
                    match to.filter(|_| !stopped) {
                        Some(dest) => drive_to(g, car, dest, SPEEDS[step], 20.0),
                        // Stopped: driven to where it is (it pulls up there).
                        None => drive_to(g, car, coords(car), 0.0, 50.0),
                    }
                    told = Some(now);
                }
                self.errand = Some((g, Errand::Drive { car, to, step, stopped, told, rode: rode || inside, boarding }));
            }
        }
    }

    /// The car order is over: the guard back to following you (out of the car with you as usual: `ride`).
    fn end_errand(&mut self, g: Guid, me: Guid, ride: Option<Guid>) {
        self.errand = None;
        self.driver_rejoined = false;
        if exists(g) && !down(g) {
            self.join(g, me);
        }
        if let Some(x) = self.list.iter_mut().find(|x| x.ped == g) {
            (x.pace, x.tasked, x.enter_told, x.seat_since) = (0, None, None, None);
            x.ride = ride.or(vehicle(g));
        }
        if vehicle(me).is_none() && vehicle(g).is_some() {
            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g, 0i32, 0i32);
        }
    }
}

/// Words for the notice, from the guards' tick (mods.rs shows them).
static LATER: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn say_later(words: &str) {
    tracing::info!(words, "persistent bodyguards: car order says");
    *LATER.lock().unwrap_or_else(|e| e.into_inner()) = Some(words.to_owned());
}

/// What a car order has to say, once.
pub(super) fn said() -> Option<String> {
    LATER.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// FOLLOW ME IN THIS CAR: `g` gets into `c` (the wheel first, then the other seats) and its driver follows you: 10 m
/// behind your car when you drive, a few metres off when you walk.
fn follow_in(g: &mut Guard, c: Guid, me: Guid, mine: Option<Guid>, now: Instant, _claimed: &mut Vec<i32>) -> bool {
    let gap = flat(coords(c), coords(me));
    g.pace = 0;
    g.ride = None;
    g.seat_since = None;
    g.target = None;
    if vehicle(g.ped) == Some(c) {
        if driver_of(c) == Some(g.ped) && g.enter_told.is_none_or(|t| now - t > Duration::from_secs(1)) {
            // You driving: 12 m behind your car, faster than you when behind (the convoy's fast style); far behind
            // (150 m, out of the drive's reach): put 30 m behind you. On foot: it waits within 20 m of you.
            if let Some(v) = mine
                && gap > 150.0
            {
                let heading: f32 = native!(natives::GET_ENTITY_HEADING, v);
                super::put(c, offset(v, 0.0, -30.0), heading);
                tracing::info!(gap, "persistent bodyguards: follow car: far behind: put behind you");
            }
            let (to, pace, style, stop) = match mine {
                Some(v) => (offset(v, 0.0, -12.0), (speed(v) + if gap > 30.0 { 15.0 } else { 4.0 }).clamp(15.0, 60.0), 786_468i32, 6.0f32),
                None if gap > 20.0 => (coords(me), if gap > 60.0 { 18.0 } else { 9.0 }, CAREFUL, 12.0f32),
                None => (coords(c), 0.0, CAREFUL, 50.0f32),
            };
            if g.aim_logged.is_none_or(|t| now - t > Duration::from_secs(5)) {
                tracing::info!(you_driving = mine.is_some(), gap, speed = speed(c), pace, "persistent bodyguards: follow car: driving after you");
                g.aim_logged = Some(now);
            }
            let () = native!(natives::TASK_VEHICLE_DRIVE_TO_COORD, g.ped, c, to, pace, 1i32, 0u32, style, stop, -1.0f32);
            g.enter_told = Some(now);
        }
        return true;
    }
    if vehicle(g.ped).is_some() {
        // In some other car (yours, before): out first.
        if g.enter_told.is_none_or(|t| now - t > Duration::from_secs(4)) {
            let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
            g.enter_told = Some(now);
        }
        return true;
    }
    let far = coords(g.ped).far(coords(c));
    // Only an empty car is got into from far (one with a driver popped the driver out).
    if far > 60.0 && driver_of(c).is_none() {
        let () = native!(natives::SET_PED_INTO_VEHICLE, g.ped, c, DRIVER_SEAT);
        tracing::info!(far, "persistent bodyguards: follow car: driver put in (far)");
    } else if g.enter_told.is_none_or(|t| now - t > Duration::from_secs(6)) {
        let () = native!(natives::TASK_ENTER_VEHICLE, g.ped, c, 20000i32, DRIVER_SEAT, 2.0f32, WALK_IN);
        g.enter_told = Some(now);
        tracing::info!(far, "persistent bodyguards: follow car: driver walking to it");
    }
    true
}

/// Seats `g` in a free seat of `car` (passengers first); whether it went in.
/// Whether the escort call was logged once (a fault after it points at it).
/// True the first time for each second car (its drive is logged once per car).
fn self_escort_logged(car: Guid) -> bool {
    static LOGGED: std::sync::Mutex<Option<Guid>> = std::sync::Mutex::new(None);
    let mut last = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if *last == Some(car) {
        return false;
    }
    *last = Some(car);
    true
}

/// A car of `yours`'s model made at `near` (3 m to its side), facing `heading`, for the guards your car has no seat for.
fn car_like(yours: Guid, near: Vec3, heading: f32) -> Option<Guid> {
    let spawn = vh::get().and_then(|h| h.spawn_vehicle)?;
    // At most once in 10 s (a refused make would otherwise be asked for each guard every 300 ms, and it waits frames).
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(10)) {
            return None;
        }
        *last = Some(Instant::now());
    }
    let model: u64 = native!(natives::GET_ENTITY_MODEL, yours);
    let at = vh::Vector3::new(near.x + 3.0, near.y, near.z);
    let mut out = [0u64; 2];
    let made = spawn(model, at, heading, &mut out) != 0;
    let car = Guid { low: out[0], high: out[1] }.some().filter(|_| made);
    tracing::info!(model = format_args!("{model:#018x}"), made = car.is_some(), "mod menu: bodyguards: your car is full: a car like it made for the rest");
    car
}

/// The second-car feature (off: see [`nearby_car`]).
const SECOND_CAR: bool = false;

/// The car nearest `near` that is not `mine` (looked for around it: the nearest one is often yours), for the guards
/// your car has no seat for.
fn nearby_car(near: Vec3, mine: Guid) -> Option<Guid> {
    // Off (2026-12-16): the script faulted (0xC0000005) and the game crashed 25 s after a reload while this searched,
    // and found nothing, five times a guard every 300 ms with your car full. Back on once the call is understood.
    if !SECOND_CAR || !natives::has(natives::GET_CLOSEST_VEHICLE) {
        return None;
    }
    for (dx, dy) in [(0.0, 0.0), (12.0, 0.0), (-12.0, 0.0), (0.0, 12.0), (0.0, -12.0)] {
        let at = Vec3::new(near.x + dx, near.y + dy, near.z);
        let v: Guid = native!(natives::GET_CLOSEST_VEHICLE, at, 35.0f32, 0u32, 70i32);
        if let Some(v) = v.some().filter(|v| *v != mine && exists(*v)) {
            return Some(v);
        }
    }
    None
}

/// A free seat of `car` (passenger seats first, as [`seat`] fills them) that no other guard is walking to.
fn free_seat(car: Guid, claimed: &[i32]) -> Option<i32> {
    (0..8i32).find(|s| {
        let free: bool = native!(natives::IS_VEHICLE_SEAT_FREE, car, *s);
        free && !claimed.contains(s)
    })
}

/// A protected person (shop keepers, story people) can be hurt again: no invincibility, no proofs, damage on, and the
/// guards' group allowed to hurt them; logged before and after.
fn unprotect(p: Guid, guard_side: u32) {
    let before: bool = natives::has(natives::GET_ENTITY_CAN_BE_DAMAGED) && native!(natives::GET_ENTITY_CAN_BE_DAMAGED, p);
    let () = native!(natives::SET_ENTITY_INVINCIBLE, p, false);
    if natives::has(natives::SET_ENTITY_CAN_BE_DAMAGED) {
        let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED, p, true);
    }
    if natives::has(natives::SET_ENTITY_PROOFS) {
        // No proofs: the bits are the proofs it has (2026-12-16: -1 here made marked people immortal).
        let () = native!(natives::SET_ENTITY_PROOFS, p, 0i32, false);
    }
    if guard_side != 0 {
        let () = native!(natives::SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP, p, true, guard_side);
    }
    let after: bool = natives::has(natives::GET_ENTITY_CAN_BE_DAMAGED) && native!(natives::GET_ENTITY_CAN_BE_DAMAGED, p);
    tracing::info!(before, after, "mod menu: bodyguards: takedown target unprotected");
}

/// Sends guard `g` after `target`: out of any vehicle first (a combat task given in one is fought from it: it drives
/// off), the fight then starting on foot (tick); else straight at it.
fn send(g: &mut Guard, target: Guid, now: Instant, mine: Option<Guid>) {
    if let Some(car) = vehicle(g.ped) {
        tracing::info!(your_car = mine == Some(car), "mod menu: bodyguards: takedown: guard in a vehicle: told to get out");
        let () = native!(natives::CLEAR_PED_TASKS, g.ped, false, false);
        let () = native!(natives::TASK_LEAVE_ANY_VEHICLE, g.ped, 0i32, 0i32);
        (g.target, g.tasked, g.pace) = (Some(target), Some(now), 0);
    } else {
        fight(g, target, now);
    }
}

fn seat(g: &mut Guard, car: Guid) -> bool {
    for s in 0..8i32 {
        let free: bool = native!(natives::IS_VEHICLE_SEAT_FREE, car, s);
        if free {
            let () = native!(natives::SET_PED_INTO_VEHICLE, g.ped, car, s);
            if vehicle(g.ped) == Some(car) {
                g.ride = Some(car);
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_weapon_row_matches_its_pictures() {
        // tools/ui_art.py draws x-0 (DEFAULT) to x-84 from the same classes.
        let all = super::weapon_choices();
        assert_eq!(all.len(), 85);
        assert_eq!(all[0], ("Default", 0));
        assert!(all[1..].iter().all(|(_, k)| *k != 0));
    }

    #[test]
    fn joaat_is_the_games() {
        // The hash the game's scripts pass for INPUT_MOVE_LR (ScriptHook VI's check).
        assert_eq!(super::joaat("INPUT_MOVE_LR"), 0x4D8F_B4C1);
    }
}
