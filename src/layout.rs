//! Motor de layouts de Easy Grid.
//!
//! Todo trabaja en un lienzo normalizado: ancho = 1.0 y alto = 1.0 / aspecto_lienzo.
//! Un layout es simplemente una lista de rectángulos (uno por imagen, en el mismo
//! orden que las imágenes). Las imágenes se recortan ("cover") para llenar su celda,
//! así que el objetivo de cada algoritmo es que la forma de cada celda se parezca lo
//! más posible a la forma de su foto: así se recorta lo mínimo.

use rayon::prelude::*;

/// Rectángulo en coordenadas del lienzo normalizado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Cell {
    pub fn aspect(&self) -> f32 {
        self.w / self.h.max(1e-6)
    }
}

/// Parámetros geométricos comunes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// ancho / alto del lienzo
    pub canvas_aspect: f32,
    /// separación entre fotos, como fracción del ancho del lienzo
    pub gap: f32,
    /// si es true, también hay separación contra los bordes del lienzo
    pub outer: bool,
}

impl Frame {
    pub fn height(&self) -> f32 {
        1.0 / self.canvas_aspect
    }

    /// Área útil (descontando el margen exterior).
    pub fn inner(&self) -> Cell {
        let m = if self.outer { self.gap } else { 0.0 };
        Cell {
            x: m,
            y: m,
            w: (1.0 - 2.0 * m).max(1e-3),
            h: (self.height() - 2.0 * m).max(1e-3),
        }
    }
}

/// Árbol de cortes tipo "guillotina": la base de los mosaicos.
#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Leaf(usize),
    /// hijos uno al lado del otro
    Horizontal(Box<Tree>, Box<Tree>),
    /// hijos uno encima del otro
    Vertical(Box<Tree>, Box<Tree>),
}

impl Tree {
    /// Aspecto natural del bloque si cada foto conservara su forma.
    fn aspect(&self, aspects: &[f32]) -> f32 {
        match self {
            Tree::Leaf(i) => aspects[*i],
            Tree::Horizontal(a, b) => a.aspect(aspects) + b.aspect(aspects),
            Tree::Vertical(a, b) => {
                let (x, y) = (a.aspect(aspects), b.aspect(aspects));
                1.0 / (1.0 / x + 1.0 / y)
            }
        }
    }

    fn place(&self, aspects: &[f32], r: Cell, gap: f32, out: &mut [Cell]) {
        match self {
            Tree::Leaf(i) => out[*i] = r,
            Tree::Horizontal(a, b) => {
                let (wa, wb) = (a.aspect(aspects), b.aspect(aspects));
                let avail = (r.w - gap).max(1e-4);
                let w1 = avail * wa / (wa + wb);
                a.place(aspects, Cell { w: w1, ..r }, gap, out);
                b.place(
                    aspects,
                    Cell { x: r.x + w1 + gap, w: avail - w1, ..r },
                    gap,
                    out,
                );
            }
            Tree::Vertical(a, b) => {
                let (ha, hb) = (1.0 / a.aspect(aspects), 1.0 / b.aspect(aspects));
                let avail = (r.h - gap).max(1e-4);
                let h1 = avail * ha / (ha + hb);
                a.place(aspects, Cell { h: h1, ..r }, gap, out);
                b.place(
                    aspects,
                    Cell { y: r.y + h1 + gap, h: avail - h1, ..r },
                    gap,
                    out,
                );
            }
        }
    }
}

/// Tipos de layout que ofrece la app.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutKind {
    /// Cuadrícula de celdas iguales (la última fila se estira para no dejar huecos).
    Grid,
    /// Filas justificadas: cada fila llena el ancho respetando proporciones.
    Rows,
    /// Columnas justificadas (estilo Pinterest pero sin huecos).
    Columns,
    /// Mosaico libre generado a partir de una semilla.
    Mosaic(Tree),
}

