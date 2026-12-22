//! Optional local DeskWidgets delivery. Never pass requests, results, commands,
//! paths, or raw OSC titles to the receiver. An absent widget is a no-op.
use crate::{
    analytics::{Status, now_ms},
    router::{Agent, Provider},
};
use serde::Serialize;

#[derive(Serialize)]
struct Notice<'a> {
    kind: &'static str,
    id: &'a str,
    title: &'a str,
    role: Agent,
    provider: Provider,
    slot: u32,
    state: Status,
    at: i64,
}

pub(crate) fn integrated(
    slot: Option<u32>,
    id: u32,
    role: Agent,
    provider: Provider,
    state: Status,
) {
    send(&Notice {
        kind: if slot.is_some() {
            "compare"
        } else {
            "assistant"
        },
        id: &id.to_string(),
        title: "",
        role,
        provider,
        slot: slot.unwrap_or_default(),
        state,
        at: now_ms(),
    });
}

#[cfg(windows)]
pub(crate) fn terminal(
    id: &str,
    title: &str,
    pane: u32,
    provider: Provider,
    state: Status,
    at: i64,
) -> bool {
    send(&Notice {
        kind: "terminal",
        id,
        title: &title.chars().take(160).collect::<String>(),
        role: Agent::Shell,
        provider,
        slot: pane,
        state,
        at,
    })
}

// True only when the widget accepted the notice and will show it itself.
#[cfg(windows)]
fn send(notice: &Notice<'_>) -> bool {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        System::DataExchange::COPYDATASTRUCT,
        UI::WindowsAndMessaging::{
            FindWindowExW, HWND_MESSAGE, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
        },
    };

    let name = "DeskWidgets.Nexo.v1";
    #[cfg(debug_assertions)]
    let name = if std::env::var_os("NEXO_QA_HOME").is_some() {
        "DeskWidgets.Nexo.v1.Test"
    } else {
        name
    };
    let name = name.encode_utf16().chain([0]).collect::<Vec<_>>();
    // SAFETY: name is NUL terminated. This looks only for a message-only
    // window in the current interactive desktop.
    let target = unsafe { FindWindowExW(HWND_MESSAGE, null_mut(), null(), name.as_ptr()) };
    if target.is_null() {
        return false;
    }
    let Ok(data) = serde_json::to_vec(notice) else {
        return false;
    };
    if data.len() > 2048 {
        return false;
    }
    let packet = COPYDATASTRUCT {
        dwData: 0x4e584f31, // NXO1
        cbData: data.len() as u32,
        lpData: data.as_ptr().cast_mut().cast(),
    };
    let mut accepted = 0;
    // SAFETY: WM_COPYDATA copies the bytes for synchronous delivery. Both the
    // descriptor and the JSON buffer live through the bounded send.
    unsafe {
        SendMessageTimeoutW(
            target,
            WM_COPYDATA,
            0,
            (&raw const packet) as isize,
            SMTO_ABORTIFHUNG,
            200,
            &raw mut accepted,
        ) != 0
            && accepted == 1
    }
}

#[cfg(not(windows))]
fn send(_notice: &Notice<'_>) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_status_and_labels_cross_the_widget_boundary() {
        let n = Notice {
            kind: "compare",
            id: "7",
            title: "",
            role: Agent::Code,
            provider: Provider::Codex,
            state: Status::Ok,
            slot: 1,
            at: 1,
        };
        assert_eq!(
            serde_json::to_value(n).unwrap(),
            serde_json::json!({
                "kind":"compare","id":"7","title":"","role":"code","provider":"codex","slot":1,"state":"ok","at":1
            })
        );
    }
}
