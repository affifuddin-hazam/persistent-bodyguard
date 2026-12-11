//! Persistent Bodyguard: your bodyguards and guard posts, run from ViceHook's script fiber inside a game script
//! thread once a frame.
//!
//! The natives and how they are called are from gta6master (MIT License, Copyright (c) 2026 gta6master
//! contributors); the bodyguard behaviour is partly from Kerosene (MIT License, see `people.rs` and NOTICE.txt).

use std::sync::{Mutex, TryLockError};
use std::time::Instant;

use crate::menu;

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
    if !bad.is_empty() {
        return refuse(format!("{} of {} natives are not where they should be: {bad:?}", bad.len(), natives::ALL.len()));
    }
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Mods::default());
    tracing::info!(base = format_args!("{base:#x}"), natives = natives::ALL.len(), "persistent bodyguards: ready");
    true
}


static PROMPT: Mutex<Option<(bool, bool, bool)>> = Mutex::new(None);

pub fn prompt() -> Option<(bool, bool, bool)> {
    *PROMPT.lock().unwrap_or_else(|e| e.into_inner())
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

/// How many rows the menu has (draw::MENU_ROWS: hire, who, post here, remove nearest post, dismiss all).
const MENU_ROWS: usize = 5;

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
    /// The model Hire takes next.
    guard_model: usize,
    guards: people::Guards,
}

impl Mods {

    /// Aiming at one of your bodyguards (right mouse, or the pad's left trigger): T stay, G follow, Y weapon, H back
    /// to its post.
    fn guard_aim(&mut self, ped: Guid) {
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
        if self.guards.any()
            && let Some(hit) = target
            && let Some((staying, armed, away)) = self.guards.state(hit)
        {
            words = Some((staying, armed, away));
            for (i, order) in [people::Order::Stay, people::Order::Follow, people::Order::Arm, people::Order::Post].into_iter().enumerate() {
                if keys[i] && !self.guard_keys[i] && (order != people::Order::Post || away) {
                    say(self.guards.order(hit, order));
                }
            }
        }
        self.guard_keys = keys;
        *PROMPT.lock().unwrap_or_else(|e| e.into_inner()) = words;
    }

    /// One frame of Persistent Bodyguard: the bodyguards and their prompts, and its keys (F5 to F8).
    fn standalone(&mut self, now: Instant) {
        // No native is called before there is a player (the start, a loading screen).
        let Some(ped) = read_u64(natives::base() + LOCAL_PLAYER).filter(|p| *p != 0).and_then(|_| player()) else { return };
        SHOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(now);
        self.guards.tick(ped, now);
        self.guard_aim(ped);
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
                    2 => self.guards.post_here(model, ped, 0),
                    3 => self.guards.remove_post(ped),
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

