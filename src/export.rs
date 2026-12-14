//! Exportación del collage a resolución completa (PNG o JPG).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{Rgba, RgbaImage, imageops};
use rayon::prelude::*;

use crate::layout::Cell;
use crate::photo::{self, Framing, Transform};

pub struct ExportItem {
    pub path: PathBuf,
    pub transform: Transform,
    pub framing: Framing,
}

/// Dibujo o texto ya resuelto para exportar, en unidades del ancho del lienzo.
#[derive(Clone, Debug)]
pub enum ExportMark {
    Ink {
        points: Vec<[f32; 2]>,
        color: [u8; 4],
        width: f32,
    },
    Text {
        /// cada letra con su punto de partida sobre la línea base (de egui, igual que en pantalla)
        glyphs: Vec<(char, [f32; 2])>,
        /// tamaño de la letra
        em: f32,
        bold: bool,
        color: [u8; 4],
        /// marco: rectángulo [x0, y0, x1, y1], radio y color
        frame: Option<([f32; 4], f32, [u8; 4])>,
    },
}

pub struct ExportJob {
    pub items: Vec<ExportItem>,
    /// dibujos y textos encima de las fotos, en orden
    pub marks: Vec<ExportMark>,
    pub cells: Vec<Cell>,
    pub width: u32,
    pub canvas_aspect: f32,
    pub background: [u8; 4],
    /// radio de las esquinas como fracción del ancho del lienzo
    pub radius: f32,
    pub output: PathBuf,
}

/// Lado más largo de la imagen final como máximo (8192 px: unos 67 megapíxeles).
/// Más grande agotaría la memoria y el portapapeles sin que se note en pantalla.
pub const MAX_SIDE: f32 = 8192.0;
/// Ancho mínimo, aunque las fotos sean chicas.
pub const MIN_WIDTH: f32 = 1080.0;

/// Ancho de máxima calidad: aquel en el que ninguna foto se achica. La foto con más
/// detalle para su espacio queda píxel por píxel y las demás nunca pierden resolución.
/// `sources` son el tamaño de cada foto ya girada y su encuadre.
pub fn max_quality_width(sources: &[((u32, u32), Framing)], cells: &[Cell], canvas_aspect: f32) -> u32 {
    let mut width = MIN_WIDTH;
    for (((pw, ph), framing), c) in sources.iter().zip(cells) {
        if c.w <= 1e-6 || c.h <= 1e-6 || *pw == 0 || *ph == 0 {
            continue;
        }
        let win = framing.window(*pw as f32 / *ph as f32, c.aspect());
        let visible = (win[2] - win[0]) * *pw as f32;
        width = width.max(visible / c.w);
    }
    let cap = if canvas_aspect >= 1.0 { MAX_SIDE } else { MAX_SIDE * canvas_aspect };
    width.min(cap).round().max(16.0) as u32
}

/// Renderiza y guarda. `done` cuenta fotos ya procesadas.
pub fn run(job: ExportJob, done: Arc<AtomicUsize>) -> Result<PathBuf, String> {
    let canvas = render(&job, &done)?;
    save(&canvas, &job.output)?;
    Ok(job.output)
}

pub fn render(job: &ExportJob, done: &AtomicUsize) -> Result<RgbaImage, String> {
    let w = job.width.max(16);
    let h = ((w as f32) / job.canvas_aspect).round().max(16.0) as u32;
    let scale = w as f32;
    let radius = job.radius * scale;

    // Pocas fotos a la vez: las originales pueden pesar cientos de MB descomprimidas.
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(4);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;

    let tiles: Vec<Result<(u32, u32, RgbaImage), String>> = pool.install(|| {
        job.items
            .par_iter()
            .zip(job.cells.par_iter())
            .map(|(item, cell)| {
                let x0 = (cell.x * scale).round().max(0.0) as u32;
                let y0 = (cell.y * scale).round().max(0.0) as u32;
                let x1 = (((cell.x + cell.w) * scale).round() as u32).min(w);
                let y1 = (((cell.y + cell.h) * scale).round() as u32).min(h);
                let (cw, ch) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));

                let img = photo::load_oriented(&item.path)?;
                let img = item.transform.apply_dynamic(img).to_rgba8();
                let tile = crop_to_cell(&img, &item.framing, cw, ch);
                drop(img);
                let tile = round_corners(tile, radius);
                done.fetch_add(1, Ordering::Relaxed);
                Ok((x0, y0, tile))
            })
            .collect()
    });

    let mut canvas = RgbaImage::from_pixel(w, h, Rgba(job.background));
    for tile in tiles {
        let (x, y, tile) = tile?;
        imageops::overlay(&mut canvas, &tile, x as i64, y as i64);
    }
    draw_marks(&mut canvas, &job.marks, scale);
    Ok(canvas)
}