impl LayoutKind {
    pub fn name(&self) -> &'static str {
        match self {
            LayoutKind::Grid => "Cuadrícula",
            LayoutKind::Rows => "Filas",
            LayoutKind::Columns => "Columnas",
            LayoutKind::Mosaic(_) => "Mosaico",
        }
    }

    /// Calcula las celdas para unas proporciones de imagen dadas.
    ///
    /// Con muchísimas fotos, la separación pedida puede no caber: en ese caso se
    /// reduce automáticamente hasta que todas las celdas tengan tamaño real.
    pub fn compute(&self, aspects: &[f32], frame: &Frame) -> Vec<Cell> {
        let mut f = *frame;
        for _ in 0..12 {
            let cells = self.compute_raw(aspects, &f);
            if cells.len() == aspects.len() && cells.iter().all(|c| c.w > 1e-5 && c.h > 1e-5) {
                return cells;
            }
            f.gap *= 0.5;
        }
        f.gap = 0.0;
        self.compute_raw(aspects, &f)
    }

    fn compute_raw(&self, aspects: &[f32], frame: &Frame) -> Vec<Cell> {
        let n = aspects.len();
        if n == 0 {
            return Vec::new();
        }
        let area = frame.inner();
        match self {
            LayoutKind::Grid => grid(aspects, area, frame.gap),
            LayoutKind::Rows => rows(aspects, area, frame.gap),
            LayoutKind::Columns => {
                // Columnas = filas en el lienzo transpuesto.
                let inv: Vec<f32> = aspects.iter().map(|a| 1.0 / a).collect();
                let t = Cell { x: area.y, y: area.x, w: area.h, h: area.w };
                rows(&inv, t, frame.gap)
                    .into_iter()
                    .map(|c| Cell { x: c.y, y: c.x, w: c.h, h: c.w })
                    .collect()
            }
            LayoutKind::Mosaic(tree) => {
                let mut out = vec![area; n];
                if tree_len(tree) == n {
                    tree.place(aspects, area, frame.gap, &mut out);
                    out
                } else {
                    grid(aspects, area, frame.gap)
                }
            }
        }
    }
}

fn tree_len(t: &Tree) -> usize {
    match t {
        Tree::Leaf(_) => 1,
        Tree::Horizontal(a, b) | Tree::Vertical(a, b) => tree_len(a) + tree_len(b),
    }
}

/// Cuánto hay que recortar en promedio (0 = nada). Menor es mejor.
pub fn crop_score(aspects: &[f32], cells: &[Cell]) -> f32 {
    if cells.is_empty() {
        return 0.0;
    }
    let total_area: f32 = cells.iter().map(|c| c.w * c.h).sum();
    let mut s = 0.0;
    for (a, c) in aspects.iter().zip(cells) {
        s += (c.aspect() / a).ln().abs();
        // Penaliza celdas diminutas o tiras muy finas.
        let share = c.w * c.h / total_area * cells.len() as f32;
        if share < 0.25 {
            s += (0.25 - share) * 2.0;
        }
        let thin = c.aspect().max(1.0 / c.aspect());
        if thin > 3.5 {
            s += (thin - 3.5) * 0.5;
        }
    }
    s / cells.len() as f32
}

/// Solo el recorte promedio (0 = cada foto se ve completa), sin otras penalizaciones.
pub fn crop_only(aspects: &[f32], cells: &[Cell]) -> f32 {
    if cells.is_empty() {
        return 0.0;
    }
    let s: f32 = aspects.iter().zip(cells).map(|(a, c)| (c.aspect() / a).ln().abs()).sum();
    s / cells.len() as f32
}

