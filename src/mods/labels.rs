//! The game's text labels with our own words (2026-12-16): while you aim at one of your bodyguards, the rows of the
//! game's own aim menu (GREET, TAUNT) read our orders instead.
//!
//! Ported from VISE's `VISE::_SET_TEXT_LABEL` (core/src/text_labels.cpp, profiles/1.0.2.1.json; MIT License,
//! Copyright (c) 2026 letilav0). A loaded text table holds one 16-byte entry per label: a vtable and a
//! pointer to the words, which the game reads each time it shows the label. We look the label up with the game's own
//! lookup, under the lock the game holds for it, and point the entry at our words; clearing puts the game's pointer
//! back. Our words are never freed (the game may still hold the pointer). Every change looks the label up again.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::sync::{Mutex, OnceLock};

/// A text entry as the game lays it out.
#[repr(C)]
struct Entry {
    vtable: *const *const c_void,
    words: *const u8,
}

/// The lookup's table selector for "any loaded table".
const ANY_TABLE: u64 = 0xFFFF_FFFF_0000_0000;

/// The game's functions and lock, found in the image.
struct Game {
    text_lock: usize,
    lock: unsafe extern "C" fn(usize),
    unlock: unsafe extern "C" fn(usize),
    find_entry: unsafe extern "C" fn(*mut u64, u32, bool, *mut c_void) -> *mut Entry,
    get_words: usize,
}

static GAME: OnceLock<Option<Game>> = OnceLock::new();

/// Labels with our words now: label -> (our words, the game's words).
static SET: Mutex<Option<HashMap<u32, (usize, usize)>>> = Mutex::new(None);
/// Our copies of words, kept for the run (the game may read a pointer it was given after we change it).
static KEPT: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

/// VISE's patterns for 1.0.2.1 (profiles/1.0.2.1.json, hooks.text_labels).
const EXISTS: &str = "56 57 53 48 83 EC 30 48 8D 3D ?? ?? ?? ?? 89 CE 48 89 F9 E8 ?? ?? ?? ?? 48 B8 00 00 00 00 FF FF FF FF";
const LOCK: &str = "41 57 41 56 56 57 55 53 48 83 EC 28 8B 69 1C 48";
const WORDS_OF: &str = "56 57 53 48 83 EC 40 45 31 C9 31 F6 E8 ?? ?? ?? ??";
const UNLOCK: &str = "48 8B 01 FF 49 10 75 ?? 49 B8 00 00 00 00 FF FF";
const FIND_ENTRY: &str = "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 78 C5 F9 7F 74 24 60";
const GET_WORDS: &str = "48 8B 41 08 C5 F8 57 C0 49 89 40 18 C4 C1 78 11 00 66 41 C7 40 10 00 00 48 83 79 08 00 0F 95 C0 C3";

pub(super) fn pattern(text: &str) -> Vec<Option<u8>> {
    text.split_whitespace().map(|b| u8::from_str_radix(b, 16).ok()).collect()
}

pub(super) fn matches(code: &[u8], pat: &[Option<u8>]) -> bool {
    code.len() >= pat.len() && pat.iter().zip(code).all(|(p, c)| p.is_none_or(|p| p == *c))
}

/// The executable sections of the image at `base`: (start, length).
///
/// # Safety
/// `base` is a mapped image, its headers on its first page.
pub(super) unsafe fn code_sections(base: usize) -> Vec<(usize, usize)> {
    // SAFETY: the caller's image headers.
    let head = unsafe { std::slice::from_raw_parts(base as *const u8, 0x1000) };
    let u16_at = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]) as usize;
    let pe = u32_at(0x3C).min(0xE00);
    let count = u16_at(pe + 6).min(64);
    let first = pe + 24 + u16_at(pe + 20);
    (0..count)
        .map(|i| first + i * 40)
        .filter(|&s| s + 40 <= head.len() && u32_at(s + 36) & 0x2000_0000 != 0)
        .map(|s| (base + u32_at(s + 12), u32_at(s + 8)))
        .collect()
}

