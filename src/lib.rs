//! Persistent Bodyguard as a ViceHook plugin (`PersistentBodyguards.asi`).
//!
//! ViceHook (MIT, github.com/0x000NULL/vicehook, larp branch by ACDevkit) finds
//! the game in the layer's process, runs plugin scripts as fibers inside a game
//! script thread once a frame, hands over the keys and pad, keeps them from the
//! game while asked, and draws a 2D overlay. This plugin uses only that: its
//! functions are looked up in `ViceHook.dll` at run time, so there is no import
//! to resolve when a layer loads the `.asi` by itself.
//!
//! larp loads every `.asi` in its `mods` folder itself, and ViceHook loads a
//! copy of each again: only the copy loaded while ViceHook is there registers,
//! and only one copy ever does (a named mutex for this process).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

mod draw;
mod keys;
mod menu;
mod mods;
mod vh;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW};
use windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};

static MODULE: AtomicIsize = AtomicIsize::new(0);
static ONE: AtomicIsize = AtomicIsize::new(0);
static REGISTERED: AtomicBool = AtomicBool::new(false);

/// The plugin's name: its log, its data folder beside it, its one-copy mutex.
pub(crate) const NAME: &str = "PersistentBodyguards";

/// Where the plugin keeps its files (`<mods>/<NAME>`).
pub(crate) fn data_dir() -> PathBuf {
    plugin_dir().join(NAME)
}

/// The folder this plugin was put in (ViceHook answers with the mods folder for its copies).
pub(crate) fn plugin_dir() -> PathBuf {
    let mut buf = [0u16; 520];
    // SAFETY: our own module and buffer.
    let n = unsafe { GetModuleFileNameW(MODULE.load(Ordering::Relaxed) as HMODULE, buf.as_mut_ptr(), buf.len() as u32) };
    let path = PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
    path.parent().map(PathBuf::from).unwrap_or_default()
}

fn log_to_file() {
    let file = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(plugin_dir().join(format!("{NAME}.log")));
    if let Ok(file) = file {
        let _ = tracing_subscriber::fmt().with_ansi(false).with_writer(Mutex::new(file)).try_init();
    }
}

/// Only one copy of the plugin in this process registers.
fn first_copy() -> bool {
    let name: Vec<u16> = format!("Local\\{NAME}-{}", unsafe { GetCurrentProcessId() }).encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name; the handle is kept until the copy is unloaded.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: right after the call.
    let other = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if handle.is_null() {
        return false;
    }
    if other {
        // SAFETY: our handle.
        unsafe { CloseHandle(handle) };
        return false;
    }
    ONE.store(handle as isize, Ordering::Relaxed);
    true
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HMODULE, reason: u32, _: *mut core::ffi::c_void) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => {
            MODULE.store(module as isize, Ordering::Relaxed);
            // SAFETY: our own module.
            unsafe { DisableThreadLibraryCalls(module) };
            // Loaded by the layer before ViceHook (larp's own mods loader): this copy stays idle.
            let Some(hook) = vh::bind() else { return 1 };
            if !first_copy() {
                return 1;
            }
            log_to_file();
            tracing::info!(dir = %plugin_dir().display(), hook = format_args!("{:#08x}", (hook.version)()), "persistent bodyguards: loaded");
            (hook.keyboard_register)(on_key);
            (hook.script_register)(module, script_main);
            // Before a reload (Insert) unloads us: the game's aim-menu rows get their own words back.
            if let Some(register) = hook.unload_register {
                register(module, on_unload);
            }
            REGISTERED.store(true, Ordering::Relaxed);
        }
        DLL_PROCESS_DETACH => {
            if REGISTERED.swap(false, Ordering::Relaxed)
                && let Some(hook) = vh::get()
            {
                (hook.keyboard_unregister)(on_key);
                (hook.script_unregister)(module);
            }
            let one = ONE.swap(0, Ordering::Relaxed);
            if one != 0 {
                // SAFETY: our mutex.
                unsafe { CloseHandle(one as HANDLE) };
            }
        }
        _ => {}
    }
    1
}

/// Keys held, by virtual key, as ViceHook reports them (pad buttons as `VK_GAMEPAD_*`).
static HELD: Mutex<[bool; 256]> = Mutex::new([false; 256]);

extern "C" fn on_key(key: u32, _repeats: u16, _scan: u8, _ext: i32, _alt: i32, _was: i32, up: i32) {
    if let Ok(mut held) = HELD.lock()
        && let Some(k) = held.get_mut(key as usize)
    {
        *k = up == 0;
    }
}

/// Whether key `vk` is held, as ViceHook reports it.
pub(crate) fn key_held(vk: usize) -> bool {
    HELD.lock().unwrap_or_else(|e| e.into_inner()).get(vk).copied().unwrap_or(false)
}

/// The pad's left stick and triggers (right less left) for no clip.
fn pad_axes(hook: &vh::Hook) -> [f32; 3] {
    let Some(get) = hook.pad else { return [0.0; 3] };
    let mut p = vh::Pad::default();
    if get(&mut p) == 0 {
        menu::set_pad_aim(false);
        return [0.0; 3];
    }
    // The left trigger is aim / focus on a pad.
    menu::set_pad_aim(p.left_trigger > 40);
    let stick = |v: i16| (f32::from(v) / 32767.0).clamp(-1.0, 1.0);
    [stick(p.thumb_lx), stick(p.thumb_ly), (f32::from(p.right_trigger) - f32::from(p.left_trigger)) / 255.0]
}

/// ViceHook's unload handler (a reload): puts the game back as we found it.
extern "C" fn on_unload() {
    let _ = std::panic::catch_unwind(mods::on_unload);
}

extern "C" fn script_main() {
    let Some(hook) = vh::get() else { return };
    let base = (hook.game_base)() as usize;
    // SAFETY: ViceHook's answer: the game's mapped image.
    let ready = std::panic::catch_unwind(|| unsafe { mods::start(base) }).unwrap_or(false);
    (hook.log)(c"Persistent Bodyguard: started (PersistentBodyguards.log has the details)".as_ptr());
    let mut art = draw::Art::load();
    loop {
        // Persistent Bodyguard: no menu; the bodyguards, their prompts, the load banner and short notices.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            menu::set_axes(pad_axes(hook));
            if ready {
                mods::tick_standalone();
            }
            if let Some((staying, armed, away)) = mods::prompt() {
                draw::guard_prompts(hook, &mut art, staying, armed, away, mods::renamed());
            } else if mods::takedown_prompt() || mods::mark_prompt().is_some() {
                draw::takedown_prompt(hook, &mut art, mods::takedown_prompt(), mods::mark_prompt(), mods::extra_rows());
            }
            let menu = mods::menu_box();
            if let Some((at, who)) = menu {
                // The menu's keys are its own while it is open.
                (hook.block_input)(vh::BLOCK_KEYBOARD | vh::BLOCK_PAD_NAV);
                draw::menu_box(hook, &mut art, at, who, mods::menu_options());
            } else {
                draw::banner(hook, &mut art, mods::shown_since());
            }
            if let Some(words) = mods::notice() {
                draw::notice(hook, &mut art, &words, menu.is_some());
            }
        }));
        (hook.wait)(0);
    }
}
