use super::*;

fn bridge(root: &Path) -> Bridge {
    Bridge::isolated(root, || AGENTS.to_vec())
}
fn links(agents: &[Agent]) -> Vec<Link> {
    agents.iter().map(|a| a.link).collect()
}
fn put(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = vec![];
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for path in fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
            if path.is_dir() {
                if !path.ends_with("AppData") {
                    folders.push(path);
                }
            } else {
                found.push((path.clone(), fs::read(path).unwrap()));
            }
        }
    }
    found.sort();
    found
}
const CODEX: &str = "# mío\nmodel = \"x\"\n\n[mcp_servers.otro]\ncommand = \"a\"\nargs = [\n  \"b\",\n]\n\n# del proyecto\n[projects.'c:\\dev\\ñ']\ntrust_level = \"trusted\"\n";

fn populated(root: &Path) {
    put(
        root,
        ".claude.json",
        "{\n  \"numStartups\": 7,\n  \"mcpServers\": {\n    \"otro\": {\n      \"command\": \"x\"\n    }\n  },\n  \"zeta\": 1.5,\n  \"alfa\": \"ñ\"\n}\n",
    );
    put(
        root,
        ".claude/settings.json",
        "{\r\n\t\"model\": \"opus\",\r\n\t\"hooks\": {\r\n\t\t\"Stop\": [\r\n\t\t\t{\r\n\t\t\t\t\"hooks\": [\r\n\t\t\t\t\t{\r\n\t\t\t\t\t\t\"type\": \"command\",\r\n\t\t\t\t\t\t\"command\": \"mio\"\r\n\t\t\t\t\t}\r\n\t\t\t\t]\r\n\t\t\t}\r\n\t\t]\r\n\t}\r\n}\r\n",
    );
    put(root, ".codex/config.toml", CODEX);
    put(
        root,
        ".kimi-code/config.toml",
        "default_model = \"k\"\r\n\r\n[[hooks]]\r\nevent = \"Stop\"\r\ncommand = \"mio\"\r\n",
    );
    put(
        root,
        ".config/opencode/opencode.json",
        "{\n  \"mcp\": {\n    \"otro\": {\n      \"type\": \"local\"\n    }\n  }\n}\n",
    );
    put(
        root,
        ".gemini/config/hooks.json",
        "{\n  \"otro\": {\n    \"Stop\": []\n  }\n}\n",
    );
}

