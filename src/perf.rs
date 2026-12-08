//! Medición opcional del rendimiento. Solo se activa con la variable de entorno
//! `EASYGRID_PERF=1`: cada segundo anota en `%TEMP%\easygrid-perf.log` cuántos
//! cuadros se dibujaron y cuánto tardó la lógica de cada uno.

use std::io::Write;
use std::time::{Duration, Instant};

pub struct Perf {
    file: std::fs::File,
    window_start: Instant,
    frames: u32,
    total: Duration,
    max: Duration,
    /// CPU del cuadro completo según eframe (lógica + teselado)
    cpu_total: f32,
    cpu_max: f32,
}

impl Perf {
    pub fn from_env() -> Option<Perf> {
        std::env::var_os("EASYGRID_PERF")?;
        let path = std::env::temp_dir().join("easygrid-perf.log");
        let file = std::fs::File::create(path).ok()?;
        Some(Perf {
            file,
            window_start: Instant::now(),
            frames: 0,
            total: Duration::ZERO,
            max: Duration::ZERO,
            cpu_total: 0.0,
            cpu_max: 0.0,
        })
    }

    /// Anota cuánto tardó una tarea concreta (por ejemplo, recalcular diseños).
    pub fn note(&mut self, what: &str, took: Duration, photos: usize) {
        let _ = writeln!(self.file, "        {what}: {:.2}ms con {photos} fotos", took.as_secs_f32() * 1000.0);
    }

    pub fn frame(&mut self, logic: Duration, cpu: Option<f32>, photos: usize) {
        self.frames += 1;
        self.total += logic;
        self.max = self.max.max(logic);
        let cpu = cpu.unwrap_or(0.0);
        self.cpu_total += cpu;
        self.cpu_max = self.cpu_max.max(cpu);
        let elapsed = self.window_start.elapsed();
        if elapsed >= Duration::from_secs(1) {
            let n = self.frames.max(1) as f32;
            let _ = writeln!(
                self.file,
                "{:>6.1}s fotos={photos:>3} cuadros={:>3} logica_prom={:>6.2}ms logica_max={:>6.2}ms cpu_prom={:>6.2}ms cpu_max={:>6.2}ms",
                elapsed.as_secs_f32(),
                self.frames,
                self.total.as_secs_f32() * 1000.0 / n,
                self.max.as_secs_f32() * 1000.0,
                self.cpu_total * 1000.0 / n,
                self.cpu_max * 1000.0,
            );
            self.window_start = Instant::now();
            self.frames = 0;
            self.total = Duration::ZERO;
            self.max = Duration::ZERO;
            self.cpu_total = 0.0;
            self.cpu_max = 0.0;
        }
    }
}
