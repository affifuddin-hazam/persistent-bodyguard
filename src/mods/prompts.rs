//! Our own words on a game interaction (2026-12-17 test: MARK as a line of the game's aim menu).
//!
//! Ported from VISE's `VISE::_SET_INTERACTION_PROMPT_TEXT` (core/src/interaction_text.cpp, profiles/1.0.2.1.json
//! hooks.interaction_text; MIT License, Copyright (c) 2026 letilav0): the game function that copies a
//! prompt's text into a command queued on the interaction, called under the native lock its own handler takes.

use std::ffi::{CString, c_void};
use std::sync::OnceLock;

use super::labels::{code_sections, expect, matches, pattern, rel, scan};

/// Every place `text` is in the image's code.
fn scan_all(sections: &[(usize, usize)], text: &str) -> Vec<usize> {
    let pat = pattern(text);
    let mut found = Vec::new();
    for &(start, len) in sections {
        // SAFETY: an executable section of the loaded image, mapped whole.
        let code = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        for i in 0..code.len().saturating_sub(pat.len()) {
            if matches(&code[i..], &pat) {
                found.push(start + i);
            }
        }
    }
    found
}

/// VISE's patterns for 1.0.2.1.
const HANDLER: &str = "56 48 83 EC 30 83 79 10 00 48 89 CE 0F 88 ?? ?? ?? ?? 48 8D 0D ?? ?? ?? ?? E8 ?? ?? ?? ?? 48 8B 06 48 8B 0D ?? ?? ?? ?? 48 8B 50 08";
const IMPL: &str = "56 48 83 EC 20 89 CE 48 89 D1 E8 ?? ?? ?? ?? 89 F1 48 89 C2 48 83 C4 20 5E E9 ?? ?? ?? ??";
const SET_TEXT: &str = "41 56 56 57 53 48 83 EC 38 48 89 D3 E8 ?? ?? ?? ?? 48 85 DB 0F 84 ?? ?? ?? ?? 48 89 C6 48 85 C0 0F 84 ?? ?? ?? ??";
const LOCK: &str = "41 57 41 56 56 57 55 53 48 83 EC 28 8B 69 1C 48";
const UNLOCK: &str = "48 8B 01 FF 49 10 75 ?? 49 B8 00 00 00 00 FF FF";

struct Game {
    base: usize,
    native_lock: usize,
    lock: unsafe extern "C" fn(usize),
    unlock: unsafe extern "C" fn(usize),
    set_text: unsafe extern "C" fn(i32, *const i8),
}

static GAME: OnceLock<Option<Game>> = OnceLock::new();

/// Finds the game's prompt-text function in the image at `base`; logs what it found.
///
/// # Safety
/// `base` is the game's mapped image.
pub(super) unsafe fn find(base: usize) -> bool {
    let game = GAME.get_or_init(|| {
        // SAFETY: the caller's image.
        let sections = unsafe { code_sections(base) };
        // The handler pattern is in 12 places (2026-12-17): the one whose call at +0x88 goes to the unique IMPL.
        let imp = scan(&sections, IMPL)?;
        // SAFETY: rel32 fields inside matched code.
        let handler = scan_all(&sections, HANDLER).into_iter().find(|&h| unsafe { rel(h + 0x88) } == imp)?;
        // SAFETY: rel32 fields inside the matched code; each target is checked against its pattern before use.
        unsafe {
            let native_lock = rel(handler + 0x15);
            let lock = rel(handler + 0x1A);
            let unlock = rel(handler + 0x94);
            if !expect(lock, LOCK) || !expect(unlock, UNLOCK) {
                return None;
            }
            let set_text = rel(imp + 0x1A);
            if !expect(set_text, SET_TEXT) {
                return None;
            }
            Some(Game {
                base,
                native_lock,
                lock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(lock),
                unlock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(unlock),
                set_text: std::mem::transmute::<usize, unsafe extern "C" fn(i32, *const i8)>(set_text),
            })
        }
    });
    tracing::info!(found = game.is_some(), "persistent bodyguards: game prompt text");
    // The game's own "Press" prompts (2026-12-21), checked once now.
    if let Some(g) = game {
        let _ = press_game(g);
    }
    game.is_some()
}

/// Gives interaction `id` the words `text`; false when the function was not found.
pub(super) fn set_text(id: i32, text: &str) -> bool {
    let Some(Some(game)) = GAME.get() else { return false };
    let Ok(c) = CString::new(text) else { return false };
    // SAFETY: the game's own lock and function (found and checked in `find`), on the game's script thread, the text
    // alive for the call (the game copies it).
    unsafe {
        (game.lock)(game.native_lock);
        (game.set_text)(id, c.as_ptr());
        (game.unlock)(game.native_lock);
    }
    let _ = std::ptr::null::<c_void>();
    true
}


// ---------------------------------------------------------------------------------------------------------------------
// The game's own "Press" prompts (2026-12-21): for someone whose aim menu can't take a line of ours, so nothing of our
// overlay is drawn. Ported from VISE's game_ui.cpp prompt_create_impl (MIT License, Copyright (c) 2026 letilav0): the
// prompt manager's commands, types 7 and 17 (the game's own "Leave" prompt: shown anywhere), a context button, standard
// mode 0, the words set with the builder's plain-string setter under the scripts' UI command lock, then registered.
// ---------------------------------------------------------------------------------------------------------------------

