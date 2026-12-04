//! Patch-resilient PE scanner for locating `load_level` inside `sinking_star.exe`.
//!
//! On `x86_64`:
//! 1. Read PE section headers of the main executable module (`GetModuleHandleA(NULL)`).
//! 2. Find `"Loading level '"` inside `.rdata`.
//! 3. Scan `.text` for `48 8D xx <disp32>` or `4C 8D xx <disp32>` (RIP-relative LEA) pointing to that string.
//! 4. Call `RtlLookupFunctionEntry` on the XREF address to obtain the exact `BeginAddress` of `load_level`.

use std::ffi::c_void;

#[cfg(target_arch = "x86_64")]
mod x86_64_impl {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use windows_sys::Win32::System::Diagnostics::Debug::{
        RtlLookupFunctionEntry, IMAGE_NT_HEADERS64, IMAGE_SECTION_HEADER,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;
    use windows_sys::Win32::System::SystemServices::IMAGE_DOS_HEADER;

    const LOAD_LEVEL_NEEDLE: &[u8] = b"Loading level '";

    struct SectionInfo {
        name: [u8; 8],
        va: usize,
        vsize: usize,
    }

    unsafe fn get_sections(base: usize) -> Option<Vec<SectionInfo>> {
        let dos = &*(base as *const IMAGE_DOS_HEADER);
        if dos.e_magic != 0x5A4D {
            return None;
        }
        let nt = &*((base + dos.e_lfanew as usize) as *const IMAGE_NT_HEADERS64);
        if nt.Signature != 0x0000_4550 {
            return None;
        }
        let num_sec = nt.FileHeader.NumberOfSections as usize;
        let opt_size = nt.FileHeader.SizeOfOptionalHeader as usize;
        let first_sec = base
            + dos.e_lfanew as usize
            + std::mem::offset_of!(IMAGE_NT_HEADERS64, OptionalHeader)
            + opt_size;

        let mut out = Vec::with_capacity(num_sec);
        for i in 0..num_sec {
            let sec = &*((first_sec + i * std::mem::size_of::<IMAGE_SECTION_HEADER>())
                as *const IMAGE_SECTION_HEADER);
            out.push(SectionInfo {
                name: sec.Name,
                va: sec.VirtualAddress as usize,
                vsize: sec.Misc.VirtualSize as usize,
            });
        }
        Some(out)
    }

    fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack.windows(needle.len()).position(|w| w == needle)
    }

    pub unsafe fn find_load_level_address() -> Result<*mut c_void, String> {
        let base = GetModuleHandleA(null_mut()) as usize;
        if base == 0 {
            return Err("GetModuleHandleA(NULL) returned 0".into());
        }

        let sections = get_sections(base).ok_or_else(|| "Invalid PE headers".to_string())?;
        let rdata = sections
            .iter()
            .find(|s| s.name.starts_with(b".rdata"))
            .ok_or_else(|| "Missing .rdata section".to_string())?;
        let text = sections
            .iter()
            .find(|s| s.name.starts_with(b".text"))
            .ok_or_else(|| "Missing .text section".to_string())?;

        let rdata_slice = std::slice::from_raw_parts((base + rdata.va) as *const u8, rdata.vsize);
        let str_rel = find_bytes(rdata_slice, LOAD_LEVEL_NEEDLE)
            .ok_or_else(|| "Could not find \"Loading level '\" in .rdata".to_string())?;
        let str_va = base + rdata.va + str_rel;

        let text_slice = std::slice::from_raw_parts((base + text.va) as *const u8, text.vsize);
        let mut xref_va: Option<usize> = None;

        for i in 0..text_slice.len().saturating_sub(7) {
            let b0 = text_slice[i];
            if (b0 == 0x48 || b0 == 0x4C)
                && text_slice[i + 1] == 0x8D
                && (text_slice[i + 2] & 0xC7) == 0x05
            {
                let disp = i32::from_le_bytes([
                    text_slice[i + 3],
                    text_slice[i + 4],
                    text_slice[i + 5],
                    text_slice[i + 6],
                ]);
                let next_rip = base + text.va + i + 7;
                let target = (next_rip as isize).wrapping_add(disp as isize) as usize;
                if target == str_va {
                    xref_va = Some(base + text.va + i);
                    break;
                }
            }
        }

        let xref =
            xref_va.ok_or_else(|| "Could not find LEA XREF to \"Loading level '\"".to_string())?;

        let mut image_base: u64 = 0;
        let runtime_fn = RtlLookupFunctionEntry(xref as u64, &mut image_base, null_mut());
        if runtime_fn.is_null() {
            return Err(format!("RtlLookupFunctionEntry failed for XREF 0x{xref:X}"));
        }

        let begin_addr = (image_base as usize) + ((*runtime_fn).BeginAddress as usize);
        Ok(begin_addr as *mut c_void)
    }
}

/// Locate the runtime entry address of `load_level` inside the current process's main module.
pub unsafe fn find_load_level_address() -> Result<*mut c_void, String> {
    #[cfg(target_arch = "x86_64")]
    {
        x86_64_impl::find_load_level_address()
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        Err(format!(
            "Unsupported CPU architecture '{}' for load_level PE scanner (x86_64 required)",
            std::env::consts::ARCH
        ))
    }
}
