//! Local record of starts and internal faults. It never holds commands, their
//! output, titles or folders, so it can be read or shared without review.
use serde::Deserialize;
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
    sync::Mutex,
};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_DETAIL: usize = 600;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Fault {
    Ipc,
    Message,
    Page,
}

pub struct Journal {
    file: PathBuf,
    turn: Mutex<()>,
}
impl Journal {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            turn: Mutex::default(),
        }
    }
    /// A full or read-only disk must not affect the sessions, so errors are dropped.
    pub fn write(&self, kind: &str, detail: &str) {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        if fs::metadata(&self.file).is_ok_and(|m| m.len() >= MAX_BYTES) {
            let _ = fs::rename(&self.file, self.file.with_extension("old.log"));
        }
        let now = time::OffsetDateTime::now_utc();
        let detail: String = detail
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(MAX_DETAIL)
            .collect();
        // One write per line, because a second window appends to the same file.
        let line = format!(
            "{}-{:02}-{:02}T{:02}:{:02}:{:02}Z {} pid={} {kind} {}\n",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second(),
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            detail.trim(),
        );
        let _ = File::options()
            .create(true)
            .append(true)
            .open(&self.file)
            .and_then(|mut f| f.write_all(line.as_bytes()));
    }
    pub fn fault(&self, fault: Fault, detail: &str) {
        let kind = match fault {
            Fault::Ipc => "fallo-canal",
            Fault::Message => "fallo-mensaje",
            Fault::Page => "fallo-interfaz",
        };
        self.write(kind, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_stay_on_one_line_and_the_file_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("nexo.log");
        let journal = Journal::new(file.clone());
        journal.write("inicio", "arm64");
        journal.fault(Fault::Ipc, &("a\r\n\x1b[31m".to_owned() + &"ñ".repeat(900)));
        let text = fs::read_to_string(&file).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains(concat!("Z ", env!("CARGO_PKG_VERSION"), " pid=")));
        assert!(lines[0].ends_with("inicio arm64"));
        assert!(lines[1].contains(" fallo-canal a") && !lines[1].contains('\x1b'));
        assert!(lines[1].chars().count() < MAX_DETAIL + 80);

        fs::write(&file, vec![b'x'; MAX_BYTES as usize]).unwrap();
        journal.write("cierre", "");
        assert_eq!(fs::read_to_string(&file).unwrap().lines().count(), 1);
        let old = fs::metadata(dir.path().join("nexo.old.log")).unwrap();
        assert_eq!(old.len(), MAX_BYTES);
    }

    #[test]
    fn an_unwritable_file_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        Journal::new(dir.path().join("falta").join("nexo.log")).write("inicio", "");
    }
}
