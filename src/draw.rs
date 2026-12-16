//! Persistent Bodyguard on ViceHook's overlay: the load banner, the menu card, the order prompts beside a guard
//! you aim at, and short notices. Pictures come from `PersistentBodyguards\ui` beside the plugin (sized for a
//! 1013-tall game window); ViceHook takes fractions of the window.

use std::collections::HashMap;
use std::ffi::CString;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetClientRect, GetWindowThreadProcessId, IsWindowVisible,
};

use crate::vh::Hook;


const TEXT: u32 = 0xF2F2_F6FF;

/// A letter's width for its height, about, in Segoe UI semibold (for cutting long text).
const LETTER: f32 = 0.56;

/// The art, and the game window's size (looked at again every second).
pub struct Art {
    window: (f32, f32),
    looked: Option<Instant>,
    /// The ui pictures (tools/ui_art.py): name to texture (-1: none), and their sizes.
    ui: HashMap<String, i32>,
    sizes: Option<HashMap<String, (f32, f32)>>,
}

impl Art {
    pub fn load() -> Art {
        Art { window: (1920.0, 1080.0), looked: None, ui: HashMap::new(), sizes: None }
    }

    /// A picture of `<NAME>/ui` (tools/ui_art.py) and the size it takes in a 1013-tall game window (its `sizes.txt`),
    /// made the first time it is asked for.
    fn ui(&mut self, hook: &Hook, name: &str) -> Option<(i32, f32, f32)> {
        let sizes = self.sizes.get_or_insert_with(|| {
            std::fs::read_to_string(crate::data_dir().join("ui").join("sizes.txt"))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| {
                    let w: Vec<&str> = l.split_whitespace().collect();
                    Some((w.first()?.to_string(), (w.get(1)?.parse().ok()?, w.get(2)?.parse().ok()?)))
                })
                .collect()
        });
        let (sw, sh) = *sizes.get(name)?;
        let texture = *self.ui.entry(name.to_owned()).or_insert_with(|| {
            let file = format!("{}\\ui\\{name}.png", crate::NAME);
            if !crate::plugin_dir().join(&file).is_file() {
                return -1;
            }
            let path = CString::new(file).expect("no NUL");
            (hook.create_texture)(path.as_ptr())
        });
        (texture >= 0).then_some((texture, sw, sh))
    }

    /// The load banner picture (`<NAME>/banner.png`).
    fn banner(&mut self, hook: &Hook) -> Option<i32> {
        let texture = *self.ui.entry("banner".to_owned()).or_insert_with(|| {
            let file = format!("{}\\banner.png", crate::NAME);
            if !crate::plugin_dir().join(&file).is_file() {
                return -1;
            }
            let path = CString::new(file).expect("no NUL");
            (hook.create_texture)(path.as_ptr())
        });
        (texture >= 0).then_some(texture)
    }

    fn window(&mut self) -> (f32, f32) {
        let now = Instant::now();
        if self.looked.is_none_or(|t| now - t > Duration::from_secs(1)) {
            self.looked = Some(now);
            if let Some(size) = game_window() {
                self.window = size;
            }
        }
        self.window
    }
}

/// The client size of this process's largest visible window that is not ViceHook's overlay.
fn game_window() -> Option<(f32, f32)> {
    struct Found {
        pid: u32,
        best: (i32, i32),
    }
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
        // SAFETY: `data` is our `Found`, alive through EnumWindows.
        let found = unsafe { &mut *(data as *mut Found) };
        let mut pid = 0;
        // SAFETY: plain queries on a window handle EnumWindows gave.
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != found.pid || IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
            if String::from_utf16_lossy(&class[..n.max(0) as usize]) == "ViceHookOverlay" {
                return 1;
            }
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetClientRect(hwnd, &mut r) != 0 {
                let size = (r.right - r.left, r.bottom - r.top);
                if size.0 * size.1 > found.best.0 * found.best.1 {
                    found.best = size;
                }
            }
        }
        1
    }
    // SAFETY: a plain query.
    let mut found = Found { pid: unsafe { GetCurrentProcessId() }, best: (0, 0) };
    // SAFETY: the callback only reads windows and writes `found`.
    unsafe { EnumWindows(Some(each), &mut found as *mut Found as LPARAM) };
    (found.best.0 >= 320 && found.best.1 >= 200).then(|| (found.best.0 as f32, found.best.1 as f32))
}

