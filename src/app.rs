//! Interfaz de Easy Grid, con el estilo Apple de `theme` y `widgets`.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, CursorIcon, Layout, Margin,
    PointerButton, Pos2, Rect, ResizeDirection, Sense, Stroke, StrokeKind, TextureFilter,
    TextureOptions, UiBuilder, Vec2, ViewportCommand, pos2, vec2,
};

use crate::export::{self, ExportItem, ExportJob, ExportMark};
use crate::layout::{self, Cell, Frame, LayoutKind, Variant};
use crate::marks::{self, Ink, Mark, Note, TextStyle};
use crate::motion;
use crate::photo::{self, Framing, Loaded, MAX_ZOOM, Photo};
use crate::settings::{self, Settings};
use crate::templates;
use crate::theme::{self, Palette};
use crate::widgets::{self as w, Icon, Kind, WindowAction};

/// Ancho de referencia para mostrar espaciado/redondeo en "px".
const REF_WIDTH: f32 = 1080.0;
const MOSAICS: usize = 9;
const BAR_HEIGHT: f32 = 48.0;
/// píldora de pincel y texto, y su separación del selector de formato
const TOOLS_W: f32 = 86.0;
const TOOLS_GAP: f32 = 12.0;

const CANVAS_PRESETS: &[(&str, f32, f32)] = &[
    ("1:1", 1.0, 1.0),
    ("4:5", 4.0, 5.0),
    ("9:16", 9.0, 16.0),
    ("16:9", 16.0, 9.0),
    ("3:4", 3.0, 4.0),
    ("4:3", 4.0, 3.0),
    ("2:3", 2.0, 3.0),
    ("3:2", 3.0, 2.0),
];
const CUSTOM_LABEL: &str = "Libre";

const BACKGROUNDS: &[Color32] = &[
    Color32::WHITE,
    Color32::from_rgb(0xf5, 0xef, 0xe6),
    Color32::from_rgb(0x1d, 0x1d, 0x1f),
    Color32::TRANSPARENT,
];

type LoadResult = (u64, Result<Loaded, String>);

/// Herramienta de la barra: ninguna (mover fotos), pincel o texto.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    None,
    Brush,
    Text,
}

#[derive(Clone, Copy, PartialEq)]
enum DragMode {
    Swap,
    Pan,
}

#[derive(Clone, Copy)]
struct Drag {
    from: usize,
    mode: DragMode,
    /// encuadre al empezar: vuelve a él si el arrastre termina en un intercambio
    start: Framing,
    /// arrastre con el botón izquierdo: puede pasar a intercambio sobre otra foto
    can_swap: bool,
}

/// Exportación o copia en curso (una a la vez).
struct Exporting {
    done: Arc<AtomicUsize>,
    total: usize,
    /// true = copiar al portapapeles, false = guardar archivo
    copy: bool,
    /// texto del aviso cuando termina bien
    rx: Receiver<Result<String, String>>,
}

struct Toast {
    text: String,
    error: bool,
    since: f64,
}

const TOAST_SECONDS: f64 = 4.5;

/// Fotos que la ventana sube a la GPU como mucho por cuadro: así una carga
/// grande se reparte en varios cuadros en vez de congelar uno.
const UPLOADS_PER_FRAME: usize = 4;

/// Cambio de tema pedido: se espera la captura de la pantalla actual.
struct ThemeShot {
    rx: Receiver<Arc<ColorImage>>,
    since: f64,
    center: Pos2,
}

/// Revelado circular del tema nuevo: la captura del tema anterior se dibuja
/// encima con un agujero que crece desde el botón de sol o luna.
struct Reveal {
    start: f64,
    old: egui::TextureHandle,
    center: Pos2,
}

/// Las fotos se deslizan de su lugar anterior al nuevo.
struct LayoutAnim {
    start: f64,
    /// rectángulos de partida, relativos al lienzo (0..1 en cada eje)
    from: HashMap<u64, [f32; 4]>,
    from_aspect: f32,
}

pub struct EasyGrid {
    photos: Vec<Photo>,
    next_texture_id: u64,

    // carga en segundo plano, manteniendo el orden elegido
    loader: rayon::ThreadPool,
    tx: Sender<LoadResult>,
    rx: Receiver<LoadResult>,
    next_seq: u64,
    next_to_add: u64,
    arrived: BTreeMap<u64, Result<Loaded, String>>,
    batch_total: usize,
    batch_done: usize,

    // lienzo
    preset: Option<usize>,
    custom: [f32; 2],
    gap_px: f32,
    outer: bool,
    radius_px: f32,
    background: Color32,

    // diseños
    variants: Vec<Variant>,
    current: usize,
    seed: u64,
    variants_dirty: bool,
    cells_dirty: bool,
    last_regen: f64,

    // interacción
    selected: Option<usize>,
    drag: Option<Drag>,

    exporting: Option<Exporting>,
    toast: Option<Toast>,

    dark: bool,
    theme_shot: Option<ThemeShot>,
    theme_reveal: Option<Reveal>,
    /// hora del cuadro actual
    now: f64,
    last_motion_check: f64,

    // continuidad del collage: lo último que se pidió mostrar y la animación en curso
    shown: Vec<(u64, [f32; 4])>,
    shown_aspect: f32,
    layout_anim: Option<LayoutAnim>,
    next_uid: u64,
    /// el usuario ya eligió un diseño a mano
    user_picked_layout: bool,

    /// plantilla de cuadrícula elegida (índice en `templates::all`); `None` = diseños automáticos
    template: Option<usize>,
    /// espacios de la plantilla para el lienzo actual (se recalculan en cada cuadro)
    template_cells: Vec<Cell>,
    /// el panel izquierdo muestra las plantillas en vez de los diseños
    show_templates: bool,
    /// el usuario ya cambió de pestaña: no se cambia sola
    tab_touched: bool,

    /// el formato del lienzo se ajusta solo a lo que se pega (hasta que el usuario elija uno)
    auto_format: bool,
    /// diseño exacto (sin recorte) para el que está ajustado el lienzo; `None` si no se ajusta
    fit_kind: Option<LayoutKind>,
    /// imágenes pegadas con Ctrl+V en esta sesión
    paste_count: usize,
    paste_dir: PathBuf,

    // dibujos y textos sobre el collage
    tool: Tool,
    marks: Vec<Mark>,
    brush_color: Color32,
    /// grosor del pincel en «px» de REF_WIDTH
    brush_px: f32,
    /// estilo de los textos nuevos (y del elegido)
    text_style: TextStyle,
    selected_note: Option<usize>,
    editing: Option<usize>,
    /// darle el foco al texto que se acaba de abrir
    focus_note: bool,
    note_drag: Option<usize>,
    drawing: bool,
    /// ancho real del selector de formato, para centrar la barra
    formats_w: f32,

    /// últimas preferencias escritas en disco
    saved: Settings,

    /// medición opcional (EASYGRID_PERF=1)
    perf: Option<crate::perf::Perf>,
}

impl Drop for EasyGrid {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.paste_dir);
    }
}

/// Carpeta temporal de las imágenes pegadas: una por proceso, y se borran las
/// que dejaron sesiones anteriores hace más de un día.
fn paste_dir() -> PathBuf {
    let root = std::env::temp_dir().join("EasyGrid").join("pegadas");
    if let Ok(entries) = std::fs::read_dir(&root) {
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        for e in entries.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > day);
            if old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    root.join(std::process::id().to_string())
}

impl EasyGrid {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        motion::refresh();
        let saved = settings::load();
        let dark = saved.dark;
        theme::apply(&cc.egui_ctx, if dark { &theme::DARK } else { &theme::LIGHT });

