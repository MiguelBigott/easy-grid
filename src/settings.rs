//! Preferencias que se recuerdan entre sesiones, en `%APPDATA%\EasyGrid\ajustes.txt`
//! (texto simple `clave=valor`, una por línea).

use std::path::PathBuf;

use eframe::egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub dark: bool,
    /// espaciado entre fotos, en px sobre 1080 de ancho
    pub gap_px: f32,
    /// redondeo de las esquinas, en px sobre 1080 de ancho
    pub radius_px: f32,
    pub outer: bool,
    pub background: Color32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { dark: true, gap_px: 2.0, radius_px: 0.0, outer: true, background: Color32::WHITE }
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("EasyGrid").join("ajustes.txt"))
}

/// Lee las preferencias; lo que falte o no se entienda queda con su valor de fábrica.
pub fn load() -> Settings {
    let mut s = Settings::default();
    let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return s };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "tema" => s.dark = value != "claro",
            "espaciado" => {
                if let Ok(v) = value.parse::<f32>() {
                    s.gap_px = v.clamp(0.0, 60.0);
                }
            }
            "esquinas" => {
                if let Ok(v) = value.parse::<f32>() {
                    s.radius_px = v.clamp(0.0, 80.0);
                }
            }
            "margen" => s.outer = value != "no",
            "fondo" => {
                if let Some(c) = parse_color(value) {
                    s.background = c;
                }
            }
            _ => {}
        }
    }
    s
}

pub fn save(s: &Settings) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let [r, g, b, a] = s.background.to_srgba_unmultiplied();
    let text = format!(
        "tema={}\nespaciado={}\nesquinas={}\nmargen={}\nfondo=#{r:02x}{g:02x}{b:02x}{a:02x}\n",
        if s.dark { "oscuro" } else { "claro" },
        s.gap_px.round(),
        s.radius_px.round(),
        if s.outer { "si" } else { "no" },
    );
    let _ = std::fs::write(p, text);
}

fn parse_color(v: &str) -> Option<Color32> {
    let hex = v.strip_prefix('#')?;
    if hex.len() != 8 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Color32::from_rgba_unmultiplied(byte(0)?, byte(2)?, byte(4)?, byte(6)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_round_trip() {
        for c in [Color32::WHITE, Color32::TRANSPARENT, Color32::from_rgb(0xf5, 0xef, 0xe6), Color32::from_rgb(1, 2, 3)] {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            assert_eq!(parse_color(&format!("#{r:02x}{g:02x}{b:02x}{a:02x}")), Some(c));
        }
        assert_eq!(parse_color("blanco"), None);
    }
}
