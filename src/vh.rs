//! ViceHook's exports (`sdk/inc/main.h`), looked up in `ViceHook.dll` once it is loaded.

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

pub const BLOCK_KEYBOARD: u32 = 1;
pub const BLOCK_PAD_NAV: u32 = 2;

pub type KeyboardHandler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

/// `VhPad`: XInput's gamepad layout.
#[repr(C)]
#[derive(Default)]
pub struct Pad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

pub struct Hook {
    pub script_register: extern "C" fn(HMODULE, extern "C" fn()),
    pub script_unregister: extern "C" fn(HMODULE),
    pub wait: extern "C" fn(u32),
    pub keyboard_register: extern "C" fn(KeyboardHandler),
    pub keyboard_unregister: extern "C" fn(KeyboardHandler),
    pub block_input: extern "C" fn(u32),
    /// Newer than ViceHook 0.3.2.
    pub pad: Option<extern "C" fn(*mut Pad) -> i32>,
    pub draw_rect: extern "C" fn(f32, f32, f32, f32, u32),
    pub draw_text: extern "C" fn(*const c_char, f32, f32, f32, u32, i32),
    pub create_texture: extern "C" fn(*const c_char) -> i32,
    pub draw_image: extern "C" fn(i32, f32, f32, f32, f32, f32),
    pub log: extern "C" fn(*const c_char),
    pub game_base: extern "C" fn() -> *mut c_void,
    pub version: extern "C" fn() -> u32,
    /// `spawnPed(model key, position, heading, out)`: waits (script frames) for the game's async create; true when
    /// the ped is there. May fail on builds where ViceHook cannot find the script program (Kerosene's notes).
    pub spawn_ped: Option<extern "C" fn(u64, Vector3, f32, *mut [u64; 2]) -> i32>,
    /// `spawnVehicle(model key, position, heading, out)`: waits for the game's async create, like spawnPed.
    pub spawn_vehicle: Option<extern "C" fn(u64, Vector3, f32, *mut [u64; 2]) -> i32>,
    /// `giveWeapon(ped, weapon key)` (ViceHook 0.6.0+): gives one weapon as the game's weapon cheats do and waits for
    /// it (a few frames), only from a script fiber; true when the ped got it.
    pub give_weapon: Option<extern "C" fn(Entity, u32) -> i32>,
    /// `unloadHandlerRegister(module, handler)` (ViceHook 0.10.0+): runs `handler` on the script thread just before a
    /// reload unloads us (natives work, nothing may wait).
    pub unload_register: Option<extern "C" fn(HMODULE, extern "C" fn())>,
    /// `nativeWatch(id, watcher)` (ViceHook 0.10.0+): `watcher(id, args, argc, ret)` after each game-script call.
    /// `mapMarkerAddForEntity(entity, style)` / `mapMarkerRemove(id)` (ViceHook 0.10.0+): the game's own map marker.
    pub marker_add: Option<extern "C" fn(Entity, u32) -> i32>,
    pub marker_remove: Option<extern "C" fn(i32) -> i32>,
    pub native_watch: Option<extern "C" fn(u64, extern "C" fn(u64, *const u64, i32, *const u64)) -> i32>,
}

/// ViceHook's `Entity` (sdk/inc/types.h): two 64-bit words, passed by value as the SDK declares it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Entity {
    pub a: u64,
    pub b: u64,
}

/// ViceHook's `Vector3` (sdk/inc/types.h): x, y, z and an unused fourth lane, packed in 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vector3 {
    pub fn new(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z, w: 0.0 }
    }
}


static HOOK: OnceLock<Hook> = OnceLock::new();

/// Looks ViceHook up; `None` while it is not loaded (or is not ViceHook).
pub fn bind() -> Option<&'static Hook> {
    if let Some(h) = HOOK.get() {
        return Some(h);
    }
    let name: Vec<u16> = "ViceHook.dll".encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name; only looks at modules already loaded.
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return None;
    }
    let get = |n: &CStr| {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, n.as_ptr().cast()) }.map(|f| f as *const c_void)
    };
    macro_rules! f {
        ($name:literal) => {
            // SAFETY: ViceHook's export of that name has the signature in its SDK.
            unsafe { std::mem::transmute::<*const c_void, _>(get($name)?) }
        };
    }
    let hook = Hook {
        script_register: f!(c"scriptRegister"),
        script_unregister: f!(c"scriptUnregister"),
        wait: f!(c"scriptWait"),
        keyboard_register: f!(c"keyboardHandlerRegister"),
        keyboard_unregister: f!(c"keyboardHandlerUnregister"),
        block_input: f!(c"blockGameInput"),
        // SAFETY: as above.
        pad: get(c"getPadState").map(|f| unsafe { std::mem::transmute::<*const c_void, extern "C" fn(*mut Pad) -> i32>(f) }),
        draw_rect: f!(c"drawRect"),
        draw_text: f!(c"drawText"),
        create_texture: f!(c"createTexture"),
        draw_image: f!(c"drawImage"),
        log: f!(c"logLine"),
        game_base: f!(c"getGameBase"),
        version: f!(c"getHookVersion"),
        // SAFETY: as above.
        // SAFETY: as above.
        spawn_vehicle: get(c"spawnVehicle").map(|f| unsafe {
            std::mem::transmute::<*const c_void, extern "C" fn(u64, Vector3, f32, *mut [u64; 2]) -> i32>(f)
        }),
        spawn_ped: get(c"spawnPed").map(|f| unsafe {
            std::mem::transmute::<*const c_void, extern "C" fn(u64, Vector3, f32, *mut [u64; 2]) -> i32>(f)
        }),
        // SAFETY: as above.
        give_weapon: get(c"giveWeapon")
            .map(|f| unsafe { std::mem::transmute::<*const c_void, extern "C" fn(Entity, u32) -> i32>(f) }),
        // SAFETY: as above.
        unload_register: get(c"unloadHandlerRegister").map(|f| unsafe {
            std::mem::transmute::<*const c_void, extern "C" fn(HMODULE, extern "C" fn())>(f)
        }),
        // SAFETY: as above.
        marker_add: get(c"mapMarkerAddForEntity")
            .map(|f| unsafe { std::mem::transmute::<*const c_void, extern "C" fn(Entity, u32) -> i32>(f) }),
        // SAFETY: as above.
        marker_remove: get(c"mapMarkerRemove")
            .map(|f| unsafe { std::mem::transmute::<*const c_void, extern "C" fn(i32) -> i32>(f) }),
        // SAFETY: as above.
        native_watch: get(c"nativeWatch").map(|f| unsafe {
            std::mem::transmute::<*const c_void, extern "C" fn(u64, extern "C" fn(u64, *const u64, i32, *const u64)) -> i32>(f)
        }),
    };
    let _ = HOOK.set(hook);
    HOOK.get()
}

pub fn get() -> Option<&'static Hook> {
    HOOK.get()
}
