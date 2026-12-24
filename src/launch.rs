//! Command-line agents that can be started by name from a new terminal.
use portable_pty::CommandBuilder;
use serde::Serialize;
use std::{env, ffi::OsStr, path::Path};

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct AgentCli {
    command: &'static str,
    name: &'static str,
}

const KNOWN: [(&str, &str); 16] = [
    ("claude", "Claude Code"),
    ("codex", "Codex"),
    ("agy", "Antigravity"),
    ("kimi", "Kimi Code"),
    ("opencode", "OpenCode"),
    ("opencode2", "OpenCode 2"),
    ("dsh", "DeepSeek Harness"),
    ("gemini", "Gemini CLI"),
    ("copilot", "GitHub Copilot"),
    ("cursor-agent", "Cursor"),
    ("qwen", "Qwen Code"),
    ("grok", "Grok"),
    ("amp", "Amp"),
    ("droid", "Droid"),
    ("crush", "Crush"),
    ("aider", "Aider"),
];

// VS Code adds a «copilot» that only offers to install the real one.
fn real(dir: &Path) -> bool {
    dir.is_absolute()
        && !dir
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("copilot-shim"))
}

fn found(path: &OsStr) -> Vec<AgentCli> {
    let dirs: Vec<_> = env::split_paths(path).filter(|d| real(d)).collect();
    // The aliases of the Microsoft Store are links that cannot be followed.
    let exists = |file: &str| {
        dirs.iter().any(|d| {
            d.join(file)
                .symlink_metadata()
                .is_ok_and(|meta| !meta.is_dir())
        })
    };
    KNOWN
        .into_iter()
        .filter(|(command, _)| {
            ["exe", "cmd", "bat"]
                .iter()
                .any(|ext| exists(&format!("{command}.{ext}")))
        })
        .map(|(command, name)| AgentCli { command, name })
        .collect()
}

/// Looks in the PATH that a new session receives, which is read from the
/// registry and can be newer than that of this process.
fn installed() -> Vec<AgentCli> {
    CommandBuilder::new("cmd.exe")
        .get_env("PATH")
        .map(found)
        .unwrap_or_default()
}

#[tauri::command]
pub async fn agent_clis() -> Result<Vec<AgentCli>, String> {
    tauri::async_runtime::spawn_blocking(installed)
        .await
        .map_err(crate::desktop::public)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn lists_only_the_programs_in_the_path_in_a_fixed_order() {
        let root = tempfile::tempdir().unwrap();
        let (a, b) = (root.path().join("a"), root.path().join("copilot-shim"));
        fs::create_dir_all(a.join("codex.exe")).unwrap();
        fs::create_dir(&b).unwrap();
        for file in ["kimi.exe", "claude.cmd", "opencode", "otro.exe"] {
            fs::write(a.join(file), "").unwrap();
        }
        fs::write(b.join("copilot.exe"), "").unwrap();
        let path = env::join_paths([b, a, "relativa".into()]).unwrap();
        let commands: Vec<_> = found(&path).iter().map(|c| c.command).collect();
        assert_eq!(commands, ["claude", "kimi"]);
    }
}