/// Pinta los trazos y textos encima del collage, con bordes suavizados.
/// `scale` pasa de unidades del lienzo a píxeles.
pub fn draw_marks(canvas: &mut RgbaImage, marks: &[ExportMark], scale: f32) {
    use vello_cpu::color::AlphaColor;
    use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, RoundedRect, Shape, Stroke};
    use vello_cpu::{PixmapMut, RasterizerSettings, RenderContext, RenderSettings, Resources, TargetInit};

    let (w, h) = canvas.dimensions();
    if marks.is_empty() || w == 0 || h == 0 || w > u16::MAX as u32 || h > u16::MAX as u32 {
        return;
    }
    let s = scale as f64;
    let color = |c: &[u8; 4]| AlphaColor::from_rgba8(c[0], c[1], c[2], c[3]);
    let settings = RenderSettings { num_threads: 0, ..Default::default() };
    let mut ctx = RenderContext::new_with(w as u16, h as u16, settings);
    for mark in marks {
        match mark {
            ExportMark::Ink { points, color: c, width } => {
                let Some(first) = points.first() else { continue };
                let mut path = BezPath::new();
                path.move_to((first[0] as f64 * s, first[1] as f64 * s));
                if points.len() == 1 {
                    // un clic: un punto redondo
                    path.line_to((first[0] as f64 * s + 0.01, first[1] as f64 * s));
                }
                for p in &points[1..] {
                    path.line_to((p[0] as f64 * s, p[1] as f64 * s));
                }
                ctx.set_paint(color(c));
                ctx.set_stroke(Stroke::new(*width as f64 * s).with_caps(Cap::Round).with_join(Join::Round));
                ctx.stroke_path(&path);
            }
            ExportMark::Text { glyphs, em, bold, color: c, frame } => {
                if let Some((r, radius, fill)) = frame {
                    let rect = RoundedRect::new(r[0] as f64 * s, r[1] as f64 * s, r[2] as f64 * s, r[3] as f64 * s, *radius as f64 * s);
                    ctx.set_paint(color(fill));
                    ctx.fill_path(&rect.to_path(0.1));
                }
                let path = text_path(glyphs, *em * scale, *bold, scale);
                ctx.set_paint(color(c));
                ctx.fill_path(&path);
            }
        }
    }
    ctx.set_transform(Affine::IDENTITY);
    ctx.flush();

    // vello trabaja en alfa premultiplicado
    let raw: &mut [u8] = canvas.as_mut();
    premultiply(raw, true);
    if let Some(target) = PixmapMut::new(w as u16, h as u16, raw) {
        let raster = RasterizerSettings { target_init: TargetInit::SrcOver, ..Default::default() };
        ctx.render_with(target, &mut Resources::new(), raster);
    }
    premultiply(canvas.as_mut(), false);
}

/// Contorno de las letras como un solo trazado, en píxeles.
fn text_path(glyphs: &[(char, [f32; 2])], em_px: f32, bold: bool, scale: f32) -> vello_cpu::kurbo::BezPath {
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::{DrawSettings, OutlinePen};
    use vello_cpu::kurbo::BezPath;

    struct Pen<'a> {
        path: &'a mut BezPath,
        x: f64,
        y: f64,
    }
    impl OutlinePen for Pen<'_> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.path.move_to((self.x + x as f64, self.y - y as f64));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.path.line_to((self.x + x as f64, self.y - y as f64));
        }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            self.path.quad_to((self.x + cx as f64, self.y - cy as f64), (self.x + x as f64, self.y - y as f64));
        }
        fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
            self.path.curve_to(
                (self.x + cx0 as f64, self.y - cy0 as f64),
                (self.x + cx1 as f64, self.y - cy1 as f64),
                (self.x + x as f64, self.y - y as f64),
            );
        }
        fn close(&mut self) {
            self.path.close_path();
        }
    }

    let mut path = BezPath::new();
    let Some(bytes) = crate::marks::font_bytes(bold) else { return path };
    let Ok(font) = skrifa::FontRef::new(bytes) else { return path };
    let (charmap, outlines) = (font.charmap(), font.outline_glyphs());
    for (ch, at) in glyphs {
        if ch.is_whitespace() {
            continue;
        }
        let Some(outline) = charmap.map(*ch).and_then(|id| outlines.get(id)) else { continue };
        let mut pen = Pen { path: &mut path, x: (at[0] * scale) as f64, y: (at[1] * scale) as f64 };
        let _ = outline.draw(DrawSettings::unhinted(Size::new(em_px), LocationRef::default()), &mut pen);
    }
    path
}

