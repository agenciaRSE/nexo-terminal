//! The Windows folder dialog, in a process of its own. It loads the shell
//! extensions of other programs, and one of them can leave it without answering
//! clicks. Without an owner window it cannot block Nexo, and it can be ended.
use std::{
    env,
    io::{Read, Write},
    path::{Component, Path, Prefix},
    process::Stdio,
    sync::{Arc, Mutex},
};
use tokio::sync::{Notify, OnceCell};
use windows::{
    Win32::{
        Foundation::ERROR_CANCELLED,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST,
            FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
            SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::AllowSetForegroundWindow,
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

fn choose(initial: &Path, here: bool) -> windows::core::Result<Option<String>> {
    // SAFETY: all COM objects live on this thread and drop before the apartment.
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
        if let Err(error) = dialog.Show(None) {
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

const PICK: &str = "--pick-folder";
type Answer = Result<Option<String>, String>;

/// Runs instead of Nexo when it has been started only to show the dialog.
pub(crate) fn serve() -> bool {
    let mut args = env::args_os().skip(1);
    if args.next().is_none_or(|a| a != PICK) {
        return false;
    }
    let here = args.next().is_some_and(|a| a == "here");
    let current = args.next().unwrap_or_default();
    // The input closes when Nexo ends, and the dialog must not outlive it.
    std::thread::spawn(|| {
        let _ = std::io::stdin().read(&mut [0]);
        std::process::exit(0);
    });
    // SAFETY: called before this process creates any window.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let home = crate::paths::home();
    let answer: Answer = choose(initial_folder(Path::new(&current), &home), here)
        .map_err(|error| format!("No se pudo elegir la carpeta. {error}"));
    if let Ok(text) = serde_json::to_vec(&answer) {
        let _ = std::io::stdout().write_all(&text);
    }
    true
}

async fn ask(current: &str, here: bool) -> Answer {
    let failed = |_| "No se pudo abrir el selector de carpetas.".to_string();
    let mut child = tokio::process::Command::new(env::current_exe().map_err(failed)?)
        .args([PICK, if here { "here" } else { "new" }, current])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(failed)?;
    // Waiting for the output would close it, and the dialog with it.
    let _input = child.stdin.take();
    if let Some(pid) = child.id() {
        // SAFETY: only lets the new process come to the front.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    let output = child.wait_with_output().await.map_err(failed)?;
    let folder = serde_json::from_slice::<Answer>(&output.stdout)
        .map_err(|_| "El selector de Windows se ha cerrado sin responder.")??;
    let Some(path) = folder else { return Ok(None) };
    if !folder_exists(path.clone()).await {
        return Err("La carpeta elegida ya no está disponible.".into());
    }
    Ok(Some(path))
}

#[derive(Default)]
struct Run {
    id: String,
    answer: OnceCell<Answer>,
    stop: Notify,
}
/// The dialog in use. A repeated request waits for the same answer.
#[derive(Default)]
pub(crate) struct Picker(Mutex<Arc<Run>>);
impl Picker {
    fn run(&self, id: String) -> Arc<Run> {
        let mut run = self.0.lock().unwrap();
        if run.id != id {
            run.stop.notify_one();
            *run = Arc::new(Run {
                id,
                ..Run::default()
            });
        }
        run.clone()
    }
    fn cancel(&self, id: &str) {
        let run = self.0.lock().unwrap();
        if run.id == id {
            run.stop.notify_one();
        }
    }
}
impl Run {
    // Dropping the question ends the process, even if it does not answer.
    async fn answer(&self, question: impl Future<Output = Answer>) -> Answer {
        self.answer
            .get_or_init(|| async {
                tokio::select! {
                    answer = question => answer,
                    () = self.stop.notified() => Ok(None),
                }
            })
            .await
            .clone()
    }
}

#[tauri::command]
pub(crate) async fn pick_folder(
    picker: tauri::State<'_, Picker>,
    id: String,
    current: String,
    here: bool,
) -> Answer {
    let run = picker.run(id);
    run.answer(ask(&current, here)).await
}

#[tauri::command]
pub(crate) fn cancel_folder(picker: tauri::State<'_, Picker>, id: String) {
    picker.cancel(&id);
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

    #[tokio::test]
    async fn a_dialog_that_never_answers_can_be_cancelled_and_opened_again() {
        let picker = Picker::default();
        let stuck = picker.run("a".into());
        picker.cancel("otro");
        picker.cancel("a");
        assert_eq!(stuck.answer(std::future::pending()).await, Ok(None));
        let next = picker.run("b".into());
        let chosen = Ok(Some(r"C:\dev".to_string()));
        assert_eq!(next.answer(async { chosen.clone() }).await, chosen);
        // The same request again gets the first answer, without another dialog.
        let again = picker.run("b".into());
        assert_eq!(again.answer(std::future::pending()).await, chosen);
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
