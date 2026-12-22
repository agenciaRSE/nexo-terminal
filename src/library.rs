//! Comparisons are saved as they finish, each one in its own folder under
//! Documents. The page names comparisons, never paths.
use crate::projects::{ProjectFile, slug, write_files};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const SLOTS: usize = 8;
const LETTERS: &[u8; SLOTS] = b"ABCDEFGH";
const MAX_VIEW: usize = 8 * 1024 * 1024;
const TASK: &str = "comparacion.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub prompt: String,
    pub context: String,
    pub shell: String,
    pub output: String,
    /// Milliseconds since 1970.
    pub created: i64,
    #[serde(default)]
    pub favorite: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    label: String,
    report: String,
    files: Vec<ProjectFile>,
    /// What the page needs to show this version again.
    view: Value,
}
#[derive(Serialize, Deserialize)]
struct Stored {
    label: String,
    view: Value,
}
#[derive(Debug, Serialize)]
pub struct Entry {
    id: String,
    title: String,
    created: i64,
    versions: Vec<String>,
}
#[derive(Serialize)]
pub struct Loaded {
    path: String,
    task: Task,
    versions: Vec<Option<Value>>,
}

pub struct Library {
    root: PathBuf,
    writing: Mutex<()>,
}
impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            writing: Mutex::default(),
        }
    }
    fn folder(&self, id: &str) -> Result<PathBuf> {
        ensure!(
            (8..=80).contains(&id.len())
                && id.starts_with(|c: char| c.is_ascii_digit())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "La comparación no es válida."
        );
        Ok(self.root.join(id))
    }
    pub fn begin(&self, id: &str, task: &Task) -> Result<String> {
        let dir = self.folder(id)?;
        let _guard = self.writing.lock().unwrap();
        fs::create_dir_all(&dir).context("No se pudo crear la carpeta en Documentos.")?;
        replace(&dir.join(TASK), &serde_json::to_vec_pretty(task)?)?;
        Ok(dir.to_string_lossy().into_owned())
    }
    pub fn put(&self, id: &str, slot: usize, version: &Version) -> Result<()> {
        let dir = self.folder(id)?;
        let letter = letter(slot)?;
        let view = serde_json::to_vec(&Stored {
            label: version.label.clone(),
            view: version.view.clone(),
        })?;
        ensure!(
            view.len() <= MAX_VIEW && version.report.len() <= MAX_VIEW,
            "El resultado es demasiado grande para guardarlo."
        );
        let _guard = self.writing.lock().unwrap();
        ensure!(dir.join(TASK).is_file(), "La comparación ya no existe.");
        // Prepare everything first. A rejected file keeps the previous version.
        let staged = tempfile::Builder::new()
            .prefix(".nueva-")
            .tempdir_in(&dir)?;
        if !version.files.is_empty() {
            write_files(staged.path(), &version.files)?;
        }
        let report = dir.join(format!("{letter}.md"));
        // A retry can receive less than the attempt it replaces.
        if let Ok(old) = fs::read(&report)
            && old != version.report.as_bytes()
        {
            replace(&dir.join(format!("{letter}-anterior.md")), &old)?;
        }
        for old in versions(&dir, letter) {
            fs::remove_dir_all(old)
                .context("No se pudo sustituir la versión. Cierra los programas que la usen.")?;
        }
        if !version.files.is_empty() {
            let target = dir.join(format!("{letter}-{}", slug(&version.label)));
            fs::rename(staged.keep(), target)?;
        }
        replace(&report, version.report.as_bytes())?;
        replace(&dir.join(format!("{letter}.json")), &view)
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let Ok(folders) = fs::read_dir(&self.root) else {
            return Ok(Vec::new());
        };
        let mut entries = folders
            .flatten()
            .filter_map(|folder| {
                let id = folder.file_name().into_string().ok()?;
                let dir = self.folder(&id).ok()?;
                let task = task(&dir).ok()?;
                let versions = (0..SLOTS)
                    .filter_map(|slot| Some(stored(&dir, slot)?.label))
                    .collect();
                Some(Entry {
                    id,
                    title: task.prompt.chars().take(200).collect(),
                    created: task.created,
                    versions,
                })
            })
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.created));
        Ok(entries)
    }
    pub fn load(&self, id: &str) -> Result<Loaded> {
        let dir = self.folder(id)?;
        Ok(Loaded {
            path: dir.to_string_lossy().into_owned(),
            task: task(&dir)?,
            versions: (0..SLOTS)
                .map(|slot| stored(&dir, slot).map(|s| s.view))
                .collect(),
        })
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.folder(id)?;
        let _guard = self.writing.lock().unwrap();
        if !dir.exists() {
            return Ok(());
        }
        ensure!(dir.join(TASK).is_file(), "La carpeta no es de Nexo.");
        fs::remove_dir_all(dir).context("No se pudo borrar. Cierra los programas que la usen.")
    }
    /// The folder of a comparison or of one version, or a page inside it.
    pub fn locate(&self, id: &str, slot: Option<usize>, page: Option<&str>) -> Result<PathBuf> {
        let dir = self.folder(id)?;
        let mut path = match slot {
            Some(slot) => versions(&dir, letter(slot)?).next().unwrap_or(dir),
            None => dir,
        };
        if let Some(page) = page {
            let extension = page.rsplit('.').next().unwrap_or_default();
            ensure!(
                ["html", "htm", "svg"].contains(&extension.to_ascii_lowercase().as_str())
                    && !page.contains(['\\', ':'])
                    && page.split('/').all(|part| !matches!(part, "" | "." | "..")),
                "Solo se pueden abrir páginas web."
            );
            path.extend(page.split('/'));
        }
        ensure!(path.exists(), "El archivo ya no está en su carpeta.");
        Ok(path)
    }
}