/// Pasa de RGBA normal a premultiplicado (`to = true`) o al revés.
fn premultiply(raw: &mut [u8], to: bool) {
    for px in raw.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 255 {
            continue;
        }
        for c in &mut px[..3] {
            *c = if to {
                ((*c as u32 * a + 127) / 255) as u8
            } else if a == 0 {
                0
            } else {
                ((*c as u32 * 255 + a / 2) / a).min(255) as u8
            };
        }
    }
}

/// Recorta la foto con su encuadre y la escala exactamente al tamaño de la celda.
fn crop_to_cell(img: &RgbaImage, framing: &Framing, cw: u32, ch: u32) -> RgbaImage {
    let (iw, ih) = (img.width() as f32, img.height() as f32);
    let win = framing.window(iw / ih, cw as f32 / ch as f32);
    let sx = (win[0] * iw).round().clamp(0.0, iw - 1.0) as u32;
    let sy = (win[1] * ih).round().clamp(0.0, ih - 1.0) as u32;
    let sw = (((win[2] - win[0]) * iw).round() as u32).clamp(1, img.width() - sx);
    let sh = (((win[3] - win[1]) * ih).round() as u32).clamp(1, img.height() - sy);
    let view = imageops::crop_imm(img, sx, sy, sw, sh);

    // Reducciones grandes: primero un paso rápido, luego Lanczos para la nitidez final.
    if sw > cw * 3 && sh > ch * 3 {
        let mid = imageops::thumbnail(&*view, cw * 2, ch * 2);
        imageops::resize(&mid, cw, ch, imageops::FilterType::Lanczos3)
    } else {
        imageops::resize(&*view, cw, ch, imageops::FilterType::Lanczos3)
    }
}