#[test]
fn every_agent_connects_and_disconnects_without_a_trace() {
    for ready in [populated as fn(&Path), |_| {}] {
        let temp = tempfile::tempdir().unwrap();
        // A profile with a space needs quotes in some agents.
        let root = temp.path().join("Ana Pérez");
        fs::create_dir(&root).unwrap();
        ready(&root);
        let (before, bridge) = (files(&root), bridge(&root));
        assert_eq!(links(&bridge.agents()), [Link::Off; 5]);
        let agents = bridge.set(&AGENTS, true);
        assert!(
            agents
                .iter()
                .all(|a| a.link == Link::On && a.problem.is_none()),
            "{agents:?}"
        );
        let connected = files(&root);
        bridge.set(&AGENTS, true);
        assert_eq!(files(&root), connected, "repetir no cambia nada");
        assert!(bridge.exe().is_file());

        let codex = fs::read_to_string(root.join(".codex/config.toml")).unwrap();
        let entry = codex.parse::<toml::Table>().unwrap()["mcp_servers"]["puente"].clone();
        assert_eq!(entry["command"].as_str(), Some(&*slashes(&bridge.exe())));
        assert_eq!(entry["env"]["PUENTE_HOME"].as_str(), Some(&*bridge.state()));
        let settings: Value =
            serde_json::from_slice(&fs::read(root.join(".claude/settings.json")).unwrap()).unwrap();
        assert_eq!(
            settings["hooks"]["SessionStart"].as_array().unwrap().len(),
            2
        );
        let kimi = fs::read_to_string(root.join(".kimi-code/config.toml")).unwrap();
        assert!(kimi.contains(r#"command = "\"C:/"#), "{kimi}");

        // One agent leaves and the others stay.
        let agents = bridge.set(&[Provider::Codex], false);
        assert_eq!(links(&agents).iter().filter(|l| **l == Link::On).count(), 4);
        assert!(bridge.exe().is_file());
        bridge.set(&AGENTS, false);
        assert_eq!(files(&root), before);
        assert!(!bridge.exe().exists());
    }
}
#[test]
fn another_installation_is_never_touched() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let python = r#"{"mcpServers":{"puente":{"command":"python.exe","args":["C:/x/Puente/app/puente.pyz"]}}}"#;
    put(root, ".claude.json", python);
    put(
        root,
        ".codex/config.toml",
        "[mcp_servers.puente]\ncommand = \"python\"\n",
    );
    put(
        root,
        ".gemini/config/hooks.json",
        r#"{"puente":{"Stop":[]}}"#,
    );
    let (before, bridge) = (files(root), bridge(root));
    let three = [Provider::Claude, Provider::Codex, Provider::Antigravity];
    for on in [true, false] {
        let agents = bridge.set(&three, on);
        assert_eq!(links(&agents)[..3], [Link::External; 3]);
        assert!(agents[..3].iter().all(|a| a.problem.is_some()));
        assert_eq!(files(root), before);
    }
}
#[test]
fn files_that_cannot_be_kept_intact_stay_as_they_are() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    put(
        root,
        ".config/opencode/opencode.jsonc",
        "{\n  // mío\n  \"mcp\": {}\n}\n",
    );
    put(
        root,
        ".codex/config.toml",
        "mcp_servers = { otro = { command = \"a\" } }\n",
    );
    put(root, ".claude/settings.json", r#"{"hooks":[]}"#);
    put(root, ".kimi-code/mcp.json", "{");
    let before = files(root);
    let agents = bridge(root).set(&AGENTS, true);
    assert_eq!(
        links(&agents),
        [Link::Off, Link::Off, Link::On, Link::Blocked, Link::Blocked]
    );
    assert_eq!(agents.iter().filter(|a| a.problem.is_some()).count(), 4);
    let after = files(root);
    assert!(before.iter().all(|f| after.contains(f)));
    assert_eq!(after.len(), before.len() + 2, "solo los dos de Antigravity");
}
#[test]
fn sections_added_later_by_codex_survive() {
    let temp = tempfile::tempdir().unwrap();
    let (root, bridge) = (temp.path(), bridge(temp.path()));
    put(root, ".codex/config.toml", CODEX);
    bridge.set(&[Provider::Codex], true);
    let path = root.join(".codex/config.toml");
    let more = "\n[mcp_servers.puente.tools.puente_send]\napproval_mode = \"approve\"\n\n# nuevo\n[projects.'d:\\x']\ntrust_level = \"trusted\"\n";
    fs::write(&path, fs::read_to_string(&path).unwrap() + more).unwrap();
    bridge.set(&[Provider::Codex], false);
    let left = fs::read_to_string(&path).unwrap();
    assert_eq!(
        left,
        format!("{CODEX}\n# nuevo\n[projects.'d:\\x']\ntrust_level = \"trusted\"\n")
    );
}
#[test]
fn an_update_replaces_the_program_even_while_it_runs() {
    let temp = tempfile::tempdir().unwrap();
    let bridge = bridge(temp.path());
    bridge.refresh().unwrap();
    assert!(!bridge.exe().exists(), "sin agentes no se instala nada");
    bridge.set(&[Provider::Kimi], true);
    let mut session = Command::new(bridge.exe())
        .args(["mcp", "--client", "kimi"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let mut old = fs::read(bridge.exe()).unwrap();
    old.push(0);
    let aside = bridge.exe().with_extension("bak");
    fs::rename(bridge.exe(), &aside).unwrap();
    fs::write(bridge.exe(), &old).unwrap();
    bridge.refresh().unwrap();
    assert!(fs::read(bridge.exe()).unwrap() == SERVER);
    drop(session.stdin.take());
    assert!(session.wait().unwrap().success());
}
#[test]
fn a_failed_last_step_undoes_the_files() {
    let temp = tempfile::tempdir().unwrap();
    populated(temp.path());
    let before = files(temp.path());
    let mut bridge = bridge(temp.path());
    bridge.claude_exe =
        Some(Path::new(&env::var("SystemRoot").unwrap()).join(r"System32\find.exe"));
    let agents = bridge.set(&[Provider::Claude], true);
    assert_eq!(agents[0].link, Link::Off);
    assert!(agents[0].problem.as_ref().unwrap().contains("Claude Code"));
    assert_eq!(files(temp.path()), before);
}
/// Connects the agents of a temporary profile with their real programs. Another
/// script opens them later: `NEXO_TEST_AGENTS=claude,codex` and its own USERPROFILE.
#[test]
#[ignore = "necesita un perfil temporal"]
fn connects_a_real_profile() {
    let list = env::var("NEXO_TEST_AGENTS").unwrap();
    let on = env::var_os("NEXO_TEST_OFF").is_none();
    let bridge = Bridge::system();
    assert!(
        bridge.home.starts_with(env::temp_dir()),
        "solo en un perfil temporal"
    );
    let chosen: Vec<_> = AGENTS
        .into_iter()
        .filter(|p| list.split(',').any(|id| id == p.id()))
        .collect();
    for agent in bridge.set(&chosen, on) {
        assert!(
            !chosen.contains(&agent.provider) || agent.problem.is_none(),
            "{agent:?}"
        );
    }
    for provider in chosen {
        assert_eq!(
            bridge.link(provider).0,
            if on { Link::On } else { Link::Off }
        );
    }
}