fn letter(slot: usize) -> Result<char> {
    let letter = LETTERS.get(slot).context("La sesión no es válida.")?;
    Ok(char::from(*letter))
}
fn versions(dir: &Path, letter: char) -> impl Iterator<Item = PathBuf> + use<> {
    let prefix = format!("{letter}-");
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |entry| {
            entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry.file_name().to_string_lossy().starts_with(&prefix)
        })
        .map(|entry| entry.path())
}
fn task(dir: &Path) -> Result<Task> {
    let bytes = fs::read(dir.join(TASK)).context("La comparación ya no está en su carpeta.")?;
    Ok(serde_json::from_slice(&bytes)?)
}
fn stored(dir: &Path, slot: usize) -> Option<Stored> {
    let file = dir.join(format!("{}.json", letter(slot).ok()?));
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}
// Replace in one step. A power cut keeps the previous file.
fn replace(target: &Path, bytes: &[u8]) -> Result<()> {
    let next = target.with_extension("tmp");
    let mut file = File::create(&next)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(next, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const ID: &str = "2026-12-22-214500-prueba-ab12";

    fn task(prompt: &str, created: i64) -> Task {
        Task {
            prompt: prompt.into(),
            context: String::new(),
            shell: "PowerShell".into(),
            output: "project".into(),
            created,
            favorite: None,
        }
    }
    fn version(label: &str, path: &str, text: &str) -> Version {
        serde_json::from_value(json!({
            "label": label, "report": text, "view": {"text": text},
            "files": if path.is_empty() { json!([]) } else { json!([{"path": path, "content": text}]) }
        }))
        .unwrap()
    }

    #[test]
    fn versions_survive_a_restart_and_a_repeated_or_rejected_write() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::new(temp.path().join("Nexo"));
        assert!(library.list().unwrap().is_empty());
        assert!(library.put(ID, 0, &version("a", "", "x")).is_err());
        let dir = PathBuf::from(library.begin(ID, &task("Una web", 5)).unwrap());
        for _ in 0..2 {
            library
                .put(ID, 0, &version("claude/opus", "css/a.css", "uno"))
                .unwrap();
        }
        assert!(!dir.join("A-anterior.md").exists());
        assert!(library.put(ID, 0, &version("x", "../fuera", "no")).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("A-claude-opus/css/a.css")).unwrap(),
            "uno"
        );
        // Another model takes the place, and the text it replaces is kept.
        library
            .put(ID, 0, &version("kimi", "index.html", "dos"))
            .unwrap();
        library.put(ID, 7, &version("otra", "", "solo")).unwrap();
        assert!(!dir.join("A-claude-opus").exists());
        assert_eq!(
            fs::read_to_string(dir.join("A-anterior.md")).unwrap(),
            "uno"
        );
        let again = Library::new(temp.path().join("Nexo"));
        again
            .begin("2026-12-23-000000-b-cd34", &task("Más nueva", 9))
            .unwrap();
        let list = again.list().unwrap();
        assert_eq!(list[0].title, "Más nueva");
        assert_eq!(list[1].versions, ["kimi", "otra"]);
        let loaded = again.load(ID).unwrap();
        assert_eq!(loaded.versions[0].as_ref().unwrap()["text"], "dos");
        assert!(loaded.versions[1].is_none() && loaded.versions[7].is_some());
        assert!(!fs::read_dir(&dir).unwrap().flatten().any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with('.') || name.ends_with(".tmp")
        }));
    }

    #[test]
    fn names_and_pages_cannot_leave_the_library() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::new(temp.path().join("Nexo"));
        library.begin(ID, &task("Una web", 5)).unwrap();
        library
            .put(ID, 1, &version("kimi", "index.html", "hola"))
            .unwrap();
        for bad in ["", "..", "20261222/../..", "C:20261222", "20261222.txt"] {
            assert!(library.begin(bad, &task("x", 1)).is_err(), "{bad}");
            assert!(library.delete(bad).is_err(), "{bad}");
        }
        assert!(library.put(ID, SLOTS, &version("x", "", "x")).is_err());
        let page = library.locate(ID, Some(1), Some("index.html")).unwrap();
        assert!(page.ends_with("B-kimi/index.html"));
        assert!(library.locate(ID, Some(0), None).unwrap().ends_with(ID));
        for bad in [
            "../../x.html",
            "run.bat",
            "C:/x.html",
            r"..\x.html",
            "falta.html",
        ] {
            assert!(library.locate(ID, Some(1), Some(bad)).is_err(), "{bad}");
        }
        library.delete(ID).unwrap();
        library.delete(ID).unwrap();
        assert!(library.list().unwrap().is_empty());
    }
}