/// Draws in pixels of the window.
struct Pen<'a> {
    hook: &'a Hook,
    w: f32,
    h: f32,
}

impl Pen<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, rgba: u32) {
        (self.hook.draw_rect)(x / self.w, y / self.h, w / self.w, h / self.h, rgba);
    }
    /// Text whose middle is at `cy`; `align` 0 left of `x`, 1 centred on it, 2 right of it.
    fn text(&self, text: &str, x: f32, cy: f32, px: f32, rgba: u32, align: i32) {
        let Ok(t) = CString::new(text) else { return };
        // Segoe UI's line is about 1.33 of its size; the box starts at its top.
        let top = cy - px * 0.68;
        (self.hook.draw_text)(t.as_ptr(), x / self.w, top / self.h, px / self.h, rgba, align);
    }
}


/// One picture at (x, y) in window pixels, `scale` window pixels per 1013-tall pixel.
fn put(hook: &Hook, w: f32, h: f32, (texture, sw, sh): (i32, f32, f32), x: f32, y: f32, scale: f32, alpha: f32) {
    (hook.draw_image)(texture, x / w, y / h, sw * scale / w, sh * scale / h, alpha);
}

/// The bodyguard rows, as the game's own aim menu draws its rows (bottom right, above its GREET and TAUNT): Stay or
/// Follow, then Holster or Arm, and Back to post for a posted guard you sent off, each with the cap of its key from
/// the ini. Measured in a 1850x1013 game window (2026-12-09, pixel scans of in-game screenshots): anchored to the
/// bottom right, rows 48 px apart, the caps' right edge 62 px from the right, the words 13 px left of the cap.
/// The game lays its prompts out in a 16:9 box centred in the window (2026-12-11: fullscreen 1920x1080 under VODKA
/// put the game's caps ~26 px further right than ours): that 1850x1013 window had 24.5 px bars each side, so the caps
/// sit 37.5 px in from the box's right edge, and the box's height is the 1013.
/// `renamed`: the game's own GREET / TAUNT rows read Stay-Follow / Holster-Arm now (2026-12-16), so ours leaves them out.
pub fn guard_prompts(hook: &Hook, art: &mut Art, staying: bool, armed: bool, away_from_post: bool, renamed: (bool, bool)) {
    let (w, h) = art.window();
    let (box_x, box_y, box_w, box_h) = hud_box(w, h);
    let u = box_h / 1013.0;
    let keys = crate::keys::get();
    let right = box_x + box_w - 37.5 * u;
    let bottom = box_y + box_h;
    let mut rows = Vec::with_capacity(3);
    if away_from_post {
        rows.push(("p-post", keys.post));
    }
    if !renamed.0 {
        rows.push(if staying { ("p-follow", keys.follow) } else { ("p-stay", keys.stay) });
    }
    if !renamed.1 {
        rows.push((if armed { "p-holster" } else { "p-arm" }, keys.weapon));
    }
    let n = rows.len();
    for (i, (word, key)) in rows.into_iter().enumerate() {
        let cy = bottom - (153.0 + 48.0 * (n - i) as f32) * u;
        let Some(cap) = art.ui(hook, &format!("cap-{}", crate::keys::label(key))) else { continue };
        let cap_x = right - cap.1 * u;
        put(hook, w, h, cap, cap_x, cy - cap.2 * u / 2.0, u, 1.0);
        if let Some(text) = art.ui(hook, word) {
            put(hook, w, h, text, cap_x - 13.0 * u - text.1 * u, cy - text.2 * u / 2.0, u, 1.0);
        }
    }
}