/// Proporción de lienzo con la que todas las fotos se ven completas, sin recortar
/// nada, contando separación y margen. Prueba filas y columnas justificadas y se
/// queda con la composición más equilibrada.
pub fn exact_fit(aspects: &[f32], gap: f32, outer: bool) -> Option<(f32, LayoutKind)> {
    let n = aspects.len();
    if n == 0 || n > 60 {
        return None;
    }
    let m = if outer { gap } else { 0.0 };
    let mut candidates: Vec<(f32, LayoutKind)> = Vec::new();
    for k in 1..=n {
        // filas: ancho 1, el alto sale de la altura natural de cada fila
        let parts = partition(aspects, k);
        let mut h = 2.0 * m + gap * (parts.len() as f32 - 1.0);
        for r in &parts {
            let s: f32 = aspects[r.clone()].iter().sum();
            h += ((1.0 - 2.0 * m) - gap * (r.len() as f32 - 1.0)) / s;
        }
        candidates.push((1.0 / h, LayoutKind::Rows));

        // columnas: se despeja el alto para que la suma de anchos llene el lienzo
        let inv: Vec<f32> = aspects.iter().map(|a| 1.0 / a).collect();
        let parts = partition(&inv, k);
        let rhs = 1.0 - 2.0 * m - gap * (parts.len() as f32 - 1.0);
        let (mut num, mut den) = (rhs, 0.0);
        for r in &parts {
            let t: f32 = inv[r.clone()].iter().sum();
            num += gap * (r.len() as f32 - 1.0) / t;
            den += 1.0 / t;
        }
        candidates.push((1.0 / (num / den + 2.0 * m), LayoutKind::Columns));
    }

    candidates
        .into_iter()
        .filter(|(a, _)| a.is_finite() && (0.1..=10.0).contains(a))
        .filter_map(|(a, kind)| {
            let frame = Frame { canvas_aspect: a, gap, outer };
            let cells = kind.compute(aspects, &frame);
            // el motor debe dar justo esa composición: sin recorte real
            if cells.len() != n || crop_only(aspects, &cells) > 1e-3 {
                return None;
            }
            // celdas equilibradas y un lienzo que no sea una tira larguísima
            Some((crop_score(aspects, &cells) + 0.5 * a.ln().abs(), a, kind))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, a, kind)| (a, kind))
}

fn grid(aspects: &[f32], area: Cell, gap: f32) -> Vec<Cell> {
    let n = aspects.len();
    let mut best: Option<(f32, Vec<Cell>)> = None;
    for cols in 1..=n {
        let r = n.div_ceil(cols);
        // Evita filas finales casi vacías.
        if r > 1 && n - (r - 1) * cols == 0 {
            continue;
        }
        let row_h = (area.h - gap * (r as f32 - 1.0)) / r as f32;
        let min_w = (area.w - gap * (cols as f32 - 1.0)) / cols as f32;
        if row_h <= 0.0 || min_w <= 0.0 {
            continue;
        }
        let mut cells = Vec::with_capacity(n);
        for row in 0..r {
            let in_row = (n - row * cols).min(cols);
            let cw = (area.w - gap * (in_row as f32 - 1.0)) / in_row as f32;
            for c in 0..in_row {
                cells.push(Cell {
                    x: area.x + c as f32 * (cw + gap),
                    y: area.y + row as f32 * (row_h + gap),
                    w: cw,
                    h: row_h,
                });
            }
        }
        // Prefiere filas completas.
        let partial = if n % cols == 0 { 0.0 } else { 0.08 };
        let score = crop_score(aspects, &cells) + partial;
        if best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, cells));
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Reparte la secuencia en `k` filas contiguas con sumas de aspecto parecidas.
fn partition(aspects: &[f32], k: usize) -> Vec<std::ops::Range<usize>> {
    let n = aspects.len();
    let total: f32 = aspects.iter().sum();
    let mut out = Vec::with_capacity(k);
    let mut start = 0;
    let mut acc = 0.0;
    for row in 1..=k {
        if start >= n {
            break;
        }
        if row == k {
            out.push(start..n);
            break;
        }
        let target = total * row as f32 / k as f32;
        let remaining_rows = k - row;
        let mut end = start;
        // Avanza mientras el punto medio de la siguiente foto quede antes del objetivo,
        // dejando al menos una foto para cada fila restante.
        while end < n - remaining_rows && (end == start || acc + aspects[end] * 0.5 <= target) {
            acc += aspects[end];
            end += 1;
        }
        out.push(start..end);
        start = end;
    }
    out
}