        let (tx, rx) = channel();
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 6);
        let loader = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("easy-grid-loader-{i}"))
            .build()
            .expect("no se pudo crear el hilo de carga");

        EasyGrid {
            photos: Vec::new(),
            next_texture_id: 0,
            loader,
            tx,
            rx,
            next_seq: 0,
            next_to_add: 0,
            arrived: BTreeMap::new(),
            batch_total: 0,
            batch_done: 0,
            preset: Some(0),
            custom: [3.0, 2.0],
            gap_px: saved.gap_px,
            outer: saved.outer,
            radius_px: saved.radius_px,
            background: saved.background,
            variants: Vec::new(),
            current: 0,
            seed: 1,
            variants_dirty: false,
            cells_dirty: false,
            last_regen: 0.0,
            selected: None,
            drag: None,
            exporting: None,
            toast: None,
            dark,
            theme_shot: None,
            theme_reveal: None,
            now: 0.0,
            last_motion_check: f64::NEG_INFINITY,
            shown: Vec::new(),
            shown_aspect: 1.0,
            layout_anim: None,
            next_uid: 0,
            user_picked_layout: false,
            template: None,
            template_cells: Vec::new(),
            // sin fotos, lo único que se puede elegir son plantillas
            show_templates: true,
            tab_touched: false,
            auto_format: true,
            fit_kind: None,
            paste_count: 0,
            paste_dir: paste_dir(),
            tool: Tool::None,
            marks: Vec::new(),
            brush_color: marks::COLORS[2],
            brush_px: 8.0,
            text_style: TextStyle { size: 56.0 / REF_WIDTH, color: marks::COLORS[0], bold: true, frame: false, frame_color: marks::COLORS[1] },
            selected_note: None,
            editing: None,
            focus_note: false,
            note_drag: None,
            drawing: false,
            formats_w: 456.0,
            saved,
            perf: crate::perf::Perf::from_env(),
        }
    }

    fn palette(&self) -> Palette {
        if self.dark { theme::DARK } else { theme::LIGHT }
    }

    /// Cambia de tema con un círculo que crece desde el botón (`center`).
    /// Primero se captura la pantalla tal como está; cuando llega la captura,
    /// el tema cambia de golpe y la captura vieja se va abriendo en círculo.
    fn toggle_theme(&mut self, ctx: &egui::Context, center: Pos2) {
        if self.theme_shot.is_some() {
            return;
        }
        if motion::reduced() {
            self.flip_theme(ctx);
            return;
        }
        let (tx, rx) = channel();
        let repaint = ctx.clone();
        ctx.request_screenshot(move |img| {
            let _ = tx.send(img);
            repaint.request_repaint();
        });
        self.theme_shot = Some(ThemeShot { rx, since: self.now, center });
        ctx.request_repaint();
    }

    fn flip_theme(&mut self, ctx: &egui::Context) {
        self.dark = !self.dark;
        theme::apply(ctx, &self.palette());
    }

    fn step_theme(&mut self, ctx: &egui::Context) {
        if let Some(shot) = &self.theme_shot {
            match shot.rx.try_recv() {
                Ok(img) => {
                    let center = shot.center;
                    self.theme_shot = None;
                    let old = ctx.load_texture("tema-anterior", egui::ImageData::Color(img), TextureOptions::LINEAR);
                    self.flip_theme(ctx);
                    self.theme_reveal = Some(Reveal { start: self.now, old, center });
                }
                // la captura llega en uno o dos cuadros; si no llega, cambio directo
                Err(std::sync::mpsc::TryRecvError::Empty) if self.now - shot.since < 0.5 => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
                Err(_) => {
                    self.theme_shot = None;
                    self.flip_theme(ctx);
                }
            }
        }
        if let Some(r) = &self.theme_reveal {
            if self.now - r.start >= motion::THEME {
                self.theme_reveal = None; // libera la captura
            } else {
                ctx.request_repaint();
            }
        }
    }

    /// Dibuja la pantalla del tema anterior con un agujero circular creciente.
    fn paint_reveal(&self, ctx: &egui::Context) {
        let Some(rv) = &self.theme_reveal else { return };
        let screen = ctx.content_rect();
        let t = motion::theme(motion::progress(self.now, rv.start, motion::THEME));
        // 10 % más allá de la esquina más lejana: queda cubierta antes del final de la curva
        let far = [screen.left_top(), screen.right_top(), screen.left_bottom(), screen.right_bottom()]
            .iter()
            .map(|c| c.distance(rv.center))
            .fold(0.0, f32::max);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::unique("revelado-tema")));
        painter.add(reveal_mesh(screen, rv.center, far * 1.1 * t, rv.old.id()));
    }

    // ------------------------------------------------------------------ estado

    fn canvas_aspect(&self) -> f32 {
        let (w, h) = match self.preset {
            Some(i) => (CANVAS_PRESETS[i].1, CANVAS_PRESETS[i].2),
            None => (self.custom[0], self.custom[1]),
        };
        (w.max(0.01) / h.max(0.01)).clamp(0.1, 10.0)
    }

    fn frame(&self) -> Frame {
        Frame { canvas_aspect: self.canvas_aspect(), gap: self.gap_px / REF_WIDTH, outer: self.outer }
    }

    fn aspects(&self) -> Vec<f32> {
        self.photos.iter().map(Photo::aspect).collect()
    }

    /// Ajusta el lienzo a lo pegado con la proporción exacta en la que todas las
    /// fotos se ven completas (contando separación y margen): nada se recorta.
    fn fit_format_to_photos(&mut self) {
        let aspects = self.aspects();
        let Some((r, kind)) = layout::exact_fit(&aspects, self.gap_px / REF_WIDTH, self.outer) else {
            return;
        };
        let before = self.canvas_aspect();
        // nombre estándar solo si coincide de verdad (p. ej. 1920 × 1080 → 16:9)
        let preset_aspect = |i: usize| CANVAS_PRESETS[i].1 / CANVAS_PRESETS[i].2;
        match (0..CANVAS_PRESETS.len()).find(|&i| (preset_aspect(i) / r).ln().abs() < 1e-4) {
            Some(i) => self.preset = Some(i),
            None => {
                self.preset = None;
                self.custom = if r >= 1.0 { [r, 1.0] } else { [1.0, 1.0 / r] };
            }
        }
        self.fit_kind = Some(kind);
        if (self.canvas_aspect() - before).abs() > 1e-6 {
            self.variants_dirty = true;
        }
    }

    fn pending(&self) -> usize {
        self.batch_total - self.batch_done
    }

    /// Proporción y rectángulos (relativos al lienzo, 0..1) que se ven en este
    /// cuadro, más la opacidad de cada foto. Cuando el collage cambia por una
    /// acción (diseño, formato, pegar, quitar, intercambiar, girar…), las fotos se
    /// deslizan desde donde estaban y las nuevas aparecen con un fundido. Lo que
    /// se maneja directamente (deslizadores, cambiar el tamaño de la ventana) sigue
    /// a la mano sin demora.
    fn layout_frame(&mut self, ctx: &egui::Context) -> (f32, Vec<[f32; 4]>, Vec<f32>) {
        let aspect = self.canvas_aspect();
        let cells = self.current_cells();
        if cells.len() != self.photos.len() {
            return (aspect, Vec::new(), Vec::new());
        }
        let target: Vec<(u64, [f32; 4])> = self
            .photos
            .iter()
            .zip(cells)
            .map(|(ph, c)| (ph.uid, [c.x, c.y * aspect, c.w, c.h * aspect]))
            .collect();

        let same = target.len() == self.shown.len()
            && target.iter().zip(&self.shown).all(|(a, b)| a.0 == b.0 && a.1.iter().zip(&b.1).all(|(x, y)| (x - y).abs() < 1e-5))
            && (aspect - self.shown_aspect).abs() < 1e-5;
        if !same {
            let direct = ctx.input(|i| i.pointer.any_down());
            self.layout_anim = if direct || motion::reduced() {
                None
            } else {
                let (from_aspect, from) = self.displayed();
                // desde un lienzo vacío no hay de dónde venir: las fotos solo aparecen
                let from_aspect = if from.is_empty() { aspect } else { from_aspect };
                Some(LayoutAnim { start: self.now, from, from_aspect })
            };
            self.shown = target;
            self.shown_aspect = aspect;
        }

        let rects = self.shown.iter().map(|(_, r)| *r).collect();
        let Some(anim) = &self.layout_anim else {
            return (aspect, rects, vec![1.0; self.shown.len()]);
        };
        let x = motion::progress(self.now, anim.start, motion::LAYOUT);
        if x >= 1.0 {
            self.layout_anim = None;
            return (aspect, rects, vec![1.0; self.shown.len()]);
        }
        ctx.request_repaint();
        let (aspect, rects, alphas) = self.interpolate(motion::enter(x));
        (aspect, rects, alphas)
    }

    /// Lo que se está viendo ahora mismo (a mitad de animación, si la hay).
    fn displayed(&self) -> (f32, HashMap<u64, [f32; 4]>) {
        match &self.layout_anim {
            Some(anim) => {
                let e = motion::enter(motion::progress(self.now, anim.start, motion::LAYOUT));
                let (aspect, rects, _) = self.interpolate(e);
                (aspect, self.shown.iter().map(|(uid, _)| *uid).zip(rects).collect())
            }
            None => (self.shown_aspect, self.shown.iter().copied().collect()),
        }
    }

    fn interpolate(&self, e: f32) -> (f32, Vec<[f32; 4]>, Vec<f32>) {
        let Some(anim) = &self.layout_anim else {
            return (self.shown_aspect, self.shown.iter().map(|(_, r)| *r).collect(), vec![1.0; self.shown.len()]);
        };
        // la proporción se interpola en escala logarítmica: 1:2 → 2:1 pasa por 1:1
        let aspect = (anim.from_aspect.ln() + (self.shown_aspect.ln() - anim.from_aspect.ln()) * e).exp();
        let mut rects = Vec::with_capacity(self.shown.len());
        let mut alphas = Vec::with_capacity(self.shown.len());
        for (uid, to) in &self.shown {
            match anim.from.get(uid) {
                Some(from) => {
                    rects.push(std::array::from_fn(|k| from[k] + (to[k] - from[k]) * e));
                    alphas.push(1.0);
                }
                None => {
                    rects.push(*to);
                    alphas.push(e);
                }
            }
        }
        (aspect, rects, alphas)
    }

    fn current_cells(&self) -> &[Cell] {
        // con plantilla, la foto N va al espacio N; los que sobran quedan vacíos
        if self.template.is_some() {
            return self.template_cells.get(..self.photos.len()).unwrap_or(&[]);
        }
        self.variants
            .get(self.current)
            .map(|v| v.cells.as_slice())
            .filter(|c| c.len() == self.photos.len())
            .unwrap_or(&[])
    }

    fn regenerate_variants(&mut self) {
        let started = std::time::Instant::now();
        self.regenerate_variants_inner();
        if let Some(perf) = &mut self.perf {
            perf.note("recalcular diseños", started.elapsed(), self.photos.len());
        }
    }

    fn regenerate_variants_inner(&mut self) {
        let aspects = self.aspects();
        let frame = self.frame();
        let previous = self.variants.get(self.current).map(|v| v.kind.clone());
        // Hasta que el usuario elija un diseño, siempre se propone el que menos recorta.
        let was_first = !self.user_picked_layout;
        let previous = if was_first { None } else { previous };
        self.variants = layout::variants(&aspects, &frame, self.seed, MOSAICS);
        // Conserva el tipo de diseño elegido cuando tiene sentido.
        self.current = match previous {
            Some(LayoutKind::Mosaic(_)) => {
                self.variants.iter().position(|v| matches!(v.kind, LayoutKind::Mosaic(_))).unwrap_or(0)
            }
            Some(kind) if !was_first => self.variants.iter().position(|v| v.kind == kind).unwrap_or(0),
            // Lienzo ajustado a lo pegado: el diseño que no recorta nada.
            _ if self.fit_kind.is_some() => {
                let exact = self.fit_kind.clone();
                self.variants
                    .iter()
                    .position(|v| Some(&v.kind) == exact.as_ref() && layout::crop_only(&aspects, &v.cells) < 1e-3)
                    .or_else(|| {
                        self.variants
                            .iter()
                            .enumerate()
                            .min_by(|a, b| layout::crop_only(&aspects, &a.1.cells).total_cmp(&layout::crop_only(&aspects, &b.1.cells)))
                            .map(|(i, _)| i)
                    })
                    .unwrap_or(0)
            }
            // Primera vez: el que menos recorta; la cuadrícula solo gana si es claramente mejor
            // (con fotos de formatos mezclados suele estirar demasiado la última fila).
            _ => self
                .variants
                .iter()
                .enumerate()
                .map(|(i, v)| (i, v.score + if v.kind == LayoutKind::Grid { 0.1 } else { 0.0 }))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(0, |(i, _)| i),
        };
        self.variants_dirty = false;
        self.cells_dirty = false;
    }

    fn refresh_template_cells(&mut self) {
        self.template_cells = match self.template {
            Some(t) => templates::all()[t].cells(&self.frame()),
            None => Vec::new(),
        };
    }

    fn apply_template(&mut self, t: usize) {
        self.template = Some(t);
        // la forma la pone la plantilla: el lienzo ya no se ajusta a lo pegado
        self.fit_kind = None;
        self.selected = None;
        self.drag = None;
        self.refresh_template_cells();
    }

    fn refresh_cells(&mut self) {
        let aspects = self.aspects();
        let frame = self.frame();
        for v in &mut self.variants {
            v.refresh(&aspects, &frame);
        }
        self.cells_dirty = false;
    }

    fn notify(&mut self, ctx: &egui::Context, text: impl Into<String>, error: bool) {
        let now = ctx.input(|i| i.time);
        self.toast = Some(Toast { text: text.into(), error, since: now });
    }

    // ------------------------------------------------------------------ carga

    fn add_paths(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        let mut files = Vec::new();
        for p in paths {
            if p.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&p) {
                    let mut inside: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.is_file() && photo::is_supported(p))
                        .collect();
                    inside.sort();
                    files.extend(inside);
                }
            } else if photo::is_supported(&p) {
                files.push(p);
            }
        }
        if files.is_empty() {
            self.notify(ctx, "No hay imágenes compatibles (JPG, PNG, WEBP, GIF, BMP o TIFF).", true);
            return;
        }
        if self.pending() == 0 {
            self.batch_total = 0;
            self.batch_done = 0;
        }
        for path in files {
            let seq = self.next_seq;
            self.next_seq += 1;
            self.batch_total += 1;
            let tx = self.tx.clone();
            let ctx = ctx.clone();
            self.loader.spawn(move || {
                let r = photo::load_thumbnail(&path);
                let _ = tx.send((seq, r));
                ctx.request_repaint();
            });
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Elige tus fotos")
            .add_filter("Imágenes", photo::EXTENSIONS)
            .pick_files()
        {
            self.add_paths(ctx, paths);
        }
    }

    /// Sube la miniatura (ya preparada en el hilo de carga) a la GPU. Los giros y
    /// el espejo no rehacen la textura: se aplican al dibujar.
    fn make_texture(&mut self, ctx: &egui::Context, index: usize, image: ColorImage) {
        let id = self.next_texture_id;
        self.next_texture_id += 1;
        let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        self.photos[index].texture = Some(ctx.load_texture(format!("photo-{id}"), image, options));
    }

    fn poll_loading(&mut self, ctx: &egui::Context) {
        while let Ok((seq, r)) = self.rx.try_recv() {
            self.arrived.insert(seq, r);
            self.batch_done += 1;
        }
        let mut errors = Vec::new();
        let mut added = false;
        let mut pasted = false;
        let mut uploads = 0;
        while uploads < UPLOADS_PER_FRAME {
            let Some(r) = self.arrived.remove(&self.next_to_add) else { break };
            self.next_to_add += 1;
            match r {
                Ok(Loaded { path, image, size }) => {
                    pasted |= path.starts_with(&self.paste_dir);
                    let uid = self.next_uid;
                    self.next_uid += 1;
                    self.photos.push(Photo::new(uid, path, size));
                    let i = self.photos.len() - 1;
                    self.make_texture(ctx, i, image);
                    added = true;
                    uploads += 1;
                }
                Err(e) => errors.push(e),
            }
        }
        if self.arrived.contains_key(&self.next_to_add) {
            ctx.request_repaint(); // quedan fotos listas: siguen en el próximo cuadro
        }
        if added {
            self.variants_dirty = true;
            match self.template {
                // más fotos que espacios: la plantilla ya no sirve, vuelven los diseños automáticos
                Some(t) if self.photos.len() > templates::all()[t].slots() => {
                    let slots = templates::all()[t].slots();
                    self.template = None;
                    self.show_templates = false;
                    self.notify(ctx, format!("La plantilla tiene {slots} espacios: pasé a los diseños automáticos."), false);
                }
                Some(_) => {}
                // primeras fotos sin plantilla: se muestran los diseños que se arman con ellas
                None if !self.tab_touched => self.show_templates = false,
                None => {}
            }
        }
        if pasted && self.auto_format && self.template.is_none() {
            self.fit_format_to_photos();
        }
        // Mientras el lienzo sigue a lo pegado, cualquier cambio (más fotos, giros,
        // separación, margen) recalcula la proporción exacta para no recortar nada.
        if self.fit_kind.is_some() && (self.variants_dirty || self.cells_dirty) {
            self.fit_format_to_photos();
        }
        if !errors.is_empty() {
            let more = if errors.len() > 1 { format!(" y {} más", errors.len() - 1) } else { String::new() };
            self.notify(ctx, format!("No se pudo abrir {}{more}", errors[0]), true);
        }

        let now = ctx.input(|i| i.time);
        if self.variants_dirty {
            // Mientras llegan fotos, recalcula como mucho dos veces por segundo.
            if self.pending() == 0 || now - self.last_regen > 0.5 {
                self.regenerate_variants();
                self.last_regen = now;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        } else if self.cells_dirty {
            self.refresh_cells();
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add_paths(ctx, dropped);
        }
    }

    /// Ctrl+V: una imagen copiada (Recortes, navegador…) entra como foto nueva;
    /// un texto con rutas de imágenes también sirve.
    fn handle_paste(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::PasteImage(img) if !typing => self.add_pasted_image(ctx, img),
                egui::Event::Copy if !typing => self.start_copy(ctx),
                egui::Event::Paste(text) if !typing => {
                    let paths: Vec<PathBuf> = text
                        .lines()
                        .map(|l| PathBuf::from(l.trim().trim_matches('"')))
                        .filter(|p| !p.as_os_str().is_empty() && p.exists())
                        .collect();
                    if !paths.is_empty() {
                        self.add_paths(ctx, paths);
                    } else {
                        self.notify(ctx, "No hay una imagen en el portapapeles.", true);
                    }
                }
                _ => {}
            }
        }
    }

    fn add_pasted_image(&mut self, ctx: &egui::Context, img: Arc<ColorImage>) {
        self.paste_count += 1;
        let name = format!("Recorte {}", self.paste_count);
        let path = self.paste_dir.join(format!("{name}.png"));
        if self.pending() == 0 {
            self.batch_total = 0;
            self.batch_done = 0;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.batch_total += 1;
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        self.loader.spawn(move || {
            let (w, h) = (img.width(), img.height());
            let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
            let r = match image::RgbaImage::from_raw(w as u32, h as u32, raw) {
                Some(rgba) => photo::save_pasted(rgba, path),
                None => Err("la imagen pegada".into()),
            };
            let _ = tx.send((seq, r));
            repaint.request_repaint();
        });
        self.notify(ctx, format!("{name} pegado"), false);
    }

    // ------------------------------------------------------------------ edición

    fn remove_photo(&mut self, i: usize) {
        if i < self.photos.len() {
            self.photos.remove(i);
            if self.photos.is_empty() {
                self.auto_format = true;
                self.fit_kind = None;
            }
            self.selected = None;
            self.drag = None;
            self.variants_dirty = true;
        }
    }

    fn swap_photos(&mut self, a: usize, b: usize) {
        if a != b && a < self.photos.len() && b < self.photos.len() {
            self.photos.swap(a, b);
            // El encuadre fino depende de la celda: se reinicia al cambiar de sitio.
            self.photos[a].framing = Framing::default();
            self.photos[b].framing = Framing::default();
            self.cells_dirty = true;
        }
    }

    fn shuffle(&mut self) {
        let mut rng = layout::Rng::new(self.seed.wrapping_mul(31).wrapping_add(self.photos.len() as u64));
        for i in (1..self.photos.len()).rev() {
            let j = rng.below(i + 1);
            self.photos.swap(i, j);
        }
        for p in &mut self.photos {
            p.framing = Framing::default();
        }
        self.seed = self.seed.wrapping_add(1);
        self.selected = None;
        self.variants_dirty = true;
    }

    fn clear(&mut self) {
        self.photos.clear();
        self.variants.clear();
        self.user_picked_layout = false;
        // collage nuevo: el formato vuelve a ajustarse solo
        self.auto_format = true;
        self.fit_kind = None;
        self.selected = None;
        self.drag = None;
        self.marks.clear();
        self.selected_note = None;
        self.editing = None;
        self.note_drag = None;
        self.drawing = false;
        self.tool = Tool::None;
    }

    // ------------------------------------------------------------------ dibujos y textos

    fn set_tool(&mut self, tool: Tool) {
        self.finish_editing();
        self.tool = tool;
        self.drawing = false;
        self.note_drag = None;
        if tool != Tool::None {
            self.selected = None;
        }
        if tool == Tool::Brush {
            self.selected_note = None;
        }
    }

    /// Cierra el texto que se está escribiendo; si quedó vacío, lo quita.
    /// Devuelve el índice quitado, si hubo.
    fn finish_editing(&mut self) -> Option<usize> {
        let e = self.editing.take()?;
        let empty = matches!(self.marks.get(e), Some(Mark::Note(n)) if n.text.trim().is_empty());
        if empty {
            self.marks.remove(e);
            self.selected_note = None;
            self.note_drag = None;
            return Some(e);
        }
        None
    }

    fn select_note(&mut self, i: usize) {
        let i = match self.finish_editing() {
            Some(r) if r < i => i - 1,
            Some(r) if r == i => return,
            _ => i,
        };
        self.selected_note = Some(i);
        self.selected = None;
    }

    fn start_editing(&mut self, i: usize) {
        if self.editing == Some(i) {
            return;
        }
        self.select_note(i);
        if let Some(i) = self.selected_note {
            self.editing = Some(i);
            self.focus_note = true;
        }
    }

    /// Texto nuevo con el cursor donde se hizo clic.
    fn new_note(&mut self, at: [f32; 2]) {
        self.finish_editing();
        let style = self.text_style;
        let pad = style.pad();
        let pos = [at[0] - pad[0], at[1] - pad[1] - style.size * 0.65];
        self.next_uid += 1;
        self.marks.push(Mark::Note(Note { uid: self.next_uid, text: String::new(), pos, style }));
        let i = self.marks.len() - 1;
        self.selected_note = Some(i);
        self.selected = None;
        self.editing = Some(i);
        self.focus_note = true;
    }

    fn remove_mark(&mut self, i: usize) {
        if i < self.marks.len() {
            self.marks.remove(i);
        }
        self.selected_note = None;
        self.editing = None;
        self.note_drag = None;
    }

    /// Ctrl+Z: quita el último dibujo o texto.
    fn undo_mark(&mut self) {
        if self.drawing {
            return;
        }
        self.finish_editing();
        self.marks.pop();
        let n = self.marks.len();
        self.selected_note = self.selected_note.filter(|&i| i < n);
        self.note_drag = None;
    }

    /// Estilo que muestra el panel: el del texto elegido o el de los textos nuevos.
    fn current_text_style(&self) -> TextStyle {
        match self.selected_note.and_then(|i| self.marks.get(i)) {
            Some(Mark::Note(n)) => n.style,
            _ => self.text_style,
        }
    }

    fn apply_text_style(&mut self, style: TextStyle) {
        self.text_style = style;
        if let Some(Mark::Note(n)) = self.selected_note.and_then(|i| self.marks.get_mut(i)) {
            n.style = style;
        }
    }

    /// Marco, origen del texto y texto ya armado de una nota, en pantalla.
    fn note_geometry(&self, ctx: &egui::Context, n: &Note, canvas: Rect) -> (Rect, Pos2, Arc<egui::Galley>) {
        let w_px = canvas.width();
        let st = n.style;
        let em = (st.size * w_px).max(1.0);
        let galley = ctx.fonts_mut(|f| f.layout_no_wrap(n.text.clone(), marks::font_id(st.bold, em), st.color));
        let pad = vec2(st.pad()[0], st.pad()[1]) * w_px;
        let top_left = canvas.min + vec2(n.pos[0], n.pos[1]) * w_px;
        let mut size = galley.size();
        if n.text.is_empty() {
            size.x = size.x.max(em * 0.5);
        }
        (Rect::from_min_size(top_left, size + pad * 2.0), top_left + pad, galley)
    }

    fn paint_marks(&self, ctx: &egui::Context, painter: &egui::Painter, canvas: Rect) {
        let w_px = canvas.width();
        for (i, m) in self.marks.iter().enumerate() {
            match m {
                Mark::Ink(ink) => {
                    let sw = (ink.width * w_px).max(0.5);
                    let pts: Vec<Pos2> = ink.points.iter().map(|q| canvas.min + vec2(q[0], q[1]) * w_px).collect();
                    let stroke = Stroke::new(sw, ink.color);
                    for pair in pts.windows(2) {
                        painter.line_segment([pair[0], pair[1]], stroke);
                    }
                    // uniones y puntas redondas, como al exportar
                    for pt in &pts {
                        painter.circle_filled(*pt, sw / 2.0, ink.color);
                    }
                }
                Mark::Note(n) => {
                    let (frame, origin, galley) = self.note_geometry(ctx, n, canvas);
                    if n.style.frame {
                        painter.rect_filled(frame, n.style.radius() * w_px, n.style.frame_color);
                    }
                    if self.editing != Some(i) {
                        painter.galley(origin, galley, n.style.color);
                    }
                }
            }
        }
    }

    /// Caja de escritura encima del texto que se está editando.
    fn note_editor(&mut self, ui: &mut egui::Ui, canvas: Rect, e: usize) {
        let ctx = ui.ctx().clone();
        let Some(Mark::Note(n)) = self.marks.get(e) else {
            self.editing = None;
            return;
        };
        let (_, origin, galley) = self.note_geometry(&ctx, n, canvas);
        let st = n.style;
        let em = (st.size * canvas.width()).max(1.0);
        let font = marks::font_id(st.bold, em);
        let ink = st.color;
        let size = vec2(galley.size().x.max(em * 0.5) + 2.0, galley.size().y);
        let id = egui::Id::unique(("nota", n.uid));
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _wrap: f32| {
            ui.ctx().fonts_mut(|f| f.layout_no_wrap(buf.as_str().to_owned(), font.clone(), ink))
        };
        let Some(Mark::Note(n)) = self.marks.get_mut(e) else { return };
        let edit = egui::TextEdit::multiline(&mut n.text)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .desired_width(size.x)
            .desired_rows(1)
            .clip_text(false)
            .layouter(&mut layouter);
        let out = ui.put(Rect::from_min_size(origin, size), edit);
        if std::mem::take(&mut self.focus_note) {
            out.request_focus();
        } else if !out.has_focus() {
            self.finish_editing();
        }
    }

    /// Dibujos y textos listos para exportar: las letras salen en el mismo lugar que en pantalla.
    fn export_marks(&self, ctx: &egui::Context) -> Vec<ExportMark> {
        const REF_EM: f32 = 200.0;
        self.marks
            .iter()
            .filter_map(|m| match m {
                Mark::Ink(ink) => Some(ExportMark::Ink {
                    points: ink.points.clone(),
                    color: ink.color.to_srgba_unmultiplied(),
                    width: ink.width,
                }),
                Mark::Note(n) => {
                    if n.text.trim().is_empty() {
                        return None;
                    }
                    let st = n.style;
                    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(n.text.clone(), marks::font_id(st.bold, REF_EM), Color32::WHITE));
                    let k = st.size / REF_EM;
                    let pad = st.pad();
                    let origin = [n.pos[0] + pad[0], n.pos[1] + pad[1]];
                    let mut glyphs = Vec::new();
                    for row in &galley.rows {
                        for g in &row.row.glyphs {
                            let at = row.pos + g.pos.to_vec2();
                            glyphs.push((g.chr, [origin[0] + at.x * k, origin[1] + at.y * k]));
                        }
                    }
                    let size = galley.size() * k;
                    let frame = st.frame.then(|| {
                        (
                            [n.pos[0], n.pos[1], n.pos[0] + size.x + 2.0 * pad[0], n.pos[1] + size.y + 2.0 * pad[1]],
                            st.radius(),
                            st.frame_color.to_srgba_unmultiplied(),
                        )
                    });
                    Some(ExportMark::Text { glyphs, em: st.size, bold: st.bold, color: st.color.to_srgba_unmultiplied(), frame })
                }
            })
            .collect()
    }

    fn more_designs(&mut self) {
        self.seed = self.seed.wrapping_add(7919);
        self.user_picked_layout = true;
        let keep = self.variants.get(self.current).map(|v| v.kind.clone());
        self.regenerate_variants();
        // Al pedir más, salta al primer mosaico nuevo.
        if !matches!(keep, Some(LayoutKind::Mosaic(_))) {
            if let Some(i) = self.variants.iter().position(|v| matches!(v.kind, LayoutKind::Mosaic(_))) {
                self.current = i;
            }
        }
    }

    fn transform_selected(&mut self, f: impl FnOnce(&mut photo::Transform)) {
        if let Some(i) = self.selected.filter(|&i| i < self.photos.len()) {
            f(&mut self.photos[i].transform);
            self.photos[i].framing = Framing::default();
            self.cells_dirty = true;
        }
    }

    /// Preferencias actuales (tema y bordes).
    fn settings(&self) -> Settings {
        Settings {
            dark: self.dark,
            gap_px: self.gap_px,
            radius_px: self.radius_px,
            outer: self.outer,
            background: self.background,
        }
    }

    /// Guarda las preferencias cuando cambian (al soltar el control, no en cada cuadro).
    fn persist_settings(&mut self, ctx: &egui::Context) {
        let now = self.settings();
        if now != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            settings::save(&now);
            self.saved = now;
        }
    }

    fn export_job(&self, ctx: &egui::Context, output: PathBuf) -> ExportJob {
        ExportJob {
            marks: self.export_marks(ctx),
            items: self
                .photos
                .iter()
                .map(|p| ExportItem { path: p.path.clone(), transform: p.transform, framing: p.framing })
                .collect(),
            cells: self.current_cells().to_vec(),
            width: self.export_width(),
            canvas_aspect: self.canvas_aspect(),
            background: self.background.to_srgba_unmultiplied(),
            radius: self.radius_px / REF_WIDTH,
            output,
        }
    }

    /// Ancho del collage exportado o copiado: siempre la máxima calidad de las fotos.
    fn export_width(&self) -> u32 {
        let sources: Vec<((u32, u32), Framing)> = self
            .photos
            .iter()
            .map(|ph| {
                let (w, h) = ph.size;
                (if ph.transform.swaps_axes() { (h, w) } else { (w, h) }, ph.framing)
            })
            .collect();
        export::max_quality_width(&sources, self.current_cells(), self.canvas_aspect())
    }

    /// Renderiza el collage en máxima calidad y lo deja en el portapapeles,
    /// listo para pegarlo en WhatsApp, Instagram, un correo…
    fn start_copy(&mut self, ctx: &egui::Context) {
        if self.photos.is_empty() || self.exporting.is_some() || self.current_cells().is_empty() {
            return;
        }
        let job = self.export_job(ctx, PathBuf::new());
        let total = job.items.len();
        let done = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        let done2 = done.clone();
        std::thread::spawn(move || {
            let r = export::render(&job, &done2).and_then(|img| {
                let (width, height) = (img.width() as usize, img.height() as usize);
                let data = arboard::ImageData { width, height, bytes: img.into_raw().into() };
                arboard::Clipboard::new()
                    .and_then(|mut c| c.set_image(data))
                    .map_err(|e| format!("No se pudo usar el portapapeles: {e}"))
            });
            let _ = tx.send(r.map(|_| "Collage copiado: pégalo donde quieras con Ctrl+V".to_string()));
            ctx2.request_repaint();
        });
        self.exporting = Some(Exporting { done, total, copy: true, rx });
    }

    fn start_export(&mut self, ctx: &egui::Context) {
        if self.photos.is_empty() || self.exporting.is_some() {
            return;
        }
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Guardar collage")
            .add_filter("PNG", &["png"])
            .add_filter("JPG", &["jpg", "jpeg"])
            .set_file_name("easy-grid.png")
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("png");
        }
        let job = self.export_job(ctx, path);
        let done = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = channel();
        let total = job.items.len();
        let ctx2 = ctx.clone();
        let done2 = done.clone();
        std::thread::spawn(move || {
            let r = export::run(job, done2).map(|path| {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                format!("Collage guardado: {name}")
            });
            let _ = tx.send(r);
            ctx2.request_repaint();
        });
        self.exporting = Some(Exporting { done, total, copy: false, rx });
    }

    fn poll_export(&mut self, ctx: &egui::Context) {
        let Some(ex) = &self.exporting else { return };
        match ex.rx.try_recv() {
            Ok(Ok(message)) => {
                self.exporting = None;
                self.notify(ctx, message, false);
            }
            Ok(Err(e)) => {
                let what = if ex.copy { "copiar" } else { "exportar" };
                self.exporting = None;
                self.notify(ctx, format!("No se pudo {what}. {e}"), true);
            }
            Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        }
    }

    // ------------------------------------------------------------------ barra superior

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let ctx = ui.ctx().clone();
        let bar = ui.max_rect();
        // los iconos con recorte (la luna) usan el color de fondo de la barra
        ui.visuals_mut().panel_fill = p.bar;
        let (maximized, focused) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().focused.unwrap_or(true)));

        // El fondo de la barra mueve la ventana; doble clic la amplía.
        let drag = ui.interact(bar, ui.scope_id().with("arrastre"), Sense::click_and_drag());
        if drag.drag_started_by(PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        ui.painter().line_segment(
            [bar.left_bottom() - vec2(0.0, 0.5), bar.right_bottom() - vec2(0.0, 0.5)],
            Stroke::new(1.0, p.text.gamma_multiply(0.09)),
        );

        let narrow = bar.width() < 1240.0;
        let has = !self.photos.is_empty();
        let lights_w = 3.0 * 46.0;

        // izquierda: marca y acciones de fotos
        let left = Rect::from_min_max(bar.min + vec2(18.0, 0.0), pos2(bar.center().x, bar.bottom()));
        let left_used = ui.scope_builder(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(egui::RichText::new("Easy Grid").font(theme::semibold(15.0)).color(p.text).extra_letter_spacing(-0.2));
            if !narrow {
                ui.label(egui::RichText::new("collage").font(theme::regular(15.0)).color(p.text2));
            }
            ui.add_space(12.0);
            let label = if narrow { "" } else { "Añadir fotos" };
            if w::pill(ui, &p, Some(Icon::Plus), label, Kind::Secondary, true, None).on_hover_text("Añadir fotos").clicked() {
                self.pick_files(&ctx);
            }
            if w::icon_button(ui, &p, Icon::Shuffle, "Mezclar el orden", has).clicked() {
                self.shuffle();
            }
            if w::icon_button(ui, &p, Icon::Trash, "Quitar todas las fotos", has).clicked() {
                self.clear();
            }
        })
        .response
        .rect;

        // derecha: tema, calidad, exportar y semáforo
        let right = Rect::from_min_max(pos2(bar.center().x, bar.top()), pos2(bar.right() - lights_w - 6.0, bar.bottom()));
        let right_used = ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let busy = self.exporting.is_some();
            let progress = |copy: bool| {
                self.exporting
                    .as_ref()
                    .filter(|e| e.copy == copy)
                    .map(|e| e.done.load(Ordering::Relaxed) as f32 / e.total.max(1) as f32)
            };
            let (export_progress, copy_progress) = (progress(false), progress(true));
            let label = if export_progress.is_some() { "Exportando…" } else { "Exportar" };
            if w::pill(ui, &p, None, label, Kind::Primary, has && (!busy || export_progress.is_some()), export_progress).clicked() {
                self.start_export(&ctx);
            }
            let label = match (copy_progress.is_some(), narrow) {
                (true, _) => "Copiando…",
                (false, true) => "",
                (false, false) => "Copiar",
            };
            if w::pill(ui, &p, Some(Icon::Copy), label, Kind::Secondary, has && (!busy || copy_progress.is_some()), copy_progress)
                .on_hover_text("Copiar el collage (Ctrl+C) para pegarlo donde quieras")
                .clicked()
            {
                self.start_copy(&ctx);
            }
            let (icon, tip) = if self.dark { (Icon::Sun, "Modo claro") } else { (Icon::Moon, "Modo oscuro") };
            let theme_btn = w::icon_button(ui, &p, icon, tip, true);
            if theme_btn.clicked() {
                self.toggle_theme(&ctx, theme_btn.rect.center());
            }
        })
        .response
        .rect;

        // centro: formato del lienzo y, aparte, pincel y texto; el conjunto va centrado
        // (si la ventana es angosta, se corre lo justo para no pisar los lados)
        let mut labels: Vec<&str> = CANVAS_PRESETS.iter().map(|c| c.0).collect();
        labels.push(CUSTOM_LABEL);
        let selected = self.preset.unwrap_or(CANVAS_PRESETS.len());
        let group_w = self.formats_w + TOOLS_GAP + TOOLS_W;
        let x0 = (bar.center().x - group_w / 2.0).min(right_used.left() - 12.0 - group_w).max(left_used.right() + 12.0);
        let y0 = bar.center().y - 15.0;
        let formats = Rect::from_min_size(pos2(x0, y0), vec2(self.formats_w + 200.0, 30.0));
        let before = self.canvas_aspect();
        let used = ui
            .scope_builder(UiBuilder::new().max_rect(formats).layout(Layout::left_to_right(Align::Center)), |ui| {
                if let Some(i) = w::segmented(ui, &p, "formato", &labels, selected) {
                    self.preset = if i < CANVAS_PRESETS.len() { Some(i) } else { None };
                    self.auto_format = false;
                    self.fit_kind = None;
                }
            })
            .response
            .rect;
        if used.width() > 1.0 && (used.width() - self.formats_w).abs() > 0.5 {
            self.formats_w = used.width();
            ctx.request_repaint();
        }
        let tools = Rect::from_min_size(pos2(x0 + self.formats_w + TOOLS_GAP, y0), vec2(TOOLS_W, 30.0));
        ui.scope_builder(UiBuilder::new().max_rect(tools).layout(Layout::left_to_right(Align::Center)), |ui| {
            self.tools_group(ui, &p);
        });
        if (self.canvas_aspect() - before).abs() > 1e-4 {
            self.variants_dirty = true;
        }

        if let Some(action) = w::traffic_lights(ui, &p, bar, maximized, focused) {
            match action {
                WindowAction::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                WindowAction::ToggleMaximize => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
                WindowAction::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
            }
        }

        // carga: una línea azul fina bajo la barra
        if self.pending() > 0 {
            let t = self.batch_done as f32 / self.batch_total.max(1) as f32;
            let y = bar.bottom() - 1.0;
            let r = Rect::from_min_max(pos2(bar.left(), y - 1.0), pos2(bar.left() + bar.width() * t, y + 1.0));
            ui.painter().rect_filled(r, 0.0, p.blue);
        }
    }

    /// Pincel (con flecha para color y grosor) y Texto, en una píldora como la de formatos.
    fn tools_group(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let enabled = !self.photos.is_empty() || self.template.is_some();
        if !enabled && self.tool != Tool::None {
            self.set_tool(Tool::None);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(TOOLS_W, 30.0), Sense::hover());
        let id = ui.make_persistent_id("herramientas");
        let pen = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2(48.0, 26.0));
        let chev = Rect::from_min_max(pos2(pen.right() - 16.0, pen.top()), pen.max);
        let pen_main = Rect::from_min_max(pen.min, pos2(chev.left(), pen.bottom()));
        let text = Rect::from_min_size(pos2(pen.right(), pen.top()), vec2(34.0, 26.0));
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let r_pen = ui.interact(pen_main, id.with("pincel"), sense).on_hover_text("Pincel: dibuja sobre el collage");
        let r_chev = ui.interact(chev, id.with("pincel-opciones"), sense).on_hover_text("Color y grosor del pincel");
        let r_text = ui.interact(text, id.with("texto"), sense).on_hover_text("Texto: haz clic en el collage para escribir");

        let painter = ui.painter();
        painter.rect_filled(rect, 8.0, p.fill);
        let on = match self.tool {
            Tool::Brush => Some(pen),
            Tool::Text => Some(text),
            Tool::None => None,
        };
        for (r, resp, is_on) in [(pen, &r_pen, self.tool == Tool::Brush), (text, &r_text, self.tool == Tool::Text)] {
            let hot = enabled && !is_on && (resp.hovered() || (r == pen && r_chev.hovered()));
            if hot {
                painter.rect_filled(r, 6.0, p.fill_hover);
            }
        }
        if let Some(hl) = on {
            painter.add(egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(30) }.as_shape(hl, 6));
            painter.rect(hl, 6.0, p.segment_on, Stroke::new(0.5, p.text.gamma_multiply(0.08)), StrokeKind::Inside);
        } else {
            let x = pen.right();
            painter.line_segment([pos2(x, rect.center().y - 7.0), pos2(x, rect.center().y + 7.0)], Stroke::new(1.0, p.text.gamma_multiply(0.14)));
        }
        let (fg, tip) = if enabled { (p.text, self.brush_color) } else { (p.text3, p.text3) };
        let bg = if on == Some(pen) { p.segment_on } else { p.fill };
        w::paint_pen(painter, Rect::from_center_size(pen_main.center() + vec2(1.0, 0.0), Vec2::splat(17.0)), fg, tip);
        w::paint_icon(painter, Icon::ChevronDown, Rect::from_center_size(chev.center() - vec2(2.0, 0.0), Vec2::splat(12.0)), if enabled { p.text2 } else { p.text3 }, bg);
        let bg = if on == Some(text) { p.segment_on } else { p.fill };
        w::paint_icon(painter, Icon::Text, Rect::from_center_size(text.center(), Vec2::splat(15.0)), fg, bg);

        if r_pen.clicked() {
            self.set_tool(if self.tool == Tool::Brush { Tool::None } else { Tool::Brush });
        }
        if r_chev.clicked() && self.tool != Tool::Brush {
            self.set_tool(Tool::Brush);
        }
        if r_text.clicked() {
            self.set_tool(if self.tool == Tool::Text { Tool::None } else { Tool::Text });
        }
        egui::Popup::menu(&r_chev).width(252.0).gap(6.0).show(|ui| {
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Pincel").font(theme::semibold(13.0)).color(p.text));
            ui.add_space(6.0);
            self.brush_options(ui, p);
        });
    }

    /// Color y grosor del pincel (en el menú de la flecha y en el panel derecho).
    fn brush_options(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if let Some(c) = color_row(ui, p, self.brush_color) {
            self.brush_color = c;
        }
        ui.add_space(4.0);
        w::separator(ui, p);
        w::row(ui, p, "Grosor", |ui| {
            ui.add_sized(vec2(30.0, 20.0), egui::Label::new(egui::RichText::new(format!("{:.0}", self.brush_px)).color(p.text2)));
            w::slider(ui, p, &mut self.brush_px, 2.0..=40.0, 104.0);
        });
    }

    // ------------------------------------------------------------------ barra lateral

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        ui.add_space(12.0);
        if let Some(i) = w::segmented(ui, &p, "pestana-panel", &["Diseños", "Plantillas"], self.show_templates as usize) {
            self.show_templates = i == 1;
            self.tab_touched = true;
        }
        ui.add_space(10.0);
        if self.show_templates {
            self.templates_list(ui, &p);
        } else {
            self.designs_list(ui, &p);
        }
    }

    /// Diseños automáticos: se arman con la forma de cada foto.
    fn designs_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.photos.is_empty() {
            ui.label(egui::RichText::new("Aparecerán al añadir fotos.").color(p.text3));
            return;
        }
        let count = match self.photos.len() {
            1 => "1 foto".to_string(),
            n => format!("{n} fotos"),
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(count).font(theme::regular(12.0)).color(p.text3));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if w::icon_button(ui, p, Icon::Sparkles, "Más diseños", self.photos.len() > 1).clicked() {
                    self.more_designs();
                }
            });
        });
        ui.add_space(8.0);

        let aspect = self.canvas_aspect();
        egui::ScrollArea::vertical().id_salt("lista-disenos").auto_shrink([false, false]).show(ui, |ui| {
            let avail = ui.available_width() - 12.0;
            let max_h = 180.0;
            let (mut tw, mut th) = (avail, avail / aspect);
            if th > max_h {
                th = max_h;
                tw = th * aspect;
            }
            let mut clicked = None;
            let mut mosaic_n = 0;
            for (vi, v) in self.variants.iter().enumerate() {
                let label = match v.kind {
                    LayoutKind::Mosaic(_) => {
                        mosaic_n += 1;
                        format!("Mosaico {mosaic_n}")
                    }
                    ref k => k.name().to_string(),
                };
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(tw, th), Sense::click());
                    let selected = self.template.is_none() && vi == self.current;
                    let painter = ui.painter_at(rect.expand(6.0));
                    if resp.hovered() && !selected {
                        painter.add(p.card_shadow().as_shape(rect, 5));
                    }
                    paint_background(&painter, rect, self.background, 5.0);
                    let scale = rect.width();
                    for (ph, c) in self.photos.iter().zip(&v.cells) {
                        paint_photo(&painter, ph, cell_rect(rect.min, scale, c), 0.0, 1.0);
                    }
                    painter.rect_stroke(rect, 5.0, p.ring(), StrokeKind::Outside);
                    if selected {
                        painter.rect_stroke(rect.expand(3.5), 8.0, Stroke::new(2.5, p.blue), StrokeKind::Middle);
                    }
                    if resp.clicked() {
                        clicked = Some(vi);
                    }
                    ui.add_space(4.0);
                    let color = if selected { p.blue_text } else { p.text2 };
                    ui.label(egui::RichText::new(label).font(theme::regular(12.0)).color(color));
                });
                ui.add_space(8.0);
            }
            if let Some(i) = clicked {
                self.current = i;
                self.user_picked_layout = true;
                self.template = None;
            }
        });
    }


    /// Plantillas de cuadrícula, agrupadas por cantidad de fotos, de a dos por fila.
    fn templates_list(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let aspect = self.canvas_aspect();
        let n = self.photos.len();
        let mut clicked = None;
        egui::ScrollArea::vertical().id_salt("lista-plantillas").auto_shrink([false, false]).show(ui, |ui| {
            let gap_x = 10.0;
            let col_w = (ui.available_width() - 12.0 - gap_x) / 2.0;
            let max_h = 110.0;
            let (mut tw, mut th) = (col_w, col_w / aspect);
            if th > max_h {
                th = max_h;
                tw = th * aspect;
            }
            let list = templates::all();
            let mut i = 0;
            while i < list.len() {
                let k = list[i].slots();
                let group: Vec<usize> = (i..list.len()).take_while(|&j| list[j].slots() == k).collect();
                i += group.len();
                let title = if k == 1 { "1 foto".to_string() } else { format!("{k} fotos") };
                ui.label(egui::RichText::new(title).font(theme::regular(12.0)).color(p.text3));
                ui.add_space(6.0);
                for pair in group.chunks(2) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap_x;
                        for &t in pair {
                            let (cell, resp) = ui.allocate_exact_size(vec2(col_w, th), Sense::click());
                            let r = Rect::from_center_size(cell.center(), vec2(tw, th));
                            let fits = k >= n;
                            let selected = self.template == Some(t);
                            let painter = ui.painter_at(cell.expand(6.0));
                            if fits && resp.hovered() && !selected {
                                painter.add(p.card_shadow().as_shape(r, 4));
                            }
                            self.paint_template_preview(&painter, p, r, t);
                            if !fits {
                                // no entran todas las fotos: se ve, pero apagada
                                painter.rect_filled(r.expand(1.0), 4.0, p.sidebar.gamma_multiply(0.62));
                            }
                            if selected {
                                painter.rect_stroke(r.expand(3.5), 7.0, Stroke::new(2.5, p.blue), StrokeKind::Middle);
                            }
                            if fits {
                                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    clicked = Some(t);
                                }
                            } else {
                                resp.on_hover_text(format!("Tiene {k} espacios y tienes {n} fotos."));
                            }
                        }
                    });
                    ui.add_space(10.0);
                }
                ui.add_space(4.0);
            }
        });
        if let Some(t) = clicked {
            self.apply_template(t);
        }
    }

    /// Miniatura de una plantilla con tus fotos en sus espacios; los que sobran, en gris.
    fn paint_template_preview(&self, painter: &egui::Painter, p: &Palette, r: Rect, t: usize) {
        let f = self.frame();
        // a este tamaño la separación real no se vería: como mínimo 3 px
        let frame = Frame { gap: f.gap.max(3.0 / r.width()), ..f };
        paint_background(painter, r, self.background, 4.0);
        let empty = slot_fill(self.background);
        for (i, c) in templates::all()[t].cells(&frame).iter().enumerate() {
            let cr = cell_rect(r.min, r.width(), c);
            match self.photos.get(i) {
                Some(ph) => paint_photo(painter, ph, cr, 2.0, 1.0),
                None => {
                    painter.rect_filled(cr, 2.0, empty);
                }
            }
        }
        painter.rect_stroke(r, 4.0, p.ring(), StrokeKind::Outside);
    }

    // ------------------------------------------------------------------ inspector

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(2.0);

            w::section(ui, &p, "Lienzo");
            let aspect = self.canvas_aspect();
            w::group(ui, &p, |ui| {
                let name = self.preset.map_or(CUSTOM_LABEL, |i| CANVAS_PRESETS[i].0);
                w::row(ui, &p, "Formato", |ui| {
                    ui.label(egui::RichText::new(name).color(p.text2));
                });
                if self.preset.is_none() {
                    w::separator(ui, &p);
                    let before = self.custom;
                    w::row(ui, &p, "Proporción", |ui| {
                        ui.add(egui::DragValue::new(&mut self.custom[1]).range(0.1..=100.0).speed(0.05));
                        ui.label(egui::RichText::new(":").color(p.text2));
                        ui.add(egui::DragValue::new(&mut self.custom[0]).range(0.1..=100.0).speed(0.05));
                    });
                    if before != self.custom {
                        self.variants_dirty = true;
                        self.auto_format = false;
                        self.fit_kind = None;
                    }
                }
                w::separator(ui, &p);
                // máxima calidad: el tamaño sale de las fotos, para que ninguna se achique
                let size = if self.photos.is_empty() {
                    "Según tus fotos".to_string()
                } else {
                    let width = self.export_width();
                    format!("{width} × {} px", (width as f32 / aspect).round())
                };
                w::row(ui, &p, "Tamaño final", |ui| {
                    ui.label(egui::RichText::new(size).color(p.text2))
                        .on_hover_text("Máxima calidad: ninguna foto se achica (hasta 8192 px por lado).");
                });
            });

            w::section(ui, &p, "Bordes");
            w::group(ui, &p, |ui| {
                let mut changed = false;
                let gap = self.gap_px.round();
                w::row(ui, &p, "Espaciado", |ui| {
                    ui.add_sized(vec2(34.0, 20.0), egui::Label::new(egui::RichText::new(format!("{gap}")).color(p.text2)));
                    changed |= w::slider(ui, &p, &mut self.gap_px, 0.0..=60.0, 112.0).changed();
                });
                w::separator(ui, &p);
                let rad = self.radius_px.round();
                w::row(ui, &p, "Esquinas", |ui| {
                    ui.add_sized(vec2(34.0, 20.0), egui::Label::new(egui::RichText::new(format!("{rad}")).color(p.text2)));
                    w::slider(ui, &p, &mut self.radius_px, 0.0..=80.0, 112.0);
                });
                w::separator(ui, &p);
                w::row(ui, &p, "Margen exterior", |ui| {
                    changed |= w::switch(ui, &p, &mut self.outer).changed();
                });
                w::separator(ui, &p);
                w::row(ui, &p, "Fondo", |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let custom = !BACKGROUNDS.contains(&self.background);
                    let mut c = self.background;
                    ui.spacing_mut().interact_size = vec2(28.0, 28.0);
                    let picker = ui.color_edit_button_srgba(&mut c).on_hover_text("Otro color");
                    if picker.changed() {
                        self.background = c;
                    }
                    // pozo de color de macOS: círculo con la rueda de colores (o el color elegido)
                    let painter = ui.painter();
                    let center = picker.rect.center();
                    painter.rect_filled(picker.rect, 0.0, p.surface);
                    if custom {
                        painter.circle_filled(center, 10.0, self.background);
                    } else {
                        let n = 24;
                        for k in 0..n {
                            let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
                            let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
                            let col: Color32 = egui::ecolor::Hsva::new(k as f32 / n as f32, 0.75, 0.95, 1.0).into();
                            painter.add(egui::Shape::convex_polygon(
                                vec![center, center + 10.0 * vec2(a0.cos(), a0.sin()), center + 10.0 * vec2(a1.cos(), a1.sin())],
                                col,
                                Stroke::new(0.6, col),
                            ));
                        }
                    }
                    painter.circle_stroke(center, 10.0, Stroke::new(1.0, p.text.gamma_multiply(0.15)));
                    if custom {
                        painter.circle_stroke(center, 13.0, Stroke::new(2.0, p.blue));
                    } else if picker.hovered() {
                        painter.circle_stroke(center, 13.0, Stroke::new(2.0, p.line_strong));
                    }
                    ui.add_space(4.0);
                    for &bg in BACKGROUNDS.iter().rev() {
                        let tip = if bg.a() == 0 { "Transparente (solo PNG)" } else { "" };
                        let r = w::swatch(ui, &p, bg, self.background == bg);
                        let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
                        if r.clicked() {
                            self.background = bg;
                        }
                    }
                });
                if changed {
                    self.cells_dirty = true;
                }
            });

            let hints: &[&str] = if self.tool == Tool::Brush {
                w::section(ui, &p, "Pincel");
                w::group(ui, &p, |ui| {
                    ui.add_space(6.0);
                    self.brush_options(ui, &p);
                    if self.marks.iter().any(|m| matches!(m, Mark::Ink(_))) {
                        w::separator(ui, &p);
                        ui.add_space(4.0);
                        ui.vertical_centered(|ui| {
                            if w::text_button(ui, "Borrar todos los dibujos", p.red).clicked() {
                                self.finish_editing();
                                self.marks.retain(|m| !matches!(m, Mark::Ink(_)));
                                self.selected_note = None;
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
                &[
                    "Arrastra sobre el collage para dibujar.",
                    "Ctrl+Z deshace el último trazo.",
                    "Esc o el mismo botón vuelve a mover fotos.",
                ]
            } else if self.tool == Tool::Text || self.selected_note.is_some() {
                w::section(ui, &p, "Texto");
                let mut st = self.current_text_style();
                let before = st;
                let mut remove = false;
                w::group(ui, &p, |ui| {
                    w::row(ui, &p, "Negrita", |ui| {
                        w::switch(ui, &p, &mut st.bold);
                    });
                    w::separator(ui, &p);
                    w::row(ui, &p, "Marco", |ui| {
                        if w::switch(ui, &p, &mut st.frame).on_hover_text("Un fondo sólido detrás del texto para que resalte").changed()
                            && st.frame
                            && st.frame_color == st.color
                        {
                            // un marco del mismo color que la letra la taparía
                            st.frame_color = marks::contrast(st.color);
                        }
                    });
                    w::separator(ui, &p);
                    let mut px = st.size * REF_WIDTH;
                    w::row(ui, &p, "Tamaño", |ui| {
                        ui.add_sized(vec2(30.0, 20.0), egui::Label::new(egui::RichText::new(format!("{:.0}", px)).color(p.text2)));
                        w::slider(ui, &p, &mut px, 16.0..=200.0, 104.0);
                    });
                    st.size = px / REF_WIDTH;
                    w::separator(ui, &p);
                    let caption = |ui: &mut egui::Ui, text: &str| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(text).font(theme::regular(12.0)).color(p.text2));
                        ui.add_space(2.0);
                    };
                    caption(ui, if st.frame { "Color de la letra" } else { "Color" });
                    if let Some(c) = color_row(ui, &p, st.color) {
                        st.color = c;
                    }
                    ui.add_space(6.0);
                    if st.frame {
                        w::separator(ui, &p);
                        caption(ui, "Color del marco");
                        if let Some(c) = color_row(ui, &p, st.frame_color) {
                            st.frame_color = c;
                        }
                        ui.add_space(6.0);
                    }
                    if self.selected_note.is_some() {
                        w::separator(ui, &p);
                        ui.add_space(4.0);
                        ui.vertical_centered(|ui| remove = w::text_button(ui, "Quitar texto", p.red).clicked());
                        ui.add_space(4.0);
                    }
                });
                if st != before {
                    self.apply_text_style(st);
                }
                if remove {
                    if let Some(i) = self.selected_note {
                        self.remove_mark(i);
                    }
                }
                &[
                    "Haz clic en el collage para escribir; Intro baja de línea.",
                    "Marco pone un fondo sólido detrás del texto, con su propio color.",
                    "Arrastra un texto para moverlo; doble clic para editarlo; Supr lo quita.",
                ]
            } else {
                w::section(ui, &p, "Foto");
                match self.selected.filter(|&i| i < self.photos.len()) {
                    None => {
                        w::group(ui, &p, |ui| {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("Elige una foto del collage para encuadrarla, girarla o quitarla.").color(p.text2));
                            ui.add_space(8.0);
                        });
                    }
                    Some(i) => self.photo_group(ui, &p, i),
                }
                &[
                    "Ctrl+V pega la imagen copiada (por ejemplo, un recorte).",
                    "Copiar (o Ctrl+C) deja el collage listo para pegarlo donde quieras.",
                    "Arrastra una foto para moverla dentro de su espacio; suéltala sobre otra para intercambiarlas.",
                    "La rueda del ratón hace zoom para tener más margen al moverla.",
                    "Pincel y Texto (arriba) dibujan y escriben sobre el collage; Ctrl+Z deshace.",
                ]
            };

            ui.add_space(16.0);
            for &hint in hints {
                ui.label(egui::RichText::new(hint).font(theme::regular(12.0)).color(p.text3));
                ui.add_space(2.0);
            }
            ui.add_space(16.0);
        });
    }

    fn photo_group(&mut self, ui: &mut egui::Ui, p: &Palette, i: usize) {
        w::group(ui, p, |ui| {
            ui.add_space(10.0);
            {
                let ph = &self.photos[i];
                let max = vec2(ui.available_width(), 150.0);
                let size = vec2(ph.aspect(), 1.0);
                let s = (max.x / size.x).min(max.y / size.y);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(size * s, Sense::hover());
                    paint_textured(ui.painter(), ph, FULL_WINDOW, r, 8.0, 1.0);
                });
                ui.add_space(8.0);
                ui.add(egui::Label::new(egui::RichText::new(&ph.name).font(theme::semibold(13.5)).color(p.text)).truncate());
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{} × {} px · {} de {}", ph.size.0, ph.size.1, i + 1, self.photos.len()))
                        .font(theme::regular(12.0))
                        .color(p.text2),
                );
                ui.add_space(8.0);
            }
            w::separator(ui, p);
            w::row(ui, p, "Zoom", |ui| {
                let z = &mut self.photos[i].framing.zoom;
                ui.add_sized(vec2(40.0, 20.0), egui::Label::new(egui::RichText::new(format!("{:.0} %", *z * 100.0)).color(p.text2)));
                w::slider(ui, p, z, 1.0..=MAX_ZOOM, 104.0);
            });
            w::separator(ui, p);
            w::row(ui, p, "Girar", |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if w::icon_button(ui, p, Icon::Flip, "Espejo", true).clicked() {
                    self.transform_selected(|t| t.flip_h = !t.flip_h);
                }
                if w::icon_button(ui, p, Icon::RotateRight, "Girar a la derecha", true).clicked() {
                    self.transform_selected(|t| t.quarter_turns = (t.quarter_turns + 1) % 4);
                }
                if w::icon_button(ui, p, Icon::RotateLeft, "Girar a la izquierda", true).clicked() {
                    self.transform_selected(|t| t.quarter_turns = (t.quarter_turns + 3) % 4);
                }
            });
            w::separator(ui, p);
            w::row(ui, p, "Orden", |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if w::icon_button(ui, p, Icon::ChevronRight, "Después", i + 1 < self.photos.len()).clicked() {
                    self.swap_photos(i, i + 1);
                    self.selected = Some(i + 1);
                }
                if w::icon_button(ui, p, Icon::ChevronLeft, "Antes", i > 0).clicked() {
                    self.swap_photos(i, i - 1);
                    self.selected = Some(i - 1);
                }
            });
            w::separator(ui, p);
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                if w::text_button(ui, "Quitar foto", p.red).clicked() {
                    self.remove_photo(i);
                }
            });
            ui.add_space(4.0);
        });
    }

    // ------------------------------------------------------------------ lienzo

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let p = self.palette();
        let ctx = ui.ctx().clone();
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 0.0, p.stage);

        if self.photos.is_empty() && self.template.is_none() {
            if self.pending() > 0 {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, "Cargando fotos…", theme::regular(15.0), p.text2);
            } else {
                self.empty_state(ui, area, &p);
            }
            self.overlays(ui, area, &p);
            return;
        }

        let (aspect, rel, alphas) = self.layout_frame(&ctx);
        let margin = 40.0;
        let avail = (area.size() - Vec2::splat(margin * 2.0)).max(Vec2::splat(50.0));
        let mut size = vec2(avail.x, avail.x / aspect);
        if size.y > avail.y {
            size = vec2(avail.y * aspect, avail.y);
        }
        let canvas = Rect::from_center_size(area.center(), size);
        // clic en el fondo, fuera del collage: quita la selección
        let backdrop = ui.interact(area, ui.scope_id().with("fondo"), Sense::click());
        if backdrop.clicked() || backdrop.secondary_clicked() {
            self.selected = None;
        }
        let resp = ui.allocate_rect(canvas, Sense::click_and_drag());
        let painter = ui.painter_at(area);

        // el collage flota sobre el área gris
        painter.add(p.card_shadow().as_shape(canvas, 0));
        paint_background(&painter, canvas, self.background, 0.0);
        painter.rect_stroke(canvas, 0.0, p.ring(), StrokeKind::Outside);

        let scale = canvas.width();
        let radius = self.radius_px / REF_WIDTH * scale;
        let cells: Vec<Rect> = rel
            .iter()
            .map(|r| {
                Rect::from_min_size(
                    canvas.min + vec2(r[0] * canvas.width(), r[1] * canvas.height()),
                    vec2(r[2] * canvas.width(), r[3] * canvas.height()),
                )
            })
            .collect();
        if cells.len() != self.photos.len() {
            self.overlays(ui, area, &p);
            return;
        }

        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let hovered = pointer.and_then(|pt| cells.iter().position(|r| r.contains(pt)));
        // espacios de la plantilla que todavía no tienen foto
        let slots: Vec<Rect> = self.template_cells.iter().skip(self.photos.len()).map(|c| cell_rect(canvas.min, scale, c)).collect();
        let mut pick = false;

        // --- dibujos y textos: van antes que las fotos
        let w_px = canvas.width();
        let to_canvas = |pt: Pos2| [(pt.x - canvas.min.x) / w_px, (pt.y - canvas.min.y) / w_px];
        let hovered_note = if self.tool == Tool::Brush {
            None
        } else {
            pointer.and_then(|pt| {
                self.marks.iter().enumerate().rev().find_map(|(i, m)| match m {
                    Mark::Note(n) if self.note_geometry(&ctx, n, canvas).0.contains(pt) => Some(i),
                    _ => None,
                })
            })
        };
        let typing = ctx.egui_wants_keyboard_input();
        let mut photos_active = false;
        match self.tool {
            Tool::Brush => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(pt) = ui.input(|i| i.pointer.press_origin()).or(pointer) {
                        self.marks.push(Mark::Ink(Ink { points: vec![to_canvas(pt)], color: self.brush_color, width: self.brush_px / REF_WIDTH }));
                        self.drawing = true;
                    }
                }
                if self.drawing {
                    if let (Some(pt), Some(Mark::Ink(ink))) = (pointer, self.marks.last_mut()) {
                        let q = to_canvas(pt);
                        let last = ink.points[ink.points.len() - 1];
                        if (q[0] - last[0]).hypot(q[1] - last[1]) * w_px > 1.5 {
                            ink.points.push(q);
                        }
                    }
                    if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                        self.drawing = false;
                    }
                } else if resp.clicked() {
                    // un clic deja un punto
                    if let Some(pt) = pointer {
                        self.marks.push(Mark::Ink(Ink { points: vec![to_canvas(pt)], color: self.brush_color, width: self.brush_px / REF_WIDTH }));
                    }
                }
            }
            Tool::Text => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(i) = hovered_note {
                        self.select_note(i);
                        self.note_drag = self.selected_note;
                    }
                } else if resp.clicked() {
                    if self.editing.is_some() {
                        // el primer clic afuera solo termina de escribir
                        self.finish_editing();
                    } else if let Some(i) = hovered_note {
                        self.start_editing(i);
                    } else if let Some(pt) = pointer {
                        self.new_note(to_canvas(pt));
                    }
                }
            }
            Tool::None => {
                let on_note = hovered_note.filter(|_| self.drag.is_none());
                if let Some(i) = on_note {
                    if resp.drag_started_by(PointerButton::Primary) {
                        self.select_note(i);
                        self.note_drag = self.selected_note;
                    } else if resp.double_clicked() {
                        self.start_editing(i);
                    } else if resp.clicked() {
                        self.select_note(i);
                    }
                }
                photos_active = on_note.is_none() && self.note_drag.is_none();
                if photos_active && (resp.clicked() || resp.drag_started()) {
                    self.finish_editing();
                    self.selected_note = None;
                }
            }
        }
        if let Some(i) = self.note_drag {
            let d = resp.drag_delta() / w_px;
            if let Some(Mark::Note(n)) = self.marks.get_mut(i) {
                n.pos[0] += d.x;
                n.pos[1] += d.y;
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                self.note_drag = None;
            }
        }
        if !typing {
            let (del, esc, undo) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                    i.key_pressed(egui::Key::Escape),
                    i.modifiers.command && i.key_pressed(egui::Key::Z),
                )
            });
            if undo {
                self.undo_mark();
            }
            if let Some(i) = self.selected_note {
                if del {
                    self.remove_mark(i);
                } else if esc {
                    self.selected_note = None;
                }
            } else if esc && self.tool != Tool::None {
                self.set_tool(Tool::None);
            }
        }
        // con una herramienta o sobre un texto, las fotos no reaccionan al puntero
        let hovered = if photos_active { hovered } else { self.drag.and(hovered) };
        let hovered_slot = if photos_active { pointer.and_then(|pt| slots.iter().position(|r| r.contains(pt))) } else { None };

        // --- interacción con las fotos
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        if photos_active {
            // Como en Canva: arrastrar una foto la mueve dentro de su espacio; llevarla
            // sobre otra foto las intercambia. Clic derecho o Ctrl + arrastrar solo encuadra.
            if resp.drag_started_by(PointerButton::Primary) || resp.drag_started_by(PointerButton::Secondary) {
                if let Some(from) = hovered {
                    let can_swap = resp.drag_started_by(PointerButton::Primary) && !ctrl;
                    let start = self.photos[from].framing;
                    self.drag = Some(Drag { from, mode: DragMode::Pan, start, can_swap });
                    self.selected = Some(from);
                }
            }
            if let Some(mut d) = self.drag {
                if d.from < self.photos.len() {
                    if d.can_swap {
                        // pasar el borde por poco no cuenta: hay que entrar de verdad en la otra foto
                        let over_other = pointer.is_some_and(|pt| {
                            cells.iter().enumerate().any(|(j, c)| j != d.from && c.shrink((c.width().min(c.height()) * 0.15).min(16.0)).contains(pt))
                        });
                        let home = pointer.is_some_and(|pt| cells[d.from].contains(pt));
                        if d.mode == DragMode::Pan && over_other {
                            d.mode = DragMode::Swap;
                            self.photos[d.from].framing = d.start;
                        } else if d.mode == DragMode::Swap && home {
                            d.mode = DragMode::Pan;
                        }
                    }
                    if d.mode == DragMode::Pan {
                        let delta = resp.drag_delta();
                        let r = cells[d.from];
                        let a = self.photos[d.from].aspect();
                        self.photos[d.from].framing.pan([delta.x, delta.y], [r.width(), r.height()], a);
                    }
                    self.drag = Some(d);
                }
                if resp.drag_stopped() {
                    if d.mode == DragMode::Swap {
                        if let Some(to) = hovered.filter(|&t| t != d.from) {
                            self.swap_photos(d.from, to);
                            self.selected = Some(to);
                        }
                    }
                    self.drag = None;
                }
            }
            if resp.clicked() {
                self.selected = hovered;
                pick = hovered.is_none() && hovered_slot.is_some();
            }
            if resp.double_clicked() {
                if let Some(i) = hovered {
                    self.photos[i].framing = Framing::default();
                }
            }
            if resp.hovered() {
                if let Some(i) = hovered {
                    let scroll = ui.input(|inp| inp.smooth_scroll_delta.y);
                    if scroll.abs() > 0.0 {
                        let f = &mut self.photos[i].framing;
                        f.zoom = (f.zoom * (scroll * 0.003).exp()).clamp(1.0, MAX_ZOOM);
                    }
                }
            }
            if let Some(i) = self.selected {
                let typing = ctx.memory(|m| m.focused().is_some());
                if !typing && ui.input(|inp| inp.key_pressed(egui::Key::Delete) || inp.key_pressed(egui::Key::Backspace)) {
                    self.remove_photo(i);
                    return;
                }
                if ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                    self.selected = None;
                }
            }
        }

        // --- dibujo
        let swapping = matches!(self.drag, Some(Drag { mode: DragMode::Swap, .. })) && resp.dragged();
        let ring_time = motion::secs(motion::HOVER);
        for (i, ((ph, r), alpha)) in self.photos.iter().zip(&cells).zip(&alphas).enumerate() {
            paint_photo(&painter, ph, *r, radius, *alpha);
            if swapping && self.drag.is_some_and(|d| d.from == i) {
                painter.rect_filled(*r, radius, Color32::from_white_alpha(150));
            }
            // anillos de hover y de selección: aparecen y se van con un fundido corto
            let hover = ctx.animate_bool_with_time(
                egui::Id::unique(("anillo-hover", ph.uid)),
                !swapping && hovered == Some(i) && self.selected != Some(i),
                ring_time,
            );
            if hover > 0.0 {
                painter.rect_stroke(*r, radius, Stroke::new(2.0, Color32::from_white_alpha((170.0 * hover) as u8)), StrokeKind::Inside);
            }
            let sel = ctx.animate_bool_with_time(egui::Id::unique(("anillo-sel", ph.uid)), !swapping && self.selected == Some(i), ring_time);
            if sel > 0.0 {
                painter.rect_stroke(*r, radius, Stroke::new(3.0, p.blue.gamma_multiply(sel)), StrokeKind::Inside);
            }
        }
        // al encuadrar se ve la foto entera, translúcida, para saber cuánto queda por mover
        if let Some(d) = self.drag.filter(|d| d.mode == DragMode::Pan && resp.dragged() && d.from < self.photos.len()) {
            let (ph, r) = (&self.photos[d.from], cells[d.from]);
            let win = ph.framing.window(ph.aspect(), r.width() / r.height().max(1.0));
            let (ww, wh) = ((win[2] - win[0]).max(1e-4), (win[3] - win[1]).max(1e-4));
            let full_size = vec2(r.width() / ww, r.height() / wh);
            let full = Rect::from_min_size(r.min - vec2(win[0] * full_size.x, win[1] * full_size.y), full_size);
            if full.width() > r.width() + 0.5 || full.height() > r.height() + 0.5 {
                let ghost = ui.painter_at(canvas);
                paint_textured(&ghost, ph, FULL_WINDOW, full, 0.0, 0.4);
                paint_photo(&ghost, ph, r, radius, 1.0);
                ghost.rect_stroke(full, 0.0, Stroke::new(1.0, Color32::from_white_alpha(140)), StrokeKind::Inside);
                ghost.rect_stroke(r, radius, Stroke::new(3.0, p.blue), StrokeKind::Inside);
            }
        }
        // espacios vacíos: un clic elige fotos, Ctrl+V pega ahí
        let fill = slot_fill(self.background);
        // con poco espaciado los huecos se fundirían en un solo bloque: al menos 2 px entre ellos
        let inset = (1.0 - self.gap_px / REF_WIDTH * scale / 2.0).max(0.0);
        for (j, r) in slots.iter().enumerate() {
            let r = &r.shrink(inset);
            let hot = ctx.animate_bool_with_time(egui::Id::unique(("hueco", j)), !swapping && hovered_slot == Some(j), ring_time);
            painter.rect_filled(*r, radius, fill);
            if hot > 0.0 {
                painter.rect_filled(*r, radius, p.blue.gamma_multiply(0.10 * hot));
                painter.rect_stroke(*r, radius, Stroke::new(2.0, p.blue.gamma_multiply(hot)), StrokeKind::Inside);
            }
            let size = (r.width().min(r.height()) * 0.2).clamp(14.0, 32.0);
            let color = if hovered_slot == Some(j) { p.blue } else { p.text3 };
            w::paint_icon(&painter, Icon::Plus, Rect::from_center_size(r.center(), Vec2::splat(size)), color, fill);
        }
        if hovered_slot.is_some() && !swapping {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }

        // dibujos y textos encima de todo, recortados al collage
        self.paint_marks(&ctx, &ui.painter_at(canvas), canvas);
        for (i, m) in self.marks.iter().enumerate() {
            let Mark::Note(n) = m else { continue };
            let r = self.note_geometry(&ctx, n, canvas).0.expand(3.0);
            if self.selected_note == Some(i) || self.editing == Some(i) {
                painter.rect_stroke(r, 5.0, Stroke::new(1.5, p.blue), StrokeKind::Outside);
            } else if hovered_note == Some(i) {
                painter.rect_stroke(r, 5.0, Stroke::new(1.0, p.blue.gamma_multiply(0.6)), StrokeKind::Outside);
            }
        }
        match self.tool {
            Tool::Brush => {
                if let Some(pt) = pointer.filter(|_| resp.hovered() || self.drawing) {
                    // el pincel se ve del tamaño y color con que va a pintar
                    let r = (self.brush_px / REF_WIDTH * w_px / 2.0).max(1.5);
                    painter.circle_stroke(pt, r + 0.5, Stroke::new(1.0, Color32::from_black_alpha(120)));
                    painter.circle_stroke(pt, r, Stroke::new(1.0, self.brush_color));
                    ctx.set_cursor_icon(CursorIcon::Crosshair);
                }
            }
            Tool::Text if resp.hovered() => {
                ctx.set_cursor_icon(if self.note_drag.is_some() { CursorIcon::Grabbing } else if hovered_note.is_some() { CursorIcon::Move } else { CursorIcon::Text });
            }
            Tool::None if hovered_note.is_some() || self.note_drag.is_some() => {
                ctx.set_cursor_icon(if self.note_drag.is_some() { CursorIcon::Grabbing } else { CursorIcon::Move });
            }
            _ => {}
        }

        // destino del intercambio: respuesta inmediata, va pegada al puntero
        if let (true, Some(h)) = (swapping, hovered) {
            painter.rect_stroke(cells[h], radius, Stroke::new(3.0, p.blue), StrokeKind::Inside);
        }
        // la foto que se arrastra sigue al puntero
        if let (true, Some(d), Some(pos)) = (swapping, self.drag, pointer) {
            let ph = &self.photos[d.from];
            let size = vec2(ph.aspect(), 1.0);
            let r = Rect::from_center_size(pos, size * (120.0 / size.x.max(size.y)));
            painter.add(p.menu_shadow().as_shape(r, 8));
            paint_textured(&painter, ph, FULL_WINDOW, r, 8.0, 1.0);
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if matches!(self.drag, Some(Drag { mode: DragMode::Pan, .. })) {
            ctx.set_cursor_icon(CursorIcon::Move);
        }

        if let Some(e) = self.editing {
            self.note_editor(ui, canvas, e);
        }

        self.overlays(ui, area, &p);
        if pick {
            self.pick_files(&ctx);
        }
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, area: Rect, p: &Palette) {
        let ctx = ui.ctx().clone();
        let r = Rect::from_center_size(area.center(), vec2((area.width() - 80.0).min(560.0), 320.0));
        let resp = ui.allocate_rect(r, Sense::click());
        let painter = ui.painter();
        if resp.hovered() {
            painter.add(p.card_shadow().as_shape(r, 18));
        }
        let fill = if p.dark { p.surface } else { p.bg };
        painter.rect(r, 18.0, fill, p.ring(), StrokeKind::Outside);

        let c = r.center();
        w::paint_icon(painter, Icon::Photos, Rect::from_center_size(c - vec2(0.0, 82.0), Vec2::splat(48.0)), p.blue, fill);
        painter.text(
            c - vec2(0.0, 22.0),
            Align2::CENTER_CENTER,
            "Crea tu collage",
            theme::semibold(28.0),
            p.text,
        );
        painter.text(
            c + vec2(0.0, 16.0),
            Align2::CENTER_CENTER,
            "Arrastra fotos o carpetas aquí, o pega un recorte con Ctrl+V.",
            theme::regular(15.0),
            p.text2,
        );
        painter.text(
            c + vec2(0.0, 38.0),
            Align2::CENTER_CENTER,
            "Verticales, horizontales o cuadradas, sin límite.",
            theme::regular(15.0),
            p.text2,
        );
        let btn = Rect::from_center_size(c + vec2(0.0, 98.0), vec2(160.0, 32.0));
        let mut clicked = resp.clicked();
        ui.scope_builder(UiBuilder::new().max_rect(btn).layout(Layout::top_down(Align::Center)), |ui| {
            clicked |= w::pill(ui, p, None, "Elegir fotos", Kind::Primary, true, None).clicked();
        });
        if clicked {
            self.pick_files(&ctx);
        }
    }

    /// Velo al soltar archivos y aviso flotante.
    fn overlays(&mut self, ui: &egui::Ui, area: Rect, p: &Palette) {
        let painter = ui.painter();
        let hovering_files = ui.input(|i| !i.raw.hovered_files.is_empty());
        let veil = ui.ctx().animate_bool_with_time(egui::Id::unique("velo-soltar"), hovering_files, motion::secs(motion::HOVER));
        if veil > 0.0 {
            painter.rect_filled(area, 0.0, p.blue.gamma_multiply(0.08 * veil));
            painter.rect_stroke(area.shrink(16.0), 18.0, Stroke::new(2.0, p.blue.gamma_multiply(veil)), StrokeKind::Inside);
            hud(painter, p, area.center(), Icon::Plus, p.blue, "Suelta para añadir las fotos", veil);
        }

        let now = self.now;
        if let Some(t) = &self.toast {
            let age = now - t.since;
            let exit_at = TOAST_SECONDS - motion::EXIT;
            if age > TOAST_SECONDS {
                self.toast = None;
            } else {
                // entra con calma subiendo 12 px; sale rápido, solo desvaneciéndose
                let (alpha, rise) = if motion::reduced() {
                    (1.0, 0.0)
                } else if age < motion::ENTER {
                    let e = motion::enter(motion::progress(now, t.since, motion::ENTER));
                    (e, (1.0 - e) * 12.0)
                } else if age > exit_at {
                    (1.0 - motion::exit(motion::progress(now, t.since + exit_at, motion::EXIT)), 0.0)
                } else {
                    (1.0, 0.0)
                };
                let pos = pos2(area.center().x, area.bottom() - 44.0 + rise);
                let (icon, color) = if t.error { (Icon::Exclamation, p.red) } else { (Icon::Check, p.green) };
                hud(painter, p, pos, icon, color, &t.text, alpha);
                // quieto, no hace falta redibujar: se despierta justo cuando empieza a salir
                if age < motion::ENTER || age > exit_at {
                    ui.ctx().request_repaint();
                } else {
                    let wait = if motion::reduced() { TOAST_SECONDS - age } else { exit_at - age };
                    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.0)));
                }
            }
        }
    }
}

