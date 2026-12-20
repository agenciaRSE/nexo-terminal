//! Round trip from the Rust writer through an actual CMD session back to the reader.
//! A blank Enter is not a useful proxy for keystroke latency, so we use a shell
//! expansion that cannot occur in the echoed command. No UI, model, or disk writes.
use anyhow::{Result, bail};
use nexo_terminal::terminal::{Packet, Terminals};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

fn wait(pool: &Terminals, rx: &Receiver<Packet>, until: &str) -> Result<()> {
    let mut buffer = String::new();
    let deadline = Instant::now() + Duration::from_secs(8);
    while let Packet::Bytes(chunk) =
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?
    {
        pool.ack(1, chunk.len());
        buffer.push_str(&String::from_utf8_lossy(&chunk));
        if buffer.contains("\x1b[6n") {
            pool.write(1, "\x1b[1;1R")?;
            buffer.clear()
        }
        if buffer.contains(until) {
            return Ok(());
        }
    }
    bail!("El intérprete terminó antes de responder")
}
fn quantile(values: &[f64], p: usize) -> f64 {
    values[(values.len() * p).div_ceil(100) - 1]
}
fn main() -> Result<()> {
    let (tx, rx) = channel();
    let pool = Terminals::default();
    let cold = Instant::now();
    pool.open(1, "cmd", None, 120, 30, move |msg| tx.send(msg).is_ok())?;
    wait(&pool, &rx, ">")?;
    println!("Inicio CMD {:.1} ms", cold.elapsed().as_secs_f64() * 1000.);
    pool.write(1, "set NEXO_LATENCY=ACK\r")?;
    for (mode, gap) in [("interactivo", 20), ("continuo", 0)] {
        let mut results = Vec::with_capacity(80);
        for i in 0..85 {
            if gap > 0 {
                std::thread::sleep(Duration::from_millis(gap))
            }
            let key = format!("NEXO-ACK-{i:04}-DONE");
            let input = format!("echo NEXO-%NEXO_LATENCY%-{i:04}-DONE\r");
            let start = Instant::now();
            pool.write(1, &input)?;
            wait(&pool, &rx, &key)?;
            let ms = start.elapsed().as_secs_f64() * 1000.;
            if i >= 5 {
                results.push(ms)
            }
        }
        results.sort_by(f64::total_cmp);
        println!(
            "{mode}, n={}: p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms",
            results.len(),
            quantile(&results, 50),
            quantile(&results, 95),
            quantile(&results, 99)
        );
    }
    pool.close_all();
    Ok(())
}
