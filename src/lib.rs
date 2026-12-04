//! Order of the Sinking Star — Native Rust Archipelago Proxy DLL (`winmm.dll`).

mod ap_state;
mod hooks;
mod logger;
mod scanner;
mod winmm_proxy;

use std::ffi::c_void;
use std::thread;

use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
use windows_sys::Win32::System::LibraryLoader::DisableThreadLibraryCalls;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HINSTANCE,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> BOOL {
    if fdw_reason == DLL_PROCESS_ATTACH {
        let _ = DisableThreadLibraryCalls(hinst_dll);
        // Never install hooks inside the OS loader lock — spawn an init thread instead.
        let _ = thread::spawn(|| {
            hooks::install_hooks();
        });
    }
    TRUE
}
