//! Changes to the settings of other programs. Each one is checked, kept as a
//! copy and written at once, and only what Nexo added is ever removed.
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Where the server is copied, inside the local data of the user.
pub const PLACE: &str = "Puente/nexo/puente.exe";
const COPIES: usize = 20;

/// True for an entry that starts the copy installed by Nexo.
pub fn ours(text: &str) -> bool {
    text.to_lowercase()
        .replace("\\\\", "/")
        .replace('\\', "/")
        .contains("/puente/nexo/puente.exe")
}
fn is_ours(value: &Value) -> bool {
    ours(&value.to_string())
}

pub fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => {
            bail!(
                "{} es un enlace simbólico. Nexo no lo modifica.",
                path.display()
            )
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context(format!("No se pudo leer {}.", path.display())),
    }
    fs::read(path)
        .map(Some)
        .with_context(|| format!("No se pudo leer {}.", path.display()))
}
fn text(raw: Option<&[u8]>, path: &Path) -> Result<String> {
    let text = std::str::from_utf8(raw.unwrap_or_default())
        .with_context(|| format!("{} no está en UTF-8.", path.display()))?;
    Ok(text.trim_start_matches('\u{feff}').into())
}

pub struct Change {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}
#[derive(Default)]
pub struct Plan(Vec<Change>);
impl Plan {
    pub fn file(&mut self, path: &Path, after: Option<Vec<u8>>) -> Result<()> {
        let before = read(path)?;
        if before != after {
            self.0.push(Change {
                path: path.into(),
                before,
                after,
            });
        }
        Ok(())
    }
    pub fn json(
        &mut self,
        path: &Path,
        edit: impl FnOnce(&mut Map<String, Value>) -> Result<()>,
    ) -> Result<()> {
        let before = read(path)?;
        let source = text(before.as_deref(), path)?;
        let old = json_object(&source, path)?;
        let mut new = old.clone();
        edit(&mut new).with_context(|| format!("Revisa {}.", path.display()))?;
        if new == old {
            return Ok(());
        }
        let after = (!new.is_empty())
            .then(|| pretty(&new, &source))
            .transpose()?;
        self.0.push(Change {
            path: path.into(),
            before,
            after,
        });
        Ok(())
    }
    pub fn toml(&mut self, path: &Path, entry: Option<&str>, mine: fn(&str) -> bool) -> Result<()> {
        let before = read(path)?;
        let source = text(before.as_deref(), path)?;
        let new = toml_edit(&source, entry, mine)
            .with_context(|| format!("Revisa {}.", path.display()))?;
        if new != source {
            self.0.push(Change {
                path: path.into(),
                before,
                after: (!new.is_empty()).then(|| new.into_bytes()),
            });
        }
        Ok(())
    }

    /// Write every file and run the last step, or leave everything as it was.
    pub fn apply(self, copies: &Path, last: impl FnOnce() -> Result<()>) -> Result<()> {
        let mut done: Vec<&Change> = vec![];
        let result = (|| {
            for change in &self.0 {
                if let Some(before) = &change.before {
                    keep(copies, &change.path, before)?;
                }
                replace(
                    &change.path,
                    change.before.as_deref(),
                    change.after.as_deref(),
                )?;
                done.push(change);
            }
            last()
        })();
        if result.is_err() {
            for change in done.iter().rev() {
                // Someone else may have written in between. Their version stays.
                let _ = replace(
                    &change.path,
                    change.after.as_deref(),
                    change.before.as_deref(),
                );
            }
        }
        result
    }
}

