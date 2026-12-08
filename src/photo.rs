//! Fotos: carga (con orientación EXIF), miniaturas para la vista previa,
//! transformaciones (rotar/voltear) y el encuadre dentro de cada celda.

use std::path::{Path, PathBuf};

use eframe::egui::ColorImage;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, metadata::Orientation};

/// Lado máximo de las miniaturas que se usan en pantalla.
pub const THUMB_SIZE: u32 = 1024;

/// Extensiones que la app sabe abrir.
pub const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Abre una imagen a resolución completa y la endereza según su EXIF.
pub fn load_oriented(path: &Path) -> Result<DynamicImage, String> {
    let err = |e: image::ImageError| format!("{}: {e}", path.display());
    let mut reader = ImageReader::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .with_guessed_format()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    reader.no_limits();
    let mut decoder = reader.into_decoder().map_err(err)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(err)?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Resultado de cargar una foto en segundo plano.
pub struct Loaded {
    pub path: PathBuf,
    /// Miniatura ya convertida al formato de textura (alfa premultiplicado), lista
    /// para subirla a la GPU sin trabajo en el hilo de la ventana.
    pub image: ColorImage,
    /// Tamaño original ya enderezado.
    pub size: (u32, u32),
}

fn texture_image(thumb: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([thumb.width() as usize, thumb.height() as usize], thumb.as_raw())
}

pub fn load_thumbnail(path: &Path) -> Result<Loaded, String> {
    let img = load_oriented(path)?;
    let size = (img.width(), img.height());
    let image = texture_image(&img.thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgba8());
    Ok(Loaded { path: path.to_path_buf(), image, size })
}

/// Guarda una imagen pegada (por ejemplo, un recorte) como PNG para poder
/// exportarla luego a tamaño completo, y prepara su miniatura.
pub fn save_pasted(img: RgbaImage, path: PathBuf) -> Result<Loaded, String> {
    if img.width() == 0 || img.height() == 0 {
        return Err("la imagen pegada está vacía".into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("la imagen pegada ({e})"))?;
    }
    img.save(&path).map_err(|e| format!("la imagen pegada ({e})"))?;
    let size = (img.width(), img.height());
    let image = texture_image(&DynamicImage::ImageRgba8(img).thumbnail(THUMB_SIZE, THUMB_SIZE).to_rgba8());
    Ok(Loaded { path, image, size })
}

/// Giros y espejo que el usuario aplica a una foto.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform {
    /// cuartos de vuelta en sentido horario (0..4)
    pub quarter_turns: u8,
    pub flip_h: bool,
}

impl Transform {
    /// Punto de la textura original que se ve en `d`, un punto 0..1 de la foto
    /// ya girada y espejada. Así se gira al dibujar, sin rehacer la textura.
    pub fn texture_uv(&self, d: [f32; 2]) -> [f32; 2] {
        let [mut u, mut v] = d;
        // deshace cada cuarto de vuelta horario: (u, v) ← (v, 1 − u)
        for _ in 0..self.quarter_turns % 4 {
            (u, v) = (v, 1.0 - u);
        }
        // y luego el espejo, que se aplicó primero
        if self.flip_h {
            u = 1.0 - u;
        }
        [u, v]
    }

    #[cfg(test)]
    pub fn apply(&self, img: &RgbaImage) -> RgbaImage {
        let flipped;
        let src = if self.flip_h {
            flipped = image::imageops::flip_horizontal(img);
            &flipped
        } else {
            img
        };
        match self.quarter_turns % 4 {
            1 => image::imageops::rotate90(src),
            2 => image::imageops::rotate180(src),
            3 => image::imageops::rotate270(src),
            _ => src.clone(),
        }
    }

    pub fn apply_dynamic(&self, img: DynamicImage) -> DynamicImage {
        let img = if self.flip_h { img.fliph() } else { img };
        match self.quarter_turns % 4 {
            1 => img.rotate90(),
            2 => img.rotate180(),
            3 => img.rotate270(),
            _ => img,
        }
    }

    pub fn swaps_axes(&self) -> bool {
        self.quarter_turns % 2 == 1
    }
}

/// Encuadre de la foto dentro de su celda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// 1.0 = llena la celda justo; más = acercar
    pub zoom: f32,
    /// -1..1 en cada eje: hacia dónde se desplaza la ventana visible
    pub offset: [f32; 2],
}

impl Default for Framing {
    fn default() -> Self {
        Framing { zoom: 1.0, offset: [0.0, 0.0] }
    }
}

