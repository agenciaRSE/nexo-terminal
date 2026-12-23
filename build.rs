fn main() {
    #[cfg(feature = "desktop")]
    {
        println!("cargo:rerun-if-changed=dist");
        for name in ["index.html", "app.js", "app.css", "mark.svg"] {
            let path = std::path::Path::new("dist").join(name);
            assert!(
                path.is_file(),
                "Falta {}. Ejecuta npm run build antes de compilar el escritorio.",
                path.display()
            );
        }
        puente();
        tauri_build::build()
    }
}

/// Nexo carries the Puente program inside, so an update of Nexo also brings its
/// version. It has its own target folder, because the main one is locked now.
#[cfg(feature = "desktop")]
fn puente() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=puente/Cargo.toml");
    println!("cargo:rerun-if-changed=puente/src");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let target = env::var("TARGET").unwrap();
    let release = env::var("PROFILE").unwrap() == "release";
    let folder = PathBuf::from(env::var("OUT_DIR").unwrap()).join("puente");
    let mut cargo = Command::new(env::var("CARGO").unwrap());
    cargo
        .args([
            "build",
            "--locked",
            "--package",
            "puente",
            "--target",
            &target,
        ])
        .arg("--target-dir")
        .arg(&folder)
        // Cargo gives this script the wrapper of clippy. It would not produce a program.
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("RUSTC_WRAPPER");
    if release {
        cargo.arg("--release");
    }
    assert!(
        cargo.status().is_ok_and(|s| s.success()),
        "No se pudo compilar Puente."
    );
    let exe = folder
        .join(&target)
        .join(if release { "release" } else { "debug" })
        .join("puente.exe");
    println!("cargo:rustc-env=NEXO_PUENTE={}", exe.display());
}