impl eframe::App for EasyGrid {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let started = std::time::Instant::now();
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        if self.now - self.last_motion_check > 2.0 {
            motion::refresh();
            self.last_motion_check = self.now;
        }
        self.step_theme(&ctx);
        self.handle_dropped_files(&ctx);
        self.handle_paste(&ctx);
        self.poll_loading(&ctx);
        self.poll_export(&ctx);
        self.refresh_template_cells();
        let p = self.palette();

        egui::Panel::top("barra")
            .exact_size(BAR_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.bar))
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::left("disenos")
            .exact_size(214.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.sidebar).inner_margin(Margin { left: 16, right: 10, top: 0, bottom: 0 }))
            .show(ui, |ui| self.sidebar(ui));
        egui::Panel::right("ajustes")
            .exact_size(304.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 16, right: 16, top: 0, bottom: 0 }))
            .show(ui, |ui| self.inspector(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas(ui));

        // líneas finas entre paneles
        let screen = ctx.content_rect();
        let line = Stroke::new(1.0, p.text.gamma_multiply(if p.dark { 0.14 } else { 0.11 }));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("lineas")));
        painter.vline(screen.left() + 214.0, (screen.top() + BAR_HEIGHT)..=screen.bottom(), line);
        painter.vline(screen.right() - 304.0, (screen.top() + BAR_HEIGHT)..=screen.bottom(), line);

        resize_edges(&ctx);
        self.paint_reveal(&ctx);
        self.persist_settings(&ctx);

        if let Some(perf) = &mut self.perf {
            perf.frame(started.elapsed(), frame.info().cpu_usage, self.photos.len());
        }
    }
}