/// TAKEDOWN, with its key's cap, where the game's aim menu has its rows (above its GREET and TAUNT), as
/// [`guard_prompts`] lays them out: shown while you aim at someone and a bodyguard follows you.
/// `takedown`: TAKEDOWN shows; `mark`: MARK (or UNMARK, for someone marked already) shows above it (2026-12-16).
/// `extra`: rows the game shows beyond a person's two (a dog's third, a bartender's own lines): ours sit above them.
pub fn takedown_prompt(hook: &Hook, art: &mut Art, takedown: bool, mark: Option<bool>, extra: u32) {
    let (w, h) = art.window();
    let (box_x, box_y, box_w, box_h) = hud_box(w, h);
    let u = box_h / 1013.0;
    let right = box_x + box_w - 37.5 * u;
    let keys = crate::keys::get();
    let mut rows = Vec::with_capacity(2);
    if let Some(marked) = mark {
        rows.push((if marked { "p-unmark" } else { "p-mark" }, keys.mark));
    }
    if takedown {
        rows.push(("p-takedown", keys.takedown));
    }
    let n = rows.len();
    for (i, (word, key)) in rows.into_iter().enumerate() {
        let extra = 48.0 * extra.min(6) as f32;
        let cy = box_y + box_h - (153.0 + extra + 48.0 * (n - i) as f32) * u;
        let Some(cap) = art.ui(hook, &format!("cap-{}", crate::keys::label(key))) else { continue };
        let cap_x = right - cap.1 * u;
        put(hook, w, h, cap, cap_x, cy - cap.2 * u / 2.0, u, 1.0);
        if let Some(text) = art.ui(hook, word) {
            put(hook, w, h, text, cap_x - 13.0 * u - text.1 * u, cy - text.2 * u / 2.0, u, 1.0);
        }
    }
}

/// The game's 16:9 HUD box in a `w` x `h` window: x, y, width, height (bars at the sides of a wider window, above and
/// below a narrower one).
fn hud_box(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (bw, bh) = if w * 9.0 > h * 16.0 { (h * 16.0 / 9.0, h) } else { (w, w * 9.0 / 16.0) };
    ((w - bw) / 2.0, (h - bh) / 2.0, bw, bh)
}

#[cfg(test)]
mod hud_tests {
    use super::hud_box;

    #[test]
    fn caps_where_the_game_draws_them() {
        // The 1850x1013 window the layout was measured in: caps' right edge 62 px from the window's right.
        let (x, _, bw, bh) = hud_box(1850.0, 1013.0);
        let right = x + bw - 37.5 * bh / 1013.0;
        assert!((1850.0 - right - 62.0).abs() < 0.5, "{right}");
        // Fullscreen 16:9: no bars.
        assert_eq!(hud_box(1920.0, 1080.0), (0.0, 0.0, 1920.0, 1080.0));
        // Ultrawide: bars at the sides; 16:10: bars above and below.
        assert_eq!(hud_box(3440.0, 1440.0), (440.0, 0.0, 2560.0, 1440.0));
        assert_eq!(hud_box(1920.0, 1200.0), (0.0, 60.0, 1920.0, 1080.0));
    }
}

/// The menu's top left corner, in 1013-tall pixels (top left: the map is bottom left, the game's prompts bottom right).
const MENU_AT: (f32, f32) = (48.0, 48.0);

/// The load banner (`<NAME>/banner.png`, design A in the game's lettering), top left: fully shown for 5 s from when
/// the player is first in the game, then faded out over a second.
pub fn banner(hook: &Hook, art: &mut Art, since: Option<Instant>) {
    let Some(since) = since else { return };
    let age = since.elapsed().as_secs_f32();
    if age > 6.0 {
        return;
    }
    // The logo banner (ui/banner) where there is one, else the lettered one (banner.png).
    let (w, h) = art.window();
    let u = h / 1013.0;
    let alpha = if age < 5.0 { 1.0 } else { 6.0 - age };
    let picture = art.ui(hook, "banner").or_else(|| art.banner(hook).map(|t| (t, 460.0, 160.0)));
    let Some(picture) = picture else { return };
    put(hook, w, h, picture, MENU_AT.0 * u, MENU_AT.1 * u, u, alpha);
}

/// The rows of Persistent Bodyguard's menu: their pictures (`m-<name>-on/off`).
const MENU_ROWS: [&str; 8] = ["hire", "who", "weapon", "god", "ff", "posthere", "remove", "dismiss"];
/// The menu card's layout (tools/ui_art.py, game-window pixels): rows 40 tall from 10 down, the key line under them.
const ROW_H: f32 = 40.0;
const ROWS_TOP: f32 = 10.0;
const CARD_W: f32 = 360.0;

/// Where the menu card's top left is (under the logo), and the card's height, in 1013-tall pixels.
fn menu_card_at(art: &mut Art, hook: &Hook) -> (f32, f32, f32) {
    let logo = art.ui(hook, "logo").map_or(0.0, |l| l.2 + 6.0);
    let height = art.ui(hook, "menu-card").map_or(0.0, |c| c.2);
    (MENU_AT.0 + 8.0, MENU_AT.1 + logo, height)
}

