//! The few Windows calls that the mailbox needs.
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_TIMEOUT},
    Globalization::{LCMAP_LOWERCASE, LCMapStringEx, NormalizationC, NormalizeString},
    Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    },
};

pub fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    // SAFETY: Both buffers outlive the call and their lengths are exact.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            data.len() as u32,
            out.as_mut_ptr(),
            32,
        )
    };
    assert!(status == 0, "SHA-256 no disponible");
    out.iter().map(|b| format!("{b:02x}")).collect()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}
/// Composed form, so the same name typed on two keyboards is one name.
pub fn nfc(text: &str) -> String {
    if text.is_ascii() {
        return text.into();
    }
    let source = wide(text);
    // Composition never needs more than three times the original length.
    let mut out = vec![0u16; source.len() * 3 + 8];
    // SAFETY: Lengths match the buffers. The function writes at most out.len() units.
    let n = unsafe {
        NormalizeString(
            NormalizationC,
            source.as_ptr(),
            source.len() as i32,
            out.as_mut_ptr(),
            out.len() as i32,
        )
    };
    if n <= 0 {
        return text.into();
    }
    String::from_utf16_lossy(&out[..n as usize])
}
/// The same spelling that Python's `os.path.normcase` gives a path. Both
/// editions must agree, because the project is a key of the shared database.
pub fn normcase(path: &str) -> String {
    let source = wide(&path.replace('/', "\\"));
    if source.is_empty() {
        return String::new();
    }
    let mut out = vec![0u16; source.len()];
    let invariant = [0u16];
    // SAFETY: Simple lowercase keeps the length. All pointers are valid for the call.
    let n = unsafe {
        LCMapStringEx(
            invariant.as_ptr(),
            LCMAP_LOWERCASE,
            source.as_ptr(),
            source.len() as i32,
            out.as_mut_ptr(),
            out.len() as i32,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if n <= 0 {
        return path.replace('/', "\\").to_lowercase();
    }
    String::from_utf16_lossy(&out[..n as usize])
}

/// The program that started this one, to stop waiting when it is gone.
pub struct Parent(OwnedHandle);
impl Parent {
    pub fn open() -> io::Result<Self> {
        // SAFETY: The snapshot is owned and closed on drop. The entry has its size set.
        unsafe {
            let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if raw == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let snapshot = OwnedHandle::from_raw_handle(raw);
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(snapshot.as_raw_handle(), &mut entry);
            while more != 0 {
                if entry.th32ProcessID == std::process::id() {
                    let parent = OpenProcess(PROCESS_SYNCHRONIZE, 0, entry.th32ParentProcessID);
                    if parent.is_null() {
                        return Err(io::Error::last_os_error());
                    }
                    return Ok(Self(OwnedHandle::from_raw_handle(parent)));
                }
                more = Process32NextW(snapshot.as_raw_handle(), &mut entry);
            }
        }
        Err(io::ErrorKind::NotFound.into())
    }
    /// Sleep up to `time`. True as soon as the parent has ended.
    pub fn ended(&self, time: Duration) -> bool {
        // SAFETY: The handle is owned by self.
        unsafe {
            WaitForSingleObject(self.0.as_raw_handle(), time.as_millis() as u32) != WAIT_TIMEOUT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_matches_the_python_edition() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(normcase("C:/Dev/ÁREA Ñ"), r"c:\dev\área ñ");
        assert_eq!(nfc("cafe\u{301}"), "café");
        assert!(!Parent::open().unwrap().ended(Duration::ZERO));
    }
}
