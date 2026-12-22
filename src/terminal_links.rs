use tauri::Url;
use windows::{
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    core::{HSTRING, w},
};

// Terminal output is untrusted. Do not let Windows interpret it as a file,
// a shell command or a registered application protocol.
fn web_url(raw: &str) -> Option<Url> {
    let (scheme, rest) = raw.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || rest.starts_with('/')
        || raw.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '\\' | '"' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    (url.has_host() && url.username().is_empty() && url.password().is_none()).then_some(url)
}

#[tauri::command]
pub(crate) fn open_terminal_link(window: tauri::Window, url: String) -> Result<(), &'static str> {
    let url = web_url(&url)
        .ok_or("Solo se pueden abrir enlaces HTTP o HTTPS válidos sin credenciales.")?;
    let owner = window
        .hwnd()
        .map_err(|_| "La ventana ya no está disponible.")?;
    let target = HSTRING::from(url.as_str());
    // SAFETY: the owner belongs to this WebView and the URL lives through the
    // call. Pass only the parsed URL, with no executable arguments or shell.
    let result =
        unsafe { ShellExecuteW(Some(owner), w!("open"), &target, None, None, SW_SHOWNORMAL) };
    if result.0 as isize <= 32 {
        return Err("No se pudo abrir el enlace en el navegador predeterminado.");
    }
    Ok(())
}

/// Opens a folder in the Explorer or a page in the browser. The caller resolves
/// the path inside the library of comparisons.
pub(crate) fn open_path(window: &tauri::Window, path: &std::path::Path) -> anyhow::Result<()> {
    let owner = window.hwnd()?;
    let target = HSTRING::from(path.as_os_str());
    // SAFETY: the owner belongs to this WebView and the path lives through the
    // call. Only folders and web pages reach this point.
    let result =
        unsafe { ShellExecuteW(Some(owner), w!("open"), &target, None, None, SW_SHOWNORMAL) };
    anyhow::ensure!(result.0 as isize > 32, "Windows no pudo abrirlo.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_login_parameters_and_local_links() {
        for raw in [
            "https://example.test/authorize?next=a%2Fb%3Fc&state=b+c&state=2#return",
            "http://localhost:8765/login?app=test&next=%2Fdocs#done",
            "http://[::1]:8080/",
        ] {
            assert_eq!(web_url(raw).unwrap().as_str(), raw);
        }
        assert_eq!(
            web_url("HTTPS://EXAMPLE.TEST").unwrap().as_str(),
            "https://example.test/"
        );
    }

    #[test]
    fn rejects_non_web_targets_and_ambiguous_addresses() {
        for raw in [
            "file:///C:/test.txt",
            r"C:\test.txt",
            r"\\server\share",
            "shell:Downloads",
            "javascript:alert(1)",
            "data:text/html,test",
            "mailto:hello@example.test",
            "https:example.test",
            "https:///example.test",
            "https://",
            "https://example.test:99999/",
            "https://name:password@example.test/",
            "https://example.test@other.test/",
            "https://example.test/\0ignored",
            "https://example.test/\nnext",
            "https://example.test/one two",
            "https://example.test/\"",
            "https://example.test/\u{202e}txt",
            r"https://example.test\@other.test/",
        ] {
            assert!(web_url(raw).is_none(), "{raw:?}");
        }
    }
}
