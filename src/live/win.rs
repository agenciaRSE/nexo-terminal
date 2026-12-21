//! Match Windows processes to the ConPTY that started them. Only inspect the CLI's
//! own writer markers. Matching by working directory would mix parallel projects.
use super::{AgentProcess, Provider};
use std::{collections::HashMap, fs::File, os::windows::io::AsRawHandle};
use windows_sys::{
    Wdk::Storage::FileSystem::{FileProcessIdsUsingFileInformation, NtQueryInformationFile},
    Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    },
};

pub(super) fn writers(file: &File) -> Vec<u32> {
    // FILE_PROCESS_IDS_USING_FILE_INFORMATION starts with a count followed
    // by a pointer-aligned array of ULONG_PTR. Both targets are 64-bit.
    #[repr(C)]
    struct Writers {
        count: u32,
        ids: [usize; 64],
    }
    let mut ids = Writers {
        count: 0,
        ids: [0; 64],
    };
    let mut io = Default::default();
    // SAFETY: the handle is borrowed from a live synchronous File and the two
    // writable outputs are correctly aligned and live until the call returns.
    let result = unsafe {
        NtQueryInformationFile(
            file.as_raw_handle(),
            &mut io,
            (&raw mut ids).cast(),
            size_of::<Writers>() as u32,
            FileProcessIdsUsingFileInformation,
        )
    };
    if result != 0 || ids.count as usize > ids.ids.len() {
        return Vec::new();
    }
    ids.ids[..ids.count as usize]
        .iter()
        .map(|&id| id as u32)
        .collect()
}

fn started(pid: u32) -> Option<i64> {
    // SAFETY: only query process creation time. All output pointers refer to
    // initialized FILETIMEs and we close the returned process handle once.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut creation = Default::default();
        let mut exit = Default::default();
        let mut kernel = Default::default();
        let mut user = Default::default();
        let ok = GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user);
        CloseHandle(handle);
        let ticks = (i64::from(creation.dwHighDateTime) << 32) | i64::from(creation.dwLowDateTime);
        (ok != 0).then_some(ticks / 10000 - 11_644_473_600_000)
    }
}

pub(super) fn agents(roots: &HashMap<u32, u32>) -> Option<Vec<AgentProcess>> {
    if roots.is_empty() {
        return Some(vec![]);
    }
    let mut parents = HashMap::new();
    let mut candidates = HashMap::new();
    // SAFETY: a Toolhelp process snapshot is read into an entry of the
    // required size and closed here. No other process is opened in this loop.
    unsafe {
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut row = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut valid = Process32FirstW(handle, &mut row);
        while valid != 0 {
            let pid = row.th32ProcessID;
            parents.insert(pid, row.th32ParentProcessID);
            let len = row
                .szExeFile
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(row.szExeFile.len());
            if matches!(len, 7..=10 | 20) {
                match String::from_utf16_lossy(&row.szExeFile[..len])
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "codex.exe" => {
                        candidates.insert(pid, Provider::Codex);
                    }
                    "claude.exe" => {
                        candidates.insert(pid, Provider::Claude);
                    }
                    "agy.exe" => {
                        candidates.insert(pid, Provider::Antigravity);
                    }
                    "dsh.exe" | "deepseek harness.exe" => {
                        candidates.insert(pid, Provider::DeepSeek);
                    }
                    // Node is only a candidate. Kimi must also own its session
                    // lock. A generic runtime alone never identifies an agent.
                    "kimi.exe" | "node.exe" => {
                        candidates.insert(pid, Provider::Kimi);
                    }
                    _ => {}
                }
            }
            valid = Process32NextW(handle, &mut row);
        }
        CloseHandle(handle);
    }
    if parents.is_empty() {
        return None;
    }
    Some(
        candidates
            .iter()
            .filter_map(|(&pid, &provider)| {
                let mut parent = pid;
                for _ in 0..32 {
                    parent = *parents.get(&parent)?;
                    if let Some(&pane) = roots.get(&parent) {
                        let since = started(pid)?;
                        if since < started(parent)? {
                            return None;
                        }
                        return Some(AgentProcess {
                            pid,
                            pane,
                            provider,
                            since,
                        });
                    }
                    if parent == 0
                        || candidates
                            .get(&parent)
                            .is_some_and(|p| *p != Provider::Kimi)
                    {
                        return None;
                    }
                }
                None
            })
            .collect(),
    )
}

pub(super) fn alive(pid: u32) -> bool {
    started(pid).is_some()
}
