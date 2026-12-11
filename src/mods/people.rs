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
            })
        })
        .collect()
}

fn save_posts(posts: &[Post]) {
    let text: String = posts
        .iter()
        .map(|p| format!("{:#018x} {:.2} {:.2} {:.2} {:.3} {}\n", p.model, p.at.x, p.at.y, p.at.z, p.heading, p.weapons))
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

/// Puts a weapon in `p`'s hand (its best), or puts it away.
fn arm(p: Guid, armed: bool) {
    let weapon: u32 = if armed {
        let best: u32 = native!(natives::GET_BEST_PED_WEAPON, p, false, false);
        // GET_BEST_PED_WEAPON says 0 for our guards (2026-12-09 log): the first gun it has, rifles first.
        if best != 0 { best } else { first_gun(p).unwrap_or(0) }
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
    next: Option<Instant>,
    /// What was logged last: peds the game listed around you, foes (logged when they change).
    logged: (usize, usize),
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
}

/// A saved bodyguard: its model and weapon set, and the ped it is this run (with the game process it was made in).
#[derive(Clone, Copy)]
struct Member {
    model: u64,
    weapons: usize,
    pid: u32,
    ped: Guid,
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
            })
        })
        .collect()
}

fn save_roster(roster: &[Member]) {
    let text: String = roster
        .iter()
        .map(|m| format!("{:#018x} {} {} {:016x} {:016x}\n", m.model, m.weapons, m.pid, m.ped.low, m.ped.high))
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
fn make_ours(p: Guid, side: u32) {
    if side == 0 {
        return;
    }
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_HASH, p, side);
    let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH, p, side);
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
    if !armed && best != 0 {
        let () = native!(natives::SET_CURRENT_PED_WEAPON, g.ped, best, true, 0i32, false, false, 0i32);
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
            return Err(format!("{MOST_GUARDS} bodyguards is the most"));
        }
        let guard = self.make_follower(model, me, weapon_set, slot)?;
        let roster = self.roster.get_or_insert_with(load_roster);
        roster.push(Member { model, weapons: weapon_set, pid: std::process::id(), ped: guard });
        save_roster(roster);
        Ok(format!("Bodyguard {} of {MOST_GUARDS} hired", slot + 1))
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
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, guard, true, true);
        make_ours(guard, my_side);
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
                continue;
            }
            let slot = self.list.iter().filter(|g| g.post.is_none()).count();
            match self.make_follower(m.model, me, m.weapons, slot) {
                Ok(ped) => {
                    tracing::info!(at = i, "mod menu: bodyguard made again");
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
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        let () = native!(natives::SET_ENTITY_AS_MISSION_ENTITY, guard, true, true);
        // Shown: a ped from the game's spawner starts hidden, and one taken back may be a spawn that finished after we
        // stopped waiting for it, never shown (2026-12-10: posted guards "missing" after a load).
        let () = native!(natives::SET_ENTITY_VISIBLE, guard, true);
        make_ours(guard, my_side);
        harden(guard);
        let () = native!(natives::SET_ENTITY_MAX_HEALTH, guard, GUARD_HEALTH);
        let () = native!(natives::SET_ENTITY_HEALTH, guard, GUARD_HEALTH, Guid::default(), false, 0i32);
        give_weapon_set(guard, post.weapons);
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
        posts.push(Post { model, at, heading, weapons });
        let (i, post, n) = (posts.len() - 1, posts[posts.len() - 1], posts.len());
        save_posts(posts);
        self.man_post(i, post, me);
        Ok(format!("Guard posted here ({n} posts)"))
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
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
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
            if player || side == my_side || riding || story != 0 || scripted {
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
                if g.armed { "Bodyguard: weapon out".into() } else { "Bodyguard: weapon away".into() }
            }
            Order::Stay => {
                g.stay = true;
                g.free = g.post.is_some();
                if g.target.is_none() {
                    stand_guard(g.ped, g.armed);
                    (g.pace, g.tasked) = (4, Some(Instant::now()));
                }
                let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                "Bodyguard: staying here".into()
            }
            Order::Post => {
                // Back under the post's care: it walks back (mind_posts), then stands guard there.
                g.stay = true;
                g.free = false;
                (g.pace, g.tasked, g.returning) = (0, None, None);
                let () = native!(natives::REMOVE_PED_FROM_GROUP, g.ped);
                "Bodyguard: back to its post".into()
            }
            Order::Follow => {
                g.stay = false;
                g.free = g.post.is_some();
                (g.pace, g.tasked) = (0, None);
                let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                "Bodyguard: following you".into()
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
        if n == 0 { "No bodyguards".into() } else { format!("{n} bodyguards dismissed") }
    }

    /// Anyone fighting you, or who hurt you or a guard, or who fights a guard and isn't on your side: a foe until
    /// down, gone, out of range or calm for [`FORGET`].
    fn scan_foes(&mut self, me: Guid, here: Vec3, now: Instant) {
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        let mut side = vec![me];
        side.extend(self.list.iter().filter(|g| g.dead_at.is_none()).map(|g| g.ped));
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
            if p == me || self.is_guard(p) || down(p) || coords(p).far(here) > THREAT_RADIUS {
                continue;
            }
            // "In combat with you" only while near (35 m): one that ran off stays "in combat" for minutes (2026-12-09).
            let near = coords(p).far(here) < 35.0;
            let attacks = (near && in_combat(p, me))
                || hurt.iter().any(|h| {
                    let by: bool = native!(natives::HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY, *h, p, true, false);
                    by
                });
            let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
            let fights_guard = near && theirs != my_side && side[1..].iter().any(|g| in_combat(p, *g));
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
        self.foes.retain(|(f, seen)| {
            !down(*f) && !list.contains(f) && now - *seen < FORGET && coords(*f).far(here) < THREAT_RADIUS * 1.5
        });
        if (seen.min(1), self.foes.len()) != (self.logged.0.min(1), self.logged.1) {
            tracing::info!(peds_around = seen, foes = self.foes.len(), "mod menu: bodyguards: threats");
            self.logged = (seen, self.foes.len());
        }
    }

    /// Every frame: every 300 ms, what each guard should be doing.
    pub(super) fn tick(&mut self, me: Guid, now: Instant) {
        if self.next.is_some_and(|t| now < t) {
            return;
        }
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
                super::say("Bodyguard down");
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
        if self.list.is_empty() {
            return;
        }
        let my_side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
        // Every 2 s: back on your side and in your group (game scripts reset peds); not mid-fight (the group's follow
        // task cancels combat, and resetting combat restarts the shooting).
        if self.next_regroup.is_none_or(|t| now >= t) {
            self.next_regroup = Some(now + Duration::from_secs(2));
            let peds: Vec<(Guid, bool)> = self.list.iter().filter(|g| g.dead_at.is_none()).map(|g| (g.ped, g.stay)).collect();
            for (p, stays) in peds {
                make_ours(p, my_side);
                if self.foes.is_empty() {
                    harden(p);
                    if !self.stay && !stays {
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
        let mut taken: Vec<Guid> = Vec::new();
        let my_speed = speed(me);
        let group = self.group_of(me);
        let all_stay = self.stay;
        for (slot, g) in self.list.iter_mut().enumerate() {
            if g.dead_at.is_some() {
                continue;
            }
            let stay = all_stay || g.stay;
            let theirs = vehicle(g.ped);
            let at = coords(g.ped);
            let distance = at.far(here);
            // Loyal: the game says it is fighting you twice running: put back on your side, its fight dropped.
            g.fighting_you = if in_combat(g.ped, me) { g.fighting_you.saturating_add(1) } else { 0 };
            if g.fighting_you >= 2 {
                tracing::info!("mod menu: bodyguard turned on you: put back on your side");
                let () = native!(natives::CLEAR_PED_TASKS_IMMEDIATELY, g.ped, false, false);
                make_ours(g.ped, my_side);
                let () = native!(natives::CLEAR_ENTITY_LAST_DAMAGE_ENTITY, g.ped);
                harden(g.ped);
                g.target = None;
                g.pace = 0;
                g.fighting_you = 0;
            }
            if g.target.is_some_and(|t| !foe_list.contains(&t)) {
                g.target = None;
            }
            // Ride with you: a moment for the group to walk in, then seated.
            match car.filter(|_| !stay) {
                Some(v) if theirs == Some(v) => {
                    g.seat_since = None;
                    g.ride = Some(v);
                }
                Some(v) if theirs.is_none() => {
                    let since = *g.seat_since.get_or_insert(now);
                    if now - since > Duration::from_millis(2500) && distance < 60.0 && seat(g, v) {
                        g.seat_since = None;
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
                    let best = g.target.filter(|t| foe_list.contains(t)).or_else(|| foe_list.iter().copied().min_by_key(|f| on(f)));
                    if let Some(best) = best {
                        taken.push(best);
                        let lost = g.target != Some(best);
                        let shooting: bool = native!(natives::IS_PED_SHOOTING, g.ped);
                        let quiet = Guard::since(g.tasked, now) >= Duration::from_secs(6) && !shooting && !in_combat(g.ped, best);
                        if lost || quiet {
                            fight(g, best, now);
                        }
                    }
                }
            }
            // Keep up once the fight is over (you teleported, or it got stuck far behind).
            if !stay && !in_air && theirs.is_none() && foe_list.is_empty() && distance > CATCH_UP && Guard::since(g.leashed, now) > Duration::from_secs(4) {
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
    }
}

/// Seats `g` in a free seat of `car` (passengers first); whether it went in.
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
    fn joaat_is_the_games() {
        // The hash the game's scripts pass for INPUT_MOVE_LR (ScriptHook VI's check).
        assert_eq!(super::joaat("INPUT_MOVE_LR"), 0x4D8F_B4C1);
    }
}
