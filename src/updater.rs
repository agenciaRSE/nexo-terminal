//! Downloads the release published on GitHub and leaves it in place of the
//! executable. The running window keeps the old one until the user restarts it.
//! Only a manifest signed with the key of the project can choose the file.
use crate::update::{self, Version};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    collections::HashMap,
    env,
    ffi::OsString,
    fs::{self, File},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Security::Cryptography::*, System::Threading::CREATE_NO_WINDOW};

/// X and Y of the P-256 public key. `scripts/sign.mjs` keeps the private one.
const KEY: &[u8; 64] = include_bytes!("update-key.bin");
const SOURCE: &str = "https://github.com/agenciaRSE/nexo-terminal/releases";
const MANIFEST: &str = "nexo-update.json";
const SELF_TEST: &str = "--self-test";
/// Files of the package that sit next to the executable.
const EXTRAS: [&str; 4] = [
    "LEEME.txt",
    "LICENCIA.txt",
    "LICENCIAS.txt",
    "SHA256SUMS.txt",
];

struct Source {
    base: String,
    key: [u8; 64],
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    /// SHA-256 of the ZIP of each architecture.
    sha256: HashMap<String, String>,
}

#[cfg(not(debug_assertions))]
fn source() -> Option<Source> {
    Some(Source {
        base: SOURCE.into(),
        key: *KEY,
    })
}
/// Development builds never replace themselves, except in a test with its own server.
#[cfg(debug_assertions)]
fn source() -> Option<Source> {
    let _ = (SOURCE, KEY);
    Some(Source {
        base: env::var("NEXO_QA_UPDATE_URL").ok()?,
        key: unhex(&env::var("NEXO_QA_UPDATE_KEY").ok()?)?,
    })
}

/// The new version starts once with this argument before it is installed.
pub fn self_test() -> bool {
    env::args().nth(1).as_deref() == Some(SELF_TEST)
}

/// The version ready to open, after downloading it if needed. Repeating the
/// call is harmless, because an installed version is not downloaded again.
pub fn check(folder: &Path) -> Result<Option<String>> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(source) = source() else {
        return Ok(update::pending());
    };
    fs::create_dir_all(folder)?;
    // Another window may be installing the same version.
    let lock = File::create(folder.join("update.lock"))?;
    if lock.try_lock().is_err() {
        return Ok(update::pending());
    }
    let exe = env::current_exe()?;
    let work = tempfile::Builder::new()
        .prefix("update-")
        .tempdir_in(folder)?;
    let (version, digest) = latest(&source, work.path())?;
    let present = update::file_version(&exe).unwrap_or_default();
    if version > present.max(update::running()) {
        let package = fetch(&source, work.path(), version, &digest)?;
        try_out(&package.join("Nexo.exe"))?;
        install(&package, &exe)?;
    }
    Ok(update::pending())
}

fn latest(source: &Source, work: &Path) -> Result<(Version, [u8; 32])> {
    let file = work.join(MANIFEST);
    let sig = work.join("signature");
    let url = format!("{}/latest/download/{MANIFEST}", source.base);
    download(&url, &file, 64 * 1024)?;
    download(&format!("{url}.sig"), &sig, 1024)?;
    let data = fs::read(file)?;
    let signature: Option<[u8; 64]> = unhex(fs::read_to_string(sig)?.trim());
    ensure!(
        signature.is_some_and(|s| verify(&source.key, &data, &s)),
        "La firma de la versión publicada no es válida."
    );
    read_manifest(&data)
}

fn read_manifest(data: &[u8]) -> Result<(Version, [u8; 32])> {
    let manifest: Manifest = serde_json::from_slice(data)?;
    let version = parse(&manifest.version).context("La versión publicada no es válida.")?;
    let digest = manifest
        .sha256
        .get(arch())
        .and_then(|s| unhex(s))
        .context("No hay una descarga para este equipo.")?;
    Ok((version, digest))
}

fn arch() -> &'static str {
    if env::consts::ARCH == "aarch64" {
        "arm64"
    } else {
        "x64"
    }
}

fn parse(text: &str) -> Option<Version> {
    let mut parts = text
        .split('.')
        .map(|n| n.parse::<u16>().ok().map(u32::from));
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

fn fetch(source: &Source, work: &Path, version: Version, digest: &[u8; 32]) -> Result<PathBuf> {
    let (a, b, c) = version;
    let name = format!("Nexo-Terminal-{a}.{b}.{c}-windows-{}.zip", arch());
    let zip = work.join("nexo.zip");
    let url = format!("{}/download/v{a}.{b}.{c}/{name}", source.base);
    download(&url, &zip, 64 * 1024 * 1024)?;
    ensure!(
        sha256(&fs::read(&zip)?) == Some(*digest),
        "La descarga no coincide con la versión publicada."
    );
    let package = work.join("package");
    fs::create_dir(&package)?;
    run(system("tar.exe")
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&package)
        .arg("Nexo.exe")
        .args(EXTRAS))
    .context("No se pudo extraer la versión nueva.")?;
    ensure!(
        update::file_version(&package.join("Nexo.exe")) == Some(version),
        "El ejecutable descargado no es la versión publicada."
    );
    Ok(package)
}