fn rows(aspects: &[f32], area: Cell, gap: f32) -> Vec<Cell> {
    let n = aspects.len();
    let mut best: Option<(f32, Vec<Cell>)> = None;
    for k in 1..=n {
        let parts = partition(aspects, k);
        // Altura natural de cada fila si todo conserva su forma.
        let natural: Vec<f32> = parts
            .iter()
            .map(|r| {
                let s: f32 = aspects[r.clone()].iter().sum();
                (area.w - gap * (r.len() as f32 - 1.0)).max(1e-4) / s
            })
            .collect();
        let sum_nat: f32 = natural.iter().sum();
        let avail = (area.h - gap * (parts.len() as f32 - 1.0)).max(1e-4);
        let scale = avail / sum_nat;

        let mut cells = Vec::with_capacity(n);
        let mut y = area.y;
        for (r, nh) in parts.iter().zip(&natural) {
            let h = nh * scale;
            let s: f32 = aspects[r.clone()].iter().sum();
            let wavail = area.w - gap * (r.len() as f32 - 1.0);
            let mut x = area.x;
            for &a in &aspects[r.clone()] {
                let w = wavail * a / s;
                cells.push(Cell { x, y, w, h });
                x += w + gap;
            }
            y += h + gap;
        }
        let valid = cells.iter().all(|c| c.w > 0.0 && c.h > 0.0);
        let score = crop_score(aspects, &cells);
        if valid && best.as_ref().is_none_or(|(b, _)| score < *b) {
            best = Some((score, cells));
        }
        // Si las filas ya son mucho más bajas de lo natural, más filas solo empeoran.
        if scale < 0.4 {
            break;
        }
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// Generador pseudoaleatorio pequeño y determinista (xorshift).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn random_tree(lo: usize, hi: usize, rng: &mut Rng) -> Tree {
    if hi - lo == 1 {
        return Tree::Leaf(lo);
    }
    let len = hi - lo;
    // Corte alrededor de la mitad, con variación para dar personalidad.
    let spread = ((len as f32) * 0.35).ceil() as usize;
    let mid = len / 2;
    let lo_k = mid.saturating_sub(spread).max(1);
    let hi_k = (mid + spread).min(len - 1).max(lo_k);
    let k = lo + lo_k + rng.below(hi_k - lo_k + 1);
    let a = Box::new(random_tree(lo, k, rng));
    let b = Box::new(random_tree(k, hi, rng));
    if rng.unit() < 0.5 {
        Tree::Horizontal(a, b)
    } else {
        Tree::Vertical(a, b)
    }
}

/// Busca el mejor mosaico para una semilla, probando muchos árboles al azar.
pub fn best_mosaic(aspects: &[f32], frame: &Frame, seed: u64) -> Option<(f32, Tree)> {
    let n = aspects.len();
    if n < 2 {
        return None;
    }
    let mut rng = Rng::new(seed);
    let tries = (6000 / n).clamp(40, 400);
    let mut best: Option<(f32, Tree)> = None;
    for _ in 0..tries {
        let t = random_tree(0, n, &mut rng);
        let kind = LayoutKind::Mosaic(t);
        let cells = kind.compute(aspects, frame);
        let s = crop_score(aspects, &cells);
        if best.as_ref().is_none_or(|(b, _)| s < *b) {
            if let LayoutKind::Mosaic(t) = kind {
                best = Some((s, t));
            }
        }
    }
    best
}

/// Una opción del carrusel de layouts.
#[derive(Clone, Debug)]
pub struct Variant {
    pub kind: LayoutKind,
    pub score: f32,
    /// celdas ya calculadas para el último `Frame`/proporciones
    pub cells: Vec<Cell>,
}

impl Variant {
    pub fn new(kind: LayoutKind, aspects: &[f32], frame: &Frame) -> Self {
        let cells = kind.compute(aspects, frame);
        let score = crop_score(aspects, &cells);
        Variant { kind, score, cells }
    }

    pub fn refresh(&mut self, aspects: &[f32], frame: &Frame) {
        self.cells = self.kind.compute(aspects, frame);
        self.score = crop_score(aspects, &self.cells);
    }
}

fn same_cells(a: &[Cell], b: &[Cell]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            (a.x - b.x).abs() < 1e-3
                && (a.y - b.y).abs() < 1e-3
                && (a.w - b.w).abs() < 1e-3
                && (a.h - b.h).abs() < 1e-3
        })
}

