//! Tasks that another application of this user leaves for Nexo. Each file names
//! a known agent, a local folder and a text. It can never carry a command.
use crate::router::Provider;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

const MAX_BYTES: u64 = 64 * 1024;
const MAX_TEXT: usize = 16_000;
/// The sender gives up long before. An old file must not start an agent later.
const FRESH: Duration = Duration::from_secs(120);

#[derive(Deserialize)]
struct Request {
    agent: Provider,
    folder: String,
    text: String,
}
impl Request {
    fn check(&self) -> Result<()> {
        let folder = Path::new(&self.folder);
        ensure!(
            matches!(
                self.agent,
                Provider::Claude | Provider::Codex | Provider::Antigravity
            ) && folder.is_absolute()
                && !self.folder.starts_with(r"\\")
                && folder.is_dir()
                && !self.text.trim().is_empty()
                && self.text.chars().count() <= MAX_TEXT
                && !self
                    .text
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')),
            "El encargo no es válido."
        );
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Order {
    pub id: String,
    pub agent: Provider,
    pub folder: String,
    /// File with the text, already prepared as one Windows argument.
    pub file: PathBuf,
}

pub struct Orders {
    dir: PathBuf,
    // Kept until the page confirms the tab, because an answer can be lost.
    taken: Mutex<Vec<Order>>,
}

fn plain_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

/// Windows PowerShell adds the outer quotes but does not escape the inner ones.
fn argument(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut slashes = 0;
    for c in text.trim().chars() {
        if c == '"' {
            out.extend(std::iter::repeat_n('\\', slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        out.push(c);
    }
    out.extend(std::iter::repeat_n('\\', slashes));
    out
}

impl Orders {
    pub fn open(folder: &Path) -> Self {
        let dir = folder.join("encargos");
        let _ = fs::create_dir_all(&dir);
        Self {
            dir,
            taken: Mutex::default(),
        }
    }
    fn files(&self, kind: &str) -> Vec<PathBuf> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == kind))
            .collect()
    }
    pub fn waiting(&self) -> bool {
        !self.files("json").is_empty()
    }
    /// Claims up to `room` new tasks. Returns them with those not confirmed yet.
    pub fn take(&self, room: usize) -> (Vec<Order>, bool) {
        let mut taken = self.taken.lock().unwrap();
        let before = taken.len();
        for kind in ["json", "claimed", "txt"] {
            for path in self.files(kind) {
                let old = fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age > FRESH);
                if old {
                    let _ = fs::remove_file(path);
                } else if kind == "json"
                    && taken.len() < room
                    && let Some(order) = self.claim(&path)
                {
                    taken.push(order);
                }
            }
        }
        (taken.clone(), taken.len() > before)
    }
    fn claim(&self, path: &Path) -> Option<Order> {
        let id = path.file_stem()?.to_str().filter(|s| plain_id(s))?;
        if fs::metadata(path).ok()?.len() > MAX_BYTES {
            return None;
        }
        let request: Request = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        request.check().ok()?;
        let file = path.with_extension("txt");
        // Only one window can rename it. The sender reads this as accepted.
        let claimed = path.with_extension("claimed");
        fs::rename(path, &claimed).ok()?;
        let written = fs::write(&file, argument(&request.text));
        let _ = fs::remove_file(claimed);
        written.ok()?;
        Some(Order {
            id: id.into(),
            agent: request.agent,
            folder: request.folder,
            file,
        })
    }
    pub fn opened(&self, id: &str) {
        self.taken.lock().unwrap().retain(|o| o.id != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    fn leave(orders: &Orders, name: &str, agent: &str, folder: &Path, text: &str) -> PathBuf {
        let file = orders.dir.join(name).with_extension("json");
        let body = serde_json::json!({"agent": agent, "folder": folder, "text": text});
        fs::write(&file, body.to_string()).unwrap();
        file
    }

    #[test]
    fn a_task_is_claimed_once_and_repeated_until_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        let (first, second) = (Orders::open(dir.path()), Orders::open(dir.path()));
        let file = leave(
            &first,
            ID,
            "claude",
            dir.path(),
            "Revisa la \"web\"\nde Ana",
        );
        assert!(first.waiting());
        assert_eq!(first.take(0), (vec![], false));
        assert!(file.exists());
        let (list, new) = first.take(16);
        assert!(new && !file.exists() && !first.waiting());
        assert_eq!((list.len(), list[0].agent), (1, Provider::Claude));
        assert_eq!(
            fs::read_to_string(&list[0].file).unwrap(),
            "Revisa la \\\"web\\\"\nde Ana"
        );
        assert_eq!(second.take(16), (vec![], false));
        assert_eq!(first.take(16), (list, false));
        first.opened(ID);
        assert_eq!(first.take(16), (vec![], false));
    }

    #[test]
    fn unknown_agents_folders_names_and_old_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let orders = Orders::open(dir.path());
        let missing = dir.path().join("no existe");
        for (name, agent, folder, text) in [
            (ID, "kimi", dir.path(), "Hola"),
            (ID, "cmd /c dir", dir.path(), "Hola"),
            (ID, "claude", missing.as_path(), "Hola"),
            (ID, "claude", Path::new("src"), "Hola"),
            (ID, "claude", dir.path(), " \n"),
            (ID, "claude", dir.path(), "uno\u{1b}[31m"),
            ("orden", "claude", dir.path(), "Hola"),
        ] {
            let file = leave(&orders, name, agent, folder, text);
            assert_eq!(orders.take(16), (vec![], false), "{agent} {text}");
            fs::remove_file(file).unwrap();
        }
        let file = leave(&orders, ID, "codex", dir.path(), "Hola");
        let past = std::time::SystemTime::now() - FRESH - Duration::from_secs(5);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(past)
            .unwrap();
        assert_eq!(orders.take(16), (vec![], false));
        assert!(!file.exists());
    }

    #[test]
    fn quotes_and_slashes_survive_as_one_argument() {
        assert_eq!(argument(r#"a "b" c"#), r#"a \"b\" c"#);
        assert_eq!(argument(r#"C:\x\"y""#), r#"C:\x\\\"y\""#);
        assert_eq!(argument(r"abre C:\dev\"), r"abre C:\dev\\");
    }
}
