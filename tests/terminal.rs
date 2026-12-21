#![cfg(windows)]
use nexo_terminal::terminal::*;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

fn open(pool: &Terminals, id: u32, shell: &str) -> Receiver<Packet> {
    let (tx, rx) = channel();
    pool.open(id, shell, None, 100, 26, move |msg| tx.send(msg).is_ok())
        .unwrap();
    rx
}
fn read(pool: &Terminals, id: u32, rx: &Receiver<Packet>, until: &str) -> String {
    let mut buf = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Packet::Bytes(bytes)) => {
                pool.ack(id, bytes.len());
                buf.extend_from_slice(&bytes);
                if buf.windows(4).any(|s| s == b"\x1b[6n") && !buf.contains(&0) {
                    pool.write(id, "\x1b[1;1R").unwrap();
                    buf.push(0);
                }
                if String::from_utf8_lossy(&buf).contains(until) {
                    return String::from_utf8_lossy(&buf).into();
                }
            }
            Ok(Packet::Exit(_)) => break,
            Err(_) => {}
        }
    }
    panic!(
        "No se recibió {until:?}. Salida: {:?}",
        String::from_utf8_lossy(&buf[..buf.len().min(2000)])
    )
}

#[test]
fn separate_consoles_keep_state_and_close_independently() {
    let pool = Terminals::default();
    let a = open(&pool, 1, "cmd");
    let b = open(&pool, 2, "cmd");
    for (id, rx) in [(1, &a), (2, &b)] {
        read(&pool, id, rx, ">");
        pool.resize(id, 118, 32).unwrap();
    }
    pool.write(1, "set NEXO_TEST=first\r").unwrap();
    pool.write(2, "set NEXO_TEST=second\r").unwrap();
    pool.write(1, "echo BEFORE-%NEXO_TEST%-DONE\r").unwrap();
    let out = read(&pool, 1, &a, "BEFORE-first-DONE");
    assert!(!out.contains("second"));
    pool.close(1);
    assert!(pool.write(1, "test").is_err());
    pool.write(2, "echo BEFORE-%NEXO_TEST%-DONE\r").unwrap();
    read(&pool, 2, &b, "BEFORE-second-DONE");
    pool.write(2, "exit 7\r").unwrap();
    loop {
        if let Packet::Exit(code) = b.recv_timeout(Duration::from_secs(5)).unwrap() {
            assert_eq!(code, 7);
            break;
        }
    }
    pool.close(2);
}

#[test]
fn powershell_starts_in_the_literal_folder_selected_for_a_new_tab() {
    let root = tempfile::tempdir().unwrap();
    let name = "Diseño de pruebas & García [2]";
    let path = root.path().join(name);
    std::fs::create_dir(&path).unwrap();
    let pool = Terminals::default();
    let (tx, rx) = channel();
    pool.open(
        1,
        "powershell",
        Some(path.to_str().unwrap().into()),
        240,
        26,
        move |packet| tx.send(packet).is_ok(),
    )
    .unwrap();
    let prompt = read(&pool, 1, &rx, name);
    pool.close_all();
    assert!(prompt.contains("NEXO;"));
}

#[test]
fn powershell_reports_completed_commands_and_reads_interactive_input() {
    let pool = Terminals::default();
    let rx = open(&pool, 3, "powershell");
    let init = read(&pool, 3, &rx, "NEXO;");
    let header = init.split_once("NEXO;").unwrap().1;
    let cmd = header.split(';').nth(3).unwrap_or_default();
    assert!(
        cmd.starts_with('\u{7}') || cmd.starts_with('\u{1b}'),
        "El arranque creó un bloque interno."
    );
    pool.write(3, "$part='PRUEBA'; Write-Output ($part + '-OK')\r")
        .unwrap();
    let mut output = read(&pool, 3, &rx, "PRUEBA-OK");
    if !output.contains("NEXO;") {
        output.push_str(&read(&pool, 3, &rx, "NEXO;"))
    }
    assert!(output.contains("NEXO;"));
    pool.write(
        3,
        "$value=Read-Host 'Entrada de prueba'; Write-Output ('LEIDO-'+$value)\r",
    )
    .unwrap();
    read(&pool, 3, &rx, "Entrada de prueba:");
    pool.write(3, "interactivo\r").unwrap();
    read(&pool, 3, &rx, "LEIDO-interactivo");
    pool.close(3);
}

#[test]
fn burst_is_batched_and_preserves_every_row() {
    let dir = tempfile::tempdir().unwrap();
    let line = "NEXO-ROW-0123456789-abcdefgh-00";
    std::fs::write(
        dir.path().join("burst.txt"),
        format!("{line}\r\n").repeat(12000) + "STOP-MARKER\r\n",
    )
    .unwrap();
    let pool = Terminals::default();
    let (tx, rx) = channel();
    pool.open(
        1,
        "cmd",
        Some(dir.path().display().to_string()),
        110,
        24,
        move |m| tx.send(m).is_ok(),
    )
    .unwrap();
    read(&pool, 1, &rx, ">");
    pool.write(1, "type burst.txt\r").unwrap();
    let mut packets = 0;
    let mut data = Vec::new();
    let mut visible = String::new();
    while let Packet::Bytes(chunk) = rx.recv_timeout(Duration::from_secs(8)).unwrap_or_else(|e| {
        panic!(
            "{e:?}; {packets} mensajes, {} bytes. Inicio {:?}. Final {:?}. Marcador en {:?}",
            data.len(),
            String::from_utf8_lossy(&data[..data.len().min(120)]),
            String::from_utf8_lossy(&data[data.len().saturating_sub(240)..]),
            String::from_utf8_lossy(&data).find("STOP-MARKER")
        )
    }) {
        packets += 1;
        pool.ack(1, chunk.len());
        let start = data.len().saturating_sub("STOP-MARKER".len() - 1);
        data.extend_from_slice(&chunk);
        if String::from_utf8_lossy(&data[start..]).contains("STOP-MARKER") {
            visible = String::from_utf8_lossy(&data).into();
            break;
        }
    }
    pool.close_all();
    assert_eq!(visible.matches(line).count(), 12000);
    assert!(packets < 2000, "Demasiados mensajes por ráfaga: {packets}");
}

#[test]
fn rejects_fake_shells_bad_sizes_duplicate_ids_and_huge_writes() {
    let pool = Terminals::default();
    assert!(
        pool.open(1, "cmd.exe /c echo test", None, 80, 24, |_| true)
            .is_err()
    );
    assert!(pool.open(1, "cmd", None, 0, 5000, |_| true).is_err());
    let _rx = open(&pool, 1, "cmd");
    assert!(pool.open(1, "cmd", None, 80, 24, |_| true).is_err());
    assert!(pool.write(1, &"a".repeat(90_000)).is_err());
    pool.close(1);
    pool.close(1);
}