// ---------------------------------------------------------------------- ventana sin marco

/// Franjas invisibles de 5 px en los bordes para redimensionar (ocultas al maximizar).
fn resize_edges(ctx: &egui::Context) {
    let (maximized, pos, pressed) = ctx.input(|i| {
        (i.viewport().maximized.unwrap_or(false), i.pointer.hover_pos(), i.pointer.primary_pressed())
    });
    let Some(pos) = pos.filter(|_| !maximized) else { return };
    let r = ctx.content_rect();
    let m = 5.0;
    let (l, rt, t, b) = (pos.x - r.left() < m, r.right() - pos.x < m, pos.y - r.top() < m, r.bottom() - pos.y < m);
    let dir = match (l, rt, t, b) {
        (true, _, true, _) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest)),
        (_, true, true, _) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast)),
        (true, _, _, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest)),
        (_, true, _, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast)),
        (true, ..) => Some((ResizeDirection::West, CursorIcon::ResizeWest)),
        (_, true, ..) => Some((ResizeDirection::East, CursorIcon::ResizeEast)),
        (_, _, true, _) => Some((ResizeDirection::North, CursorIcon::ResizeNorth)),
        (.., true) => Some((ResizeDirection::South, CursorIcon::ResizeSouth)),
        _ => None,
    };
    if let Some((d, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(d));
        }
    }
}

