use super::*;

// Keep discovery under the same isolated QA root as the Codex and Claude readers.
pub(super) fn agy_home() -> PathBuf {
    profile("ANTIGRAVITY_CLI_HOME", ".gemini/antigravity-cli")
}
fn files_under(folder: &Path, depth: u8, out: &mut Vec<(Kind, PathBuf)>) {
    if out.len() >= LIMIT {
        return;
    }
    for path in children(folder, false).take(LIMIT - out.len()) {
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|s| s.ends_with(".conversation.json"))
        {
            out.push((Kind::LmStudio, path))
        }
    }
    if depth > 0 {
        for sub in children(folder, true).take(512) {
            files_under(&sub, depth - 1, out)
        }
    }
}
pub(super) fn files() -> Vec<(Kind, PathBuf)> {
    let local = profile("LOCALAPPDATA", "AppData/Local");
    let mut list = vec![
        (Kind::Warp, local.join("warp/Warp/data/warp.sqlite")),
        (Kind::Ollama, local.join("Ollama/db.sqlite")),
    ];
    let opencode = profile("XDG_DATA_HOME", ".local/share").join("opencode");
    for path in children(&opencode, false).take(64) {
        if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            n == "opencode.db" || (n.starts_with("opencode-") && n.ends_with(".db"))
        }) {
            list.push((Kind::OpenCode, path))
        }
    }
    list.extend(agy_files().map(|p| (Kind::Agy, p)));
    for root in [
        profile("KIMI_CODE_HOME", ".kimi-code"),
        profile("KIMI_SHARE_DIR", ".kimi"),
    ] {
        for folder in sessions(&root) {
            for name in ["agents/main/wire.jsonl", "wire.jsonl"] {
                let p = folder.join(name);
                if regular(&p) {
                    list.push((Kind::Kimi, p));
                    break;
                }
            }
        }
    }
    for folder in sessions(&profile("DSH_HOME", ".dsh")) {
        for name in [
            "session.v4.jsonl.zstd",
            "session.v4.jsonl",
            "session.v3.jsonl",
        ] {
            let p = folder.join(name);
            if regular(&p) {
                list.push((Kind::DeepSeek, p));
                break;
            }
        }
    }
    files_under(
        &profile("LMSTUDIO_HOME", ".lmstudio").join("conversations"),
        3,
        &mut list,
    );
    let devia = profile("DEVIA_HOME", "Documents/DevIA");
    for folder in children(&devia.join("Sitios"), true).take(LIMIT) {
        if regular(&folder.join("index.html")) {
            list.push((Kind::Devia, folder.join("encargo.txt")))
        }
    }
    list
}
pub(super) fn sessions(root: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    children(&root.join("sessions"), true)
        .take(4096)
        .flat_map(|workspace| children(&workspace, true))
        .take(LIMIT)
}
pub(super) fn agy_files() -> impl Iterator<Item = PathBuf> {
    children(&agy_home().join("conversations"), false)
        .take(LIMIT)
        .filter(|p| {
            p.extension().is_some_and(|s| s == "db")
                && p.file_stem().and_then(|n| n.to_str()).is_some_and(uuid)
        })
}