use super::natives::{self, native};

/// VISE's 1.0.2.1 places and first bytes (game_ui.cpp: prompt.lookup, prompt.set_text, the UI command lock object and
/// its lock / unlock, which must be the ones found above).
const PROMPT_LOOKUP: (usize, &str) = (0x29E_8D30, "56 48 83 EC 20 E8");
const PROMPT_SET_TEXT: (usize, &str) = (0x50_8D30, "48 85 C9 74 12 4D 85 C0 75 05 E9");
const UI_LOCK_OBJECT: usize = 0xAAD_44E0;
const UI_LOCK: usize = 0x4B40;
const UI_UNLOCK: usize = 0x4D9_DAB0;

/// The context buttons a prompt can be on (VISE: INPUT_CONTEXT_A, X, Y, B).
pub(super) const CONTEXT_A: u32 = 0x5181_713D;
pub(super) const CONTEXT_X: u32 = 0xE3BF_959B;
pub(super) const CONTEXT_Y: u32 = 0xD51B_784F;

struct Press {
    lock_object: usize,
    lock: unsafe extern "C" fn(usize),
    unlock: unsafe extern "C" fn(usize),
    lookup: unsafe extern "C" fn(i32) -> *mut c_void,
    set_words: unsafe extern "C" fn(*mut c_void, u32, *const i8),
}

static PRESS: OnceLock<Option<Press>> = OnceLock::new();

fn press_game(g: &Game) -> Option<&'static Press> {
    PRESS
        .get_or_init(|| {
            let at = |rva: usize| g.base + rva;
            // SAFETY: places inside the loaded image (1.0.2.1 checked at start), read only to compare bytes.
            let bytes_ok = unsafe { expect(at(PROMPT_LOOKUP.0), PROMPT_LOOKUP.1) && expect(at(PROMPT_SET_TEXT.0), PROMPT_SET_TEXT.1) };
            let lock_ok = g.lock as usize == at(UI_LOCK) && g.unlock as usize == at(UI_UNLOCK);
            let natives_ok = [
                natives::UI_PROMPT_REGISTER_BEGIN,
                natives::UI_PROMPT_SET_TYPE,
                natives::UI_PROMPT_SET_CONTROL_ACTION,
                natives::UI_PROMPT_SET_STANDARD_MODE,
                natives::UI_PROMPT_END_REGISTRATION,
                natives::UI_PROMPT_IS_JUST_PRESSED,
                natives::UI_PROMPT_DELETE,
            ]
            .into_iter()
            .all(natives::has);
            tracing::info!(
                bytes_ok,
                lock_ok,
                natives_ok,
                lock_object = format_args!("{:#x}", g.native_lock - g.base),
                "persistent bodyguards: game press prompts"
            );
            (bytes_ok && lock_ok && natives_ok).then(|| Press {
                lock_object: at(UI_LOCK_OBJECT),
                lock: g.lock,
                unlock: g.unlock,
                // SAFETY: byte-checked above.
                lookup: unsafe { std::mem::transmute::<usize, unsafe extern "C" fn(i32) -> *mut c_void>(at(PROMPT_LOOKUP.0)) },
                set_words: unsafe {
                    std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, u32, *const i8)>(at(PROMPT_SET_TEXT.0))
                },
            })
        })
        .as_ref()
}

fn press() -> Option<&'static Press> {
    PRESS.get().and_then(Option::as_ref)
}

/// A game prompt reading `words` on context button `action`: its handle, or None.
pub(super) fn show(words: &str, action: u32) -> Option<i32> {
    let p = press()?;
    let c = CString::new(words).ok()?;
    let h: i32 = native!(natives::UI_PROMPT_REGISTER_BEGIN);
    if h == 0 {
        return None;
    }
    let () = native!(natives::UI_PROMPT_SET_TYPE, h, 7i32);
    let () = native!(natives::UI_PROMPT_SET_TYPE, h, 17i32);
    let () = native!(natives::UI_PROMPT_SET_CONTROL_ACTION, h, action);
    let () = native!(natives::UI_PROMPT_SET_STANDARD_MODE, h, 0i32);
    // SAFETY: the game's lock, lookup and setter (byte-checked), on the script thread; the words are copied by the game.
    let set = unsafe {
        (p.lock)(p.lock_object);
        let prompt = (p.lookup)(h);
        if !prompt.is_null() {
            (p.set_words)(prompt, 0, c.as_ptr());
        }
        (p.unlock)(p.lock_object);
        !prompt.is_null()
    };
    if !set {
        let () = native!(natives::UI_PROMPT_DELETE, h);
        tracing::info!(words, "persistent bodyguards: game press prompt: no prompt behind the handle");
        return None;
    }
    let () = native!(natives::UI_PROMPT_END_REGISTRATION, h);
    tracing::info!(words, h, action = format_args!("{action:#010x}"), "persistent bodyguards: game press prompt shown");
    Some(h)
}

/// Whether prompt `h` was pressed (true for one update: ask once a tick).
pub(super) fn pressed(h: i32) -> bool {
    press().is_some() && native!(natives::UI_PROMPT_IS_JUST_PRESSED, h)
}

pub(super) fn hide(h: i32) {
    if press().is_some() {
        let () = native!(natives::UI_PROMPT_DELETE, h);
    }
}
