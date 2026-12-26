//! Serves the pages written by the models to a frame in Comparar. They are
//! untrusted: each session has its own host, an opaque origin and a policy that
//! keeps it away from Nexo, its commands and the rest of the computer.
use crate::{
    library::SLOTS,
    projects::{LIMIT, ProjectFile},
};
use anyhow::{Context, Result, ensure};
use std::sync::Mutex;
use tauri::http::{Response, Uri};

pub const SCHEME: &str = "nexo-preview";

// An opaque origin has no storage. Give the page a temporary one, or anything
// that remembers a preference would stop at its first line.
const STORAGE: &str = "<script>(()=>{const make=()=>{const m=new Map,api={getItem:k=>m.get(String(k))??null,setItem:(k,v)=>{m.set(String(k),String(v))},removeItem:k=>{m.delete(String(k))},clear:()=>m.clear(),key:i=>[...m.keys()][i]??null};return new Proxy(api,{get:(t,k)=>k==='length'?m.size:t[k]??m.get(k),set:(t,k,v)=>{m.set(String(k),String(v));return true},deleteProperty:(t,k)=>{m.delete(k);return true}})};for(const k of ['localStorage','sessionStorage'])Object.defineProperty(window,k,{value:make(),configurable:true});let jar=new Map;Object.defineProperty(document,'cookie',{configurable:true,get:()=>[...jar].map(p=>p.join('=')).join('; '),set:s=>{const [k,...v]=String(s).split(';')[0].split('=');jar.set(k.trim(),v.join('='))}})})()</script>";

#[derive(Default)]
pub struct Previews(Mutex<[Vec<ProjectFile>; SLOTS]>);
impl Previews {
    pub fn set(&self, slot: usize, files: Vec<ProjectFile>) -> Result<()> {
        ensure!(
            files.iter().map(|f| f.content.len()).sum::<usize>() <= LIMIT,
            "El proyecto es demasiado grande para mostrarlo."
        );
        *self
            .0
            .lock()
            .unwrap()
            .get_mut(slot)
            .context("La sesión no es válida.")? = files;
        Ok(())
    }
    /// Addresses look like `nexo-preview://a.localhost/css/site.css`.
    pub fn answer(&self, uri: &Uri) -> Response<Vec<u8>> {
        self.find(uri).unwrap_or_else(missing)
    }
    fn find(&self, uri: &Uri) -> Option<Response<Vec<u8>>> {
        let letter = uri.host()?.strip_suffix(".localhost")?;
        let slot = match letter.as_bytes() {
            [c @ b'a'..=b'h'] => usize::from(c - b'a'),
            _ => return None,
        };
        let mut path = decode(uri.path().trim_start_matches('/'))?;
        if path.is_empty() || path.ends_with('/') {
            path.push_str("index.html");
        }
        let previews = self.0.lock().unwrap();
        let file = previews[slot]
            .iter()
            .find(|f| f.path.eq_ignore_ascii_case(&path))?;
        let kind = mime(&path);
        let body = if kind.starts_with("text/html") {
            with_storage(&file.content)
        } else {
            file.content.clone()
        };
        Some(respond(
            200,
            kind,
            &format!("http://{SCHEME}.{letter}.localhost"),
            body,
        ))
    }
}

pub fn missing() -> Response<Vec<u8>> {
    let page = crate::lang::pick(
        "<!doctype html><meta charset=utf-8><body style=\"font:16px system-ui;padding:2rem;background:#fff;color:#222\">Esta página no está incluida en la entrega.",
        "<!doctype html><meta charset=utf-8><body style=\"font:16px system-ui;padding:2rem;background:#fff;color:#222\">This page is not included in the result.",
    );
    respond(404, "text/html; charset=utf-8", "'none'", page.into())
}

