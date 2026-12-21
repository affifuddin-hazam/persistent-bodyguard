//! Persistent Bodyguard: your bodyguards and guard posts, run from ViceHook's script fiber inside a game script
//! thread once a frame.
//!
//! The natives and how they are called are from gta6master (MIT License, Copyright (c) 2026 gta6master
//! contributors); the bodyguard behaviour is partly from Kerosene (MIT License, see `people.rs` and NOTICE.txt).

use std::sync::{Mutex, TryLockError};
use std::time::Instant;

use crate::menu;

mod animals;
mod labels;
mod listmenu;
mod prompts;
mod speech;
pub(crate) mod natives;
mod people;

use natives::{Guid, Vec3, native};

/// The local player's entity, while there is one.
const LOCAL_PLAYER: usize = 0xAB5_6E38;

/// The time and the size in the headers of `game_scarlett_master.exe` 1.0.2.1 (every offset used here is in that size).
const VERSION: (u32, u32) = (0x6AF7_83D4, 0x0B06_D000);

/// Whether the image at `base` is [`VERSION`]; what it is otherwise.
///
/// # Safety
/// `size` bytes are mapped at `base`, the headers first.
unsafe fn version(base: usize, size: usize) -> Result<(), (u32, u32)> {
    // SAFETY: the caller's image: its headers are on its first page.
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, size.min(0x1000)) };
    let u32_at = |at: usize| head.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let pe = (u32_at(0x3C) as usize).min(0xF00);
    let found = (u32_at(pe + 8), u32_at(pe + 24 + 56));
    if found == VERSION && size >= VERSION.1 as usize { Ok(()) } else { Err(found) }
}

static STATE: Mutex<Option<Mods>> = Mutex::new(None);


/// The size the image at `base` says it has.
///
/// # Safety
/// `base` is a mapped image, its headers on its first page.
unsafe fn image_size(base: usize) -> usize {
    let at = |off: usize| read_u32(base + off).unwrap_or(0) as usize;
    let pe = at(0x3C).min(0xF00);
    at(pe + 24 + 56)
}


/// Checks the game at `base` and readies the bodyguards; off for any other game version.
///
/// # Safety
/// `base` is the game's mapped image (ViceHook's `getGameBase`).
pub unsafe fn start(base: usize) -> bool {
    let refuse = |why: String| {
        tracing::warn!("persistent bodyguards: off: {why}");
        false
    };
    if base == 0 {
        return refuse("ViceHook found no game".into());
    }
    // SAFETY: the caller's image.
    let size = unsafe { image_size(base) };
    // SAFETY: the caller's image.
    if let Err(found) = unsafe { version(base, size) } {
        return refuse(format!("this exe is {found:x?} (time, size), 1.0.2.1 is {VERSION:x?}"));
    }
    // SAFETY: the caller's image, large enough for every offset here.
    let bad = unsafe { natives::find(base) };
    // The interaction probe's natives are optional: without them the probe does nothing.
    let (optional, bad): (Vec<_>, Vec<_>) = bad.into_iter().partition(|n| OPTIONAL.contains(n));
    if !optional.is_empty() {
        tracing::warn!(?optional, "persistent bodyguards: optional natives not found");
    }
    if !bad.is_empty() {
        return refuse(format!("{} of {} natives are not where they should be: {bad:?}", bad.len(), natives::ALL.len()));
    }
    // The game's aim-menu rows with our words (off, and the overlay's rows instead, if the game's functions aren't found).
    // SAFETY: the caller's image.
    unsafe { labels::find(base) };
    // SAFETY: as above.
    unsafe { prompts::find(base) };
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Mods::default());
    tracing::info!(base = format_args!("{base:#x}"), natives = natives::ALL.len(), "persistent bodyguards: ready");
    true
}


static PROMPT: Mutex<Option<(bool, bool, bool)>> = Mutex::new(None);

