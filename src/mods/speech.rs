//! Speech spy (2026-12-16): which lines the game plays when you give Lucia an order (Jason's "stay here", "follow me"),
//! so the bodyguard orders can play them too. Read-only: ViceHook's nativeWatch logs each game-script call to the
//! speech natives with its arguments (and the request block a pointer argument points at), and the player's playing
//! speech context is logged when it changes. Off with nothing to see once the lines are known.

use std::sync::Mutex;

use super::natives::{self, Guid, native};
use crate::vh;

/// The speech natives watched: (name, hash).
const WATCHED: [(&str, u64); 19] = [
    ("PLAY_PED_AMBIENT_SPEECH_NATIVE", 0xD72B_DB9D_71FB_0122),
    ("PLAY_AMBIENT_SPEECH_FROM_POSITION_NATIVE", 0x12CC_81BA_129B_FFE8),
    ("_CREATE_NEW_SCRIPTED_PED_AMBIENT_SPEECH", 0x9C64_3B9A_8D1B_2E3B),
    ("_PLAY_SOUND_FROM_SCRIPTED_PED_AMBIENT_SPEECH", 0xC383_9396_4E70_13EC),
    ("CREATE_NEW_SCRIPTED_CONVERSATION", 0xA8D5_51A9_2D36_E5F4),
    ("ADD_PED_TO_CONVERSATION", 0xBBC6_A918_6A26_0B43),
    ("_PED_APPLY_SPEECH_RELATIONSHIP", 0x87B5_595C_E1FE_8BFB),
    // 2026-12-17: how the game's scripts add aim-menu lines (a security guard's TAG).
    ("_REGISTER_STANDALONE_INTERACTION", 0x8035_4D9F_D1E3_C19F),
    ("_REGISTER_INTERACTION_GROUP", 0x4C94_1FA2_C856_14FE),
    ("_ADD_INTERACTION_OPTION", 0xA484_B343_073A_BC02),
    ("_REGISTER_ENTITY_INTERACTION", 0x4324_8C36_1426_8FBD),
    ("_ADD_INTERACTION_ENTITY_CONTEXT", 0x0B4F_E790_A3F9_2FF0),
    ("_ADD_INTERACTION_CONTEXT", 0x9164_77AD_D9DA_FE41),
    ("_SET_ENTITY_INTERACTION_PROMPT", 0xB814_DD7D_7D67_D47D),
    ("_SET_ENTITY_INTERACTION_CONTEXT", 0xDA24_B748_5219_A805),
    ("_SET_PLAYER_ACTION_PROMPT_LABEL_TEXT", 0xDA93_2CAE_E92F_54FB),
    ("_GRANT_INTERACTION_GROUP", 0x2BE0_C75F_0255_927C),
    ("_INCLUDE_INTERACTION_GROUP", 0xD3A9_B7AF_2AB6_11C6),
    ("_REGISTER_INTERACTION_DISPLAY_TARGET", 0xFFE8_FBF0_9FF2_555D),
];

/// People game scripts gave aim-menu lines of their own (seen by the watcher), most recent last.
static SCRIPT_LINES: Mutex<Vec<(Guid, i32, u32)>> = Mutex::new(Vec::new());

/// The interaction group a game script gave `p` (a bartender's BROWSE / TIP), if any: its id.
pub(super) fn script_group(p: Guid) -> Option<(i32, u32)> {
    SCRIPT_LINES.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|(w, _, _)| *w == p).map(|(_, g, n)| (*g, *n))
}

/// Log what the watchers see (speech and interaction calls, the player's speech): for finding lines, off in releases.
const LOG_CALLS: bool = false;

/// What the watchers saw, logged on the script thread (at most 256 waiting).
static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `N` bytes at `at` if they can be read (the kernel copies; a bad address is no fault).
fn read<const N: usize>(at: u64) -> Option<[u8; N]> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut out = [0u8; N];
    let mut got = 0;
    // SAFETY: the kernel copies at most N bytes into `out` and fails where there is nothing to read.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), N, &mut got) };
    (at > 0x10000 && ok != 0 && got == N).then_some(out)
}