fn respond(status: u16, kind: &str, own: &str, body: String) -> Response<Vec<u8>> {
    // Without http: in connect-src the page cannot reach the internal commands,
    // served from http://ipc.localhost. Modals would block the whole window.
    let policy = format!(
        "sandbox allow-scripts allow-forms; default-src 'none'; \
         script-src {own} 'unsafe-inline' 'unsafe-eval' blob: https:; \
         style-src {own} 'unsafe-inline' https:; \
         img-src {own} data: blob: https:; media-src {own} data: blob: https:; \
         font-src {own} data: https:; connect-src {own} data: blob: https:; \
         worker-src blob:; frame-src 'none'; object-src 'none'; \
         base-uri {own}; form-action {own}"
    );
    Response::builder()
        .status(status)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", policy)
        .header("X-Content-Type-Options", "nosniff")
        .header("Referrer-Policy", "no-referrer")
        .header("Cache-Control", "no-store")
        // Modules and fonts are requested with CORS from the opaque origin.
        .header("Access-Control-Allow-Origin", "*")
        .body(body.into_bytes())
        .unwrap_or_default()
}

fn decode(path: &str) -> Option<String> {
    let mut out = Vec::with_capacity(path.len());
    let mut bytes = path.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            out.push((digit()? * 16 + digit()?) as u8);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

fn mime(path: &str) -> &'static str {
    let extension = path.rsplit('.').next().unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" | "webmanifest" => "application/json",
        "svg" => "image/svg+xml",
        "xml" => "application/xml",
        _ => "text/plain; charset=utf-8",
    }
}

// Before any script of the page, but after the doctype: a script ahead of it
// would switch the document to quirks mode and change the design.
fn with_storage(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let end = |start: usize| lower[start..].find('>').map(|i| start + i + 1);
    let head = lower
        .match_indices("<head")
        .find(|(i, _)| lower[i + 5..].starts_with(|c: char| c == '>' || c.is_ascii_whitespace()))
        .and_then(|(i, _)| end(i));
    let doctype = || lower.find("<!doctype").and_then(end);
    let at = head.or_else(doctype).unwrap_or(0);
    format!("{}{STORAGE}{}", &html[..at], &html[at..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(previews: &Previews, address: &str) -> (u16, String, String) {
        let answer = previews.answer(&address.parse().unwrap());
        let policy = answer.headers()["Content-Security-Policy"]
            .to_str()
            .unwrap()
            .to_owned();
        let status = answer.status().as_u16();
        (
            status,
            policy,
            String::from_utf8(answer.into_body()).unwrap(),
        )
    }

    #[test]
    fn each_session_serves_only_its_own_files_under_a_closed_policy() {
        let file = |path: &str, content: &str| ProjectFile {
            path: path.into(),
            content: content.into(),
        };
        let previews = Previews::default();
        previews
            .set(
                0,
                vec![file("index.html", "A"), file("css/año nuevo.css", "a{}")],
            )
            .unwrap();
        previews.set(1, vec![file("index.html", "B")]).unwrap();
        assert!(previews.set(SLOTS, vec![]).is_err());
        let (status, policy, body) = get(&previews, "nexo-preview://a.localhost/?v=2");
        assert_eq!(status, 200);
        assert!(body.ends_with('A'));
        assert!(policy.starts_with("sandbox allow-scripts allow-forms;"));
        assert!(
            !policy.contains("same-origin")
                && !policy.contains("ipc")
                && !policy.contains("http: ")
        );
        assert!(
            get(&previews, "nexo-preview://b.localhost/index.html")
                .2
                .ends_with('B')
        );
        let css = get(
            &previews,
            "nexo-preview://a.localhost/css/a%C3%B1o%20nuevo.css",
        );
        assert_eq!((css.0, css.2.as_str()), (200, "a{}"));
        for bad in [
            "nexo-preview://b.localhost/css/a%C3%B1o%20nuevo.css",
            "nexo-preview://z.localhost/",
            "nexo-preview://localhost/",
            "nexo-preview://a.localhost/%",
            "nexo-preview://a.localhost/../index.htm",
        ] {
            assert_eq!(get(&previews, bad).0, 404, "{bad}");
        }
    }

    #[test]
    fn storage_comes_first_and_keeps_the_standard_mode() {
        for (html, before) in [
            (
                "<!DOCTYPE html><html><HEAD lang=es><script>",
                "<!DOCTYPE html><html><HEAD lang=es>",
            ),
            ("<!doctype html><header>ñ</header>", "<!doctype html>"),
            ("<p>hola", ""),
        ] {
            let out = with_storage(html);
            assert!(out.starts_with(&format!("{before}<script>(()")), "{out}");
            assert_eq!(out.replace(STORAGE, ""), html);
        }
    }
}
