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
                native_lock,
                lock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(lock),
                unlock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(unlock),
                set_text: std::mem::transmute::<usize, unsafe extern "C" fn(i32, *const i8)>(set_text),
            })
        }
    });
    tracing::info!(found = game.is_some(), "persistent bodyguards: game prompt text");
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