/// Persistent Bodyguard's menu, top left: the logo, then one flat dark card with a pink edge (chosen
/// 2026-12-09) holding the rows (the picked one white on a soft pink highlight, Model with the guard to hire on the
/// right) and the keys from the ini with what they do.
/// `weapon`: the Weapon row's choice (its pictures `x-<i>-on/off`); `god`: guard godmode on.
pub fn menu_box(hook: &Hook, art: &mut Art, at: usize, who: usize, (weapon, god, ff): (usize, bool, bool)) {
    let (w, h) = art.window();
    let u = h / 1013.0;
    let (cx, cy0, _) = menu_card_at(art, hook);
    // The logo centred over the card.
    if let Some(logo) = art.ui(hook, "logo") {
        put(hook, w, h, logo, (cx + CARD_W / 2.0 - logo.1 / 2.0) * u, MENU_AT.1 * u, u, 1.0);
    }
    let Some(card) = art.ui(hook, "menu-card") else { return };
    put(hook, w, h, card, cx * u, cy0 * u, u, 1.0);
    for (i, row) in MENU_ROWS.iter().enumerate() {
        let on = i == at;
        let top = cy0 + ROWS_TOP + ROW_H * i as f32;
        let mid = top + ROW_H / 2.0;
        if on && let Some(pick) = art.ui(hook, "pick") {
            put(hook, w, h, pick, (cx + 12.0) * u, (top + 3.0) * u, u, 1.0);
        }
        if let Some(label) = art.ui(hook, &format!("m-{row}-{}", if on { "on" } else { "off" })) {
            put(hook, w, h, label, (cx + 24.0) * u, (mid - label.2 / 2.0) * u, u, 1.0);
        }
        let state = if on { "on" } else { "off" };
        let value = match *row {
            "who" => Some(format!("w-{who}-{state}")),
            "weapon" => Some(format!("x-{weapon}-{state}")),
            "god" => Some(format!("g-{}-{state}", if god { "yes" } else { "no" })),
            "ff" => Some(format!("g-{}-{state}", if ff { "yes" } else { "no" })),
            _ => None,
        };
        if let Some(value) = value
            && let Some(name) = art.ui(hook, &value)
        {
            put(hook, w, h, name, (cx + CARD_W - 22.0 - name.1) * u, (mid - name.2 / 2.0) * u, u, 1.0);
        }
    }
    // The keys: up and down move, choose, close.
    let keys = crate::keys::get();
    let mid = cy0 + ROWS_TOP + ROW_H * MENU_ROWS.len() as f32 + 6.0 + 22.0;
    let mut x = cx + 20.0;
    for (caps, word) in [(vec![keys.up, keys.down], "f-move"), (vec![keys.choose], "f-choose"), (vec![keys.menu], "f-close")] {
        for key in caps {
            if let Some(cap) = art.ui(hook, &format!("mcap-{}", crate::keys::label(key))) {
                put(hook, w, h, cap, x * u, (mid - cap.2 / 2.0) * u, u, 1.0);
                x += cap.1 + 4.0;
            }
        }
        if let Some(text) = art.ui(hook, word) {
            put(hook, w, h, text, (x + 1.0) * u, (mid - text.2 / 2.0) * u, u, 1.0);
            x += text.1 + 18.0;
        }
    }
}

/// A short notice (what a key did), top left: under the menu when it is open, else where the menu would start.
pub fn notice(hook: &Hook, art: &mut Art, words: &str, menu_open: bool) {
    let (w, h) = art.window();
    let u = h / 1013.0;
    let (cx, cy0, card_h) = menu_card_at(art, hook);
    let pen = Pen { hook, w, h };
    let px = 18.0 * u;
    let width = words.chars().count() as f32 * px * LETTER + 28.0 * u;
    let mid = if menu_open { cy0 + card_h + 24.0 } else { MENU_AT.1 + 16.0 };
    pen.rect(cx * u, (mid - 16.0) * u, width, 32.0 * u, 0x120F_18E0);
    pen.rect(cx * u, (mid - 16.0) * u, 3.0 * u, 32.0 * u, 0xF670_D2FF);
    pen.text(words, (cx + 14.0) * u, mid * u, px, TEXT, 0);
}