/// Where `text` is in the image's code: the one place, else nothing (none, or more than one).
pub(super) fn scan(sections: &[(usize, usize)], text: &str) -> Option<usize> {
    let pat = pattern(text);
    let (lead, first) = pat.iter().enumerate().find_map(|(i, b)| b.map(|b| (i, b)))?;
    let mut found = None;
    for &(start, len) in sections {
        // SAFETY: an executable section of the loaded image, mapped whole.
        let code = unsafe { std::slice::from_raw_parts(start as *const u8, len) };
        let mut at = 0;
        while let Some(i) = code.get(at + lead..).and_then(|rest| rest.iter().position(|&b| b == first)) {
            let here = at + i;
            if here + pat.len() > code.len() {
                break;
            }
            if matches(&code[here..], &pat) {
                if found.is_some() {
                    return None;
                }
                found = Some(start + here);
            }
            at = here + 1;
        }
    }
    found
}

/// The address a rel32 at `at` points to.
///
/// # Safety
/// `at` is readable code.
pub(super) unsafe fn rel(at: usize) -> usize {
    // SAFETY: the caller's code.
    let d = unsafe { (at as *const i32).read_unaligned() };
    (at as isize + 4 + d as isize) as usize
}

/// The code at `at` starts with `text`.
///
/// # Safety
/// `at` is readable code at least as long as the pattern.
pub(super) unsafe fn expect(at: usize, text: &str) -> bool {
    let pat = pattern(text);
    // SAFETY: the caller's code.
    matches(unsafe { std::slice::from_raw_parts(at as *const u8, pat.len()) }, &pat)
}

/// Finds the game's text functions in the image at `base`; logs what it found.
///
/// # Safety
/// `base` is the game's mapped image.
pub(super) unsafe fn find(base: usize) -> bool {
    let started = std::time::Instant::now();
    let game = GAME.get_or_init(|| {
        // SAFETY: the caller's image.
        let sections = unsafe { code_sections(base) };
        let exists = scan(&sections, EXISTS)?;
        let get_words = scan(&sections, GET_WORDS)?;
        // SAFETY: rel32 fields inside the matched code; each target is checked against its pattern before use.
        unsafe {
            let text_lock = rel(exists + 0x0A);
            let lock = rel(exists + 0x14);
            let words_of = rel(exists + 0x30);
            let unlock = rel(exists + 0x3E);
            if !expect(lock, LOCK) || !expect(words_of, WORDS_OF) || !expect(unlock, UNLOCK) {
                return None;
            }
            let find_entry = rel(words_of + 0x0D);
            if !expect(find_entry, FIND_ENTRY) {
                return None;
            }
            Some(Game {
                text_lock,
                lock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(lock),
                unlock: std::mem::transmute::<usize, unsafe extern "C" fn(usize)>(unlock),
                find_entry: std::mem::transmute::<usize, unsafe extern "C" fn(*mut u64, u32, bool, *mut c_void) -> *mut Entry>(
                    find_entry,
                ),
                get_words,
            })
        }
    });
    tracing::info!(found = game.is_some(), ms = started.elapsed().as_millis() as u64, "persistent bodyguards: game text labels");
    game.is_some()
}

pub(super) fn ready() -> bool {
    GAME.get().is_some_and(Option::is_some)
}

/// Runs `work` with the label's plain-text entry (null when there is none), under the game's text lock.
fn with_entry<R>(label: u32, work: impl FnOnce(*mut Entry) -> R) -> Option<R> {
    let game = GAME.get()?.as_ref()?;
    // SAFETY: the game's own lock and lookup (found and checked in `find`), on the game's script thread; the entry is
    // used only while the lock is held, and only if its vtable is the plain text one.
    unsafe {
        (game.lock)(game.text_lock);
        let mut selector = ANY_TABLE;
        let mut entry = (game.find_entry)(&mut selector, label, true, std::ptr::null_mut());
        if !entry.is_null() && ((*entry).vtable.is_null() || *(*entry).vtable.add(1) as usize != game.get_words) {
            entry = std::ptr::null_mut();
        }
        let out = work(entry);
        (game.unlock)(game.text_lock);
        Some(out)
    }
}

