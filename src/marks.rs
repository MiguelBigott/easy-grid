//! Dibujos (pincel) y textos sobre el collage.
//!
//! Viven en unidades del ancho del lienzo, igual que las celdas: se ven igual en
//! pantalla que al copiar o exportar, a cualquier tamaño.

use std::path::Path;
use std::sync::OnceLock;

use eframe::egui::{Color32, FontFamily, FontId};

/// Familias de egui con la letra de los textos (ver `theme::install_fonts`).
pub const FAMILY: &str = "nota";
pub const FAMILY_BOLD: &str = "nota-negrita";

/// Segoe UI, la letra de Windows y de Easy Grid. La misma se usa en pantalla y al
/// exportar, así que el texto sale idéntico.
pub fn font_bytes(bold: bool) -> Option<&'static [u8]> {
    static REGULAR: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    static BOLD: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let (cell, name) = if bold { (&BOLD, "segoeuib.ttf") } else { (&REGULAR, "segoeui.ttf") };
    cell.get_or_init(|| std::fs::read(Path::new(r"C:\Windows\Fonts").join(name)).ok()).as_deref()
}

pub fn font_id(bold: bool, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name((if bold { FAMILY_BOLD } else { FAMILY }).into()))
}

/// Colores del pincel y del texto: blanco, negro y los de sistema de Apple.
pub const COLORS: [Color32; 8] = [
    Color32::from_rgb(0xff, 0xff, 0xff),
    Color32::from_rgb(0x1d, 0x1d, 0x1f),
    Color32::from_rgb(0xff, 0x3b, 0x30),
    Color32::from_rgb(0xff, 0x95, 0x00),
    Color32::from_rgb(0xff, 0xcc, 0x00),
    Color32::from_rgb(0x34, 0xc7, 0x59),
    Color32::from_rgb(0x00, 0x7a, 0xff),
    Color32::from_rgb(0xaf, 0x52, 0xde),
];

pub const COLOR_NAMES: [&str; 8] = ["Blanco", "Negro", "Rojo", "Naranja", "Amarillo", "Verde", "Azul", "Morado"];

/// Un trazo del pincel.
#[derive(Clone, Debug)]
pub struct Ink {
    pub points: Vec<[f32; 2]>,
    pub color: Color32,
    /// grosor, en ancho del lienzo
    pub width: f32,
}

/// Estilo de un texto: lo único que se puede cambiar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    /// tamaño de la letra, en ancho del lienzo
    pub size: f32,
    /// color de la letra
    pub color: Color32,
    pub bold: bool,
    /// marco sólido detrás para resaltar
    pub frame: bool,
    /// color del marco
    pub frame_color: Color32,
}

impl TextStyle {
    /// Margen del marco alrededor del texto (horizontal, vertical).
    pub fn pad(&self) -> [f32; 2] {
        [self.size * 0.32, self.size * 0.14]
    }

    pub fn radius(&self) -> f32 {
        self.size * 0.24
    }
}

/// Un texto en el collage. `pos` es la esquina superior izquierda del marco.
#[derive(Clone, Debug)]
pub struct Note {
    pub uid: u64,
    pub text: String,
    pub pos: [f32; 2],
    pub style: TextStyle,
}

#[derive(Clone, Debug)]
pub enum Mark {
    Ink(Ink),
    Note(Note),
}

/// Blanco o casi negro sobre `bg`: blanco salvo que el negro se lea claramente
/// mejor (amarillo, blanco, verde…). Sirve para proponer el color del marco.
pub fn contrast(bg: Color32) -> Color32 {
    let lin = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let l = 0.2126 * lin(bg.r()) + 0.7152 * lin(bg.g()) + 0.0722 * lin(bg.b());
    let with_white = 1.05 / (l + 0.05);
    let with_black = (l + 0.05) / 0.05;
    if with_black < with_white * 2.0 { Color32::WHITE } else { Color32::from_rgb(0x1d, 0x1d, 0x1f) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_text_has_contrast() {
        assert_eq!(contrast(COLORS[0]), Color32::from_rgb(0x1d, 0x1d, 0x1f)); // blanco → letra negra
        assert_eq!(contrast(COLORS[1]), Color32::WHITE); // negro → letra blanca
        assert_eq!(contrast(COLORS[4]), Color32::from_rgb(0x1d, 0x1d, 0x1f)); // amarillo → negra
        assert_eq!(contrast(COLORS[6]), Color32::WHITE); // azul → blanca
        assert_eq!(contrast(COLORS[2]), Color32::WHITE); // rojo → blanca
        assert_eq!(contrast(COLORS[7]), Color32::WHITE); // morado → blanca
    }
}
