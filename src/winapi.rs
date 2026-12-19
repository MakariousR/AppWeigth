//! Small wrappers around Win32 calls: exe version info and drive space.

use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW,
    GetLogicalDrives, VerQueryValueW,
};

use crate::model::Drive;

const DRIVE_FIXED: u32 = 3;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn wide_str(s: &str) -> Vec<u16> {
    wide(OsStr::new(s))
}

#[derive(Debug, Default, Clone)]
pub struct ExeInfo {
    pub description: String,
    pub company: String,
    pub product: String,
}

/// Read FileDescription / CompanyName / ProductName from an .exe's version resource.
pub fn exe_info(path: &Path) -> Option<ExeInfo> {
    let w = wide(path.as_os_str());
    unsafe {
        let mut handle = 0u32;
        let len = GetFileVersionInfoSizeW(w.as_ptr(), &mut handle);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, len, buf.as_mut_ptr() as *mut c_void) == 0 {
            return None;
        }

        let mut langs: Vec<String> = Vec::new();
        let q = wide_str("\\VarFileInfo\\Translation");
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut plen = 0u32;
        if VerQueryValueW(buf.as_ptr() as *const c_void, q.as_ptr(), &mut ptr, &mut plen) != 0
            && plen >= 4
            && !ptr.is_null()
        {
            let words = std::slice::from_raw_parts(ptr as *const u16, (plen / 2) as usize);
            for c in words.chunks(2) {
                if c.len() == 2 {
                    langs.push(format!("{:04x}{:04x}", c[0], c[1]));
                }
            }
        }
        for l in ["040904b0", "040904e4", "04090000", "000004b0"] {
            langs.push(l.to_string());
        }

        let get = |field: &str| -> String {
            for l in &langs {
                let q = wide_str(&format!("\\StringFileInfo\\{l}\\{field}"));
                let mut p: *mut c_void = std::ptr::null_mut();
                let mut n = 0u32;
                if VerQueryValueW(buf.as_ptr() as *const c_void, q.as_ptr(), &mut p, &mut n) != 0
                    && n > 1
                    && !p.is_null()
                {
                    let s = std::slice::from_raw_parts(p as *const u16, n as usize);
                    let s = String::from_utf16_lossy(s);
                    let s = s.trim_end_matches('\0').trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                }
            }
            String::new()
        };

        let info = ExeInfo {
            description: get("FileDescription"),
            company: get("CompanyName"),
            product: get("ProductName"),
        };
        if info.description.is_empty() && info.product.is_empty() && info.company.is_empty() {
            None
        } else {
            Some(info)
        }
    }
}

/// All fixed (local) drives with their capacity and free space.
pub fn drives() -> Vec<Drive> {
    let mut out = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let root = format!("{}:\\", (b'A' + i as u8) as char);
        let w = wide_str(&root);
        unsafe {
            if GetDriveTypeW(w.as_ptr()) != DRIVE_FIXED {
                continue;
            }
            let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(w.as_ptr(), &mut avail, &mut total, &mut free) != 0 {
                out.push(Drive { root, total, free });
            }
        }
    }
    out
}
