//! Match Windows processes to the ConPTY that started them. Only inspect the CLI's
//! own writer markers. Matching by working directory would mix parallel projects.
use super::{AgentProcess, Client, Discovery, Provider};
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

fn provider(exe: &str) -> Option<Provider> {
    Some(match exe {
        "codex" => Provider::Codex,
        "claude" => Provider::Claude,
        "agy" | "antigravity" => Provider::Antigravity,
        "opencode" | "opencode2" => Provider::OpenCode,
        "kimi" | "kimi2" | "kimi-cli" => Provider::Kimi,
        "dsh" | "deepseek harness" => Provider::DeepSeek,
        "oz" | "warp" => Provider::Warp,
        "ollama" => Provider::Ollama,
        "llama-cli" | "llama-run" | "lms" => Provider::Local,
        _ => return None,
    })
}

type Children = HashMap<u32, Vec<(u32, String)>>;

// Only descend through launchers. A CLI may start other agents, language
// servers and tools of its own. None of those should rename its tab.
fn discover(
    roots: &HashMap<u32, u32>,
    tree: &Children,
    start: impl Fn(u32) -> Option<i64>,
) -> Discovery {
    let mut result = Discovery::default();
    for (&root, &pane) in roots {
        if !tree.contains_key(&root) {
            continue;
        }
        let Some(birth) = start(root) else { continue };
        let mut queue = std::collections::VecDeque::from([(root, birth)]);
        let mut candidates = Vec::new();
        let mut fallback = None;
        let mut seen = std::collections::HashSet::from([root]);
        while let Some((parent, parent_birth)) = queue.pop_front() {
            for (pid, name) in tree.get(&parent).into_iter().flatten() {
                if seen.len() >= 256 || !seen.insert(*pid) {
                    continue;
                }
                let exe = name.to_ascii_lowercase();
                if matches!(
                    exe.as_str(),
                    "conhost" | "openconsole" | "winpty-agent" | "conhostv2"
                ) {
                    continue;
                }
                let Some(since) = start(*pid).filter(|t| *t >= parent_birth) else {
                    continue;
                };
                let process = |provider| AgentProcess {
                    pid: *pid,
                    pane,
                    provider,
                    since,
                };
                if let Some(provider) = provider(&exe) {
                    candidates.push(process(provider));
                    continue;
                }
                let shell = matches!(
                    exe.as_str(),
                    "cmd" | "powershell" | "pwsh" | "bash" | "sh" | "wsl" | "wslhost"
                );
                if !shell && !name.is_empty() {
                    fallback.get_or_insert_with(|| name.clone());
                }
                // A Node process is only a candidate until it owns a Kimi lock.
                if exe == "node" {
                    result.agents.push(process(Provider::Kimi));
                }
                if shell
                    || matches!(
                        exe.as_str(),
                        "node" | "bun" | "python" | "python3" | "uv" | "npx" | "env" | "winpty"
                    )
                {
                    queue.push_back((*pid, since));
                }
            }
        }
        if let [agent] = candidates.as_slice() {
            result
                .clients
                .insert(pane, Client::Provider(agent.provider));
        } else if candidates.is_empty()
            && let Some(program) = fallback
        {
            result.clients.insert(pane, Client::Program(program));
        }
        result.agents.extend(candidates);
    }
    result
}

pub(super) fn agents(roots: &HashMap<u32, u32>) -> Option<Discovery> {
    if roots.is_empty() {
        return Some(Discovery::default());
    }
    let mut tree = Children::new();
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
            let len = row
                .szExeFile
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(row.szExeFile.len());
            let name = String::from_utf16_lossy(&row.szExeFile[..len]);
            let stem = name
                .rsplit_once('.')
                .filter(|(_, ext)| ext.eq_ignore_ascii_case("exe"))
                .map_or(name.as_str(), |(stem, _)| stem);
            tree.entry(row.th32ParentProcessID)
                .or_default()
                .push((pid, stem.to_owned()));
            valid = Process32NextW(handle, &mut row);
        }
        CloseHandle(handle);
    }
    (!tree.is_empty()).then(|| discover(roots, &tree, started))
}

pub(super) fn alive(pid: u32) -> bool {
    started(pid).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_clients_use_the_owning_pane_and_never_its_background_tools() {
        let mut roots = HashMap::new();
        let mut children = Children::new();
        for (i, (exe, provider)) in [
            ("codex", Provider::Codex),
            ("Claude", Provider::Claude),
            ("agy", Provider::Antigravity),
            ("OpenCode2", Provider::OpenCode),
            ("opencode", Provider::OpenCode),
            ("kimi", Provider::Kimi),
            ("DeepSeek Harness", Provider::DeepSeek),
            ("dsh", Provider::DeepSeek),
            ("oz", Provider::Warp),
            ("warp", Provider::Warp),
            ("ollama", Provider::Ollama),
            ("llama-cli", Provider::Local),
        ]
        .into_iter()
        .enumerate()
        {
            let pane = i as u32 + 1;
            let root = pane * 10;
            roots.insert(root, pane);
            children.insert(root, vec![(root + 1, "cmd".into())]);
            children.insert(root + 1, vec![(root + 2, exe.into())]);
            children.insert(root + 2, vec![(root + 3, "claude".into())]);
            let found = discover(&roots, &children, |pid| Some(pid.into()));
            assert_eq!(found.clients[&pane], Client::Provider(provider));
            assert_eq!(found.agents.len(), roots.len());
        }
    }

    #[test]
    fn generic_clients_and_runtimes_have_labels_but_do_not_claim_an_agent() {
        let roots = HashMap::from([(1, 6), (10, 7), (20, 8), (30, 9)]);
        let children = HashMap::from([
            (1, vec![(2, "conhost".into()), (3, "otherCLI".into())]),
            (10, vec![(11, "node".into())]),
            (20, vec![(19, "agy".into())]),
            (30, vec![(31, "node".into())]),
            (31, vec![(32, "opencode".into())]),
            (40, vec![(41, "codex".into())]),
        ]);
        let found = discover(&roots, &children, |pid| Some(pid.into()));
        assert_eq!(found.clients[&6], Client::Program("otherCLI".into()));
        assert_eq!(found.clients[&7], Client::Program("node".into()));
        assert!(!found.clients.contains_key(&8));
        assert_eq!(found.clients[&9], Client::Provider(Provider::OpenCode));
        assert!(found.agents.iter().all(|p| p.pid != 41 && p.pid != 19));
    }
}
