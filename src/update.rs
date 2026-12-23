//! A new build replaces the executable while Nexo keeps running the old one.
//! Windows keeps reporting the path used at launch, which now holds the new file.
use anyhow::{Context, Result, ensure};
use std::{env, ffi::c_void, os::windows::ffi::OsStrExt, path::Path, process::Command, ptr};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    },
    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
};

const AFTER: &str = "--after";
pub(crate) type Version = (u32, u32, u32);

pub(crate) fn file_version(path: &Path) -> Option<Version> {
    // For the path of a loaded module Windows answers with the resources already
    // in memory, those of the old version. The verbatim form reads the file.
    let path = path.canonicalize().ok()?;
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `name` is null-terminated, `data` has the size that Windows asked
    // for and outlives `info`, whose length is checked before it is read.
    unsafe {
        let size = GetFileVersionInfoSizeW(name.as_ptr(), ptr::null_mut());
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(name.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let mut info: *mut c_void = ptr::null_mut();
        let mut len = 0;
        let root = [u16::from(b'\\'), 0];
        if VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut info, &mut len) == 0
            || (len as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Some((
            info.dwFileVersionMS >> 16,
            info.dwFileVersionMS & 0xffff,
            info.dwFileVersionLS >> 16,
        ))
    }
}

pub(crate) fn running() -> Version {
    let mut parts = env!("CARGO_PKG_VERSION")
        .split('.')
        .map(|n| n.parse().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0);
    (next(), next(), next())
}

/// The version installed over the running one, only if it is newer.
pub fn pending() -> Option<String> {
    let (a, b, c) = file_version(&env::current_exe().ok()?).filter(|v| *v > running())?;
    Some(format!("{a}.{b}.{c}"))
}

/// Start the installed version. It waits for this process to end, so the list
/// of tabs and the WebView2 profile are never shared.
pub fn relaunch() -> Result<()> {
    ensure!(
        pending().is_some(),
        "Ya no hay una versión nueva para abrir."
    );
    Command::new(env::current_exe()?)
        .args([AFTER, &std::process::id().to_string()])
        .spawn()
        .context("No se pudo abrir la versión nueva.")?;
    Ok(())
}

pub fn wait_for_previous() {
    let mut args = env::args().skip(1);
    if args.next().as_deref() != Some(AFTER) {
        return;
    }
    let Some(pid) = args.next().and_then(|s| s.parse().ok()) else {
        return;
    };
    // SAFETY: the handle is checked and closed once.
    unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !process.is_null() {
            WaitForSingleObject(process, 20_000);
            CloseHandle(process);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_from_files_and_compared_by_number() {
        let system = env::var("SystemRoot").unwrap();
        assert!(
            file_version(&Path::new(&system).join(r"System32\cmd.exe"))
                .unwrap()
                .0
                >= 6
        );
        assert_eq!(file_version(Path::new(r"C:\no existe\Nexo.exe")), None);
        let text = tempfile::NamedTempFile::new().unwrap();
        assert_eq!(file_version(text.path()), None);
        let (a, b, c) = running();
        assert_eq!(format!("{a}.{b}.{c}"), env!("CARGO_PKG_VERSION"));
        assert!((0, 10, 0) > (0, 9, 9));
    }
}
