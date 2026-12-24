//! The folders of a location, read from the disk. The Windows dialog also asks
//! the extensions of other programs, and one that does not answer freezes it.
use serde::Serialize;
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Component, Path, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, GetLogicalDrives,
};

const MAX: usize = 5000;

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Listing {
    /// Empty for the list of drives.
    path: String,
    parent: Option<String>,
    folders: Vec<String>,
}

fn drives() -> Listing {
    // SAFETY: no arguments. It does not touch the drives.
    let mask = unsafe { GetLogicalDrives() };
    Listing {
        path: String::new(),
        parent: None,
        folders: (0..26u8)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| format!("{}:\\", char::from(b'A' + i)))
            .collect(),
    }
}

fn list(path: &str) -> Result<Listing, String> {
    let path = path.trim();
    if path.is_empty() {
        return Ok(drives());
    }
    let folder = Path::new(path);
    let known = matches!(folder.components().next(), Some(Component::Prefix(p))
        if matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(..)));
    if !known || !folder.is_absolute() {
        return Err(r"Escribe la ruta completa, por ejemplo C:\dev.".into());
    }
    // It also removes a final separator and the «.» in the middle.
    let folder: std::path::PathBuf = folder.components().collect();
    let entries = fs::read_dir(&folder).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "No se encuentra esa carpeta.".to_string(),
        std::io::ErrorKind::PermissionDenied => "No tienes permiso para abrir esa carpeta.".into(),
        _ => format!("No se pudo abrir la carpeta. {e}"),
    })?;
    let mut folders: Vec<String> = entries
        .flatten()
        .filter(|entry| {
            let Ok(meta) = entry.metadata() else {
                return false;
            };
            meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) == 0
                // A link to a folder has to be followed to know it.
                && (meta.is_dir() || meta.is_symlink() && entry.path().is_dir())
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .take(MAX)
        .collect();
    folders.sort_by_cached_key(|name| name.to_lowercase());
    Ok(Listing {
        parent: Some(
            folder
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
        path: folder.to_string_lossy().into_owned(),
        folders,
    })
}

#[tauri::command]
pub(crate) async fn list_folders(path: String) -> Result<Listing, String> {
    tauri::async_runtime::spawn_blocking(move || list(&path))
        .await
        .map_err(crate::desktop::public)?
}

// Asked only for the entry that the user has chosen, because a network folder
// may take a while to answer.
#[tauri::command]
pub(crate) async fn folder_exists(path: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        let path = Path::new(&path);
        path.is_absolute() && path.is_dir()
    })
    .await
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_folders_are_listed_and_the_parent_leads_to_the_drives() {
        let root = tempfile::tempdir().unwrap();
        for name in ["beta [2]", "Alfa", "ñu d'or"] {
            fs::create_dir(root.path().join(name)).unwrap();
        }
        fs::write(root.path().join("archivo.txt"), "").unwrap();
        let path = root.path().to_str().unwrap();
        let found = list(&format!(" {path}\\ ")).unwrap();
        assert_eq!(found.folders, ["Alfa", "beta [2]", "ñu d'or"]);
        assert_eq!(found.path, path);
        assert_eq!(
            found.parent.as_deref(),
            root.path().parent().unwrap().to_str()
        );
        let drive = list(r"C:\").unwrap();
        assert_eq!(
            (drive.path.as_str(), drive.parent.as_deref()),
            (r"C:\", Some(""))
        );
        let drives = list("").unwrap();
        assert!(drives.parent.is_none() && drives.folders.contains(&r"C:\".to_string()));
    }

    #[test]
    fn relative_and_device_paths_are_refused() {
        for path in [
            "dev",
            r"..\x",
            "C:",
            r"\\.\pipe\x",
            r"\\?\C:\",
            "HKLM:\\SOFTWARE",
            r"C:\no-existe-nexo",
        ] {
            assert!(list(path).is_err(), "{path}");
        }
    }
}
