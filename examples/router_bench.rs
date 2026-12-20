use nexo_terminal::router::*;
use std::{hint::black_box, time::Instant};

fn main() {
    let mut models = Vec::new();
    for p in [Provider::Codex, Provider::Claude, Provider::Ollama] {
        for tier in [Tier::Quick, Tier::Standard, Tier::Deep] {
            models.push(Model::new(p, &format!("test-{tier:?}"), tier));
        }
    }
    let short = Request::new("Analiza este error de PowerShell al listar archivos");
    let mut long=Request::new(&"Migración de un servicio de terminal en Rust con requisitos de latencia y pruebas de regresión. ".repeat(24));
    long.review = true;
    for (name, request, n) in [("Una etapa", &short, 20000), ("Dos etapas", &long, 5000)] {
        let mut results = [0f64; 5];
        for value in &mut results {
            let start = Instant::now();
            for _ in 0..n {
                black_box(route(black_box(request), black_box(&models), &[]).unwrap());
            }
            *value = start.elapsed().as_nanos() as f64 / n as f64 / 1000.;
        }
        results.sort_by(f64::total_cmp);
        println!(
            "{name}: {:.2} µs por decisión, muestras {results:.2?}",
            results[2]
        );
    }
}
