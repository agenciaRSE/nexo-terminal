use std::{env, path::PathBuf};

pub fn home() -> PathBuf {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| env::current_dir().unwrap_or_default())
}

/// Resolve executable names from absolute PATH entries only. Never search a project's CWD.
pub fn program(file: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .map(|dir| dir.join(file))
        .find(|p| p.is_file())
}
