//! Creates the folder of a new project without the Windows dialog.
use std::{fs, io::ErrorKind, path::Path, sync::Mutex};

/// The last folder created, in case the page repeats a request already served.
#[derive(Default)]
pub(crate) struct Created(Mutex<Option<(String, String)>>);

fn valid_name(name: &str) -> Result<&str, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Escribe el nombre del proyecto.");
    }
    if name.contains(|c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c)) {
        return Err(r#"El nombre no puede contener < > : " / \ | ? *"#);
    }
    if name.ends_with('.') {
        return Err("El nombre no puede acabar en punto.");
    }
    // Windows keeps these names for devices, also with an extension.
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let stem = stem.to_uppercase();
    let numbered = stem
        .strip_prefix("COM")
        .or(stem.strip_prefix("LPT"))
        .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n));
    if numbered || ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) {
        return Err("Windows reserva ese nombre. Elige otro.");
    }
    if name.encode_utf16().count() > 200 {
        return Err("El nombre es demasiado largo.");
    }
    Ok(name)
}

fn create(parent: &str, name: &str) -> Result<String, String> {
    let name = valid_name(name)?;
    let parent = Path::new(parent.trim());
    if !parent.is_absolute() {
        return Err(r"Escribe la ubicación completa, por ejemplo C:\dev.".into());
    }
    if !parent.is_dir() {
        return Err("La ubicación no existe o no está disponible.".into());
    }
    let folder = parent.join(name);
    match fs::create_dir(&folder) {
        Ok(()) => Ok(folder.to_string_lossy().into_owned()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            Err(format!("Ya existe «{name}» en esa ubicación."))
        }
        Err(e) => Err(format!("No se pudo crear la carpeta. {e}")),
    }
}

impl Created {
    fn once(&self, id: String, parent: &str, name: &str) -> Result<String, String> {
        // A location that does not answer must not hold the next request.
        if let Some((last, path)) = &*self.0.lock().unwrap()
            && *last == id
        {
            return Ok(path.clone());
        }
        let path = create(parent, name)?;
        *self.0.lock().unwrap() = Some((id, path.clone()));
        Ok(path)
    }
}

#[tauri::command]
pub(crate) async fn create_project(
    app: tauri::AppHandle,
    id: String,
    parent: String,
    name: String,
) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || app.state::<Created>().once(id, &parent, &name))
        .await
        .map_err(crate::desktop::public)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_created_once_and_never_replaces_another() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().to_str().unwrap();
        let created = Created::default();
        let name = " Diseño d'or & [2] ";
        let path = created.once("1".into(), parent, name).unwrap();
        assert_eq!(Path::new(&path), root.path().join(name.trim()));
        assert!(Path::new(&path).is_dir());
        assert_eq!(created.once("1".into(), parent, name), Ok(path));
        assert!(created.once("2".into(), parent, name).is_err());
        assert!(create(&format!(r"{parent}\falta"), "x").is_err());
        assert!(!root.path().join("falta").exists());
        assert!(create("dev", "x").is_err());
    }

    #[test]
    fn names_that_windows_changes_or_rejects_are_refused() {
        for name in [
            "", "  ", "..", r"a\b", "a/b", "C:", "a?", "a.", "con", "Nul.txt", "LPT1", "a\nb",
        ] {
            assert!(valid_name(name).is_err(), "{name}");
        }
        for name in ["Web 2.0", "consola", "COM10", ".config", "日本"] {
            assert_eq!(valid_name(name), Ok(name));
        }
    }
}