/// Esquinas redondeadas con antialiasing (escribe el alfa).
fn round_corners(mut tile: RgbaImage, radius: f32) -> RgbaImage {
    let (w, h) = (tile.width() as f32, tile.height() as f32);
    let r = radius.min(w * 0.5).min(h * 0.5);
    if r < 0.5 {
        return tile;
    }
    let ri = r.ceil() as u32;
    let (tw, th) = (tile.width(), tile.height());
    for y in (0..ri.min(th)).chain(th.saturating_sub(ri).max(ri.min(th))..th) {
        for x in (0..ri.min(tw)).chain(tw.saturating_sub(ri).max(ri.min(tw))..tw) {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(r, w - r);
            let cy = py.clamp(r, h - r);
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cover = (r - d + 0.5).clamp(0.0, 1.0);
            if cover < 1.0 {
                let p = tile.get_pixel_mut(x, y);
                p.0[3] = (p.0[3] as f32 * cover).round() as u8;
            }
        }
    }
    tile
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{self, Frame};

    /// Crea fotos de prueba de distintos formatos, exporta todos los diseños y
    /// deja los resultados en target/test-output para poder mirarlos.
    #[test]
    fn exports_every_layout() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-output");
        std::fs::create_dir_all(&dir).unwrap();
        let sizes = [(1600, 900), (900, 1600), (1000, 1000), (1200, 800), (800, 1200), (2000, 700), (1080, 1350)];
        let colors = [[230, 80, 80], [80, 160, 230], [90, 200, 120], [240, 190, 60], [170, 100, 220], [60, 200, 200], [240, 130, 40]];
        let mut paths = Vec::new();
        for (i, ((w, h), c)) in sizes.iter().zip(colors).enumerate() {
            // degradado + diagonal para ver bien el recorte
            let img = RgbaImage::from_fn(*w, *h, |x, y| {
                let t = (x + y) as f32 / (*w + *h) as f32;
                let k = if (x as i64 - y as i64 * *w as i64 / *h as i64).abs() < 12 { 0.3 } else { 1.0 };
                Rgba([
                    (c[0] as f32 * (0.6 + 0.4 * t) * k) as u8,
                    (c[1] as f32 * (0.6 + 0.4 * t) * k) as u8,
                    (c[2] as f32 * (0.6 + 0.4 * t) * k) as u8,
                    255,
                ])
            });
            let p = dir.join(format!("foto{i}.jpg"));
            image::DynamicImage::ImageRgba8(img).to_rgb8().save(&p).unwrap();
            paths.push(p);
        }
        let aspects: Vec<f32> = sizes.iter().map(|(w, h)| *w as f32 / *h as f32).collect();
        let frame = Frame { canvas_aspect: 0.8, gap: 10.0 / 1080.0, outer: true };
        let vars = layout::variants(&aspects, &frame, 1, 3);
        for (vi, v) in vars.iter().enumerate() {
            let job = ExportJob {
                marks: Vec::new(),
                items: paths
                    .iter()
                    .map(|p| ExportItem { path: p.clone(), transform: Transform::default(), framing: Framing::default() })
                    .collect(),
                cells: v.cells.clone(),
                width: 1080,
                canvas_aspect: 0.8,
                background: [255, 255, 255, 255],
                radius: 16.0 / 1080.0,
                output: dir.join(format!("collage-{vi}-{}.png", v.kind.name())),
            };
            let done = Arc::new(AtomicUsize::new(0));
            let out = run(job, done.clone()).unwrap();
            assert_eq!(done.load(Ordering::Relaxed), paths.len());
            let img = image::open(&out).unwrap();
            assert_eq!((img.width(), img.height()), (1080, 1350));
            // la esquina es margen → fondo blanco
            assert_eq!(img.to_rgba8().get_pixel(2, 2).0, [255, 255, 255, 255]);
        }
        // También en JPG
        let mut canvas = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 0]));
        canvas.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        save(&canvas, &dir.join("t.jpg")).unwrap();
    }

    #[test]
    fn max_quality_never_shrinks_a_photo() {
        let full = Framing::default();
        // dos fotos de 4000 × 3000 lado a lado: 8000 px de ancho, cada una píxel por píxel
        let cells = [Cell { x: 0.0, y: 0.0, w: 0.5, h: 0.375 }, Cell { x: 0.5, y: 0.0, w: 0.5, h: 0.375 }];
        let sources = [((4000, 3000), full), ((4000, 3000), full)];
        assert_eq!(max_quality_width(&sources, &cells, 1.0 / 0.375), 8000);
        // con zoom ×2 se ve la mitad de la foto: alcanza con la mitad del ancho
        let zoomed = Framing { zoom: 2.0, ..full };
        assert_eq!(max_quality_width(&[((4000, 3000), zoomed); 2], &cells, 1.0 / 0.375), 4000);
        // fotos chicas: nunca menos de 1080 px
        assert_eq!(max_quality_width(&[((300, 225), full); 2], &cells, 1.0 / 0.375), 1080);
        // fotos enormes: tope de 8192 px en el lado más largo
        assert_eq!(max_quality_width(&[((20000, 15000), full); 2], &cells, 1.0 / 0.375), 8192);
        let tall = [Cell { x: 0.0, y: 0.0, w: 1.0, h: 2.0 }];
        assert_eq!(max_quality_width(&[((6000, 12000), full)], &tall, 0.5), 4096);
    }

    /// A máxima calidad, una foto con líneas de 1 px sale idéntica: nada se achica ni se borronea.
    #[test]
    fn max_quality_keeps_every_pixel() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-output");
        std::fs::create_dir_all(&dir).unwrap();
        let (pw, ph) = (1600u32, 1200u32);
        let mut paths = Vec::new();
        for i in 0..2u8 {
            let img = RgbaImage::from_fn(pw, ph, |x, y| {
                if x % 4 == 0 || y % 5 == 0 { Rgba([255, 255, 255, 255]) } else { Rgba([40 + i * 100, 90, 160, 255]) }
            });
            let p = dir.join(format!("lineas{i}.png"));
            img.save(&p).unwrap();
            paths.push(p);
        }
        // lado a lado, sin separación: el lienzo mide 3200 × 1200
        let aspect = 2.0 * pw as f32 / ph as f32;
        let frame = layout::Frame { canvas_aspect: aspect, gap: 0.0, outer: false };
        let cells = layout::LayoutKind::Rows.compute(&[pw as f32 / ph as f32; 2], &frame);
        let sources = [((pw, ph), Framing::default()); 2];
        let width = max_quality_width(&sources, &cells, aspect);
        assert_eq!(width, 2 * pw);
        let job = ExportJob {
            marks: Vec::new(),
            items: paths
                .iter()
                .map(|p| ExportItem { path: p.clone(), transform: Transform::default(), framing: Framing::default() })
                .collect(),
            cells,
            width,
            canvas_aspect: aspect,
            background: [0, 0, 0, 255],
            radius: 0.0,
            output: dir.join("lineas-collage.png"),
        };
        let out = render(&job, &AtomicUsize::new(0)).unwrap();
        assert_eq!((out.width(), out.height()), (2 * pw, ph));
        for (i, path) in paths.iter().enumerate() {
            let src = image::open(path).unwrap().to_rgba8();
            let x0 = i as u32 * pw;
            let worst = (0..ph)
                .flat_map(|y| (0..pw).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let (a, b) = (src.get_pixel(x, y).0, out.get_pixel(x0 + x, y).0);
                    (0..3).map(|c| (a[c] as i32 - b[c] as i32).abs()).max().unwrap()
                })
                .max()
                .unwrap();
            assert!(worst <= 1, "la foto {i} cambió hasta {worst} niveles");
        }
    }

    /// Los trazos y los textos salen en el collage exportado, en su sitio y con su color.
    #[test]
    fn marks_are_drawn() {
        let mut canvas = RgbaImage::from_pixel(1000, 500, Rgba([255, 255, 255, 255]));
        let red = [255, 59, 48, 255];
        let marks = vec![
            // línea horizontal de 20 px de grosor a media altura de la mitad izquierda
            ExportMark::Ink { points: vec![[0.05, 0.25], [0.45, 0.25]], color: red, width: 0.02 },
            // texto con marco negro en la mitad derecha
            ExportMark::Text {
                glyphs: vec![('H', [0.6, 0.3]), ('I', [0.68, 0.3])],
                em: 0.1,
                bold: true,
                color: [255, 255, 255, 255],
                frame: Some(([0.55, 0.15, 0.95, 0.35], 0.02, [0, 0, 0, 255])),
            },
        ];
        draw_marks(&mut canvas, &marks, 1000.0);
        assert_eq!(canvas.get_pixel(250, 250).0, red, "centro del trazo");
        assert_eq!(canvas.get_pixel(250, 200).0, [255, 255, 255, 255], "fuera del trazo");
        assert_eq!(canvas.get_pixel(30, 250).0, [255, 255, 255, 255], "antes del extremo redondo");
        assert_eq!(canvas.get_pixel(570, 340).0, [0, 0, 0, 255], "dentro del marco, sin letra");
        if crate::marks::font_bytes(true).is_some() {
            // la H: algún píxel blanco en su zona
            let white = (600..660).flat_map(|x| (220..300).map(move |y| (x, y))).filter(|&(x, y)| canvas.get_pixel(x, y).0 == [255, 255, 255, 255]).count();
            assert!(white > 200, "la letra se dibujó ({white} px)");
        }
        canvas.save(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-output/marcas.png")).ok();
    }

    /// Con fondo transparente, el trazo queda opaco y el resto sigue transparente.
    #[test]
    fn marks_keep_transparency() {
        let mut canvas = RgbaImage::from_pixel(200, 100, Rgba([0, 0, 0, 0]));
        draw_marks(&mut canvas, &[ExportMark::Ink { points: vec![[0.1, 0.25], [0.9, 0.25]], color: [0, 122, 255, 255], width: 0.05 }], 200.0);
        assert_eq!(canvas.get_pixel(100, 50).0, [0, 122, 255, 255]);
        assert_eq!(canvas.get_pixel(100, 5).0[3], 0);
    }
}

pub fn save(canvas: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let fail = |e: &dyn std::fmt::Display| format!("No se pudo guardar {}: {e}", path.display());
    if ext == "jpg" || ext == "jpeg" {
        // JPG no tiene transparencia: lo transparente queda blanco.
        let mut rgb = image::RgbImage::new(canvas.width(), canvas.height());
        for (dst, src) in rgb.pixels_mut().zip(canvas.pixels()) {
            let a = src.0[3] as u32;
            for c in 0..3 {
                dst.0[c] = ((src.0[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
            }
        }
        let file = std::fs::File::create(path).map_err(|e| fail(&e))?;
        let mut enc =
            image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 100);
        enc.encode_image(&rgb).map_err(|e| fail(&e))
    } else {
        canvas.save_with_format(path, image::ImageFormat::Png).map_err(|e| fail(&e))
    }
}