extern "C" fn watcher(id: u64, args: *const u64, argc: i32, ret: *const u64) {
    let name = WATCHED.iter().find(|(_, h)| *h == id).map_or("?", |(n, _)| *n);
    let n = argc.clamp(0, 16) as usize;
    // SAFETY: ViceHook hands ARGC cells at ARGS (and one result cell at RET when not null), alive during the call.
    let cells: Vec<u64> = if args.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(args, n) }.to_vec() };
    let result = if ret.is_null() { None } else { Some(unsafe { *ret }) };
    // A game script giving someone its own aim-menu lines (args: definition, a vector, the entity, ...).
    if name == "_REGISTER_INTERACTION_GROUP" && cells.len() >= 5 {
        let mut owned = SCRIPT_LINES.lock().unwrap_or_else(|e| e.into_inner());
        let who = Guid { low: cells[3], high: cells[4] };
        let group = result.map_or(0, |r| r as u32 as i32);
        owned.retain(|(w, _, _)| *w != who);
        if owned.len() >= 256 {
            owned.remove(0);
        }
        owned.push((who, group, 0));
    }
    // Its lines, counted (the overlay sits above them).
    if name == "_ADD_INTERACTION_OPTION" && !cells.is_empty() {
        let group = cells[0] as u32 as i32;
        let mut owned = SCRIPT_LINES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = owned.iter_mut().rev().find(|(_, g, _)| *g == group) {
            e.2 += 1;
        }
    }
    if !LOG_CALLS {
        return;
    }
    let mut line = format!("{name} args={:x?} ret={result:x?}", cells);
    // Request blocks behind pointer-looking cells: 0x60 bytes as 8-byte cells.
    for &c in &cells {
        if c > 0x10000 && c < 0x7FFF_FFFF_FFFF
            && let Some(block) = read::<0x60>(c)
        {
            let words: Vec<u64> = block.chunks(8).map(|b| u64::from_le_bytes(b.try_into().unwrap_or([0; 8]))).collect();
            line.push_str(&format!(" [{c:#x}]={words:x?}"));
        }
    }
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.len() < 256 {
        seen.push(line);
    }
}

#[derive(Default)]
pub(super) struct Spy {
    started: bool,
    /// The player's playing context and last played, as last logged.
    last: (u32, u32),
}

impl Spy {
    /// Every frame on the script thread: watchers set up once, what they saw logged, the player's speech followed.
    pub(super) fn tick(&mut self, me: Guid) {
        if !self.started {
            self.started = true;
            let watch = vh::get().and_then(|h| h.native_watch);
            let ok: Vec<(&str, bool)> =
                WATCHED
                    .iter()
                    // Without LOG_CALLS only what the mod uses: a script giving someone its own aim-menu lines.
                    .filter(|(n, _)| LOG_CALLS || *n == "_REGISTER_INTERACTION_GROUP" || *n == "_ADD_INTERACTION_OPTION")
                    .map(|(n, h)| (*n, watch.is_some_and(|w| w(*h, watcher) != 0)))
                    .collect();
            tracing::info!(?ok, "persistent bodyguards: speech spy watching");
        }
        // Calls seen are logged only with LOG_CALLS (a spy for finding lines; off in releases).
        let lines = std::mem::take(&mut *SEEN.lock().unwrap_or_else(|e| e.into_inner()));
        if LOG_CALLS {
            for line in lines {
                tracing::info!(line, "persistent bodyguards: speech spy: call");
            }
        }
        if LOG_CALLS && natives::has(natives::GET_PLAYING_SPEECH_CONTEXT) {
            let playing: u32 = native!(natives::GET_PLAYING_SPEECH_CONTEXT, me);
            let last: u32 = native!(natives::GET_LAST_PLAYED_SPEECH_FOR_PED, me);
            if (playing, last) != self.last && (playing != 0 || last != self.last.1) {
                tracing::info!(
                    playing = format_args!("{playing:#010x}"),
                    last = format_args!("{last:#010x}"),
                    "persistent bodyguards: speech spy: you"
                );
            }
            self.last = (playing, last);
        }
    }
}
