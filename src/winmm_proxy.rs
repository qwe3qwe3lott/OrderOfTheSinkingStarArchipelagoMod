//! Transparent proxy for the system `winmm.dll`.
//! `sinking_star.exe` only imports a single symbol from `WINMM.dll`: `timeBeginPeriod`.

use std::ffi::c_void;
use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

type TimeBeginPeriodFn = unsafe extern "system" fn(u32) -> u32;

static REAL_TIME_BEGIN_PERIOD: OnceLock<Option<TimeBeginPeriodFn>> = OnceLock::new();

fn resolve_real_time_begin_period() -> Option<TimeBeginPeriodFn> {
    unsafe {
        let mut buf = [0u16; 260];
        let len = GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) as usize;
        if len == 0 || len >= buf.len() {
            return None;
        }

        let mut wide_path = Vec::with_capacity(len + 16);
        wide_path.extend_from_slice(&buf[..len]);
        if !wide_path.ends_with(&[b'\\' as u16]) {
            wide_path.push(b'\\' as u16);
        }
        wide_path.extend("winmm.dll\0".encode_utf16());

        let lib = LoadLibraryW(wide_path.as_ptr());
        if lib.is_null() {
            return None;
        }
        let proc = GetProcAddress(lib, c"timeBeginPeriod".as_ptr() as *const u8);
        proc.map(|f| std::mem::transmute::<*const c_void, TimeBeginPeriodFn>(f as *const c_void))
    }
}

#[no_mangle]
pub unsafe extern "system" fn timeBeginPeriod(uperiod: u32) -> u32 {
    if let Some(real_fn) = *REAL_TIME_BEGIN_PERIOD.get_or_init(resolve_real_time_begin_period) {
        real_fn(uperiod)
    } else {
        0
    }
}
