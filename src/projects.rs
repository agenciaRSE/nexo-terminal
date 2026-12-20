//! Text projects are staged in memory. Only an explicit export writes files.
//! Provider output never selects the parent folder or a command to execute.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

const LIMIT: usize = 128 * 1024;
const MAX_FILES: usize = 64;
const BEGIN: &str = "<<<NEXO_FILE ";
const END: &str = "<<<NEXO_END>>>";

pub const FORMAT: &str = "Entrega un proyecto funcional, completo y autocontenido, con archivos de texto UTF-8. \
    Resume qué has creado y cómo probarlo en pocas líneas. Después incluye cada archivo completo una vez. \
    Escribe una línea <<<NEXO_FILE ruta/archivo.ext>>> con su ruta relativa real, luego su contenido literal \
    sin bloques Markdown y al final una línea <<<NEXO_END>>>. Repite el formato para cada archivo. \
    Usa / para subcarpetas, sin rutas absolutas ni segmentos .. ni directorio raíz adicional. \
    No incluyas binarios, credenciales ni dependencias instaladas. Máximo 64 archivos y 128 KiB en total.";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct Project {
    pub summary: String,
    pub files: Vec<ProjectFile>,
}

pub fn parse(text: &str) -> Result<Project> {
    ensure!(text.len() <= LIMIT, "El proyecto supera los 128 KiB.");
    let mut files = Vec::new();
    let mut summary = String::new();
    let mut current: Option<ProjectFile> = None;
    for line in text.split_inclusive('\n') {
        let marker = line.trim();
        if let Some(path) = marker
            .strip_prefix(BEGIN)
            .or_else(|| marker.strip_prefix("<<<NEXO_FILE: "))
            .and_then(|s| s.strip_suffix(">>>"))
        {
            ensure!(
                current.is_none() && files.len() < MAX_FILES,
                "Falta el cierre de un archivo o el modelo superó los 64 archivos."
            );
            current = Some(ProjectFile {
                path: path.into(),
                content: String::new(),
            });
        } else if marker == END {
            files.push(
                current
                    .take()
                    .context("El modelo cerró un archivo sin indicar su ruta.")?,
            );
        } else if marker.starts_with("<<<NEXO_") {
            anyhow::bail!("El modelo dejó una ruta o un cierre de archivo incompleto.");
        } else if let Some(file) = &mut current {
            file.content.push_str(line);
        } else {
            summary.push_str(line);
        }
    }
    ensure!(
        current.is_none(),
        "El último archivo está incompleto. Prueba con un proyecto más pequeño."
    );
    ensure!(
        !files.is_empty(),
        "El modelo no devolvió archivos con el formato de proyecto. Puedes copiar su respuesta o reintentar."
    );
    validate(&files)?;
    Ok(Project {
        summary: summary.trim().into(),
        files,
    })
}

fn safe_component(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 96
        || s.trim() != s
        || s.ends_with('.')
        || !s
            .chars()
            .all(|c| c.is_alphanumeric() || " ._-+@#()[]$".contains(c))
    {
        return false;
    }
    let lower = s.to_lowercase();
    let stem = lower.split('.').next().unwrap().trim_end();
    let device = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    !matches!(stem, "con" | "nul" | "aux" | "prn" | "conin$" | "conout$")
        && !device.is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        && !matches!(lower.as_str(), ".git" | "desktop.ini")
        && !matches!(
            lower.rsplit_once('.').map(|(_, ext)| ext),
            Some("lnk" | "url" | "scf" | "search-ms" | "library-ms")
        )
}