pub const MAX_ZOOM: f32 = 5.0;

impl Framing {
    /// Ventana visible de la foto en coordenadas UV [u0, v0, u1, v1].
    pub fn window(&self, img_aspect: f32, cell_aspect: f32) -> [f32; 4] {
        let (fw, fh) = self.visible_fraction(img_aspect, cell_aspect);
        let cx = 0.5 + self.offset[0].clamp(-1.0, 1.0) * (1.0 - fw) * 0.5;
        let cy = 0.5 + self.offset[1].clamp(-1.0, 1.0) * (1.0 - fh) * 0.5;
        [cx - fw * 0.5, cy - fh * 0.5, cx + fw * 0.5, cy + fh * 0.5]
    }

    fn visible_fraction(&self, img_aspect: f32, cell_aspect: f32) -> (f32, f32) {
        let (fw, fh) = if img_aspect > cell_aspect {
            (cell_aspect / img_aspect, 1.0)
        } else {
            (1.0, img_aspect / cell_aspect)
        };
        let z = self.zoom.clamp(1.0, MAX_ZOOM);
        (fw / z, fh / z)
    }

    /// Mueve la foto `delta` píxeles dentro de una celda de `cell` píxeles.
    pub fn pan(&mut self, delta: [f32; 2], cell: [f32; 2], img_aspect: f32) {
        let (fw, fh) = self.visible_fraction(img_aspect, cell[0] / cell[1].max(1.0));
        for (axis, frac) in [(0, fw), (1, fh)] {
            let slack = (1.0 - frac) * 0.5;
            if slack > 1e-4 && cell[axis] > 0.0 {
                let uv = delta[axis] / cell[axis] * frac;
                self.offset[axis] = (self.offset[axis] - uv / slack).clamp(-1.0, 1.0);
            }
        }
    }
}

/// Una foto dentro del collage.
pub struct Photo {
    /// identidad estable (sigue a la foto aunque cambie de lugar)
    pub uid: u64,
    pub path: PathBuf,
    pub name: String,
    pub size: (u32, u32),
    pub transform: Transform,
    pub framing: Framing,
    pub texture: Option<eframe::egui::TextureHandle>,
}

impl Photo {
    pub fn new(uid: u64, path: PathBuf, size: (u32, u32)) -> Self {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Photo {
            uid,
            path,
            name,
            size,
            transform: Transform::default(),
            framing: Framing::default(),
            texture: None,
        }
    }

    /// Proporción ancho/alto tal como se ve (con giros aplicados).
    pub fn aspect(&self) -> f32 {
        let (w, h) = (self.size.0.max(1) as f32, self.size.1.max(1) as f32);
        if self.transform.swaps_axes() { h / w } else { w / h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_covers_cell() {
        let f = Framing::default();
        // Foto horizontal 2:1 en celda cuadrada: se ve la mitad central.
        let w = f.window(2.0, 1.0);
        assert!((w[0] - 0.25).abs() < 1e-5 && (w[2] - 0.75).abs() < 1e-5);
        assert!(w[1].abs() < 1e-5 && (w[3] - 1.0).abs() < 1e-5);
    }

    /// Girar con coordenadas de textura debe mostrar exactamente los mismos
    /// píxeles que girar la imagen de verdad.
    #[test]
    fn texture_uv_matches_real_rotation() {
        let (w, h) = (5u32, 3u32);
        let img = RgbaImage::from_fn(w, h, |x, y| image::Rgba([x as u8 * 40, y as u8 * 80, 7, 255]));
        for quarter_turns in 0..4 {
            for flip_h in [false, true] {
                let t = Transform { quarter_turns, flip_h };
                let real = t.apply(&img);
                for (x, y, px) in real.enumerate_pixels() {
                    let d = [(x as f32 + 0.5) / real.width() as f32, (y as f32 + 0.5) / real.height() as f32];
                    let [u, v] = t.texture_uv(d);
                    let (sx, sy) = ((u * w as f32).floor() as u32, (v * h as f32).floor() as u32);
                    assert_eq!(img.get_pixel(sx, sy), px, "{t:?} en ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn pan_stays_inside() {
        let mut f = Framing::default();
        f.pan([-10_000.0, 0.0], [100.0, 100.0], 2.0);
        let w = f.window(2.0, 1.0);
        assert!((w[2] - 1.0).abs() < 1e-5);
    }
}