pub fn prompt() -> Option<(bool, bool, bool)> {
    *PROMPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The game's aim-menu rows read our orders now: (GREET is Stay/Follow, TAUNT is Holster/Arm).
static RENAMED: Mutex<(bool, bool)> = Mutex::new((false, false));

pub fn renamed() -> (bool, bool) {
    *RENAMED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Natives the mod starts without (the interaction probe's).
const OPTIONAL: [&str; 50] = [
    "IS_PED_ON_ANY_BIKE",
    "SET_VEHICLE_DOORS_LOCKED",
    "IS_ENTITY_A_VEHICLE",
    "IS_WAYPOINT_ACTIVE",
    "GET_WAYPOINT_COORDS",
    "SET_VEHICLE_DOOR_OPEN",
    "TASK_CLEAR_LIST_MENU_ITEMS",
    "CREATE_LOCALIZED_TEXT",
    "INSERT_LIST_MENU_ITEM",
    "SET_ENTITY_LIST_MENU_HIGHLIGHT",
    "OPEN_LIST_MENU_AT_COORDS",
    "UPDATE_LIST_MENU_ITEM_STATE",
    "CLOSE_LIST_MENU",
    "IS_CONTROL_PRESSED",
    "UI_PROMPT_REGISTER_BEGIN",
    "UI_PROMPT_SET_TYPE",
    "UI_PROMPT_SET_CONTROL_ACTION",
    "UI_PROMPT_SET_STANDARD_MODE",
    "UI_PROMPT_END_REGISTRATION",
    "UI_PROMPT_IS_JUST_PRESSED",
    "UI_PROMPT_DELETE",
    "GET_ENTITY_POPULATION_TYPE",
    "GET_LINKED_INTERACTION_HASH_OF_ENTITY",
    "GET_PLAYER_GROUP_OPTION_FROM_INDEX",
    "GET_PED_INTERACTION_PERSONALITY",
    "REGISTER_INTERACTION_GROUP",
    "ADD_INTERACTION_OPTION",
    "INCLUDE_INTERACTION_GROUP",
    "UNREGISTER_INTERACTION_GROUP",
    "IS_INTERACTION_GROUP_VALID",
    "REGISTER_STANDALONE_INTERACTION",
    "UNREGISTER_STANDALONE_INTERACTION",
    "GRANT_INTERACTION",
    "GET_HAS_INTERACTION_BEEN_COMPLETED",
    "TASK_VEHICLE_DRIVE_TO_COORD",
    "IS_ENTITY_LAST_DAMAGED_BY_ENTITY",
    "GET_CLOSEST_VEHICLE",
    "GET_PED_IN_VEHICLE_SEAT",
    "TASK_VEHICLE_ESCORT",
    "SET_ENTITY_CAN_BE_DAMAGED",
    "SET_ENTITY_PROOFS",
    "GET_ENTITY_CAN_BE_DAMAGED",
    "GET_PLAYING_SPEECH_CONTEXT",
    "GET_LAST_PLAYED_SPEECH_FOR_PED",
    "GET_ENTITY_INTERACTION_ENABLED",
    "GET_ENTITY_INTERACTION_ACTIVE",
    "SET_ENTITY_INTERACTION_ENABLED",
    "BLOCK_ENTITY_INTERACTION",
    "PREVENT_ENTITY_INTERACTION",
    "SHOULD_PED_DEFER_INTERACTION",
];

/// The labels the game's aim menu shows on a guard, by row, and the words they read: GREET / TAUNT, and DEFUSE / WARN
/// once the guard holds a weapon (2026-12-16 in game). Each name that exists and reads one of its row's words is
/// renamed while you aim at a guard (INTERACT_TAUNT and INTERACT_INSULT both read "Taunt"; the menu uses the second).
// GOODBYE: the first row once you greeted someone (2026-12-17, a guard read "Goodbye"); its label name is not known, so
// the likely ones are looked up and those that read Goodbye / Bye / Farewell are renamed too (logged at start).
const FIRST_ROW: ([&str; 10], [&str; 5]) = (
    [
        "INTERACT_GREET",
        "INTERACT_DEFUSE",
        "INTERACT_GOODBYE",
        "INTERACT_GOOD_BYE",
        "INTERACT_BYE",
        "INTERACT_FAREWELL",
        "INTERACT_SAY_GOODBYE",
        "INTERACT_LEAVE",
        "INTERACT_GREET_GOODBYE",
        "INTERACT_GREET_BYE",
    ],
    ["greet", "defuse", "goodbye", "bye", "farewell"],
);
const SECOND_ROW: ([&str; 6], [&str; 2]) = (
    ["INTERACT_TAUNT", "INTERACT_INSULT", "INTERACT_WARN", "INTERACT_WARNING", "INTERACT_WARN_OFF", "INTERACT_WARN_AWAY"],
    ["taunt", "warn"],
);
/// The game's lock-on option controls (VISE's ui_kit_game list): logged when pressed on a guard, to learn which row is
/// which before they give orders.
const LOCKON_OPTIONS: [u32; 3] = [0xF63A_17F9, 0x26A1_8F47, 0x09A9_2B8B];

/// TAKEDOWN's prompt shows (aiming at someone, a bodyguard following you).
static TAKEDOWN: Mutex<bool> = Mutex::new(false);

pub fn takedown_prompt() -> bool {
    *TAKEDOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// MARK's prompt shows (aiming at someone): whether they are marked already (the row reads UNMARK then).
static MARK: Mutex<Option<bool>> = Mutex::new(None);

pub fn mark_prompt() -> Option<bool> {
    *MARK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Rows the game's aim menu has on the aimed one beyond a person's two (GREET / TAUNT): one on an animal (a dog's
/// PRAISE / SCOLD / STUDY); a game script's own lines (a bartender's ORDER / TIP, counted by the spy) less one (they
/// show GREET only). Ours sit above them.
static EXTRA_ROWS: Mutex<u32> = Mutex::new(0);

pub fn extra_rows() -> u32 {
    *EXTRA_ROWS.lock().unwrap_or_else(|e| e.into_inner())
}


/// A short notice and when it was said (drawn on the overlay).
static NOTICE: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn notice() -> Option<String> {
    let notice = NOTICE.lock().unwrap_or_else(|e| e.into_inner());
    notice.as_ref().filter(|(_, at)| at.elapsed() < std::time::Duration::from_secs(4)).map(|(w, _)| w.clone())
}

/// When the player was first in the game this run (the load banner's clock).
static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);

pub fn shown_since() -> Option<Instant> {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Persistent Bodyguard's menu when open: (the picked row, the guard to hire).
static MENU: Mutex<Option<(usize, usize)>> = Mutex::new(None);

pub fn menu_box() -> Option<(usize, usize)> {
    *MENU.lock().unwrap_or_else(|e| e.into_inner())
}

/// The menu's Weapon row (index in people::weapon_choices) and Godmode row (on).
static MENU_OPTIONS: Mutex<(usize, bool, bool)> = Mutex::new((0, false, false));

/// (Weapon row's choice, godmode, friendly fire).
pub fn menu_options() -> (usize, bool, bool) {
    *MENU_OPTIONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Before a reload unloads us (ViceHook's unload handler): the game's aim-menu rows get their own words back.
pub fn on_unload() {
    labels::clear_all();
    if let Some(id) = MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let () = native!(natives::UNREGISTER_INTERACTION_GROUP, id);
    }
    for id in GUARD_LINE_IDS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let () = native!(natives::UNREGISTER_INTERACTION_GROUP, id);
    }
    for h in PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        prompts::hide(h);
    }
}

const MODE_PLAIN: u8 = 0;
const MODE_AWAY: u8 = 1;
const MODE_GET_OUT: u8 = 2;

/// The guard's LOADOUT / POST lines' group while there is one (taken back on a reload).
static GUARD_LINE_IDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());
/// The game "Press" prompts up now (taken back on a reload).
static PRESS_IDS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

/// A page of a guard's LOADOUT list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Top,
    Classes,
    /// A weapon class (index in people::WEAPON_CLASSES), and the page of it.
    Weapons(usize, usize),
    /// ORDERS on a car you aim at (the list's Guid is the car).
    Car,
    /// DRIVER: the guard driving you.
    Driver,
}

/// What a row of the LOADOUT list does.
#[derive(Clone, Copy, Debug)]
enum Act {
    Pick(people::Loadout, &'static str),
    Go(Page),
    Car(people::CarOrder),
    Driver(people::DriverOrder),
}

/// Weapons on one page of a class (the last row is MORE when there are more).
/// Ticks between closing a page and opening the next.
const PAGE_GAP: u32 = 8;

/// Weapons a page: with PREVIOUS PAGE first and NEXT PAGE last, the label pool's 11 (all found in game, 2026-12-21).
const WEAPONS_A_PAGE: usize = listmenu::MOST_ROWS - 2;

/// The rows of `page` for a guard carrying (`set`, `own`), and the row to highlight.
fn loadout_rows(page: Page, set: usize, own: Option<u32>) -> (Vec<(String, Act)>, usize) {
    let classes: Vec<&menu::catalog::Class<u32>> = people::WEAPON_CLASSES
        .iter()
        .filter_map(|name| menu::catalog::WEAPONS.iter().find(|c| c.name == *name))
        .collect();
    match page {
        Page::Top => {
            let mut rows = vec![("DEFAULT".to_owned(), Act::Pick(people::Loadout::Default, "Default"))];
            for (i, name) in people::WEAPON_SET_NAMES.iter().enumerate() {
                rows.push((format!("{} SET", name.to_uppercase()), Act::Pick(people::Loadout::Set(i), name)));
            }
            rows.push(("CHOOSE A WEAPON".to_owned(), Act::Go(Page::Classes)));
            // Always from the top (v3: it started on the guard's choice, CHOOSE A WEAPON at the bottom).
            let _ = (set, own);
            (rows, 0)
        }
        Page::Classes => {
            let rows: Vec<(String, Act)> =
                classes.iter().enumerate().map(|(i, c)| (c.name.to_uppercase(), Act::Go(Page::Weapons(i, 0)))).collect();
            let at = own.and_then(|w| classes.iter().position(|c| c.keys.contains(&w))).unwrap_or(0);
            (rows.into_iter().take(listmenu::MOST_ROWS).collect(), at)
        }
        Page::Car | Page::Driver => (Vec::new(), 0),
        Page::Weapons(class, page) => {
            let Some(c) = classes.get(class) else { return (Vec::new(), 0) };
            let all: Vec<(&'static str, u32)> = c.names.iter().copied().zip(c.keys.iter().copied()).collect();
            let pages = all.len().div_ceil(WEAPONS_A_PAGE).max(1);
            let start = page * WEAPONS_A_PAGE;
            // Page moves are rows of their own, named with the page (v2: a MORE row out of sight, and B to go back,
            // were not found).
            let mut rows: Vec<(String, Act)> = Vec::new();
            if page > 0 {
                rows.push((format!("PREVIOUS PAGE ({page} OF {pages})"), Act::Go(Page::Weapons(class, page - 1))));
            }
            let first = rows.len();
            rows.extend(
                all.iter()
                    .skip(start)
                    .take(WEAPONS_A_PAGE)
                    .map(|(n, k)| (n.to_uppercase(), Act::Pick(people::Loadout::Weapon(*k), n))),
            );
            let at = own
                .and_then(|w| rows.iter().position(|(_, a)| matches!(a, Act::Pick(people::Loadout::Weapon(k), _) if *k == w)))
                .unwrap_or(first);
            if page + 1 < pages {
                rows.push((format!("NEXT PAGE ({} OF {pages})", page + 2), Act::Go(Page::Weapons(class, page + 1))));
            }
            (rows, at)
        }
    }
}

/// Put there by the game for a job, not a street person: population type 5 or more (2026-12-17: a dive bar's bartender
/// read 5, a street person 4; 6 and 7 are permanent and mission ones), or a mission entity. Their menu may hold a
/// script's own lines (ORDER, TIP) that a group of ours would replace.
fn script_made(p: Guid) -> bool {
    let pop: u32 = if natives::has(natives::GET_ENTITY_POPULATION_TYPE) { native!(natives::GET_ENTITY_POPULATION_TYPE, p) } else { 0 };
    pop >= 5 || native!(natives::IS_ENTITY_A_MISSION_ENTITY, p)
}

/// The MARK line's interaction id while there is one (taken back on a reload).
static MARK_LINE_ID: Mutex<Option<i32>> = Mutex::new(None);

/// The bartender's TIP group as the game's script makes it (2026-12-17 spy): its definition and two options.
const GROUP_DEFINITION: u32 = 0x40D3_3625;
const OPTION_FIRST: u32 = 0x6336_4687;
const OPTION_WORDS: u32 = 0xC430_8FF9;

/// The game's controls kept from it while the menu is open (ScriptHook VI's list for its own menu, names checked against
/// the hash scripts pass for INPUT_MOVE_LR, plus jump, sprint and duck): under larp the menu's keys also reach the game
/// as the pad (Enter is A: 2026-12-09, choosing a row made you jump), and ViceHook can't keep them from it.
const MENU_CONTROLS: [&str; 18] = [
    "INPUT_FRONTEND_UP",
    "INPUT_FRONTEND_DOWN",
    "INPUT_FRONTEND_LEFT",
    "INPUT_FRONTEND_RIGHT",
    "INPUT_FRONTEND_ACCEPT",
    "INPUT_FRONTEND_CANCEL",
    "INPUT_FRONTEND_RDOWN",
    "INPUT_FRONTEND_RRIGHT",
    "INPUT_PHONE",
    "INPUT_CHARACTER_WHEEL",
    "INPUT_SELECT_WEAPON_UNARMED",
    "INPUT_ATTACK",
    "INPUT_AIM",
    "INPUT_MELEE_ATTACK",
    "INPUT_JUMP",
    "INPUT_SPRINT",
    "INPUT_DUCK",
    "INPUT_ENTER",
];

/// A sound of `<NAME>/sounds` (`open` when the menu opens, `move` for each step and choice),
/// played without waiting. Read once; nothing when the file is not there.
fn sound(name: &'static str) {
    use std::collections::HashMap;
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static SOUNDS: Mutex<Option<HashMap<&'static str, &'static [u8]>>> = Mutex::new(None);
    let mut sounds = SOUNDS.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = *sounds.get_or_insert_with(HashMap::new).entry(name).or_insert_with(|| {
        let file = crate::data_dir().join("sounds").join(format!("{name}.wav"));
        // Kept for the run: PlaySound reads it while it plays.
        Box::leak(std::fs::read(file).unwrap_or_default().into_boxed_slice())
    });
    if !bytes.is_empty() {
        // SAFETY: a whole WAV file in memory that lives for the run.
        unsafe { PlaySoundW(bytes.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}

/// How many rows the menu has (draw::MENU_ROWS: hire, who, weapon, godmode, friendly fire, post here, remove nearest
/// post, dismiss all).
const MENU_ROWS: usize = 8;

/// One frame of Persistent Bodyguard.
pub fn tick_standalone() {
    let ran = std::panic::catch_unwind(|| {
        let mut state = match STATE.try_lock() {
            Ok(state) => state,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return,
        };
        if let Some(mods) = &mut *state {
            mods.standalone(Instant::now());
        }
    });
    if ran.is_err() {
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::error!("persistent bodyguards: failed; off for this run");
    }
}



/// `N` bytes at `at`, if they can be read.
fn read<const N: usize>(at: usize) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut out = [0u8; N];
    let mut got = 0;
    // SAFETY: the kernel copies at most `N` bytes into `out`, and fails where there is nothing to read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), N, &mut got) };
    (at != 0 && ok != 0 && got == N).then_some(out)
}
fn read_u32(at: usize) -> Option<u32> {
    read(at).map(u32::from_le_bytes)
}
fn read_u64(at: usize) -> Option<u64> {
    read(at).map(u64::from_le_bytes)
}


/// The player, there now.
fn player() -> Option<Guid> {
    let ped: Guid = native!(natives::GET_PLAYER_PED, 0i32);
    ped.some().filter(|p| exists(*p))
}

fn exists(entity: Guid) -> bool {
    native!(natives::DOES_ENTITY_EXIST, entity)
}

fn put(entity: Guid, at: Vec3, heading: f32) {
    native!(natives::SET_ENTITY_COORDS_AND_HEADING, entity, at, heading, false, 0i32, 0.0f32)
}

/// Where a shot lands, along the gameplay camera's line as the crosshair is, and what it hit (Kerosene's aimHit).
fn aim_hit(me: Guid) -> Option<(Vec3, Guid)> {
    let from: Vec3 = native!(natives::GET_GAMEPLAY_CAM_COORD);
    let turn: Vec3 = native!(natives::GET_CAMERA_ROTATION, 2i32);
    if !from.finite() || !turn.finite() {
        return None;
    }
    let d = flight([0.0, 1.0, 0.0], (turn.x, turn.z), 1000.0);
    let to = Vec3::new(from.x + d.x, from.y + d.y, from.z + d.z);
    let test: i32 = native!(natives::SHAPE_TEST_LOS, from, to, -1i32, me, 7i32);
    // 16 bytes the game writes "hit" into (a Guid is such a buffer).
    let mut hit = Guid::default();
    let mut end = Vec3::default();
    let mut normal = Vec3::default();
    let mut entity = Guid::default();
    let status: u32 =
        native!(natives::GET_SHAPE_TEST_RESULT, test, &raw mut hit, &raw mut end, &raw mut normal, &raw mut entity, false);
    (status == 2 && hit.low & 0xFF != 0).then_some((end, entity))
}


/// Persistent Bodyguard's state from frame to frame.
#[derive(Default)]
struct Mods {
    /// The menu's keys were down last frame (a press is acted on once).
    hot_keys: [bool; 7],
    /// The bodyguard order keys were down last frame.
    guard_keys: [bool; 4],
    /// Friendly fire off: the guard you aim at, made unhurtable, and when you last aimed at it.
    shielded: Option<(Guid, Instant)>,
    /// The last person the aim menu was on (for the log).
    last_target: Option<Guid>,
    /// The TAKEDOWN key was down last frame.
    takedown_key: bool,
    /// The MARK key was down last frame.
    mark_key: bool,
    /// The model Hire takes next.
    guard_model: usize,
    /// The Weapon row's choices (people::weapon_choices), and the one shown.
    weapons: Vec<(&'static str, u32)>,
    weapon_pick: usize,
    /// The guard that reacts to events while you aim at it (its game rows usable).
    unblocked: Option<Guid>,
    /// The interaction probe: the last target looked at, and the slots an ordinary ped had on.
    probed: Option<Guid>,
    ordinary_slots: u16,
    /// The last ordinary ped's relationship group, and the grey test's keys last frame.
    ordinary_side: u32,
    grey_keys: [bool; 3],
    /// The aim menu rows' labels (first row, second row), once looked for.
    row_labels: Option<(Vec<u32>, Vec<u32>)>,
    /// The speech spy (which lines Jason says to Lucia).
    speech: speech::Spy,
    /// MARK as a line of the game's aim menu (2026-12-17 test): the person it is on and its interaction id.
    mark_line: Option<(Guid, i32, i32)>,
    mark_line_words: &'static str,
    /// The MARK line's (group valid, option done, group done) as last logged.
    mark_line_seen: (bool, bool, bool),
    mark_line_first: i32,
    mark_line_first_done: bool,
    mark_line_tick: u32,
    mark_line_c: bool,
    /// The MARK line is in a game script's group (a bartender's), not one of ours.
    mark_line_theirs: bool,
    /// Our lines added to game scripts' groups: group -> (MARK option, TAKEDOWN option).
    their_lines: std::collections::HashMap<i32, (i32, i32)>,
    mark_line_first_was: bool,
    /// Which of their lines were done last tick: group -> (MARK, TAKEDOWN).
    their_done: std::collections::HashMap<i32, (bool, bool)>,
    their_tick: u32,
    /// The game "Press" prompts for someone whose aim menu takes no line of ours: (them, MARK, TAKEDOWN, marked).
    press_on: Option<(Guid, i32, i32, bool)>,
    /// LOADOUT (F) and POST (C) as aim-menu lines on each guard (2026-12-21): (guard, group, LOADOUT, POST, away). Kept
    /// while you look away (v2: made again each time the game's aim target came back, they flickered).
    guard_lines: Vec<(Guid, i32, i32, i32, u8)>,
    /// The guard aimed at last frame, and whether its LOADOUT line read done then.
    guard_line_on: Option<Guid>,
    guard_line_c: bool,
    guard_line_done: bool,
    /// The game's list menu, and the guard and page of the LOADOUT list in it.
    list: listmenu::ListMenu,
    loadout: Option<(Guid, Page, Vec<Act>)>,
    /// The ORDERS prompt on a car you aim at, and the DRIVER prompt while a guard drives you: (car or 0, handle).
    car_prompt: Option<(Guid, i32)>,
    /// When a car was last aimed at (the ORDERS prompt is kept 1 s past it: v2, it was made again each time the
    /// lock-on jumped between a car and its driver, too quick to press).
    car_seen: Option<Instant>,
    /// F down last frame (passenger_entry).
    enter_key: bool,
    /// The car of the person the game's aim menu is on, if they sit in one.
    aim_person_car: Option<Guid>,
    driver_prompt: Option<i32>,
    /// The next page to open, and in how many ticks (v2, 2026-12-21: a page opened on the tick the last one closed
    /// showed the last list's rows, the weapons, instead of its own).
    next_page: Option<(Guid, Page, u32)>,
    guards: people::Guards,
}

impl Mods {

    /// Aiming at one of your bodyguards (right mouse, or the pad's left trigger): T stay, G follow, Y weapon, H back
    /// to its post.
    /// MARK as a line of the game's own aim menu (2026-12-17 test v2): as the game's script gives a bartender TIP
    /// (spy log): an interaction group on the person (definition 0x40D33625), its two options (0x63364687, then
    /// 0xC4308FF9, the one given words), included. Taken back when you aim elsewhere. True on the frame it was pressed.
    /// `first`: the F line's words (MARK, UNMARK, or ORDERS for someone in a car: 2026-12-21).
    fn mark_line(&mut self, on: Option<Guid>, first: &'static str) -> (bool, bool) {
        if !natives::has(natives::REGISTER_INTERACTION_GROUP) || !natives::has(natives::ADD_INTERACTION_OPTION) {
            return (false, false);
        }
        if let Some((who, group, _)) = self.mark_line
            && Some(who) != on
        {
            // Our own group goes; a game script's (a bartender's) stays, our lines in it kept for next time.
            if group != 0 && !self.mark_line_theirs {
                let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
            }
            self.mark_line = None;
            self.mark_line_seen = (false, false, false);
            *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        // Someone a game script gave its own lines (a bartender's ORDER / TIP, 2026-12-17): a group of ours replaced
        // theirs, and our two line types are theirs. Left alone: the overlay sits above their lines.
        // Also anyone a script made (a mission entity): a bartender whose lines were made before a reload, unseen.
        // v2 (2026-12-21): someone a script made with no lines seen gets our group too (the "Press" prompts showed MARK only).
        let on = on.filter(|p| speech::script_group(*p).is_none());
        if self.mark_line.is_some_and(|(who, _, _)| Some(who) != on) {
            if let Some((_, group, _)) = self.mark_line
                && group != 0
            {
                let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
            }
            self.mark_line = None;
            self.mark_line_seen = (false, false, false);
            *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        let Some(hit) = on else { return (false, false) };
        let words = first;
        match self.mark_line {
            None => {
                self.mark_line_theirs = false;
                let zero = Vec3::default();
                let group: i32 = native!(
                    natives::REGISTER_INTERACTION_GROUP,
                    GROUP_DEFINITION,
                    zero,
                    hit,
                    zero,
                    true,
                    false,
                    0i32,
                    false,
                    false
                );
                let (mut first, mut option, mut texted) = (0, 0, false);
                if group != 0 {
                    first = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_FIRST);
                    option = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_WORDS);
                    texted = option != 0 && prompts::set_text(option, "TAKEDOWN");
                    // Test v3: which option type is enabled on anyone: the first gets MARK.
                    if first != 0 {
                        prompts::set_text(first, words);
                    }
                    let () = native!(natives::INCLUDE_INTERACTION_GROUP, group);
                    *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = Some(group);
                }
                tracing::info!(group, first, option, texted, words, "mod menu: mark line: group made on the person aimed at");
                self.mark_line = Some((hit, group, option));
                self.mark_line_first = first;
                self.mark_line_words = words;
                (false, false)
            }
            Some((_, 0, _)) => (false, false),
            Some((_, group, option)) => {
                // Words given again every 15 frames (2026-12-17: a fresh person showed the option's own TIP, the
                // words set once before the game drew the line lost).
                self.mark_line_tick = self.mark_line_tick.wrapping_add(1);
                if self.mark_line_words != words || self.mark_line_tick % 2 == 0 {
                    if self.mark_line_first != 0 {
                        prompts::set_text(self.mark_line_first, words);
                    }
                    if option != 0 {
                        prompts::set_text(option, "TAKEDOWN");
                    }
                    self.mark_line_words = words;
                }
                let valid: bool = native!(natives::IS_INTERACTION_GROUP_VALID, group);
                let done_option: bool = option != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, option);
                let first = self.mark_line_first;
                let done_first: bool = first != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, first);
                if done_first != self.mark_line_first_done {
                    tracing::info!(first, done_first, "mod menu: mark line: first option (MARK)");
                    self.mark_line_first_done = done_first;
                }
                let done_group: bool = native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, group);
                let seen = (valid, done_option, done_group);
                if seen != self.mark_line_seen {
                    tracing::info!(group, option, valid, done_option, done_group, "mod menu: mark line: state");
                    self.mark_line_seen = seen;
                }
                // The TAKEDOWN line's press never reads as completed (2026-12-17): its key (C) read from Windows while
                // the line is up, and the game's lock-on option controls logged to learn which is C.
                // SAFETY: a plain key-state query.
                let c_down = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x43) } as u16 & 0x8000 != 0;
                let c_pressed = c_down && !self.mark_line_c;
                self.mark_line_c = c_down;
                for (i, control) in LOCKON_OPTIONS.into_iter().enumerate() {
                    let pressed: bool = native!(natives::IS_CONTROL_JUST_PRESSED, 0i32, control);
                    if pressed {
                        tracing::info!(i, control = format_args!("{control:#010x}"), "mod menu: mark line: lock-on control pressed");
                    }
                }
                let mark_pressed = done_first && !self.mark_line_first_was;
                self.mark_line_first_was = done_first;
                let takedown_pressed = done_option || c_pressed;
                if (mark_pressed || done_option) && !self.mark_line_theirs {
                    // Made again next frame, ready for another press.
                    let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
                    self.mark_line = None;
                    self.mark_line_seen = (false, false, false);
                    self.mark_line_first_was = false;
                    *MARK_LINE_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                (mark_pressed, takedown_pressed)
            }
        }
    }

    /// LOADOUT (F) and, for a posted guard you sent off, POST (C) as lines of the game's aim menu on the guard `on` you
    /// aim at (2026-12-21), the way MARK / TAKEDOWN are on others: a group of ours on the guard, the two line types the
    /// bartender's script uses. (LOADOUT pressed, POST pressed) on the frame it is.
    /// `on`: the guard and its lines: MODE_PLAIN (LOADOUT), MODE_AWAY (LOADOUT, POST) or MODE_GET_OUT (GET OUT: the
    /// follow car's driver, 2026-12-21).
    fn guard_line(&mut self, on: Option<(Guid, u8)>) -> (bool, bool) {
        if !natives::has(natives::REGISTER_INTERACTION_GROUP)
            || !natives::has(natives::ADD_INTERACTION_OPTION)
            || !natives::has(natives::IS_INTERACTION_GROUP_VALID)
        {
            return (false, false);
        }
        // Lines of guards that are gone (dismissed, dead) are taken back.
        let guards = &self.guards;
        self.guard_lines.retain(|(g, group, _, _, mode)| {
            // A guard sitting in a car keeps only GET OUT (its LOADOUT from on foot showed in the car).
            let in_car: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, *g, false);
            let keep = guards.state(*g).is_some() && (in_car.some().is_none() || *mode == MODE_GET_OUT);
            if !keep && *group != 0 {
                let () = native!(natives::UNREGISTER_INTERACTION_GROUP, *group);
            }
            keep
        });
        if on.map(|(g, _)| g) != self.guard_line_on {
            self.guard_line_on = on.map(|(g, _)| g);
            self.guard_line_done = false;
        }
        let Some((hit, mode)) = on else {
            self.note_guard_lines();
            return (false, false);
        };
        // Its group again if the game dropped it, or POST came or went.
        if let Some(i) = self.guard_lines.iter().position(|(g, ..)| *g == hit) {
            let (_, group, _, _, was_away) = self.guard_lines[i];
            let valid: bool = native!(natives::IS_INTERACTION_GROUP_VALID, group);
            if !valid || was_away != mode {
                if valid {
                    let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
                }
                tracing::info!(valid, mode, "persistent bodyguards: guard line: made again");
                self.guard_lines.remove(i);
            }
        }
        if !self.guard_lines.iter().any(|(g, ..)| *g == hit) {
            let zero = Vec3::default();
            let group: i32 =
                native!(natives::REGISTER_INTERACTION_GROUP, GROUP_DEFINITION, zero, hit, zero, true, false, 0i32, false, false);
            let (mut loadout, mut post) = (0, 0);
            if group != 0 {
                loadout = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_FIRST);
                if mode == MODE_AWAY {
                    post = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_WORDS);
                }
                let () = native!(natives::INCLUDE_INTERACTION_GROUP, group);
            }
            tracing::info!(group, loadout, post, mode, "persistent bodyguards: guard line: group made on the guard");
            self.guard_lines.push((hit, group, loadout, post, mode));
            self.guard_line_done = false;
        }
        self.note_guard_lines();
        let Some(&(_, group, loadout, post, _)) = self.guard_lines.iter().find(|(g, ..)| *g == hit) else { return (false, false) };
        if group == 0 {
            return (false, false);
        }
        // Our words every frame while it shows (a line drawn before them showed the game's own for a moment).
        if loadout != 0 {
            prompts::set_text(
                loadout,
                if mode == MODE_GET_OUT {
                    if people::on_bike(hit) { "GET OFF" } else { "GET OUT" }
                } else {
                    "LOADOUT"
                },
            );
        }
        if post != 0 {
            prompts::set_text(post, "POST");
        }
        let done: bool = loadout != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, loadout);
        let loadout_pressed = done && !self.guard_line_done;
        self.guard_line_done = done;
        // The C line never reads as completed (2026-12-17): its key read from Windows while the line is up.
        // SAFETY: a plain key-state query.
        let c_down = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x43) } as u16 & 0x8000 != 0;
        let post_pressed = post != 0 && c_down && !self.guard_line_c;
        self.guard_line_c = c_down;
        if loadout_pressed {
            tracing::info!(mode, "persistent bodyguards: guard line: F line pressed");
            // Made again next frame, ready for another press.
            let () = native!(natives::UNREGISTER_INTERACTION_GROUP, group);
            self.guard_lines.retain(|(g, ..)| *g != hit);
            self.note_guard_lines();
        }
        (loadout_pressed, post_pressed)
    }

    /// The guards' line groups, for a reload to take back.
    fn note_guard_lines(&self) {
        *GUARD_LINE_IDS.lock().unwrap_or_else(|e| e.into_inner()) =
            self.guard_lines.iter().map(|(_, g, ..)| *g).filter(|g| *g != 0).collect();
    }

    /// MARK and TAKEDOWN added into the group a game script already gave `hit` (a bartender's ORDER / TIP, 2026-12-21):
    /// a group of ours would replace theirs. (MARK pressed, TAKEDOWN pressed, our lines are in).
    fn their_line(&mut self, group: i32, marked: bool) -> (bool, bool, bool) {
        if !natives::has(natives::ADD_INTERACTION_OPTION) || !natives::has(natives::IS_INTERACTION_GROUP_VALID) {
            return (false, false, false);
        }
        let valid: bool = native!(natives::IS_INTERACTION_GROUP_VALID, group);
        if !valid {
            if self.their_lines.remove(&group).is_some() {
                tracing::info!(group, "persistent bodyguards: their line: group gone");
            }
            self.their_done.remove(&group);
            return (false, false, false);
        }
        let words = if marked { "UNMARK" } else { "MARK" };
        let (mark, takedown) = *self.their_lines.entry(group).or_insert_with(|| {
            let mark: i32 = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_FIRST);
            let takedown: i32 = native!(natives::ADD_INTERACTION_OPTION, group, OPTION_WORDS);
            let texted = (mark != 0 && prompts::set_text(mark, words), takedown != 0 && prompts::set_text(takedown, "TAKEDOWN"));
            tracing::info!(group, mark, takedown, ?texted, "persistent bodyguards: their line: added to a script's group");
            (mark, takedown)
        });
        self.their_tick = self.their_tick.wrapping_add(1);
        if mark != 0 {
            prompts::set_text(mark, words);
        }
        if takedown != 0 {
            prompts::set_text(takedown, "TAKEDOWN");
        }
        let done_mark: bool = mark != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, mark);
        let done_takedown: bool = takedown != 0 && native!(natives::GET_HAS_INTERACTION_BEEN_COMPLETED, takedown);
        let was = self.their_done.insert(group, (done_mark, done_takedown)).unwrap_or((false, false));
        if (done_mark, done_takedown) != was {
            tracing::info!(group, done_mark, done_takedown, "persistent bodyguards: their line: state");
        }
        (done_mark && !was.0, done_takedown && !was.1, mark != 0 || takedown != 0)
    }

    /// MARK and TAKEDOWN as the game's own "Press" prompts, for someone a script made whose lines we can't see (a mission
    /// character; 2026-12-21): MARK on context Y, TAKEDOWN on context X. (MARK pressed, TAKEDOWN pressed, shown).
    fn press_line(&mut self, on: Option<Guid>, marked: bool) -> (bool, bool, bool) {
        if let Some((who, m, t, was_marked)) = self.press_on
            && (Some(who) != on || was_marked != marked)
        {
            for h in [m, t] {
                if h != 0 {
                    prompts::hide(h);
                }
            }
            PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.press_on = None;
        }
        let Some(hit) = on else { return (false, false, false) };
        let Some((_, m, t, _)) = self.press_on else {
            let m = prompts::show(if marked { "UNMARK" } else { "MARK" }, prompts::CONTEXT_Y).unwrap_or(0);
            let t = prompts::show("TAKEDOWN", prompts::CONTEXT_X).unwrap_or(0);
            *PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()) = [m, t].into_iter().filter(|h| *h != 0).collect();
            self.press_on = Some((hit, m, t, marked));
            return (false, false, m != 0 || t != 0);
        };
        let mark = m != 0 && prompts::pressed(m);
        let takedown = t != 0 && prompts::pressed(t);
        if mark || takedown {
            tracing::info!(mark, takedown, "persistent bodyguards: press prompt pressed");
            // A press leaves the prompt spent: made again next frame.
            for h in [m, t] {
                if h != 0 {
                    prompts::hide(h);
                }
            }
            PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.press_on = None;
        }
        (mark, takedown, m != 0 || t != 0)
    }

    /// ORDERS (2026-12-21): aiming at a car with guards along, the game's "Press" prompt; pressed, the car's list.
    /// DRIVER: while a guard drives you, the same kind of prompt; pressed, its list.
    fn car_prompts(&mut self, ped: Guid, right_mouse: bool) {
        let listing = self.list.is_open() || self.next_page.is_some();
        // The car you aim at (not yours).
        let aimed = (!listing && self.guards.any() && natives::has(natives::IS_ENTITY_A_VEHICLE) && (right_mouse || menu::pad_aim()))
            .then(|| {
                // What the crosshair's line hits first, when that is a car (a guard beside it took the lock-on).
                aim_hit(ped)
                    .map(|(_, e)| e)
                    .filter(|e| {
                        let is_car: bool = e.some().is_some() && native!(natives::IS_ENTITY_A_VEHICLE, *e);
                        is_car
                    })
                    .or_else(|| aimed_entity(ped))
            })
            .flatten()
            // v2: the lock-on takes the driver of a car with someone in it: their car then.
            .map(|e| {
                let is_ped: bool = native!(natives::IS_ENTITY_A_PED, e);
                if is_ped {
                    let theirs: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, e, false);
                    theirs.some().unwrap_or(e)
                } else {
                    e
                }
            })
            .filter(|e| {
                let is_car: bool = native!(natives::IS_ENTITY_A_VEHICLE, *e);
                is_car
            })
            .filter(|e| {
                let mine: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, ped, false);
                mine != *e
            })
            // Someone the aim menu is on sits in it: their lines have ORDERS (or GET OUT).
            .filter(|e| self.aim_person_car != Some(*e));
        let now = Instant::now();
        if aimed.is_some() {
            self.car_seen = Some(now);
        }
        let lost = self.car_seen.is_none_or(|t| now - t > std::time::Duration::from_millis(1000));
        if let Some((_, h)) = self.car_prompt
            && (lost || listing)
        {
            prompts::hide(h);
            self.car_prompt = None;
        }
        // Another car aimed at: the same prompt, on it.
        if let (Some(car), Some((old, h))) = (aimed, self.car_prompt)
            && car != old
        {
            self.car_prompt = Some((car, h));
        }
        if let Some(car) = aimed.or(self.car_prompt.map(|(c, _)| c)) {
            match self.car_prompt {
                None if aimed.is_some() => {
                    if let Some(h) = prompts::show("ORDERS", prompts::CONTEXT_Y) {
                        self.car_prompt = Some((car, h));
                        tracing::info!("persistent bodyguards: ORDERS shown on a car");
                    }
                }
                Some((_, h)) if prompts::pressed(h) => {
                    prompts::hide(h);
                    self.car_prompt = None;
                    self.next_page = Some((car, Page::Car, 0));
                }
                _ => {}
            }
        }
        // DRIVER while a guard drives you.
        let driven = !listing && self.guards.driving_you(ped);
        match (self.driver_prompt, driven) {
            (Some(h), false) => {
                prompts::hide(h);
                self.driver_prompt = None;
            }
            (None, true) => self.driver_prompt = prompts::show("DRIVER", prompts::CONTEXT_Y),
            (Some(h), true) if prompts::pressed(h) => {
                prompts::hide(h);
                self.driver_prompt = None;
                self.next_page = Some((ped, Page::Driver, 0));
            }
            _ => {}
        }
        let ids: Vec<i32> = self.car_prompt.map(|(_, h)| h).into_iter().chain(self.driver_prompt).collect();
        let mut kept = PRESS_IDS.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|h| !ids.contains(h));
        kept.extend(ids);
    }

    /// DRIVE ME (2026-12-21): with a guard at the wheel waiting for you, F near that car walks you to a passenger
    /// door. The game's own entry (also F) went for the nearest door: the driver's, and it pulled the guard out.
    fn passenger_entry(&mut self, ped: Guid) {
        let Some(car) = self.guards.waiting_for_you(ped) else {
            self.enter_key = false;
            return;
        };
        let enter = people::joaat("INPUT_ENTER");
        let game_press: bool = native!(natives::IS_CONTROL_JUST_PRESSED, 0i32, enter);
        let f = key_down(0x46);
        let pressed = game_press || (f && !self.enter_key);
        self.enter_key = f;
        // The game's own entry off near that car, every frame.
        let () = native!(natives::DISABLE_CONTROL_ACTION, 0i32, enter, false);
        if pressed {
            // The driver back in your group first: a stranger at the wheel fought you getting in (2026-12-21).
            self.guards.rejoin_driver(ped);
            let seat = people::passenger_seat(car);
            let () = native!(natives::TASK_ENTER_VEHICLE, ped, car, 10000i32, seat, 1.0f32, 0i32);
            tracing::info!(seat, game_press, "persistent bodyguards: car order: you to a passenger door");
        }
    }

    /// Opens `page` of guard `ped`'s LOADOUT list in the game's list menu (or the ORDERS of car `ped`, or DRIVER).
    fn open_loadout(&mut self, ped: Guid, page: Page) {
        let (rows, at) = match page {
            // The follow car (2026-12-21): already your guard's, so GET OUT and the drive only.
            Page::Car if self.guards.is_follow_car(ped) => (
                vec![
                    (
                        if self.guards.follow_on_bike() { "GET OFF" } else { "GET OUT" }.to_owned(),
                        Act::Car(people::CarOrder::Release),
                    ),
                    ("DRIVE ME TO THE WAYPOINT".to_owned(), Act::Car(people::CarOrder::DriveMe)),
                ],
                0,
            ),
            Page::Car => (
                vec![
                    ("STEAL IT".to_owned(), Act::Car(people::CarOrder::Steal)),
                    ("DRIVE ME TO THE WAYPOINT".to_owned(), Act::Car(people::CarOrder::DriveMe)),
                    ("FOLLOW ME IN THIS CAR".to_owned(), Act::Car(people::CarOrder::Follow)),
                ],
                0,
            ),
            Page::Driver => {
                let stop = if self.guards.driver_stopped() {
                    ("GO ON".to_owned(), Act::Driver(people::DriverOrder::Go))
                } else {
                    ("STOP".to_owned(), Act::Driver(people::DriverOrder::Stop))
                };
                (
                    vec![
                        ("FASTER".to_owned(), Act::Driver(people::DriverOrder::Faster)),
                        ("SLOWER".to_owned(), Act::Driver(people::DriverOrder::Slower)),
                        stop,
                        ("NEW WAYPOINT".to_owned(), Act::Driver(people::DriverOrder::NewWaypoint)),
                    ],
                    0,
                )
            }
            _ => {
                let Some((set, own)) = self.guards.loadout(ped) else { return };
                loadout_rows(page, set, own)
            }
        };
        let (words, acts): (Vec<String>, Vec<Act>) = rows.into_iter().unzip();
        if self.list.open(&words, at) {
            self.loadout = Some((ped, page, acts));
        } else {
            self.loadout = None;
            say("The game's list menu is not available");
        }
    }

    /// Every tick: the LOADOUT list's buttons; a pick given to the guard, a page opened, or back a page.
    fn mind_loadout(&mut self) {
        if let Some((ped, page, wait)) = self.next_page {
            if wait > 0 {
                self.next_page = Some((ped, page, wait - 1));
            } else {
                self.next_page = None;
                self.open_loadout(ped, page);
            }
            return;
        }
        let Some(event) = self.list.update() else { return };
        let Some((ped, page, acts)) = self.loadout.take() else { return };
        match event {
            listmenu::Event::Back => match page {
                Page::Top | Page::Car | Page::Driver => {}
                Page::Classes => self.next_page = Some((ped, Page::Top, PAGE_GAP)),
                Page::Weapons(..) => self.next_page = Some((ped, Page::Classes, PAGE_GAP)),
            },
            listmenu::Event::Picked(row) => match acts.get(row) {
                Some(Act::Go(next)) => self.next_page = Some((ped, *next, PAGE_GAP)),
                Some(Act::Pick(pick, name)) => say(self.guards.set_loadout(ped, *pick, name)),
                Some(Act::Car(order)) => {
                    if let Some(me) = player() {
                        say(self.guards.car_order(ped, *order, me));
                    }
                }
                Some(Act::Driver(order)) => say(self.guards.driver_order(*order)),
                None => {}
            },
        }
    }

    /// Logs the model of each new person the game's aim menu is on (2026-12-17: which model Jason / Lucia have as a
    /// companion), with whether they count as a partner or on your side.
    fn log_new_target(&mut self, ped: Guid) {
        if !natives::has(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY) {
            return;
        }
        let mut seen = Guid::default();
        let found: bool = native!(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY, 0i32, &raw mut seen, false, false);
        let target = found.then_some(seen).and_then(Guid::some);
        if target == self.last_target {
            return;
        }
        self.last_target = target;
        if let Some(t) = target {
            let model: u64 = native!(natives::GET_ENTITY_MODEL, t);
            let pop: u32 = if natives::has(natives::GET_ENTITY_POPULATION_TYPE) { native!(natives::GET_ENTITY_POPULATION_TYPE, t) } else { 0 };
            let mission: bool = native!(natives::IS_ENTITY_A_MISSION_ENTITY, t);
            tracing::info!(
                model = format_args!("{model:#018x}"),
                pop,
                mission,
                script_lines = speech::script_group(t).is_some(),
                partner = people::is_partner(t),
                my_side = on_my_side(t, ped),
                "persistent bodyguards: aim target"
            );
        }
    }

    /// Friendly fire off: a guard you aim at can't be hurt while you do, and for 1.5 s after (2026-12-17: with friendly
    /// fire off, the aim assist locked on a guard and your shots still hurt it: the game's "not hurt by this group"
    /// does not stop the player's own shots).
    fn shield(&mut self, ped: Guid, target: Option<Guid>, right_mouse: bool) {
        let now = Instant::now();
        let options = self.guards.options();
        let aimed = target.or_else(|| if right_mouse || menu::pad_aim() { aimed_entity(ped) } else { None });
        let guard = aimed.filter(|t| !options.friendly_fire && self.guards.state(*t).is_some());
        if let Some((old, since)) = self.shielded {
            if guard == Some(old) {
                self.shielded = Some((old, now));
                return;
            }
            if now - since < std::time::Duration::from_millis(1500) && guard.is_none() {
                return;
            }
            if !options.godmode && exists(old) {
                let () = native!(natives::SET_ENTITY_INVINCIBLE, old, false);
            }
            self.shielded = None;
        }
        if let Some(g) = guard {
            let () = native!(natives::SET_ENTITY_INVINCIBLE, g, true);
            self.shielded = Some((g, now));
        }
    }

    fn guard_aim(&mut self, ped: Guid) {
        self.log_new_target(ped);
        let mut words = None;
        // SAFETY: a plain key-state query.
        let right_mouse = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x02) } as u16 & 0x8000 != 0;
        // Read from Windows: under larp, ViceHook's key feed only has the keys larp maps to the pad (T, G, Y aren't).
        let k = crate::keys::get();
        let keys = [k.stay, k.follow, k.weapon, k.post].map(|vk| key_down(usize::from(vk)));
        // Shown while the game's own aim menu is: its interaction target (what it shows GREET and TAUNT for) is one of
        // your guards. Following the right mouse button put ours up 0.2 s early and took it down 0.4 s before the
        // game's faded (2026-12-10 video). Without that function, the old way: aiming, and what you aim at.
        let target = if natives::has(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY) {
            let mut seen = Guid::default();
            let found: bool = native!(natives::GET_PLAYER_INTERACTION_TARGET_ENTITY, 0i32, &raw mut seen, false, false);
            found.then_some(seen).and_then(Guid::some)
        } else if right_mouse || menu::pad_aim() {
            aimed_entity(ped)
        } else {
            None
        };
        self.shield(ped, target, right_mouse);
        // The car of whoever the game's aim menu is on (its lines carry ORDERS / GET OUT; no prompt for that car).
        self.aim_person_car = target.and_then(|t| {
            let is_ped: bool = native!(natives::IS_ENTITY_A_PED, t);
            if !is_ped {
                return None;
            }
            let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, t, false);
            v.some()
        });
        // The follow car's driver aimed at in its seat: GET OUT as its game line (the game's aim menu covered ORDERS).
        let mut get_out_line = false;
        if self.guards.any()
            && !self.list.is_open()
            && let Some(hit) = target
            && self.guards.state(hit).is_some()
        {
            let in_car: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, hit, false);
            if let Some(c) = in_car.some()
                && self.guards.is_follow_car(c)
            {
                get_out_line = true;
                let (pressed, _) = self.guard_line(Some((hit, MODE_GET_OUT)));
                if pressed {
                    say(self.guards.car_order(c, people::CarOrder::Release, ped));
                }
            }
        }
        if self.guards.any()
            && let Some(hit) = target
            && let Some((staying, armed, away)) = self.guards.state(hit)
            // A guard sitting in a car (the follow car's driver, 2026-12-21): no guard lines, so ORDERS on its car is
            // the only one (GET OUT there).
            && {
                let in_car: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, hit, false);
                in_car.some().is_none()
            }
        {
            words = Some((staying, armed, away));
            // LOADOUT and POST as the game's own lines (not while its list is open).
            if !self.list.is_open() {
                let (loadout, post) = self.guard_line(Some((hit, if away { MODE_AWAY } else { MODE_PLAIN })));
                if loadout {
                    self.open_loadout(hit, Page::Top);
                }
                if post && away {
                    say(self.guards.order(hit, people::Order::Post));
                }
            }
            for (i, order) in [people::Order::Stay, people::Order::Follow, people::Order::Arm, people::Order::Post].into_iter().enumerate() {
                if keys[i] && !self.guard_keys[i] && (order != people::Order::Post || away) {
                    say(self.guards.order(hit, order));
                }
            }
        }
        if words.is_none() && !get_out_line {
            self.guard_line(None);
        }
        // TAKEDOWN (2026-12-16): someone else you aim at, a bodyguard following you: they take them down.
        let takedown_down = key_down(usize::from(k.takedown));
        let mark_down = key_down(usize::from(k.mark));
        let mut takedown = false;
        let mut mark = None;
        if words.is_none()
            && self.guards.any()
            && let Some(hit) = target
            && self.guards.state(hit).is_none()
            && hit != ped
            && self.guards.can_take_down(ped)
            && native!(natives::IS_ENTITY_A_PED, hit)
            && !people::down(hit)
            && !people::is_partner(hit)
            && !on_my_side(hit, ped)
        {
            let player: bool = native!(natives::IS_PED_A_PLAYER, hit);
            if !player {
                takedown = true;
                if takedown_down && !self.takedown_key {
                    // On someone marked: all the marked (them too); else just them.
                    if self.guards.is_marked(hit) {
                        say(self.guards.take_down_marked(ped));
                    } else {
                        say(self.guards.take_down(hit, ped));
                    }
                }
            }
        }
        // MARK (2026-12-16): aiming at someone (not a guard, not a player, not down, not on your side), with guards
        // hired, O marks or unmarks them (2026-12-17: MARK showed with no guards, and on Jason along as a companion).
        if words.is_none()
            && self.guards.any()
            && let Some(hit) = target
            && self.guards.state(hit).is_none()
            && hit != ped
            && native!(natives::IS_ENTITY_A_PED, hit)
            && !people::down(hit)
            && !people::is_partner(hit)
            && !on_my_side(hit, ped)
            && !native!(natives::IS_PED_A_PLAYER, hit)
        {
            mark = Some(self.guards.is_marked(hit));
            let marked = mark == Some(true);
            let their_car: Option<Guid> = {
                let v: Guid = native!(natives::GET_VEHICLE_PED_IS_IN, hit, false);
                v.some()
            };
            // Our lines in the aim menu: in the group a game script gave them (a bartender), else the game's "Press"
            // prompts for someone a script made with no lines seen (a mission character), else a group of ours.
            let (line_mark, line_takedown) = if let Some((group, _)) = speech::script_group(hit) {
                self.mark_line(None, "MARK");
                self.press_line(None, false);
                // v3: no "Press" prompts when their group won't take our lines (they showed MARK only, and were made
                // again every frame while the group flickered).
                let (m, t, _) = self.their_line(group, marked);
                (m, t)
            } else {
                self.press_line(None, false);
                // Someone in a car: ORDERS (its car's list) on F instead of MARK.
                self.mark_line(Some(hit), if their_car.is_some() { "ORDERS" } else if marked { "UNMARK" } else { "MARK" })
            };
            if let Some(c) = their_car {
                if line_mark && !self.list.is_open() {
                    tracing::info!("persistent bodyguards: ORDERS line pressed on someone in a car");
                    self.next_page = Some((c, Page::Car, 0));
                }
            } else if (mark_down && !self.mark_key) || line_mark {
                say(self.guards.mark(hit, ped));
            }
            // The game's TAKEDOWN line: as U on them.
            if line_takedown && takedown && !(takedown_down && !self.takedown_key) {
                if self.guards.is_marked(hit) {
                    say(self.guards.take_down_marked(ped));
                } else {
                    say(self.guards.take_down(hit, ped));
                }
            }
        }
        if mark.is_none() {
            self.mark_line(None, "MARK");
            self.press_line(None, false);
        }
        // TAKEDOWN with nobody aimed at: the guards go after everyone marked.
        if !takedown && mark.is_none() && takedown_down && !self.takedown_key && self.guards.marked_count() > 0 {
            say(self.guards.take_down_marked(ped));
        }
        self.mark_key = mark_down;
        self.takedown_key = takedown_down;
        // The game's own MARK / TAKEDOWN lines up: ours not drawn over them.
        // Someone with a game script's own lines (a bartender, 2026-12-17): no overlay either (it lay over TIP); O
        // and U still work.
        // 2026-12-21: our lines are the game's for everyone now (their group, or its "Press" prompts): no overlay.
        let in_theirs = target.and_then(speech::script_group).is_some_and(|(g, _)| self.their_lines.get(&g).is_some_and(|(m, t)| *m != 0 || *t != 0));
        let game_line = self.mark_line.is_some_and(|(_, group, _)| group != 0) || self.press_on.is_some() || in_theirs;
        *TAKEDOWN.lock().unwrap_or_else(|e| e.into_inner()) = takedown && !game_line;
        *MARK.lock().unwrap_or_else(|e| e.into_inner()) = mark.filter(|_| !game_line);
        let extra = match target.filter(|_| takedown || mark.is_some()) {
            Some(t) => match speech::script_group(t) {
                Some((_, lines)) => lines.saturating_sub(1),
                // Placed for a job, no script lines seen (a grocer: GREET only, 2026-12-17): a person's rows less
                // TAUNT. (Right after a reload a bartender's lines go unseen; a fresh game sees them made.)
                None if script_made(t) => 0,
                None => u32::from(animals::is_animal(native!(natives::GET_ENTITY_MODEL, t))),
            },
            None => 0,
        };
        *EXTRA_ROWS.lock().unwrap_or_else(|e| e.into_inner()) = extra;
        self.guard_keys = keys;
        let renamed = self.rename(words);
        self.game_rows(target, words, renamed);
        *RENAMED.lock().unwrap_or_else(|e| e.into_inner()) = renamed;
        // POST is a game line when ours took (the overlay leaves it out).
        let post_line = self.guard_lines.iter().any(|(g, group, _, post, _)| Some(*g) == target && *group != 0 && *post != 0);
        *PROMPT.lock().unwrap_or_else(|e| e.into_inner()) = words.map(|(s, a, away)| (s, a, away && !post_line));
    }

    /// The interaction probe (2026-12-16: the game greys GREET/TAUNT out on guards): once per new aim target, its
    /// interaction slots (enabled, active) and whether it defers interactions, logged for guards and anyone else; on a
    /// guard, slots an ordinary ped had on that are off for the guard are switched on, and blocking is lifted.
    fn probe_interactions(&mut self, target: Option<Guid>, guard: bool) {
        if target == self.probed || !natives::has(natives::GET_ENTITY_INTERACTION_ENABLED) {
            self.probed = target;
            return;
        }
        self.probed = target;
        let Some(t) = target else { return };
        let read = |t: Guid| -> (u16, u16) {
            let (mut on, mut active) = (0u16, 0u16);
            for slot in 0..16i32 {
                let e: bool = native!(natives::GET_ENTITY_INTERACTION_ENABLED, t, slot);
                let a: bool = native!(natives::GET_ENTITY_INTERACTION_ACTIVE, t, slot);
                on |= u16::from(e) << slot;
                active |= u16::from(a) << slot;
            }
            (on, active)
        };
        let (on, active) = read(t);
        let defer: bool = native!(natives::SHOULD_PED_DEFER_INTERACTION, t, false);
        tracing::info!(guard, enabled = format_args!("{on:#06x}"), active = format_args!("{active:#06x}"), defer, "persistent bodyguards: interaction probe");
        if !guard {
            if on != 0 {
                self.ordinary_slots = on;
            }
            let side: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, t);
            if side != 0 {
                self.ordinary_side = side;
            }
            return;
        }
        let () = native!(natives::BLOCK_ENTITY_INTERACTION, t, false);
        let () = native!(natives::PREVENT_ENTITY_INTERACTION, t, false);
        let missing = self.ordinary_slots & !on;
        for slot in 0..16i32 {
            if missing & (1 << slot) != 0 {
                let () = native!(natives::SET_ENTITY_INTERACTION_ENABLED, t, slot, true, false);
            }
        }
        let (after, _) = read(t);
        tracing::info!(ordinary = format_args!("{:#06x}", self.ordinary_slots), switched_on = format_args!("{missing:#06x}"), after = format_args!("{after:#06x}"), "persistent bodyguards: interaction probe: guard unblocked");
    }

    /// Grey-row test keys (2026-12-16): aiming at a guard, numpad 1 takes it out of your group, numpad 2 puts it in the
    /// last ordinary ped's relationship group, numpad 3 lets it react to events again; you look whether GREET/TAUNT
    /// turn white. Each is logged.
    fn grey_test(&mut self, target: Option<Guid>, guard: bool) {
        let keys = [0x61usize, 0x62, 0x63].map(key_down);
        if guard && let Some(t) = target {
            for (i, down) in keys.iter().enumerate() {
                if !*down || self.grey_keys[i] {
                    continue;
                }
                let what = match i {
                    0 => {
                        let () = native!(natives::REMOVE_PED_FROM_GROUP, t);
                        "left your group"
                    }
                    1 => {
                        if self.ordinary_side == 0 {
                            say("Grey test: aim at an ordinary ped first");
                            continue;
                        }
                        let () = native!(natives::SET_PED_RELATIONSHIP_GROUP_HASH, t, self.ordinary_side);
                        "ordinary ped's relationship group"
                    }
                    _ => {
                        let () = native!(natives::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, t, false);
                        "reacts to events again"
                    }
                };
                tracing::info!(test = i + 1, what, side = format_args!("{:#010x}", self.ordinary_side), "persistent bodyguards: grey test");
                say(format!("Grey test {}: {what}", i + 1));
            }
        }
        self.grey_keys = keys;
    }

    /// The game's aim-menu rows on a guard (2026-12-16): the game greys GREET/TAUNT out while a ped ignores events
    /// (numpad-3 test: rows white once the guard reacted again), and guards ignore events so their orders hold. While
    /// you aim at a guard it reacts again (after its rows got our words, so the game draws the white rows with them),
    /// and pressing a row gives its order: the first row (control 0xF63A17F9, seen in the log) Stay or Follow, the
    /// other two lock-on option controls Arm or Holster. Aim leaves it: it ignores events again.
    fn game_rows(&mut self, target: Option<Guid>, words: Option<(bool, bool, bool)>, renamed: (bool, bool)) {
        let guard = target.filter(|_| words.is_some());
        if self.unblocked != guard {
            if let Some(old) = self.unblocked.filter(|o| exists(*o)) {
                let () = native!(natives::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, old, true);
            }
            self.unblocked = guard;
            tracing::info!(on_guard = guard.is_some(), renamed = ?renamed, "persistent bodyguards: game rows");
        }
        let (Some(t), Some((staying, _, _))) = (guard, words) else { return };
        // Every frame: the guard's own tick sets it back.
        let () = native!(natives::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, t, false);
        // F (LOADOUT) and C (POST) are lines of ours on the guard (2026-12-21): a lock-on control they fire is not an order.
        let ours = key_down(0x46) || key_down(0x43);
        for (i, control) in LOCKON_OPTIONS.into_iter().enumerate() {
            let pressed: bool = native!(natives::IS_CONTROL_JUST_PRESSED, 0i32, control);
            if !pressed {
                continue;
            }
            if ours {
                tracing::info!(control = format_args!("{control:#010x}"), "persistent bodyguards: game row pressed with F or C held: no order");
                continue;
            }
            let order = match i {
                0 if staying => people::Order::Follow,
                0 => people::Order::Stay,
                _ => people::Order::Arm,
            };
            tracing::info!(control = format_args!("{control:#010x}"), ?order, "persistent bodyguards: game row pressed");
            say(self.guards.order(t, order));
        }
    }

    /// The game's aim-menu rows with our orders while the target is a guard (`words`: staying, armed, away), the game's
    /// words again otherwise; which rows read ours now.
    fn rename(&mut self, words: Option<(bool, bool, bool)>) -> (bool, bool) {
        if !labels::ready() {
            return (false, false);
        }
        let (first_row, second_row) = self
            .row_labels
            .get_or_insert_with(|| {
                let pick = |names: &[&str], words: &[&str]| -> Vec<u32> {
                    let found: Vec<(&str, Option<String>)> =
                        names.iter().map(|n| (*n, labels::words(people::joaat(n)))).collect();
                    tracing::info!(?found, "persistent bodyguards: aim menu labels");
                    found
                        .iter()
                        .filter(|(_, w)| w.as_deref().is_some_and(|w| words.iter().any(|x| w.trim().eq_ignore_ascii_case(x))))
                        .map(|(n, _)| people::joaat(n))
                        .collect()
                };
                (pick(&FIRST_ROW.0, &FIRST_ROW.1), pick(&SECOND_ROW.0, &SECOND_ROW.1))
            })
            .clone();
        let Some((staying, armed, _)) = words else {
            // Only the rows' labels: the list menu's (lent while it is open) stay.
            for l in first_row.iter().chain(&second_row) {
                labels::clear(*l);
            }
            return (false, false);
        };
        let mut first = false;
        for l in &first_row {
            first |= labels::set(*l, if staying { "FOLLOW" } else { "STAY" });
        }
        let mut second = false;
        for l in &second_row {
            second |= labels::set(*l, if armed { "HOLSTER" } else { "ARM" });
        }
        (first, second)
    }

    /// One frame of Persistent Bodyguard: the bodyguards and their prompts, and its keys (F5 to F8).
    fn standalone(&mut self, now: Instant) {
        // No native is called before there is a player (the start, a loading screen).
        let Some(ped) = read_u64(natives::base() + LOCAL_PLAYER).filter(|p| *p != 0).and_then(|_| player()) else { return };
        SHOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(now);
        self.guards.tick(ped, now);
        self.speech.tick(ped);
        self.guard_aim(ped);
        // SAFETY: a plain key-state query.
        let right_mouse = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x02) } as u16 & 0x8000 != 0;
        self.car_prompts(ped, right_mouse);
        self.passenger_entry(ped);
        self.mind_loadout();
        if let Some(words) = people::said() {
            say(words);
        }
        // The menu: its key opens and closes it; up and down pick a row, left and right the guard to hire, choose does
        // the row, back closes it.
        let k = crate::keys::get();
        let keys = [k.menu, k.up, k.down, k.left, k.right, k.choose, k.back].map(|vk| key_down(usize::from(vk)));
        let pressed = |i: usize| keys[i] && !self.hot_keys[i];
        let mut open = menu_box();
        let mut words = None;
        let before = open;
        if pressed(0) {
            open = if open.is_some() { None } else { Some((0, self.guard_model.min(menu::GUARDS.len() - 1))) };
            if open.is_some() {
                // The Weapon row starts at the weapon the guards are handed now.
                if self.weapons.is_empty() {
                    self.weapons = people::weapon_choices();
                }
                let now_key = self.guards.options().weapon;
                self.weapon_pick = self.weapons.iter().position(|(_, k)| *k == now_key).unwrap_or(0);
                sound("open");
            }
        } else if let Some((at, who)) = open.as_mut() {
            let guards = menu::GUARDS.len();
            if pressed(1) {
                *at = (*at + MENU_ROWS - 1) % MENU_ROWS;
            } else if pressed(2) {
                *at = (*at + 1) % MENU_ROWS;
            } else if pressed(3) && *at == 1 {
                *who = (*who + guards - 1) % guards;
            } else if pressed(4) && *at == 1 {
                *who = (*who + 1) % guards;
            } else if (pressed(3) || pressed(4)) && *at == 2 {
                let n = self.weapons.len();
                self.weapon_pick = if pressed(3) { (self.weapon_pick + n - 1) % n } else { (self.weapon_pick + 1) % n };
            } else if pressed(6) {
                open = None;
            } else if pressed(5) {
                let (_, model) = menu::GUARDS[*who];
                words = Some(match *at {
                    0 => self.guards.add(model, ped, 0),
                    1 => {
                        *who = (*who + 1) % guards;
                        Ok(format!("Next to hire: {}", menu::GUARDS[*who].0))
                    }
                    2 => {
                        let (name, key) = self.weapons[self.weapon_pick];
                        Ok(self.guards.set_weapon(key, name))
                    }
                    3 => Ok(self.guards.toggle_godmode()),
                    4 => Ok(self.guards.toggle_friendly_fire(ped)),
                    5 => self.guards.post_here(model, ped, 0),
                    6 => self.guards.remove_post(ped),
                    _ => Ok(self.guards.dismiss()),
                });
            }
        }
        if let Some((_, who)) = open {
            self.guard_model = who;
        }
        // A step (a row, or the model) or a choice: the tick.
        if before.is_some() && open.is_some() && (open != before || pressed(5)) {
            sound("move");
        }
        if open.is_some() {
            for control in MENU_CONTROLS {
                let () = native!(natives::DISABLE_CONTROL_ACTION, 0i32, people::joaat(control), false);
            }
        }
        *MENU.lock().unwrap_or_else(|e| e.into_inner()) = open;
        *MENU_OPTIONS.lock().unwrap_or_else(|e| e.into_inner()) = {
            let o = self.guards.options();
            (self.weapon_pick, o.godmode, o.friendly_fire)
        };
        self.hot_keys = keys;
        if let Some(Ok(words) | Err(words)) = words {
            say(words);
        }
    }
}


