//! MinHook detour for `load_level` in sinking_star.exe.

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::OnceLock;

use minhook::MinHook;

use crate::ap_state::with_state;
use crate::scanner::find_load_level_address;

/// Jai `string` ABI representation: 16 bytes `{ count: i64, data: *const u8 }`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct JaiString {
    pub count: i64,
    pub data: *const u8,
}

impl JaiString {
    pub unsafe fn as_str(&self) -> Option<&str> {
        if self.count <= 0 || self.count > 512 || self.data.is_null() {
            return None;
        }
        let slice = std::slice::from_raw_parts(self.data, self.count as usize);
        std::str::from_utf8(slice).ok()
    }
}

type LoadLevelFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *const JaiString, u8);

static ORIG_LOAD_LEVEL: OnceLock<LoadLevelFn> = OnceLock::new();

pub fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("sinking_star_ap.log")
    {
        let _ = writeln!(f, "[SinkingStarAP] {msg}");
    }
}

fn is_internal_level(name: &str) -> bool {
    name == "overworld"
        || name.starts_with("ingame_")
        || name.starts_with("menu_")
        || name.is_empty()
}

unsafe extern "C" fn detour_load_level(
    arg1: *mut c_void,
    arg2: *mut c_void,
    level_name: *const JaiString,
    arg4: u8,
) {
    let orig = match ORIG_LOAD_LEVEL.get() {
        Some(f) => *f,
        None => return,
    };

    let requested = if !level_name.is_null() {
        (*level_name).as_str().map(|s| s.to_string())
    } else {
        None
    };

    if let Some(req) = requested {
        if !is_internal_level(&req) {
            enum Action {
                AllowOriginal,
                Block,
                Redirect(String),
            }

            let action = with_state(|st| {
                if st.portal_to_level.is_empty() {
                    return Action::AllowOriginal;
                }
                if st.enforce_locks
                    && st.portal_to_level.contains_key(&req)
                    && !st.unlocked_puzzles.contains(&req)
                {
                    return Action::Block;
                }
                if let Some(target) = st.portal_to_level.get(&req) {
                    if target != &req {
                        return Action::Redirect(target.clone());
                    }
                }
                Action::AllowOriginal
            });

            match action {
                Action::Block => {
                    log_line(&format!("BLOCKED locked puzzle '{req}' (missing Puzzle Access)"));
                    return;
                }
                Action::Redirect(target) => {
                    log_line(&format!("SHUFFLE '{req}' -> '{target}'"));
                    let bytes = target.as_bytes();
                    let redirected = JaiString {
                        count: bytes.len() as i64,
                        data: bytes.as_ptr(),
                    };
                    orig(arg1, arg2, &redirected as *const JaiString, arg4);
                    return;
                }
                Action::AllowOriginal => {
                    log_line(&format!("load_level('{req}')"));
                }
            }
        }
    }

    orig(arg1, arg2, level_name, arg4);
}

pub fn install_hooks() {
    log_line("Initializing native hooks...");
    unsafe {
        match find_load_level_address() {
            Ok(target_addr) => {
                log_line(&format!("Resolved load_level at {:p}", target_addr));
                match MinHook::create_hook(target_addr, detour_load_level as *mut c_void) {
                    Ok(trampoline) => {
                        let orig_fn: LoadLevelFn = std::mem::transmute(trampoline);
                        let _ = ORIG_LOAD_LEVEL.set(orig_fn);
                        if let Err(e) = MinHook::enable_hook(target_addr) {
                            log_line(&format!("ERROR enabling load_level hook: {e:?}"));
                        } else {
                            log_line("SUCCESS: load_level hook active!");
                        }
                    }
                    Err(e) => log_line(&format!("ERROR creating load_level hook: {e:?}")),
                }
            }
            Err(e) => log_line(&format!("ERROR scanning for load_level: {e}")),
        }
    }
}