/// The game's own words of `label` (not ours), if it is loaded.
pub(super) fn words(label: u32) -> Option<String> {
    let ours = SET.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.get(&label).copied());
    with_entry(label, |entry| {
        if entry.is_null() {
            return None;
        }
        // SAFETY: a live entry under the lock; its words are a NUL-terminated string the game owns.
        let now = unsafe { (*entry).words } as usize;
        let at = match ours {
            Some((mine, original)) if now == mine => original,
            _ => now,
        };
        // SAFETY: as above.
        (at != 0).then(|| unsafe { CStr::from_ptr(at as *const _) }.to_string_lossy().into_owned())
    })
    .flatten()
}

/// Our copy of `text`, kept for the run.
fn keep(text: &str) -> usize {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    *kept.get_or_insert_with(HashMap::new).entry(text.to_owned()).or_insert_with(|| {
        let c = CString::new(text.replace('\0', "")).unwrap_or_default();
        Box::leak(c.into_boxed_c_str()).as_ptr() as usize
    })
}

/// Shows `text` wherever the game shows `label`; true when the label is loaded and now reads `text`.
pub(super) fn set(label: u32, text: &str) -> bool {
    let mine = keep(text);
    let mut set = SET.lock().unwrap_or_else(|e| e.into_inner());
    let set = set.get_or_insert_with(HashMap::new);
    let before = set.get(&label).copied();
    let done = with_entry(label, |entry| {
        if entry.is_null() {
            return None;
        }
        // SAFETY: a live entry under the lock; one aligned 8-byte store.
        unsafe {
            let now = (*entry).words as usize;
            if now == mine {
                return before.map(|(_, o)| o).or(Some(now));
            }
            // Words of ours still there: the game's own are the ones remembered. Anything else is the game's.
            let original = match before {
                Some((old, o)) if now == old => o,
                _ => now,
            };
            std::ptr::write_volatile(&raw mut (*entry).words, mine as *const u8);
            Some(original)
        }
    })
    .flatten();
    match done {
        Some(original) => {
            set.insert(label, (mine, original));
            true
        }
        None => {
            set.remove(&label);
            false
        }
    }
}

/// Gives `label` the game's words back (if ours are still there).
pub(super) fn clear(label: u32) {
    let Some((mine, original)) = SET.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|s| s.remove(&label))
    else {
        return;
    };
    with_entry(label, |entry| {
        // SAFETY: a live entry under the lock; one aligned 8-byte store.
        unsafe {
            if !entry.is_null() && (*entry).words as usize == mine {
                std::ptr::write_volatile(&raw mut (*entry).words, original as *const u8);
            }
        }
    });
}

/// Gives every label we changed the game's words back.
pub(super) fn clear_all() {
    let labels: Vec<u32> =
        SET.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.keys().copied().collect()).unwrap_or_default();
    for label in labels {
        clear(label);
    }
}

/// Whether any label has our words now.
#[allow(dead_code)]
pub(super) fn any_set() -> bool {
    SET.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_with_wildcards() {
        let pat = pattern("48 ?? 01");
        assert!(matches(&[0x48, 0x99, 0x01, 0x00], &pat));
        assert!(!matches(&[0x48, 0x99, 0x02], &pat));
        assert!(!matches(&[0x48, 0x99], &pat));
    }

    #[test]
    fn a_scan_finds_the_one_place() {
        let code: Vec<u8> = vec![0, 1, 0x56, 0x57, 9, 0x56, 0x58];
        let sections = [(code.as_ptr() as usize, code.len())];
        assert_eq!(scan(&sections, "56 57"), Some(code.as_ptr() as usize + 2));
        assert_eq!(scan(&sections, "56 ??"), None, "two places is none");
        assert_eq!(scan(&sections, "57 57"), None);
    }

    #[test]
    fn rel32_points_past_itself() {
        let bytes: [u8; 4] = 16i32.to_le_bytes();
        let at = bytes.as_ptr() as usize;
        assert_eq!(unsafe { rel(at) }, at + 4 + 16);
    }
}
