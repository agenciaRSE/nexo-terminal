use std::path::{Component, Path, Prefix};
use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST,
            FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
            SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
        },
    },
    core::{HRESULT, HSTRING, w},
};

// The prompt can be written by any program in the PTY. Never ask the Windows
// shell to resolve arbitrary parsing names or UNC addresses from its output.
fn initial_folder<'a>(current: &'a Path, home: &'a Path) -> &'a Path {
    if let Some(Component::Prefix(prefix)) = current.components().next()
        && matches!(prefix.kind(), Prefix::Disk(_))
        && current.is_absolute()
        && current.is_dir()
    {
        current
    } else {
        home
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balanced with the successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() }
    }
}

fn choose(owner: HWND, initial: &Path, here: bool) -> windows::core::Result<Option<String>> {
    // SAFETY: all COM objects live on this worker and drop before the apartment.
    // The parent handle comes from the invoking Tauri window, never from JS.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apartment = Apartment;
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST
                | FOS_NOCHANGEDIR
                | FOS_DONTADDTORECENT,
        )?;
        let (title, action) = if here {
            (
                w!("Cambiar la carpeta de esta pestaña"),
                w!("Cambiar carpeta"),
            )
        } else {
            (
                w!("Abrir carpeta en una pestaña nueva"),
                w!("Abrir en Terminal"),
            )
        };
        dialog.SetTitle(title)?;
        dialog.SetOkButtonLabel(action)?;
        // A removable drive can disappear between the directory check and Show.
        let path = HSTRING::from(initial.as_os_str());
        if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&path, None) {
            let _ = dialog.SetFolder(&folder);
        }
        if let Err(error) = dialog.Show(Some(owner)) {
            if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                return Ok(None);
            }
            return Err(error);
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let folder = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(Some(folder?))
    }
}

#[tauri::command]
pub(crate) async fn pick_folder(
    window: tauri::Window,
    current: String,
    here: bool,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let owner = window
            .hwnd()
            .map_err(|_| "La ventana ya no está disponible.")?;
        let home = crate::paths::home();
        let initial = initial_folder(Path::new(&current), &home);
        let folder = choose(owner, initial, here)
            .map_err(|error| format!("No se pudo elegir la carpeta. {error}"))?;
        if let Some(ref path) = folder
            && !Path::new(path).is_dir()
        {
            return Err("La carpeta elegida ya no está disponible.".into());
        }
        Ok(folder)
    })
    .await
    .map_err(|_| "No se pudo abrir el selector de carpetas.")?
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
    use std::fs;

    #[test]
    fn current_directory_is_a_literal_path_and_can_disappear() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("Diseño de pruebas & García [2]");
        fs::create_dir(&folder).unwrap();
        assert_eq!(initial_folder(&folder, home.path()), folder);
        fs::remove_dir(&folder).unwrap();
        assert_eq!(initial_folder(&folder, home.path()), home.path());
        let file = home.path().join("archivo.txt");
        fs::write(&file, "").unwrap();
        assert_eq!(initial_folder(&file, home.path()), home.path());
    }

    #[test]
    fn terminal_output_is_not_interpreted_as_a_shell_or_network_location() {
        let home = tempfile::tempdir().unwrap();
        for path in [
            "",
            "~",
            r"..\trabajo",
            r"HKCU:\Software",
            r"shell:Downloads",
            r"\\servidor\equipo",
            r"\\?\UNC\servidor\equipo",
            r"\\.\pipe\demo",
            "https://example.invalid",
        ] {
            assert_eq!(initial_folder(Path::new(path), home.path()), home.path());
        }
    }
}
