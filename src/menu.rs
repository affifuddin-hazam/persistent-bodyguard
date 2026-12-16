//! What Persistent Bodyguard offers: the guard models, and the pad state its prompts read.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub mod catalog;

/// The bodyguard models offered: Kerosene 0.9.2's presets first (first model of each; police can't be guards), then
/// (2026-12-16, more choice than security uniforms) gangs, bikers, mafia, cartel and story characters, keys from
/// Menyoo's ped list (menyooStuff/names.json). tools/ui_art.py MODELS draws the same names in the same order.
pub const GUARDS: [(&str, u64); 32] = [
    ("Private security", 0x338C29CB996D7D58),
    ("Elite coast guard", 0x9840711075AE2DD8),
    ("Penthouse security", 0x0CF7D6E42B585A9F),
    ("Bouncer", 0xF63449A8E51DB6A3),
    ("Guardia", 0x47A40FB31D871395),
    ("Hitman", 0x47552309E06E00EB),
    ("Valentina's bodyguard", 0x93DC85E366C863A5),
    ("Female security", 0x1DB6838691F188B1),
    ("Mafia enforcer", 0x60EF4825CE79BDFE),
    ("Mafia enforcer 2", 0x89EA2441B3E2733E),
    ("Cartel", 0x108784DACF931E96),
    ("Cartel hotel", 0x981AF9CDFF8A08EC),
    ("Biker", 0x4079B93F4028C7CC),
    ("Biker (female)", 0xFCD23EC5ACACF007),
    ("Biker bar", 0x80B1823F5EDC2F1D),
    ("M7 Mara", 0x738D7DEA1347CCC9),
    ("M7 Mara (female)", 0xE0C62E31266A361A),
    ("Kingfishers", 0xC6781EFA67D2DAE7),
    ("Cash City", 0x724ABB11BF7F968F),
    ("Cash City (female)", 0xBD770653856867A6),
    ("Guardia (female)", 0xD507B1E6ED90A635),
    ("San 4 San", 0xBC50B64D025B33B9),
    ("La Polilla Negra", 0x052C28DD4E645BE0),
    ("Final Chapter", 0xF409F72CEE49EDE6),
    ("Bayview gang", 0xB819506B9D465953),
    ("Chop shop gang", 0x24EBDE8C8D81E063),
    ("Recovery merc", 0x888436B532DF3DAB),
    ("Navy combat soldier", 0x3FDCA8BFD9F800AE),
    ("Club bouncer", 0x3B0B638338D40714),
    ("Hitman (story)", 0x1360AE277E105942),
    ("Raul", 0x0520920FDF951443),
    ("Boobie Ike", 0x1AC332332A7E7C3F),
];

/// The pad's left stick and triggers, each -1 to 1.
static AXES: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

pub fn set_axes(axes: [f32; 3]) {
    for (to, v) in AXES.iter().zip(axes) {
        to.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// Whether the pad's left trigger (aim / focus) is held.
static PAD_AIM: AtomicBool = AtomicBool::new(false);

pub fn set_pad_aim(held: bool) {
    PAD_AIM.store(held, Ordering::Relaxed);
}

pub fn pad_aim() -> bool {
    PAD_AIM.load(Ordering::Relaxed)
}