/// Windows may block an unknown executable. Installing it would leave the user
/// without a terminal the next time, so it must start here first.
fn try_out(exe: &Path) -> Result<()> {
    let mut child = Command::new(exe)
        .arg(SELF_TEST)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .context("Windows no permite abrir la versión nueva. Se mantiene la actual.")?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(
                status.success(),
                "La versión nueva no arranca. Se mantiene la actual."
            );
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("La versión nueva no responde. Se mantiene la actual.");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn beside(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(exe.file_name().unwrap_or_default());
    name.push(suffix);
    exe.with_file_name(name)
}

/// Windows allows renaming a running executable, but not writing over it.
fn install(package: &Path, exe: &Path) -> Result<()> {
    const DENIED: &str = "No se puede escribir en la carpeta de Nexo.";
    let fresh = beside(exe, ".new");
    let copied = fs::copy(package.join("Nexo.exe"), &fresh)
        .and_then(|_| File::options().write(true).open(&fresh)?.sync_all());
    if let Err(e) = copied {
        let _ = fs::remove_file(&fresh);
        return Err(e).context(DENIED);
    }
    let nonce = crate::analytics::now_ms();
    let old = beside(exe, &format!(".{nonce}.old"));
    if let Err(e) = fs::rename(exe, &old) {
        let _ = fs::remove_file(&fresh);
        return Err(e).context(DENIED);
    }
    if let Err(e) = fs::rename(&fresh, exe) {
        fs::rename(&old, exe).context("No se pudo recuperar la versión anterior.")?;
        let _ = fs::remove_file(&fresh);
        return Err(e).context(DENIED);
    }
    // The texts are only refreshed in a folder that holds the whole package.
    let ours = fs::read_to_string(exe.with_file_name(EXTRAS[0]))
        .is_ok_and(|text| text.starts_with("Nexo Terminal"));
    if ours {
        for name in EXTRAS {
            let _ = fs::copy(package.join(name), exe.with_file_name(name));
        }
    }
    Ok(())
}

/// Remove the executables that earlier updates set aside. One still in use stays.
pub fn clean() {
    if let Ok(exe) = env::current_exe() {
        clean_beside(&exe);
    }
}
fn clean_beside(exe: &Path) {
    let (Some(folder), Some(name)) = (exe.parent(), exe.file_name().and_then(|n| n.to_str()))
    else {
        return;
    };
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let file = entry.file_name();
        let nonce = file.to_str().and_then(|f| {
            f.strip_prefix(name)?
                .strip_prefix('.')?
                .strip_suffix(".old")
        });
        if nonce.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn system(tool: &str) -> Command {
    let root = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut command = Command::new(Path::new(&root).join("System32").join(tool));
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null());
    command
}

fn run(command: &mut Command) -> Result<()> {
    let out = command.output()?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        bail!("{}", text.lines().next().unwrap_or("sin respuesta").trim());
    }
    Ok(())
}

/// The curl included in Windows uses its certificates and proxy settings.
fn download(url: &str, target: &Path, max: u64) -> Result<()> {
    let protocol = if cfg!(debug_assertions) {
        "=http,https"
    } else {
        "=https"
    };
    run(system("curl.exe")
        .args(["-q", "--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", protocol, "--proto-redir", protocol])
        .args([
            "--max-redirs",
            "5",
            "--connect-timeout",
            "15",
            "--max-time",
            "600",
        ])
        .args(["--ssl-revoke-best-effort", "--user-agent", "Nexo-Terminal"])
        .args(["--max-filesize", &max.to_string(), "--output"])
        .arg(target)
        .arg(url))
    .context("No se pudo descargar la actualización de GitHub.")?;
    ensure!(
        fs::metadata(target)?.len() <= max,
        "La descarga es demasiado grande."
    );
    Ok(())
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.as_bytes();
    if text.len() != N * 2 || !text.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut out = [0; N];
    for (byte, pair) in out.iter_mut().zip(text.chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    // SAFETY: the lengths match the buffers, which outlive the call.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            ptr::null(),
            0,
            data.as_ptr(),
            u32::try_from(data.len()).ok()?,
            out.as_mut_ptr(),
            32,
        )
    };
    (status == 0).then_some(out)
}

