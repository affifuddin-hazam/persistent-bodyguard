//! The plugin's keys, from `<NAME>\<NAME>.ini` beside it (written with the defaults the first time). The key caps on
//! screen follow these: each key has a cap picture `ui\cap-<LABEL>.png` (tools/ui_art.py).

use std::sync::OnceLock;

/// What each key does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Keys {
    /// Opens and closes the menu (Persistent Bodyguard).
    pub menu: u8,
    pub up: u8,
    pub down: u8,
    pub left: u8,
    pub right: u8,
    pub choose: u8,
    pub back: u8,
    /// Orders to the bodyguard you aim at.
    pub stay: u8,
    pub follow: u8,
    pub weapon: u8,
    pub post: u8,
    /// TAKEDOWN: aiming at someone, your bodyguards take them down.
    pub takedown: u8,
    /// MARK: aiming at someone, marks or unmarks them; TAKEDOWN with nobody aimed at sends the guards after the marked.
    pub mark: u8,
}

const DEFAULTS: Keys = Keys {
    menu: 0x72, // F3 (larp has F7, F9 and F10; ViceMenu F4; Kerosene F4, F5, F8, F11, F12; Menyoo F6 and F7)
    up: 0x26,
    down: 0x28,
    left: 0x25,
    right: 0x27,
    choose: 0x0D,
    back: 0x08,
    stay: b'T',
    follow: b'G',
    weapon: b'Y',
    post: b'H',
    // U: free in VODKA's bindings (J, K, L look around; T, G, Y, H are the orders).
    takedown: b'U',
    // O: free in VODKA's bindings (2026-12-16).
    mark: b'O',
};

/// The ini's names, in the order they are written.
const NAMES: [&str; 13] =
    ["menu", "up", "down", "left", "right", "choose", "back", "stay", "follow", "weapon", "post", "takedown", "mark"];

impl Keys {
    fn get(&self, i: usize) -> u8 {
        [self.menu, self.up, self.down, self.left, self.right, self.choose, self.back, self.stay, self.follow, self.weapon, self.post, self.takedown, self.mark][i]
    }
    fn set(&mut self, i: usize, vk: u8) {
        let slot = [
            &mut self.menu,
            &mut self.up,
            &mut self.down,
            &mut self.left,
            &mut self.right,
            &mut self.choose,
            &mut self.back,
            &mut self.stay,
            &mut self.follow,
            &mut self.weapon,
            &mut self.post,
            &mut self.takedown,
            &mut self.mark,
        ];
        *slot.into_iter().nth(i).expect("a key") = vk;
    }
}

/// The named keys besides letters, digits and F1 to F12: (ini name and cap label, virtual key).
const NAMED: [(&str, u8); 30] = [
    ("ENTER", 0x0D),
    ("BKSP", 0x08),
    ("SPACE", 0x20),
    ("TAB", 0x09),
    ("ESC", 0x1B),
    ("UP", 0x26),
    ("DOWN", 0x28),
    ("LEFT", 0x25),
    ("RIGHT", 0x27),
    ("INS", 0x2D),
    ("DEL", 0x2E),
    ("HOME", 0x24),
    ("END", 0x23),
    ("PGUP", 0x21),
    ("PGDN", 0x22),
    ("NUM0", 0x60),
    ("NUM1", 0x61),
    ("NUM2", 0x62),
    ("NUM3", 0x63),
    ("NUM4", 0x64),
    ("NUM5", 0x65),
    ("NUM6", 0x66),
    ("NUM7", 0x67),
    ("NUM8", 0x68),
    ("NUM9", 0x69),
    ("LMB", 0x01),
    ("RMB", 0x02),
    ("MMB", 0x04),
    ("M4", 0x05),
    ("M5", 0x06),
];

/// The virtual key an ini name stands for (A, 7, F9, ENTER, NUM5, ... any case).
pub(crate) fn vk_of(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if let Some(&(_, vk)) = NAMED.iter().find(|(n, _)| *n == name) {
        return Some(vk);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(0x6F + n);
    }
    match name.as_bytes() {
        [c] if c.is_ascii_uppercase() || c.is_ascii_digit() => Some(*c),
        _ => None,
    }
}

/// The cap label of virtual key `vk` (the picture `ui\cap-<label>.png`).
pub(crate) fn label(vk: u8) -> String {
    if let Some(&(name, _)) = NAMED.iter().find(|(_, v)| *v == vk) {
        return name.to_owned();
    }
    match vk {
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        b'A'..=b'Z' | b'0'..=b'9' => (vk as char).to_string(),
        _ => "?".to_owned(),
    }
}

fn ini_path() -> std::path::PathBuf {
    crate::data_dir().join(format!("{}.ini", crate::NAME))
}

fn default_ini() -> String {
    let mut text = String::from(
        "; Keys. Use a letter, a digit, F1 to F12, or ENTER BKSP SPACE TAB ESC UP DOWN LEFT RIGHT INS DEL HOME END\n\
         ; PGUP PGDN NUM0 to NUM9 LMB RMB MMB M4 M5. Two actions on one key: both go back to their defaults.\n",
    );
    for (i, name) in NAMES.iter().enumerate() {
        text.push_str(&format!("{name} = {}\n", label(DEFAULTS.get(i))));
    }
    text
}

fn load() -> Keys {
    let path = ini_path();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        let text = default_ini();
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
        let _ = std::fs::write(&path, &text);
        text
    });
    let mut keys = DEFAULTS;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        let Some((name, value)) = line.split_once('=') else { continue };
        let Some(i) = NAMES.iter().position(|n| n.eq_ignore_ascii_case(name.trim())) else { continue };
        match vk_of(value) {
            Some(vk) => keys.set(i, vk),
            None => tracing::warn!(key = name.trim(), value = value.trim(), "keys: not a key name, default kept"),
        }
    }
    // The menu keys only clash with each other while it is open, and the orders only while aiming: each group is
    // checked by itself (the menu key against everything).
    let groups: [&[usize]; 2] = [&[0, 1, 2, 3, 4, 5, 6], &[0, 7, 8, 9, 10, 11, 12]];
    for group in groups {
        for (a, &i) in group.iter().enumerate() {
            for &j in &group[a + 1..] {
                if keys.get(i) == keys.get(j) {
                    tracing::warn!(first = NAMES[i], second = NAMES[j], key = label(keys.get(i)), "keys: same key twice, both back to defaults");
                    keys.set(i, DEFAULTS.get(i));
                    keys.set(j, DEFAULTS.get(j));
                }
            }
        }
    }
    tracing::info!(?keys, "keys");
    keys
}

/// The keys (read once).
pub(crate) fn get() -> &'static Keys {
    static KEYS: OnceLock<Keys> = OnceLock::new();
    KEYS.get_or_init(load)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_labels_round_trip() {
        for name in ["A", "z", "7", "F1", "f12", "ENTER", "num5", "RMB", "PgUp"] {
            let vk = vk_of(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(label(vk), name.to_ascii_uppercase());
        }
        assert_eq!(vk_of("F13"), None);
        assert_eq!(vk_of("hello"), None);
        assert_eq!(default_ini().lines().filter(|l| l.contains('=')).count(), NAMES.len());
    }
}