// ---------------------------------------------------------------------- dibujo

fn cell_rect(origin: Pos2, scale: f32, c: &Cell) -> Rect {
    Rect::from_min_size(origin + vec2(c.x, c.y) * scale, vec2(c.w, c.h) * scale)
}

/// La foto entera, sin encuadre (vista previa y foto que se arrastra).
const FULL_WINDOW: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// Foto dentro de su celda, con su encuadre.
fn paint_photo(painter: &egui::Painter, ph: &Photo, r: Rect, radius: f32, alpha: f32) {
    let win = ph.framing.window(ph.aspect(), r.width() / r.height().max(1.0));
    paint_textured(painter, ph, win, r, radius, alpha);
}

/// Dibuja la ventana `win` (0..1, en la foto ya girada) dentro de `r`. El giro y
/// el espejo se resuelven con las coordenadas de textura, así que girar es
/// instantáneo y no hace falta guardar otra copia de la imagen. Las esquinas
/// redondeadas llevan un borde suavizado de 1 px, como las formas de egui.
fn paint_textured(painter: &egui::Painter, ph: &Photo, win: [f32; 4], r: Rect, radius: f32, alpha: f32) {
    if r.width() < 0.5 || r.height() < 0.5 || alpha <= 0.0 {
        return;
    }
    let tint = Color32::WHITE.gamma_multiply(alpha);
    let Some(tex) = &ph.texture else {
        painter.rect_filled(r, radius, Color32::from_gray(200).gamma_multiply(alpha));
        return;
    };
    let uv_at = |p: Pos2| {
        let d = [
            win[0] + (p.x - r.min.x) / r.width() * (win[2] - win[0]),
            win[1] + (p.y - r.min.y) / r.height() * (win[3] - win[1]),
        ];
        let [u, v] = ph.transform.texture_uv(d);
        pos2(u, v)
    };

    // contorno en sentido horario: punto y dirección hacia afuera
    let rad = radius.min(r.width() * 0.5).min(r.height() * 0.5).max(0.0);
    let corners = [
        (pos2(r.min.x + rad, r.min.y + rad), 180.0f32, vec2(-1.0, -1.0)),
        (pos2(r.max.x - rad, r.min.y + rad), 270.0, vec2(1.0, -1.0)),
        (pos2(r.max.x - rad, r.max.y - rad), 0.0, vec2(1.0, 1.0)),
        (pos2(r.min.x + rad, r.max.y - rad), 90.0, vec2(-1.0, 1.0)),
    ];
    let steps = if rad < 0.5 { 0 } else { (rad * 0.5).ceil().clamp(2.0, 16.0) as usize };
    let mut outline: Vec<(Pos2, Vec2)> = Vec::with_capacity(4 * (steps + 1));
    for (c, start, diag) in corners {
        if steps == 0 {
            outline.push((c, diag * 0.5)); // esquina recta: inglete
        } else {
            for k in 0..=steps {
                let a = (start + 90.0 * k as f32 / steps as f32).to_radians();
                let n = vec2(a.cos(), a.sin());
                outline.push((c + n * rad, n * 0.5));
            }
        }
    }

    let mut mesh = egui::Mesh::with_texture(tex.id());
    let center = r.center();
    mesh.vertices.push(egui::epaint::Vertex { pos: center, uv: uv_at(center), color: tint });
    for (p, n) in &outline {
        let inner = *p - *n;
        let outer = *p + *n;
        mesh.vertices.push(egui::epaint::Vertex { pos: inner, uv: uv_at(inner), color: tint });
        mesh.vertices.push(egui::epaint::Vertex { pos: outer, uv: uv_at(outer), color: Color32::TRANSPARENT });
    }
    let n = outline.len() as u32;
    for k in 0..n {
        let (i0, o0) = (1 + 2 * k, 2 + 2 * k);
        let (i1, o1) = (1 + 2 * ((k + 1) % n), 2 + 2 * ((k + 1) % n));
        mesh.add_triangle(0, i0, i1);
        mesh.add_triangle(i0, o0, o1);
        mesh.add_triangle(i0, o1, i1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Pantalla anterior menos un círculo: rayos desde el centro hasta el borde de la
/// ventana (incluidas sus cuatro esquinas, para que el borde quede exacto), con
/// 1 px suavizado en el filo del círculo.
fn reveal_mesh(screen: Rect, center: Pos2, radius: f32, texture: egui::TextureId) -> egui::Mesh {
    let mut angles: Vec<f32> = (0..128).map(|k| k as f32 / 128.0 * std::f32::consts::TAU).collect();
    for c in [screen.left_top(), screen.right_top(), screen.right_bottom(), screen.left_bottom()] {
        let a = (c.y - center.y).atan2(c.x - center.x);
        angles.push(if a < 0.0 { a + std::f32::consts::TAU } else { a });
    }
    angles.sort_by(f32::total_cmp);

    let uv = |p: Pos2| pos2((p.x - screen.min.x) / screen.width(), (p.y - screen.min.y) / screen.height());
    let mut mesh = egui::Mesh::with_texture(texture);
    for a in &angles {
        let dir = vec2(a.cos(), a.sin());
        // distancia hasta el borde de la ventana en esta dirección
        let tx = if dir.x > 1e-6 { (screen.max.x - center.x) / dir.x } else if dir.x < -1e-6 { (screen.min.x - center.x) / dir.x } else { f32::INFINITY };
        let ty = if dir.y > 1e-6 { (screen.max.y - center.y) / dir.y } else if dir.y < -1e-6 { (screen.min.y - center.y) / dir.y } else { f32::INFINITY };
        let edge = tx.min(ty).max(0.0);
        let hole = center + dir * radius.min(edge);
        let solid = center + dir * (radius + 1.0).min(edge);
        let border = center + dir * edge;
        for (p, c) in [(hole, Color32::TRANSPARENT), (solid, Color32::WHITE), (border, Color32::WHITE)] {
            mesh.vertices.push(egui::epaint::Vertex { pos: p, uv: uv(p), color: c });
        }
    }
    let n = angles.len() as u32;
    for k in 0..n {
        let a = 3 * k;
        let b = 3 * ((k + 1) % n);
        for (x, y) in [(0, 1), (1, 2)] {
            mesh.add_triangle(a + x, a + y, b + y);
            mesh.add_triangle(a + x, b + y, b + x);
        }
    }
    mesh
}

/// Fondo del collage; si es transparente, un tablero de ajedrez discreto.
fn paint_background(painter: &egui::Painter, r: Rect, c: Color32, radius: f32) {
    if c.a() < 255 {
        painter.rect_filled(r, radius, Color32::from_gray(250));
        let s = (r.width().min(r.height()) / 14.0).clamp(5.0, 12.0);
        let (nx, ny) = ((r.width() / s).ceil() as i32, (r.height() / s).ceil() as i32);
        for y in 0..ny {
            for x in 0..nx {
                if (x + y) % 2 == 0 {
                    let cell = Rect::from_min_size(r.min + vec2(x as f32 * s, y as f32 * s), Vec2::splat(s)).intersect(r);
                    painter.rect_filled(cell, 0.0, Color32::from_gray(232));
                }
            }
        }
    }
    painter.rect_filled(r, radius, c);
}

/// Gris de los espacios vacíos de una plantilla: oscuro sobre fondos claros y al revés.
/// Fila de muestras de color del pincel y del texto. Devuelve la tocada.
fn color_row(ui: &mut egui::Ui, p: &Palette, current: Color32) -> Option<Color32> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        for (c, name) in marks::COLORS.iter().zip(marks::COLOR_NAMES) {
            if w::swatch(ui, p, *c, *c == current).on_hover_text(name).clicked() {
                picked = Some(*c);
            }
        }
    });
    picked
}

