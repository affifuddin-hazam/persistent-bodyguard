//! What Persistent Bodyguard offers: the guard models, and the pad state its prompts read.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub mod catalog;

/// The bodyguard models offered (Kerosene 0.9.2's presets, first model of each; police can't be guards): label, key.
pub const GUARDS: [(&str, u64); 8] = [
    ("Private security", 0x338C29CB996D7D58),
    ("Elite coast guard", 0x9840711075AE2DD8),
    ("Penthouse security", 0x0CF7D6E42B585A9F),
    ("Bouncer", 0xF63449A8E51DB6A3),
    ("Guardia", 0x47A40FB31D871395),
    ("Hitman", 0x47552309E06E00EB),
    ("Valentina's bodyguard", 0x93DC85E366C863A5),
    ("Female security", 0x1DB6838691F188B1),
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
