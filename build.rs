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
        tauri_build::build()
    }
}
