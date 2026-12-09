//! Plantillas de cuadrícula, como las de Canva: espacios fijos que se llenan con
//! fotos. A diferencia de los diseños automáticos (que se acomodan a la forma de
//! cada foto), aquí la forma la pone la plantilla y cada foto se recorta para
//! llenar su espacio.
//!
//! Cada plantilla es un árbol de cortes con pesos: `Row` reparte el ancho y `Col`
//! el alto. Los espacios se numeran en orden de lectura (recorrido en profundidad),
//! y la foto N va al espacio N.

use std::sync::OnceLock;

use crate::layout::{Cell, Frame};

pub enum Node {
    Leaf,
    /// hijos uno al lado del otro, con su peso en el ancho
    Row(Vec<(f32, Node)>),
    /// hijos uno encima del otro, con su peso en el alto
    Col(Vec<(f32, Node)>),
}

impl Node {
    fn slots(&self) -> usize {
        match self {
            Node::Leaf => 1,
            Node::Row(v) | Node::Col(v) => v.iter().map(|(_, n)| n.slots()).sum(),
        }
    }

    fn place(&self, r: Cell, gap: f32, out: &mut Vec<Cell>) {
        match self {
            Node::Leaf => out.push(r),
            Node::Row(parts) => {
                let total: f32 = parts.iter().map(|(w, _)| w).sum();
                let avail = (r.w - gap * (parts.len() - 1) as f32).max(1e-4);
                let mut x = r.x;
                for (w, n) in parts {
                    let cw = avail * w / total;
                    n.place(Cell { x, w: cw, ..r }, gap, out);
                    x += cw + gap;
                }
            }
            Node::Col(parts) => {
                let total: f32 = parts.iter().map(|(h, _)| h).sum();
                let avail = (r.h - gap * (parts.len() - 1) as f32).max(1e-4);
                let mut y = r.y;
                for (h, n) in parts {
                    let ch = avail * h / total;
                    n.place(Cell { y, h: ch, ..r }, gap, out);
                    y += ch + gap;
                }
            }
        }
    }
}

pub struct Template {
    root: Node,
    slots: usize,
}

impl Template {
    fn new(root: Node) -> Self {
        let slots = root.slots();
        Template { root, slots }
    }

    /// Cantidad de fotos que entran.
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Espacios en el lienzo normalizado (ancho 1, alto 1/aspecto), con la
    /// separación y el margen del `Frame`.
    pub fn cells(&self, frame: &Frame) -> Vec<Cell> {
        let mut out = Vec::with_capacity(self.slots);
        self.root.place(frame.inner(), frame.gap, &mut out);
        out
    }
}

fn leaf() -> Node {
    Node::Leaf
}

/// `n` hijos iguales uno al lado del otro.
fn row(n: usize) -> Node {
    Node::Row((0..n).map(|_| (1.0, leaf())).collect())
}

/// `n` hijos iguales uno encima del otro.
fn col(n: usize) -> Node {
    Node::Col((0..n).map(|_| (1.0, leaf())).collect())
}

/// Cuadrícula de `cols` × `rows`, en orden de lectura.
fn grid(cols: usize, rows: usize) -> Node {
    Node::Col((0..rows).map(|_| (1.0, row(cols))).collect())
}

fn r(parts: Vec<(f32, Node)>) -> Node {
    Node::Row(parts)
}

fn c(parts: Vec<(f32, Node)>) -> Node {
    Node::Col(parts)
}

/// Todas las plantillas, de menos a más espacios.
pub fn all() -> &'static [Template] {
    static LIST: OnceLock<Vec<Template>> = OnceLock::new();
    LIST.get_or_init(|| {
        [
            // 1
            leaf(),
            // 2
            row(2),
            col(2),
            r(vec![(2.0, leaf()), (1.0, leaf())]),
            c(vec![(2.0, leaf()), (1.0, leaf())]),
            // 3
            row(3),
            col(3),
            r(vec![(2.0, leaf()), (1.0, col(2))]),
            r(vec![(1.0, col(2)), (2.0, leaf())]),
            c(vec![(2.0, leaf()), (1.0, row(2))]),
            c(vec![(1.0, row(2)), (2.0, leaf())]),
            // 4
            grid(2, 2),
            row(4),
            col(4),
            r(vec![(2.0, leaf()), (1.0, col(3))]),
            c(vec![(2.0, leaf()), (1.0, row(3))]),
            r(vec![(1.0, leaf()), (1.0, c(vec![(1.0, leaf()), (1.0, row(2))]))]),
            // 5
            c(vec![(1.0, row(2)), (1.0, row(3))]),
            r(vec![(1.0, col(2)), (1.0, col(3))]),
            r(vec![(1.0, leaf()), (1.0, grid(2, 2))]),
            c(vec![(2.0, leaf()), (1.0, row(4))]),
            // 6
            grid(3, 2),
            grid(2, 3),
            c(vec![(2.0, r(vec![(2.0, leaf()), (1.0, col(2))])), (1.0, row(3))]),
            // 8
            grid(4, 2),
            grid(2, 4),
            // 9
            grid(3, 3),
            // 12
            grid(3, 4),
        ]
        .into_iter()
        .map(Template::new)
        .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_fill_canvas_without_overlap() {
        for aspect in [1.0, 0.8, 9.0 / 16.0, 16.0 / 9.0] {
            let frame = Frame { canvas_aspect: aspect, gap: 0.01, outer: true };
            let mut last = 0;
            for t in all() {
                assert!(t.slots() >= last, "las plantillas van de menos a más espacios");
                last = t.slots();
                let cells = t.cells(&frame);
                assert_eq!(cells.len(), t.slots());
                let mut area = 0.0;
                for (i, a) in cells.iter().enumerate() {
                    assert!(a.w > 0.0 && a.h > 0.0);
                    assert!(a.x >= 0.01 - 1e-4 && a.y >= 0.01 - 1e-4);
                    assert!(a.x + a.w <= 0.99 + 1e-4 && a.y + a.h <= frame.height() - 0.01 + 1e-4);
                    area += a.w * a.h;
                    for b in &cells[i + 1..] {
                        let ox = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                        let oy = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                        assert!(ox <= 1e-4 || oy <= 1e-4, "dos espacios se pisan");
                    }
                }
                // sin separación llenan el lienzo entero
                let full = Frame { gap: 0.0, outer: false, ..frame };
                let total: f32 = t.cells(&full).iter().map(|c| c.w * c.h).sum();
                assert!((total - frame.height()).abs() < 1e-4);
                assert!(area < total);
            }
        }
    }
}
