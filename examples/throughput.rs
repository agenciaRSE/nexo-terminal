use nexo_terminal::terminal::*;
use std::io::Write;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut file = std::io::BufWriter::new(std::fs::File::create(dir.path().join("sample.txt"))?);
    let line = "NEXO bench | 0123456789abcdef 0123456789abcdef 0123456789abcdef\r\n";
    for _ in 0..40000 {
        file.write_all(line.as_bytes())?
    }
    file.write_all(b"END-OF-SAMPLE\r\n")?;
    drop(file);
    let pool = Terminals::default();
    let (tx, rx) = channel();
    pool.open(
        1,
        "cmd",
        Some(dir.path().display().to_string()),
        120,
        30,
        move |msg| tx.send(msg).is_ok(),
    )?;
    let mut start = Instant::now();
    let mut bytes = 0;
    let mut packets = 0;
    let mut left = 5;
    let mut ready = false;
    let mut tail = String::new();
    while let Packet::Bytes(chunk) = rx.recv_timeout(Duration::from_secs(30))? {
        bytes += chunk.len();
        packets += 1;
        pool.ack(1, chunk.len());
        tail.push_str(&String::from_utf8_lossy(&chunk));
        if tail.contains("\x1b[6n") {
            pool.write(1, "\x1b[1;1R")?;
            tail.clear()
        }
        if (!ready && tail.contains('>')) || tail.contains("END-OF-SAMPLE") {
            if ready {
                println!(
                    "{} B / {} mensajes, {:.2} MiB/s, {:.1} ms",
                    bytes,
                    packets,
                    bytes as f64 / 1048576. / start.elapsed().as_secs_f64(),
                    start.elapsed().as_secs_f64() * 1000.
                );
                left -= 1;
                if left == 0 {
                    break;
                }
            }
            ready = true;
            tail.clear();
            bytes = 0;
            packets = 0;
            start = Instant::now();
            pool.write(1, "type sample.txt\r")?;
        }
        if tail.len() > 256 {
            tail = tail
                .chars()
                .rev()
                .take(40)
                .collect::<String>()
                .chars()
                .rev()
                .collect()
        }
    }
    pool.close_all();
    anyhow::ensure!(left == 0);
    Ok(())
}