/// Whether key `vk` is held now: from Windows, or from ViceHook's key feed. Windows misses keys while ViceHook keeps
/// them from the game (an open menu: 2026-12-09, the menu took no keys at all); the feed misses keys larp doesn't map
/// to the pad (T, G, Y). Either one is enough.
fn key_down(vk: usize) -> bool {
    // SAFETY: a plain key-state query.
    let windows = (unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) } as u16) & 0x8000 != 0;
    windows || crate::key_held(vk)
}

/// What you aim at: the game's lock-on target (the camera swings onto it, off the crosshair line), else what you
/// free-aim at, else what the crosshair's line hits.
fn aimed_entity(me: Guid) -> Option<Guid> {
    let player: i32 = native!(natives::GET_PLAYER_INDEX);
    let mut target = Guid::default();
    let locked: bool = native!(natives::GET_PLAYER_TARGET_ENTITY, player, &raw mut target);
    if locked && target.some().is_some() {
        return Some(target);
    }
    let mut free = Guid::default();
    let aiming: bool = native!(natives::GET_ENTITY_PLAYER_IS_FREE_AIMING_AT, player, &raw mut free);
    if aiming && free.some().is_some() {
        return Some(free);
    }
    aim_hit(me).map(|(_, hit)| hit).filter(|h| h.some().is_some())
}


fn say(words: impl Into<String>) {
    let words = words.into();
    tracing::info!(words, "persistent bodyguards");
    *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = Some((words, Instant::now()));
}

fn flight(pushed: [f32; 3], (pitch, yaw): (f32, f32), far: f32) -> Vec3 {
    let [side, forward, up] = pushed;
    // No faster across than straight on.
    let far = far / (side * side + forward * forward + up * up).sqrt().max(1.0);
    Vec3::new(
        (-yaw.sin() * pitch.cos() * forward + yaw.cos() * side) * far,
        (yaw.cos() * pitch.cos() * forward + yaw.sin() * side) * far,
        (pitch.sin() * forward + up) * far,
    )
}

/// Whether `p` is in your own relationship group (a companion along with you, such as Jason or Lucia in a mission).
fn on_my_side(p: Guid, me: Guid) -> bool {
    let mine: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, me);
    let theirs: u32 = native!(natives::GET_PED_RELATIONSHIP_GROUP_HASH, p);
    mine != 0 && mine == theirs
}