fn keep(folder: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(folder)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let parent = path.parent().and_then(Path::file_name).unwrap_or_default();
    let name = format!(
        "{stamp}-{}-{}",
        parent.to_string_lossy(),
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    fs::write(folder.join(name), bytes).context("No se pudo guardar una copia previa.")?;
    let mut copies: Vec<_> = fs::read_dir(folder)?.flatten().map(|e| e.path()).collect();
    copies.sort();
    for old in copies.iter().rev().skip(COPIES) {
        let _ = fs::remove_file(old);
    }
    Ok(())
}
fn replace(path: &Path, expected: Option<&[u8]>, value: Option<&[u8]>) -> Result<()> {
    let same = || -> Result<()> {
        ensure!(
            read(path)?.as_deref() == expected,
            "Otro programa ha cambiado {}. Vuelve a intentarlo.",
            path.display()
        );
        Ok(())
    };
    same()?;
    let Some(value) = value else {
        if expected.is_some() {
            fs::remove_file(path)?;
        }
        return Ok(());
    };
    let folder = path.parent().context("Ruta sin carpeta.")?;
    fs::create_dir_all(folder)?;
    let mut stage = tempfile::Builder::new()
        .prefix(".nexo-")
        .tempfile_in(folder)?;
    stage.write_all(value)?;
    stage.as_file().sync_all()?;
    same()?;
    stage
        .persist(path)
        .with_context(|| format!("No se pudo guardar {}.", path.display()))?;
    Ok(())
}

pub fn json_object(source: &str, path: &Path) -> Result<Map<String, Value>> {
    if source.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(source).with_context(|| {
        format!(
            "{} tiene comentarios o no es un JSON válido. Nexo no lo modifica.",
            path.display()
        )
    })
}
/// Keep the indentation and the line endings that the file already had.
fn pretty(value: &Map<String, Value>, source: &str) -> Result<Vec<u8>> {
    let indent: String = source
        .lines()
        .skip(1)
        .find(|l| !l.trim().is_empty())
        .map(|l| l.chars().take_while(|c| matches!(c, ' ' | '\t')).collect())
        .filter(|s: &String| !s.is_empty())
        .unwrap_or_else(|| "  ".into());
    let mut out = vec![];
    let format = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
    value.serialize(&mut serde_json::Serializer::with_formatter(
        &mut out, format,
    ))?;
    let mut out = String::from_utf8(out)? + "\n";
    if source.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Ok(out.into_bytes())
}

/// Set or remove `puente` under a path of objects. An entry from elsewhere is never touched.
pub fn server(doc: &mut Map<String, Value>, path: &[&str], entry: Option<Value>) -> Result<()> {
    let Some((key, rest)) = path.split_first() else {
        match doc.get("puente") {
            Some(old) if !is_ours(old) => bail!("Ya hay otro «puente» configurado."),
            _ => {}
        }
        match entry {
            Some(entry) => {
                doc.insert("puente".into(), entry);
            }
            None => {
                doc.shift_remove("puente");
            }
        }
        return Ok(());
    };
    if entry.is_none() && !doc.contains_key(*key) {
        return Ok(());
    }
    let removing = entry.is_none();
    let inner = doc
        .entry(*key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .with_context(|| format!("«{key}» no tiene el formato esperado."))?;
    let had = !inner.is_empty();
    server(inner, rest, entry)?;
    if removing && had && inner.is_empty() {
        doc.shift_remove(*key);
    }
    Ok(())
}

/// Replace our handlers in a `hooks` object with the given ones.
pub fn hooks(doc: &mut Map<String, Value>, handlers: &[(&str, Value)]) -> Result<()> {
    if handlers.is_empty() && !doc.contains_key("hooks") {
        return Ok(());
    }
    let hooks = doc
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("«hooks» no tiene el formato esperado.")?;
    let mut cleaned = false;
    hooks.retain(|_, groups| {
        let Some(list) = groups.as_array_mut() else {
            return true;
        };
        let count = list.len();
        list.retain_mut(|group| {
            let Some(inner) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = inner.len();
            inner.retain(|h| !is_ours(h));
            before == inner.len() || !inner.is_empty()
        });
        let emptied = list.is_empty() && count > 0;
        cleaned |= emptied;
        !emptied
    });
    for (event, handler) in handlers {
        hooks
            .entry(*event)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .with_context(|| format!("El evento «{event}» no tiene el formato esperado."))?
            .push(json!({ "hooks": [handler] }));
    }
    if cleaned && hooks.is_empty() {
        doc.shift_remove("hooks");
    }
    Ok(())
}

type Table = toml::Table;
fn header(line: &str) -> Option<Table> {
    line.trim_start()
        .starts_with('[')
        .then(|| line.parse::<Table>().ok())
        .flatten()
}
/// Codex: `[mcp_servers.puente]` and its own subtables.
pub fn codex_section(section: &str) -> bool {
    section
        .lines()
        .next()
        .and_then(header)
        .and_then(|t| Some(t.get("mcp_servers")?.get("puente").is_some()))
        .unwrap_or(false)
}
/// Kimi Code: each `[[hooks]]` that runs our program.
pub fn kimi_section(section: &str) -> bool {
    ours(section)
        && section
            .lines()
            .next()
            .and_then(header)
            .is_some_and(|t| t.contains_key("hooks"))
}
pub fn toml_table(source: &str) -> Result<Table> {
    source
        .parse::<Table>()
        .ok()
        .context("No es un TOML válido. Nexo no lo modifica.")
}
/// The document without our entries, to check that a text edit kept all the rest.
fn others(source: &str) -> Result<Table> {
    let mut doc = toml_table(source)?;
    if let Some(servers) = doc.get_mut("mcp_servers").and_then(|v| v.as_table_mut()) {
        servers.remove("puente");
        if servers.is_empty() {
            doc.remove("mcp_servers");
        }
    }
    if let Some(list) = doc.get_mut("hooks").and_then(|v| v.as_array_mut()) {
        list.retain(|h| !ours(&h.to_string()));
        if list.is_empty() {
            doc.remove("hooks");
        }
    }
    Ok(doc)
}
/// Edit whole sections as text, so comments and order survive. TOML writers may
/// move a comment, so there are no markers: a section is known by what it says.
fn toml_edit(source: &str, entry: Option<&str>, mine: fn(&str) -> bool) -> Result<String> {
    let before = others(source)?;
    let mut sections = vec![String::new()];
    for line in source.split_inclusive('\n') {
        if header(line).is_some() {
            sections.push(String::new());
        }
        sections
            .last_mut()
            .expect("nunca está vacía")
            .push_str(line);
    }
    let mut out = String::new();
    for section in sections {
        if !mine(&section) {
            out += &section;
            continue;
        }
        // Blank lines and comments at the end belong to whatever comes next.
        let lines: Vec<&str> = section.split_inclusive('\n').collect();
        let is_gap = |l: &&str| l.trim().is_empty() || l.trim_start().starts_with('#');
        let mut tail = lines.iter().rev().take_while(|l| is_gap(l)).count();
        // One blank line came with the section, before it or after it.
        if out.ends_with("\n\n") {
            out.pop();
        } else if out.ends_with("\n\r\n") {
            out.truncate(out.len() - 2);
        } else if tail > 0 && lines[lines.len() - tail].trim().is_empty() {
            tail -= 1;
        }
        out.extend(lines[lines.len() - tail..].iter().copied());
    }
    if let Some(entry) = entry {
        let end = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !out.is_empty() {
            if !out.ends_with('\n') {
                out += end;
            }
            out += end;
        }
        out += &entry.replace('\n', end);
    }
    ensure!(
        others(&out).is_ok_and(|after| after == before),
        "El formato no permite un cambio seguro. Nexo no lo modifica."
    );
    Ok(out)
}