/// Genera la colección de layouts para elegir (como el carrusel de Instagram Layout).
pub fn variants(aspects: &[f32], frame: &Frame, seed: u64, mosaics: usize) -> Vec<Variant> {
    let mut out = Vec::new();
    if aspects.is_empty() {
        return out;
    }
    for kind in [LayoutKind::Grid, LayoutKind::Rows, LayoutKind::Columns] {
        let v = Variant::new(kind, aspects, frame);
        if !out.iter().any(|o: &Variant| same_cells(&o.cells, &v.cells)) {
            out.push(v);
        }
    }
    if aspects.len() >= 2 {
        let mut m: Vec<Variant> = Vec::new();
        let mut s = seed;
        let mut attempts = 0;
        while m.len() < mosaics && attempts < mosaics * 3 {
            // Cada búsqueda es independiente: se reparten entre los núcleos. Las
            // semillas y el orden son los mismos que uno por uno, así que el
            // resultado no cambia; solo tarda menos.
            let batch = (mosaics - m.len()).min(mosaics * 3 - attempts);
            let seeds: Vec<u64> = (0..batch)
                .map(|_| {
                    s = s.wrapping_add(0x51_7CC1_B727_220A);
                    s
                })
                .collect();
            attempts += batch;
            let found: Vec<Option<(f32, Tree)>> = seeds.par_iter().map(|&sd| best_mosaic(aspects, frame, sd)).collect();
            for (_, tree) in found.into_iter().flatten() {
                if m.len() >= mosaics {
                    break;
                }
                let v = Variant::new(LayoutKind::Mosaic(tree), aspects, frame);
                // Evita duplicados (también los que coinciden con filas/columnas).
                if !out.iter().chain(m.iter()).any(|o| same_cells(&o.cells, &v.cells)) {
                    m.push(v);
                }
            }
        }
        m.sort_by(|a, b| a.score.total_cmp(&b.score));
        out.extend(m);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(aspect: f32) -> Frame {
        Frame { canvas_aspect: aspect, gap: 0.01, outer: true }
    }

    fn check_inside(cells: &[Cell], f: &Frame) {
        for c in cells {
            assert!(c.w > 0.0 && c.h > 0.0, "{c:?}");
            assert!(c.x >= -1e-4 && c.y >= -1e-4, "{c:?}");
            assert!(c.x + c.w <= 1.0 + 1e-4, "{c:?}");
            assert!(c.y + c.h <= f.height() + 1e-4, "{c:?}");
        }
    }

    fn no_overlap(cells: &[Cell]) {
        for (i, a) in cells.iter().enumerate() {
            for b in &cells[i + 1..] {
                let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(ox <= 1e-4 || oy <= 1e-4, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn all_layouts_fill_canvas_without_overlap() {
        let aspects = [1.5, 0.66, 1.0, 1.78, 0.56, 0.8, 1.33, 2.0, 0.75];
        for ca in [1.0, 0.8, 0.5625, 1.78] {
            let f = frame(ca);
            for n in 1..=aspects.len() {
                for v in variants(&aspects[..n], &f, 7, 6) {
                    let cells = v.cells;
                    assert_eq!(cells.len(), n);
                    check_inside(&cells, &f);
                    no_overlap(&cells);
                }
            }
        }
    }

    #[test]
    fn many_images_work() {
        let aspects: Vec<f32> = (0..300).map(|i| [0.56, 1.0, 1.5, 0.75][i % 4]).collect();
        let f = frame(1.0);
        let v = variants(&aspects, &f, 1, 4);
        assert!(v.len() >= 4);
        for v in v {
            assert_eq!(v.cells.len(), 300);
            check_inside(&v.cells, &f);
        }
    }

    #[test]
    fn matching_shapes_need_no_crop() {
        // Dos fotos cuadradas en un lienzo 2:1 sin separación → cero recorte.
        let f = Frame { canvas_aspect: 2.0, gap: 0.0, outer: false };
        let cells = LayoutKind::Rows.compute(&[1.0, 1.0], &f);
        assert!(crop_score(&[1.0, 1.0], &cells) < 1e-3);
    }

    #[test]
    fn exact_fit_never_crops() {
        // recortes de pantalla con tamaños ligeramente distintos
        let sets: [&[f32]; 5] = [
            &[498.0 / 281.0],
            &[498.0 / 281.0, 512.0 / 290.0],
            &[1.77, 1.74, 1.8],
            &[1.78, 0.58, 1.0, 0.75],
            &[2.4, 0.5, 1.33, 1.6, 0.9, 1.1, 0.7],
        ];
        for aspects in sets {
            for (gap, outer) in [(0.0, false), (8.0 / 1080.0, true), (30.0 / 1080.0, false)] {
                let (a, kind) = exact_fit(aspects, gap, outer).expect("debe encontrar un lienzo exacto");
                let cells = kind.compute(aspects, &Frame { canvas_aspect: a, gap, outer });
                assert!(crop_only(aspects, &cells) < 1e-3, "{aspects:?} {gap} {outer} → {a} {kind:?}");
            }
        }
    }
}