fn validate(files: &[ProjectFile]) -> Result<()> {
    ensure!(
        (1..=MAX_FILES).contains(&files.len()),
        "Cada proyecto debe tener entre 1 y 64 archivos."
    );
    let mut paths = HashSet::new();
    let mut total = 0;
    for file in files {
        total += file.path.len() + file.content.len();
        ensure!(
            total <= LIMIT && !file.content.contains('\0'),
            "Solo se admiten archivos de texto de hasta 128 KiB en conjunto."
        );
        ensure!(
            file.path.len() <= 180
                && file.path.split('/').count() <= 12
                && file.path.split('/').all(safe_component),
            "Una ruta del proyecto no es segura o válida para Windows. Revisa la respuesta antes de copiarla."
        );
        ensure!(
            paths.insert(file.path.to_lowercase()),
            "El proyecto contiene rutas duplicadas."
        );
    }
    for path in &paths {
        for (index, _) in path.match_indices('/') {
            ensure!(
                !paths.contains(&path[..index]),
                "Un archivo y una carpeta comparten la misma ruta."
            );
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Export {
    Project {
        label: String,
        files: Vec<ProjectFile>,
    },
    Comparison {
        sessions: Vec<SessionResult>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionResult {
    label: String,
    report: String,
    files: Vec<ProjectFile>,
}

fn slug(label: &str) -> String {
    label
        .chars()
        .take(40)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn directory(parent: &Path, label: &str) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(&format!("Nexo-{}-", slug(label)))
        .tempdir_in(parent)
        .context("No se pudo crear una carpeta nueva en Descargas.")
}

pub fn export(parent: &Path, request: &Export) -> Result<PathBuf> {
    match request {
        Export::Project { label, files } => save(parent, label, files),
        Export::Comparison { sessions } => {
            ensure!(
                (2..=4).contains(&sessions.len()),
                "Número de sesiones incorrecto."
            );
            let dir = directory(parent, "comparacion")?;
            let mut report = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(dir.path().join("Comparacion.txt"))?;
            writeln!(report, "Nexo Terminal · Comparación")?;
            for (letter, session) in ('A'..='D').zip(sessions) {
                ensure!(
                    session.report.len() <= LIMIT + 4096,
                    "El informe es demasiado extenso."
                );
                let name = format!("{letter}-{}", slug(&session.label));
                writeln!(report, "\n{name}\n{}\n", session.report)?;
                if !session.files.is_empty() {
                    let subdir = dir.path().join(name);
                    fs::create_dir(&subdir)?;
                    write_files(&subdir, &session.files)?;
                }
            }
            report.sync_all()?;
            Ok(dir.keep())
        }
    }
}

fn save(parent: &Path, label: &str, files: &[ProjectFile]) -> Result<PathBuf> {
    let dir = directory(parent, label)?;
    write_files(dir.path(), files)?;
    Ok(dir.keep())
}

fn write_files(dir: &Path, files: &[ProjectFile]) -> Result<()> {
    // IPC clients must pass the same checks as streamed model responses.
    validate(files)?;
    // Only descend through directories created by this export. Never reuse
    // existing entries (including reparse points, case aliases and short names).
    let mut created = HashSet::new();
    for file in files {
        let mut path = dir.to_path_buf();
        let mut components = file.path.split('/').peekable();
        while let Some(part) = components.next() {
            path.push(part);
            if components.peek().is_some() && created.insert(path.clone()) {
                fs::create_dir(&path).context("No se pudo crear una subcarpeta del proyecto.")?;
            }
        }
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .context(
                "No se pudo crear el archivo. Revisa los nombres y la longitud de las rutas.",
            )?;
        out.write_all(file.content.as_bytes())?;
        out.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(path: &str) -> ProjectFile {
        ProjectFile {
            path: path.into(),
            content: "texto".into(),
        }
    }

    #[test]
    fn compares_and_exports_without_overwriting_or_reformatting_sources() {
        let data = "Resumen\n<<<NEXO_FILE src/prueba.ts>>>\r\n  const x = 'ñ';\r\n<<<NEXO_END>>>\r\n<<<NEXO_FILE src/vacío.txt>>>\n<<<NEXO_END>>>";
        let project = parse(data).unwrap();
        assert_eq!(project.summary, "Resumen");
        assert_eq!(project.files.len(), 2);
        let temp = tempfile::tempdir().unwrap();
        let a = save(temp.path(), "A-../codex", &project.files).unwrap();
        let b = save(temp.path(), "A-../codex", &project.files).unwrap();
        assert_ne!(a, b);
        for dir in [a, b] {
            assert_eq!(dir.parent().unwrap(), temp.path());
            assert_eq!(
                fs::read_to_string(dir.join("src/prueba.ts")).unwrap(),
                "  const x = 'ñ';\r\n"
            );
            assert_eq!(fs::read(dir.join("src/vacío.txt")).unwrap().len(), 0);
        }
    }

    #[test]
    fn exporting_a_comparison_is_all_or_nothing_and_separates_same_model_projects() {
        let temp = tempfile::tempdir().unwrap();
        let version = |text: &str, path: &str| SessionResult {
            label: "local:1b".into(),
            report: text.into(),
            files: vec![ProjectFile {
                path: path.into(),
                content: text.into(),
            }],
        };
        let bad = Export::Comparison {
            sessions: vec![version("A", "src/app.ts"), version("B", "../secret")],
        };
        assert!(export(temp.path(), &bad).is_err());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
        let results = Export::Comparison {
            sessions: vec![
                version("uno", "src/app.ts"),
                version("dos", "src/app.ts"),
                SessionResult {
                    label: "otra".into(),
                    report: "Cancelada".into(),
                    files: vec![],
                },
            ],
        };
        let folder = export(temp.path(), &results).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join("A-local-1b/src/app.ts")).unwrap(),
            "uno"
        );
        assert_eq!(
            fs::read_to_string(folder.join("B-local-1b/src/app.ts")).unwrap(),
            "dos"
        );
        assert!(!folder.join("C-otra").exists());
        assert!(
            fs::read_to_string(folder.join("Comparacion.txt"))
                .unwrap()
                .contains("Cancelada")
        );
        assert!(parse("<<<NEXO_FILE a>>>\n<<<NEXO_END>>>\n<<<NEXO_FILE truncated").is_err());
    }

    #[test]
    fn skips_invalid_incomplete_or_oversized_projects_entirely() {
        for answer in [
            "solo texto",
            "<<<NEXO_END>>>",
            "<<<NEXO_FILE a>>>\ntruncado",
            "<<<NEXO_FILE a>>>\n<<<NEXO_FILE b>>>\n<<<NEXO_END>>>",
        ] {
            assert!(parse(answer).is_err());
        }
        assert!(parse(&"x".repeat(LIMIT + 1)).is_err());
        let temp = tempfile::tempdir().unwrap();
        for path in [
            "",
            ".",
            "..",
            "a/../x",
            "a/./x",
            "a//b",
            "C:/bad",
            "/bad",
            r"..\bad",
            r"\\server\share",
            "x:secret",
            "COM1.rs",
            "lpt²",
            "NuL .txt",
            "foo.",
            "foo /x",
            "foo~1",
            "x\u{202e}.txt",
            ".GIT/config",
            "x.lnk",
            "x.URL",
            "desktop.INI",
            "a",
            "a/b",
            "sub/file",
            "SUB/FiLe",
        ] {
            assert!(
                save(
                    temp.path(),
                    "ok",
                    &[file("A"), file("sub/file"), file(path)]
                )
                .is_err(),
                "{path}"
            );
        }
        assert!(validate(&(0..65).map(|i| file(&format!("{i}"))).collect::<Vec<_>>()).is_err());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    }
}