/// ECDSA P-256 with SHA-256. Any failure counts as an invalid signature.
fn verify(key: &[u8; 64], data: &[u8], signature: &[u8; 64]) -> bool {
    let Some(hash) = sha256(data) else {
        return false;
    };
    let mut blob = Vec::with_capacity(72);
    blob.extend(BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend(32u32.to_le_bytes());
    blob.extend(key);
    let mut handle: BCRYPT_KEY_HANDLE = ptr::null_mut();
    // SAFETY: the lengths match the buffers, and the handle is only used and
    // destroyed when the import succeeds.
    unsafe {
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            ptr::null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut handle,
            blob.as_ptr(),
            blob.len() as u32,
            0,
        ) != 0
        {
            return false;
        }
        let status = BCryptVerifySignature(
            handle,
            ptr::null(),
            hash.as_ptr(),
            32,
            signature.as_ptr(),
            64,
            0,
        );
        BCryptDestroyKey(handle);
        status == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6979, A.2.5: P-256 with SHA-256 and the message «sample».
    const RFC_KEY: &str = "60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb67903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299";
    const RFC_SIG: &str = "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";

    #[test]
    fn only_the_exact_signed_text_is_accepted() {
        let (key, sig) = (unhex(RFC_KEY).unwrap(), unhex(RFC_SIG).unwrap());
        assert!(verify(&key, b"sample", &sig));
        assert!(!verify(&key, b"sampleX", &sig));
        assert!(!verify(KEY, b"sample", &sig));
        assert!(!verify(&key, b"sample", &[0; 64]));
        assert!(!verify(&[0; 64], b"sample", &sig));
    }

    #[test]
    fn manifests_need_a_plain_version_and_this_architecture() {
        assert_eq!(parse("0.19.0"), Some((0, 19, 0)));
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "../1.2.3",
            "1.2.3-beta",
            "1.2.70000",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        let hash = "ab".repeat(32);
        let good = format!(
            r#"{{"version":"1.2.3","sha256":{{"{}":"{hash}"}}}}"#,
            arch()
        );
        assert_eq!(
            read_manifest(good.as_bytes()).unwrap(),
            ((1, 2, 3), [0xab; 32])
        );
        let other = format!(r#"{{"version":"1.2.3","sha256":{{"mips":"{hash}"}}}}"#);
        assert!(read_manifest(other.as_bytes()).is_err());
        assert!(read_manifest(good.replace("ab", "zz").as_bytes()).is_err());
    }

    fn package(folder: &Path) -> PathBuf {
        let package = folder.join("package");
        fs::create_dir(&package).unwrap();
        fs::write(package.join("Nexo.exe"), "new").unwrap();
        for name in EXTRAS {
            fs::write(package.join(name), "new text").unwrap();
        }
        package
    }

    #[test]
    fn a_running_executable_is_replaced_and_cleaned_later() {
        let temp = tempfile::tempdir().unwrap();
        let package = package(temp.path());
        let app = temp.path().join("app");
        fs::create_dir(&app).unwrap();
        let exe = app.join("Mi Nexo.exe");
        let ping = Path::new(&env::var("SystemRoot").unwrap()).join(r"System32\ping.exe");
        fs::copy(ping, &exe).unwrap();
        fs::write(app.join("LEEME.txt"), "Nexo Terminal 0.1").unwrap();
        fs::write(app.join("Mi Nexo.exe.copia.old"), "mine").unwrap();
        let mut child = Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .unwrap();
        install(&package, &exe).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(
            fs::read_to_string(app.join("LICENCIA.txt")).unwrap(),
            "new text"
        );
        clean_beside(&exe);
        assert_eq!(
            fs::read_dir(&app).unwrap().count(),
            7,
            "in use, so it stays"
        );
        child.kill().unwrap();
        child.wait().unwrap();
        clean_beside(&exe);
        assert_eq!(fs::read_dir(&app).unwrap().count(), 6);
        assert!(app.join("Mi Nexo.exe.copia.old").exists());
    }

    #[test]
    fn other_files_are_left_alone_and_a_failure_keeps_the_old_version() {
        let temp = tempfile::tempdir().unwrap();
        let package = package(temp.path());
        let exe = temp.path().join("Nexo.exe");
        fs::write(&exe, "old").unwrap();
        fs::write(temp.path().join("LEEME.txt"), "de otro programa").unwrap();
        fs::remove_file(package.join("Nexo.exe")).unwrap();
        assert!(install(&package, &exe).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "old");
        fs::write(package.join("Nexo.exe"), "new").unwrap();
        install(&package, &exe).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "new");
        let text = fs::read_to_string(temp.path().join("LEEME.txt")).unwrap();
        assert_eq!(text, "de otro programa");
        assert!(!temp.path().join("LICENCIA.txt").exists());
    }

    #[test]
    fn something_that_does_not_start_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let fake = temp.path().join("Nexo.exe");
        fs::write(&fake, "no es un programa").unwrap();
        assert!(try_out(&fake).is_err());
    }
}