fn slot_fill(bg: Color32) -> Color32 {
    let [r, g, b, a] = bg.to_srgba_unmultiplied();
    let light = a < 255 || 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32 > 140.0;
    if light { Color32::from_black_alpha(22) } else { Color32::from_white_alpha(30) }
}

/// Aviso flotante tipo iOS: píldora con un círculo de color y texto.
fn hud(painter: &egui::Painter, p: &Palette, center: Pos2, icon: Icon, color: Color32, text: &str, alpha: f32) {
    let galley = painter.layout_no_wrap(text.to_owned(), theme::regular(13.5), p.text.gamma_multiply(alpha));
    let size = vec2(galley.size().x + 58.0, 40.0);
    let r = Rect::from_center_size(center, size);
    let mut shadow = p.menu_shadow();
    shadow.color = shadow.color.gamma_multiply(alpha);
    painter.add(shadow.as_shape(r, 20));
    painter.rect(r, 20.0, p.menu.gamma_multiply(alpha), Stroke::new(1.0, p.ring().color.gamma_multiply(alpha)), StrokeKind::Outside);
    let ic = pos2(r.left() + 22.0, r.center().y);
    painter.circle_filled(ic, 10.0, color.gamma_multiply(alpha));
    w::paint_icon(painter, icon, Rect::from_center_size(ic, Vec2::splat(12.0)), Color32::WHITE.gamma_multiply(alpha), color);
    painter.galley(pos2(r.left() + 40.0, r.center().y - galley.size().y / 2.0), galley, p.text);
}
