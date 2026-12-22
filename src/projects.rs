//! Text projects are parsed and checked in memory before any file is written.
//! Provider output never selects the parent folder or a command to execute.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

pub(crate) const LIMIT: usize = 512 * 1024;
const MAX_FILES: usize = 64;
const BEGIN: &str = "<<<NEXO_FILE ";
const END: &str = "<<<NEXO_END>>>";

pub const FORMAT: &str = "Entrega un proyecto funcional, completo y autocontenido, con archivos de texto UTF-8. \
    Resume qué has creado y cómo probarlo en pocas líneas. Después incluye cada archivo completo una vez. \
    Escribe una línea <<<NEXO_FILE ruta/archivo.ext>>> con su ruta relativa real, luego su contenido literal \
    sin bloques Markdown y al final una línea <<<NEXO_END>>>. Repite el formato para cada archivo. \
    Usa / para subcarpetas, sin rutas absolutas ni segmentos .. ni directorio raíz adicional. \
    Si es una web o una interfaz, index.html debe funcionar al abrirlo, sin compilación, instalación ni servidor. \
    No incluyas binarios, credenciales ni dependencias instaladas. Máximo 64 archivos y 512 KiB en total.";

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
    ensure!(text.len() <= LIMIT, "El proyecto supera los 512 KiB.");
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
            "Solo se admiten archivos de texto de hasta 512 KiB en conjunto."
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

/// Joins an answer that was cut with its continuation. The partial text ends at
/// a line break. Models tend to repeat its last lines, so drop that overlap.
pub fn resume(partial: &str, rest: &str) -> String {
    let base = resumable(partial);
    let before = base.lines().rev().take(60).collect::<Vec<_>>();
    let after = rest.split_inclusive('\n').collect::<Vec<_>>();
    let repeated = (1..=before.len().min(after.len())).rev().find(|&n| {
        let same = (0..n).all(|i| after[i].trim_end() == before[n - 1 - i].trim_end());
        // A lone brace or a blank line may be a legitimate next line.
        same && after[..n].iter().map(|s| s.trim().len()).sum::<usize>() >= 12
    });
    base.to_owned() + &after[repeated.unwrap_or(0)..].concat()
}
/// Only whole lines are kept, so the model never has to finish half a word.
pub fn resumable(partial: &str) -> &str {
    &partial[..partial.rfind('\n').map_or(0, |i| i + 1)]
}

pub(crate) fn slug(label: &str) -> String {
    label
        .chars()
        .take(40)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

pub(crate) fn write_files(dir: &Path, files: &[ProjectFile]) -> Result<()> {
    // IPC clients must pass the same checks as streamed model responses.
    validate(files)?;
    // Only descend through directories created by this call. Never reuse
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
    fn writes_the_sources_without_reformatting_them() {
        let data = "Resumen\n<<<NEXO_FILE src/prueba.ts>>>\r\n  const x = 'ñ';\r\n<<<NEXO_END>>>\r\n<<<NEXO_FILE src/vacío.txt>>>\n<<<NEXO_END>>>";
        let project = parse(data).unwrap();
        assert_eq!(project.summary, "Resumen");
        assert_eq!(project.files.len(), 2);
        let temp = tempfile::tempdir().unwrap();
        write_files(temp.path(), &project.files).unwrap();
        assert_eq!(
            fs::read_to_string(temp.path().join("src/prueba.ts")).unwrap(),
            "  const x = 'ñ';\r\n"
        );
        assert_eq!(
            fs::read(temp.path().join("src/vacío.txt")).unwrap().len(),
            0
        );
        // An existing file is never replaced.
        assert!(write_files(temp.path(), &project.files).is_err());
    }

    #[test]
    fn a_cut_answer_continues_on_a_whole_line_without_repeating_it() {
        let cut = "<<<NEXO_FILE a.js>>>\nconst uno = 1;\nconst dos = 2;\ncons";
        assert!(resumable(cut).ends_with("dos = 2;\n"));
        let whole =
            "<<<NEXO_FILE a.js>>>\nconst uno = 1;\nconst dos = 2;\nconst tres = 3;\n<<<NEXO_END>>>";
        for rest in [
            "const tres = 3;\n<<<NEXO_END>>>",
            "const dos = 2;\nconst tres = 3;\n<<<NEXO_END>>>",
            "const uno = 1;\r\nconst dos = 2;\nconst tres = 3;\n<<<NEXO_END>>>",
            whole,
        ] {
            assert_eq!(resume(cut, rest), whole);
        }
        assert_eq!(parse(&resume(cut, whole)).unwrap().files.len(), 1);
        // Short lines are real content and stay.
        assert_eq!(resume("}\n", "}\nfin"), "}\n}\nfin");
        assert_eq!(resume("sin salto", "nuevo"), "nuevo");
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
        for (n, path) in [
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
        ]
        .into_iter()
        .enumerate()
        {
            let dir = temp.path().join(n.to_string());
            fs::create_dir(&dir).unwrap();
            assert!(
                write_files(&dir, &[file("A"), file("sub/file"), file(path)]).is_err(),
                "{path}"
            );
            assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
        }
        assert!(validate(&(0..65).map(|i| file(&format!("{i}"))).collect::<Vec<_>>()).is_err());
    }
}
