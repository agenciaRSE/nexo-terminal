//! Remember the open tabs so the next start can bring them back. Only layout,
//! folders and conversation ids are written, never commands or their output.
use crate::router::Provider;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_PANES: usize = 16;
const MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Conversation {
    pub provider: Provider,
    pub id: String,
    /// Folder in which the client looks up the conversation, when it says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}
impl Conversation {
    // The id ends up in a command line. Accept nothing but a plain UUID.
    fn valid(&self) -> bool {
        matches!(
            self.provider,
            Provider::Claude | Provider::Codex | Provider::Antigravity
        ) && self.id.len() == 36
            && self.id.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedPane {
    pub shell: String,
    pub folder: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<Conversation>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedTab {
    pub panes: Vec<SavedPane>,
    pub active: usize,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Saved {
    pub tabs: Vec<SavedTab>,
    pub selected: usize,
}
impl Saved {
    fn check(&self) -> Result<()> {
        ensure!(
            self.tabs.iter().map(|t| t.panes.len()).sum::<usize>() <= MAX_PANES
                && self.tabs.iter().all(|t| matches!(t.panes.len(), 1 | 2)),
            "La lista de sesiones no es válida."
        );
        Ok(())
    }
    // Folders can disappear between two starts. A conversation belongs to its
    // folder, so without it only the interpreter comes back.
    fn existing(mut self) -> Self {
        let is_dir = |s: &str| Path::new(s).is_absolute() && Path::new(s).is_dir();
        for pane in self.tabs.iter_mut().flat_map(|t| &mut t.panes) {
            pane.session = pane.session.take().filter(Conversation::valid);
            if let Some(cwd) = pane.session.as_ref().and_then(|s| s.cwd.clone()) {
                pane.folder = cwd;
            }
            if !is_dir(&pane.folder) {
                pane.folder.clear();
                pane.session = None;
            }
        }
        self
    }
}

pub struct Sessions {
    file: PathBuf,
    // Held while Nexo runs. A second window must neither open the same
    // conversations again nor replace the list of the first one.
    owner: Option<File>,
}
impl Sessions {
    pub fn open(folder: &Path) -> Self {
        let owner = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join("sessions.lock"))
            .ok()
            .filter(|f| f.try_lock().is_ok());
        Self {
            file: folder.join("sessions.json"),
            owner,
        }
    }
    /// Whether this is the first window of Nexo, the one that is remembered.
    pub fn owned(&self) -> bool {
        self.owner.is_some()
    }
    pub fn load(&self) -> Option<Saved> {
        self.owner.as_ref()?;
        let mut bytes = Vec::new();
        File::open(&self.file)
            .ok()?
            .take(MAX_BYTES)
            .read_to_end(&mut bytes)
            .ok()?;
        let saved: Saved = serde_json::from_slice(&bytes).ok()?;
        saved.check().ok()?;
        Some(saved.existing())
    }
    pub fn save(&self, saved: &Saved) -> Result<()> {
        if self.owner.is_none() {
            return Ok(());
        }
        saved.check()?;
        // Replace the file in one step. A power cut keeps the previous list.
        let next = self.file.with_extension("tmp");
        let mut file = File::create(&next)?;
        file.write_all(&serde_json::to_vec(saved)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(next, &self.file)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "11111111-2222-4333-8444-555555555555";

    fn pane(folder: &Path, id: &str) -> SavedPane {
        SavedPane {
            shell: "powershell".into(),
            folder: folder.to_string_lossy().into(),
            session: Some(Conversation {
                provider: Provider::Claude,
                id: id.into(),
                cwd: None,
            }),
        }
    }
    fn one(pane: SavedPane) -> Saved {
        Saved {
            tabs: vec![SavedTab {
                panes: vec![pane],
                active: 0,
            }],
            selected: 0,
        }
    }

    #[test]
    fn the_list_survives_a_restart_and_belongs_to_the_first_window() {
        let dir = tempfile::tempdir().unwrap();
        let first = Sessions::open(dir.path());
        assert_eq!(first.load(), None);
        let saved = one(pane(dir.path(), ID));
        first.save(&saved).unwrap();
        let second = Sessions::open(dir.path());
        assert_eq!(second.load(), None);
        second.save(&Saved::default()).unwrap();
        assert_eq!(first.load(), Some(saved.clone()));
        drop((first, second));
        assert_eq!(Sessions::open(dir.path()).load(), Some(saved));
    }

    #[test]
    fn missing_folders_and_unsafe_ids_only_open_the_interpreter() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = Sessions::open(dir.path());
        for bad in ["", "x; Remove-Item *", &format!("{ID}\r")] {
            sessions.save(&one(pane(dir.path(), bad))).unwrap();
            let loaded = &sessions.load().unwrap().tabs[0].panes[0];
            assert_eq!(loaded.session, None);
            assert!(!loaded.folder.is_empty());
        }
        sessions
            .save(&one(pane(&dir.path().join("borrada"), ID)))
            .unwrap();
        let loaded = &sessions.load().unwrap().tabs[0].panes[0];
        assert_eq!((loaded.folder.as_str(), &loaded.session), ("", &None));
    }

    #[test]
    fn a_damaged_or_oversized_list_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let sessions = Sessions::open(dir.path());
        fs::write(dir.path().join("sessions.json"), b"{\"tabs\":[{").unwrap();
        assert_eq!(sessions.load(), None);
        let mut many = one(pane(dir.path(), ID));
        many.tabs = vec![many.tabs[0].clone(); MAX_PANES + 1];
        assert!(sessions.save(&many).is_err());
        many.tabs.truncate(1);
        many.tabs[0].panes.clear();
        assert!(sessions.save(&many).is_err());
    }
}
