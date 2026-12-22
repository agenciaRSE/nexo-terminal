//! Windows notifications for agents that finish or wait while the user works in
//! another window. Titles come from a terminal, so they are always escaped.
use crate::desktop::public;
use std::{collections::HashMap, path::Path, sync::Mutex};
use tauri::{Emitter, Manager, UserAttentionType, WebviewWindow};
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{ToastNotification, ToastNotificationManager},
    Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW},
    core::{HSTRING, Result},
};

const APP: &str = "com.agenciarse.nexo";

// Windows raises Activated only while the notification object is alive.
#[derive(Default)]
pub(crate) struct Alerts(Mutex<HashMap<u32, ToastNotification>>);

// Pane numbers repeat in every window, so each process has its own group.
fn group() -> HSTRING {
    HSTRING::from(std::process::id().to_string())
}

// A portable program has no installer to declare its name and icon.
fn register(icon: &Path) -> Result<()> {
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP}"));
    let icon = icon.to_string_lossy();
    for (name, value) in [("DisplayName", "Nexo Terminal"), ("IconUri", &*icon)] {
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: the buffer is NUL terminated and outlives the call, which
        // receives its exact size in bytes.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &HSTRING::from(name),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
            .ok()?
        }
    }
    Ok(())
}

fn escape(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars().take(160).filter(|c| !c.is_control()) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Not valid in XML 1.0, one of them would discard the notification.
            '\u{fffe}' | '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

fn toast(pane: u32, heading: &str, title: &str, waiting: bool) -> Result<ToastNotification> {
    // A question stays longer and sounds. A finished turn is silent.
    let (duration, silent) = if waiting {
        ("long", "")
    } else {
        ("short", r#"<audio silent="true"/>"#)
    };
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        r#"<toast duration="{duration}"><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{silent}</toast>"#,
        escape(heading),
        escape(title)
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    toast.SetTag(&HSTRING::from(pane.to_string()))?;
    toast.SetGroup(&group())?;
    Ok(toast)
}

#[tauri::command]
pub(crate) async fn agent_alert(
    window: WebviewWindow,
    alerts: tauri::State<'_, Alerts>,
    pane: u32,
    heading: String,
    title: String,
    waiting: bool,
    toast: bool,
) -> std::result::Result<(), String> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("NEXO_QA_HOME") {
        // Tests must never show anything on the desktop in use.
        use std::io::Write;
        let row = serde_json::json!({"pane":pane,"heading":heading,"title":title,"waiting":waiting,"toast":toast});
        return std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(Path::new(&dir).join("alerts.jsonl"))
            .and_then(|mut f| writeln!(f, "{row}"))
            .map_err(public);
    }
    let _ = window.request_user_attention(Some(if waiting {
        UserAttentionType::Critical
    } else {
        UserAttentionType::Informational
    }));
    if !toast {
        return Ok(());
    }
    let icon = window
        .path()
        .app_local_data_dir()
        .map_err(public)?
        .join("nexo.png");
    if !icon.is_file() {
        std::fs::write(&icon, include_bytes!("../icons/icon.png")).map_err(public)?;
    }
    register(&icon).map_err(public)?;
    let notice = self::toast(pane, &heading, &title, waiting).map_err(public)?;
    notice
        .Activated(&TypedEventHandler::new(move |_, _| {
            let _ = window.unminimize();
            let _ = window.set_focus();
            let _ = window.emit("focus-pane", pane);
            Ok(())
        }))
        .map_err(public)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP))
        .and_then(|n| n.Show(&notice))
        .map_err(public)?;
    alerts.0.lock().map_err(public)?.insert(pane, notice);
    Ok(())
}

#[tauri::command]
pub(crate) async fn dismiss_alert(
    alerts: tauri::State<'_, Alerts>,
    pane: u32,
) -> std::result::Result<(), String> {
    if alerts.0.lock().map_err(public)?.remove(&pane).is_some() {
        // It fails if the user has already removed it.
        let _ = ToastNotificationManager::History().and_then(|h| {
            h.RemoveGroupedTagWithId(
                &HSTRING::from(pane.to_string()),
                &group(),
                &HSTRING::from(APP),
            )
        });
    }
    Ok(())
}

// A notification that outlives its session could not open anything.
pub(crate) fn clear(alerts: &Alerts) {
    if alerts.0.lock().is_ok_and(|mut a| {
        let used = !a.is_empty();
        a.clear();
        used
    }) {
        let _ = ToastNotificationManager::History()
            .and_then(|h| h.RemoveGroupWithId(&group(), &HSTRING::from(APP)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_titles_cannot_add_markup_to_a_notification() {
        let title = "</text><action content=\"x\"/>&\u{1b}\u{ffff} ñ";
        let notice = toast(3, "Codex espera tu respuesta", title, true).unwrap();
        let xml = notice.Content().unwrap();
        let count = |tag: &str| {
            let list = xml.GetElementsByTagName(&HSTRING::from(tag)).unwrap();
            list.Length().unwrap()
        };
        assert_eq!((count("text"), count("action"), count("audio")), (2, 0, 0));
        let texts = xml.GetElementsByTagName(&HSTRING::from("text")).unwrap();
        assert_eq!(
            texts.Item(1).unwrap().InnerText().unwrap().to_string(),
            "</text><action content=\"x\"/>& ñ"
        );
    }

    #[test]
    #[ignore = "registers Nexo in the user profile and briefly adds a hidden notification"]
    fn windows_accepts_the_portable_identity() {
        let icon = std::env::temp_dir().join("nexo.png");
        register(&icon).unwrap();
        let app = HSTRING::from(APP);
        let notice = toast(9, "Prueba", "Aviso oculto", false).unwrap();
        notice.SetSuppressPopup(true).unwrap();
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&app).unwrap();
        notifier.Show(&notice).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let history = ToastNotificationManager::History().unwrap();
        let mine = |n: &ToastNotification| n.Group().is_ok_and(|g| g == group());
        let found = history
            .GetHistoryWithId(&app)
            .unwrap()
            .into_iter()
            .filter(mine)
            .count();
        history.RemoveGroupWithId(&group(), &app).unwrap();
        assert_eq!(found, 1);
    }
}
