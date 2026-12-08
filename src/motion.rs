//! Movimiento de la interfaz, con las curvas y tiempos de la guía de estilo:
//! todo responde a una acción, lo que llega entra con calma, lo que se va sale
//! rápido, nada se encoge ni rebota, y con «reducir movimiento» todo es inmediato.

use std::sync::atomic::{AtomicBool, Ordering};

/// Cambio de tema (revelado circular). Máximo de la guía para cambios grandes.
pub const THEME: f64 = 0.46;
/// Las fotos se reacomodan al cambiar el diseño, el formato o el contenido.
pub const LAYOUT: f64 = 0.42;
/// Hovers y anillos de selección.
pub const HOVER: f32 = 0.2;
/// Entrada de avisos y velos.
pub const ENTER: f64 = 0.42;
/// Salida de avisos y velos.
pub const EXIT: f64 = 0.22;

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Lee la preferencia de Windows («Efectos de animación» en Accesibilidad).
pub fn refresh() {
    REDUCED.store(!system_animations(), Ordering::Relaxed);
}

/// true si el usuario pidió reducir el movimiento.
pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Duración efectiva: cero con «reducir movimiento».
pub fn secs(d: f32) -> f32 {
    if reduced() { 0.0 } else { d }
}

#[cfg(windows)]
fn system_animations() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
    let mut on: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION escribe un BOOL en el puntero recibido.
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
    ok == 0 || on != 0
}

#[cfg(not(windows))]
fn system_animations() -> bool {
    true
}

/// Entradas al estilo iOS: `cubic-bezier(.32, .72, 0, 1)`.
pub fn enter(x: f32) -> f32 {
    cubic_bezier(x, 0.32, 0.72, 0.0, 1.0)
}

/// Salidas: lo que se va acelera, `cubic-bezier(.4, 0, 1, 1)`.
pub fn exit(x: f32) -> f32 {
    cubic_bezier(x, 0.4, 0.0, 1.0, 1.0)
}

/// Revelado del tema: empieza lento, cruza rápido y frena, `cubic-bezier(.6, 0, .3, 1)`.
pub fn theme(x: f32) -> f32 {
    cubic_bezier(x, 0.6, 0.0, 0.3, 1.0)
}

/// Progreso 0..1 de una animación que empezó en `start` y dura `dur` segundos.
pub fn progress(now: f64, start: f64, dur: f64) -> f32 {
    if dur <= 0.0 { 1.0 } else { ((now - start) / dur).clamp(0.0, 1.0) as f32 }
}

fn cubic_bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let curve = |t: f32, a: f32, b: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    // busca el t cuya x coincide (la x de la curva es creciente)
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) * 0.5;
        if curve(mid, x1, x2) < x { lo = mid } else { hi = mid }
    }
    curve((lo + hi) * 0.5, y1, y2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_and_end_in_place() {
        for f in [enter, exit, theme] {
            assert!(f(0.0).abs() < 1e-3);
            assert!((f(1.0) - 1.0).abs() < 1e-3);
            // monótonas: nada vuelve atrás ni rebota
            let mut prev = 0.0;
            for i in 1..=100 {
                let y = f(i as f32 / 100.0);
                assert!(y + 1e-4 >= prev && y <= 1.0 + 1e-4);
                prev = y;
            }
        }
        // la entrada llega rápido (desacelera), la salida arranca lento (acelera)
        assert!(enter(0.3) > 0.6);
        assert!(exit(0.3) < 0.2);
    }
}
