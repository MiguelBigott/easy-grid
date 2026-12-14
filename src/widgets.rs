//! Controles estilo Apple dibujados a mano: íconos de línea, píldoras, control
//! segmentado, interruptor y deslizador de iOS, muestras de color y semáforo.

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Layout, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, epaint::PathShape, pos2, vec2,
};

use crate::theme::{self, Palette};

// ------------------------------------------------------------------ íconos

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Plus,
    Shuffle,
    Trash,
    Sun,
    Moon,
    RotateLeft,
    RotateRight,
    Flip,
    ChevronLeft,
    ChevronRight,
    Sparkles,
    Photos,
    Copy,
    Check,
    Exclamation,
    Close,
    Minimize,
    Maximize,
    Restore,
    Text,
    ChevronDown,
}

/// Dibuja un ícono de línea centrado en `rect` (diseñado en una caja de 16 × 16).
pub fn paint_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32, bg: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 16.0;
    let p = |x: f32, y: f32| c + vec2(x, y) * s;
    let st = Stroke::new((1.5 * s).max(1.0), color);
    let line = |pts: Vec<Pos2>| painter.add(Shape::Path(PathShape::line(pts, st)));
    let tri = |a: Pos2, b: Pos2, d: Pos2| painter.add(Shape::convex_polygon(vec![a, b, d], color, Stroke::NONE));
    let arrow_head = |tip: Pos2, from: Pos2| {
        let dir = (tip - from).normalized();
        let len = 3.2 * s;
        let rot = |v: Vec2, a: f32| vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
        let a = tip - rot(dir, 0.65) * len;
        let b = tip - rot(dir, -0.65) * len;
        painter.add(Shape::Path(PathShape::line(vec![a, tip, b], st)));
    };
    match icon {
        Icon::Plus => {
            line(vec![p(-5.5, 0.0), p(5.5, 0.0)]);
            line(vec![p(0.0, -5.5), p(0.0, 5.5)]);
        }
        Icon::Shuffle => {
            line(vec![p(-6.5, -4.0), p(-2.5, -4.0), p(2.0, 4.0), p(6.0, 4.0)]);
            line(vec![p(-6.5, 4.0), p(-2.5, 4.0), p(2.0, -4.0), p(6.0, -4.0)]);
            arrow_head(p(6.5, -4.0), p(2.0, -4.0));
            arrow_head(p(6.5, 4.0), p(2.0, 4.0));
        }
        Icon::Trash => {
            line(vec![p(-6.5, -4.5), p(6.5, -4.5)]);
            line(vec![p(-2.2, -4.5), p(-2.2, -6.5), p(2.2, -6.5), p(2.2, -4.5)]);
            line(vec![p(-4.8, -4.5), p(-4.0, 6.5), p(4.0, 6.5), p(4.8, -4.5)]);
            line(vec![p(-1.4, -1.8), p(-1.4, 3.8)]);
            line(vec![p(1.4, -1.8), p(1.4, 3.8)]);
        }
        Icon::Sun => {
            painter.circle_stroke(c, 3.0 * s, st);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                line(vec![c + d * 5.2 * s, c + d * 7.0 * s]);
            }
        }
        Icon::Moon => {
            painter.circle_filled(p(-0.5, 0.5), 6.0 * s, color);
            painter.circle_filled(p(2.6, -2.4), 5.2 * s, bg);
        }
        Icon::RotateLeft | Icon::RotateRight => {
            let mirror = if icon == Icon::RotateLeft { 1.0 } else { -1.0 };
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let t = -2.6 + 3.9 * i as f32 / 20.0;
                    p(mirror * t.cos() * 5.5, t.sin() * 5.5 + 0.8)
                })
                .collect();
            let (end, prev) = (pts[pts.len() - 1], pts[pts.len() - 3]);
            let (start, next) = (pts[0], pts[2]);
            line(pts);
            let _ = (end, prev);
            arrow_head(start, next);
        }
        Icon::Flip => {
            for k in 0..4 {
                let y = -7.0 + k as f32 * 4.0;
                line(vec![p(0.0, y), p(0.0, y + 2.0)]);
            }
            line(vec![p(-2.0, -4.5), p(-7.0, 4.5), p(-2.0, 4.5), p(-2.0, -4.5)]);
            tri(p(2.0, -4.5), p(7.0, 4.5), p(2.0, 4.5));
        }
        Icon::ChevronLeft => {
            line(vec![p(2.5, -5.5), p(-3.0, 0.0), p(2.5, 5.5)]);
        }
        Icon::ChevronRight => {
            line(vec![p(-2.5, -5.5), p(3.0, 0.0), p(-2.5, 5.5)]);
        }
        Icon::Sparkles => {
            let star = |cx: f32, cy: f32, r: f32| {
                let o = vec2(cx, cy);
                let tips = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)];
                let inner = r * 0.28;
                for k in 0..4 {
                    let t = tips[k];
                    let side = vec2(-t.y, t.x).normalized() * inner;
                    let center = p(o.x, o.y);
                    tri(p(o.x + t.x, o.y + t.y), center + side * s, center - side * s);
                }
            };
            star(-1.5, 1.0, 6.0);
            star(4.5, -4.5, 2.8);
        }
        Icon::Photos => {
            painter.rect_stroke(Rect::from_min_max(p(-7.0, -5.5), p(7.0, 5.5)), 2.0 * s, st, StrokeKind::Middle);
            line(vec![p(-5.0, 3.5), p(-1.5, -0.5), p(1.5, 2.5), p(3.2, 1.0), p(5.0, 3.5)]);
            painter.circle_filled(p(3.0, -2.2), 1.3 * s, color);
        }
        Icon::Copy => {
            // hoja delantera y, detrás, el borde de la copia
            painter.rect_stroke(Rect::from_min_max(p(-6.0, -2.5), p(3.0, 6.5)), 2.0 * s, st, StrokeKind::Middle);
            line(vec![p(-2.8, -2.5), p(-2.8, -5.0), p(-1.8, -6.0), p(5.5, -6.0), p(6.5, -5.0), p(6.5, 2.3), p(5.5, 3.3), p(3.0, 3.3)]);
        }
        Icon::Check => {
            line(vec![p(-4.5, 0.3), p(-1.2, 3.6), p(4.8, -3.6)]);
        }
        Icon::Exclamation => {
            line(vec![p(0.0, -4.5), p(0.0, 1.5)]);
            painter.circle_filled(p(0.0, 4.4), 1.0 * s, color);
        }
        Icon::Close => {
            line(vec![p(-3.2, -3.2), p(3.2, 3.2)]);
            line(vec![p(3.2, -3.2), p(-3.2, 3.2)]);
        }
        Icon::Minimize => {
            line(vec![p(-3.8, 0.0), p(3.8, 0.0)]);
        }
        Icon::Maximize => {
            tri(p(-3.6, 3.6), p(-3.6, -1.2), p(1.2, 3.6));
            tri(p(3.6, -3.6), p(3.6, 1.2), p(-1.2, -3.6));
        }
        Icon::Restore => {
            tri(p(-0.6, 0.6), p(-0.6, 4.4), p(-4.4, 0.6));
            tri(p(0.6, -0.6), p(0.6, -4.4), p(4.4, -0.6));
        }
        Icon::Text => {
            line(vec![p(-5.5, -4.0), p(-5.5, -6.0), p(5.5, -6.0), p(5.5, -4.0)]);
            line(vec![p(0.0, -6.0), p(0.0, 6.0)]);
            line(vec![p(-2.2, 6.0), p(2.2, 6.0)]);
        }
        Icon::ChevronDown => {
            line(vec![p(-3.5, -1.8), p(0.0, 1.8), p(3.5, -1.8)]);
        }
    }
}

/// Lápiz en diagonal con la punta del color del pincel (como en Recortes).
pub fn paint_pen(painter: &Painter, rect: Rect, color: Color32, tip: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 16.0;
    let p = |x: f32, y: f32| c + vec2(x, y) * s;
    let st = Stroke::new((1.5 * s).max(1.0), color);
    // cuerpo: de la punta (abajo a la izquierda) a la goma (arriba a la derecha)
    let (n, d) = (vec2(0.707, 0.707), vec2(0.707, -0.707));
    let a = p(-2.6, 2.6).to_vec2();
    let b = p(4.6, -4.6).to_vec2();
    let half = 2.3 * s;
    let body = vec![
        (a + n * half).to_pos2(),
        (b + n * half).to_pos2(),
        (b - n * half).to_pos2(),
        (a - n * half).to_pos2(),
    ];
    let tip_pt = (a - d * (3.4 * s)).to_pos2();
    painter.add(Shape::convex_polygon(vec![(a + n * half).to_pos2(), tip_pt, (a - n * half).to_pos2()], tip, Stroke::NONE));
    painter.add(Shape::Path(PathShape::closed_line(body, st)));
    // goma
    let band = b - d * (2.2 * s);
    painter.line_segment([(band + n * half).to_pos2(), (band - n * half).to_pos2()], st);
}

// ------------------------------------------------------------------ píldoras y botones

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// azul con texto blanco: la acción principal
    Primary,
    /// gris de control
    Secondary,
}

/// 0..1: cuánto está encima el puntero, con un fundido de 0,2 s (nada se mueve
/// ni cambia de tamaño, solo el color).
fn hover_amount(ui: &Ui, id: egui::Id, hovered: bool) -> f32 {
    ui.ctx().animate_bool_with_time(id.with("hover"), hovered, crate::motion::secs(crate::motion::HOVER))
}

fn pressed_tint(c: Color32, pressed: bool) -> Color32 {
    if pressed { c.gamma_multiply(0.86).to_opaque() } else { c }
}

/// Botón en píldora de 32 px. `progress` rellena el botón de izquierda a derecha.
pub fn pill(ui: &mut Ui, p: &Palette, icon: Option<Icon>, text: &str, kind: Kind, enabled: bool, progress: Option<f32>) -> Response {
    let font = theme::semibold(13.5);
    let (fill, hover, fg) = match kind {
        Kind::Primary => (p.blue, p.blue_hover, Color32::WHITE),
        Kind::Secondary => (p.fill, p.fill_hover, p.text),
    };
    let (fill, hover, fg) = if enabled { (fill, hover, fg) } else { (p.fill, p.fill, p.text3) };
    // con barra de progreso el fondo es azul: texto blanco en cualquier estilo
    let fg = if progress.is_some() { Color32::WHITE } else { fg };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let icon_w = if icon.is_some() { 16.0 + if text.is_empty() { 0.0 } else { 6.0 } } else { 0.0 };
    let pad = if text.is_empty() { 8.0 } else { 15.0 };
    let size = vec2(galley.size().x + icon_w + pad * 2.0, 32.0);
    let sense = if enabled && progress.is_none() { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let r = CornerRadius::same(16);
        let base = lerp_color(fill, hover, hover_amount(ui, resp.id, resp.hovered() && enabled));
        match progress {
            Some(t) => {
                painter.rect_filled(rect, r, p.blue.gamma_multiply(0.45));
                let w = rect.width() * t.clamp(0.0, 1.0);
                if w > 0.5 {
                    let clip = Rect::from_min_size(rect.min, vec2(w, rect.height()));
                    painter.with_clip_rect(clip).rect_filled(rect, r, p.blue);
                }
            }
            None => {
                painter.rect_filled(rect, r, pressed_tint(base, resp.is_pointer_button_down_on()));
            }
        }
        let content_w = galley.size().x + icon_w;
        let mut x = rect.center().x - content_w / 2.0;
        if let Some(icon) = icon {
            let ir = Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
            paint_icon(painter, icon, ir, fg, base);
            x += icon_w;
        }
        let pos = pos2(x, rect.center().y - galley.size().y / 2.0);
        painter.galley(pos, galley, fg);
    }
    if enabled {
        resp.on_hover_cursor(CursorIcon::Default)
    } else {
        resp
    }
}

/// Botón de ícono sin borde: el relleno gris aparece solo al pasar el mouse.
pub fn icon_button(ui: &mut Ui, p: &Palette, icon: Icon, tooltip: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), if enabled { Sense::click() } else { Sense::hover() });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let h = hover_amount(ui, resp.id, enabled && resp.hovered());
        let panel = ui.visuals().panel_fill;
        let bg = if h > 0.0 {
            let c = pressed_tint(lerp_color(panel, p.fill, h), resp.is_pointer_button_down_on());
            painter.rect_filled(rect, 8.0, c);
            c
        } else {
            panel
        };
        let fg = if !enabled { p.text3.gamma_multiply(0.6) } else { lerp_color(p.text2, p.text, h) };
        paint_icon(painter, icon, Rect::from_center_size(rect.center(), Vec2::splat(17.0)), fg, bg);
    }
    if tooltip.is_empty() { resp } else { resp.on_hover_text(tooltip) }
}

/// Botón de texto (por ejemplo «Quitar foto» en rojo).
pub fn text_button(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::regular(13.5), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(8.0, 8.0), Sense::click());
    let c = if resp.is_pointer_button_down_on() { color.gamma_multiply(0.7) } else { color };
    ui.painter().galley(rect.min + vec2(4.0, 4.0), galley, c);
    resp
}

// ------------------------------------------------------------------ control segmentado

/// Píldora gris con la opción elegida en blanco. Devuelve la opción tocada.
pub fn segmented(ui: &mut Ui, p: &Palette, id_salt: &str, labels: &[&str], selected: usize) -> Option<usize> {
    let id = ui.make_persistent_id(id_salt);
    let font = theme::regular(13.0);
    let galleys: Vec<_> = labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_owned(), font.clone(), p.text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| (g.size().x + 22.0).max(36.0)).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, 30.0), Sense::hover());
    let mut clicked = None;
    let mut seg_rects = Vec::with_capacity(labels.len());
    let mut x = rect.left() + 2.0;
    for (i, w) in widths.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(*w, 26.0));
        let resp = ui.interact(r, id.with(i), Sense::click());
        if resp.clicked() && i != selected {
            clicked = Some(i);
        }
        let h = hover_amount(ui, resp.id, resp.hovered() && i != selected);
        seg_rects.push((r, h, resp.is_pointer_button_down_on()));
        x += w;
    }
    if !ui.is_rect_visible(rect) {
        return clicked;
    }
    let target = seg_rects.get(selected).map(|s| s.0).unwrap_or(Rect::NOTHING);
    let ctx = ui.ctx();
    let slide = crate::motion::secs(0.22);
    let x0 = ctx.animate_value_with_time(id.with("x0"), target.left(), slide);
    let x1 = ctx.animate_value_with_time(id.with("x1"), target.right(), slide);
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, p.fill);
    // separadores finos entre opciones no elegidas
    for i in 1..seg_rects.len() {
        if i != selected && i != selected + 1 {
            let xs = seg_rects[i].0.left();
            painter.line_segment(
                [pos2(xs, rect.center().y - 7.0), pos2(xs, rect.center().y + 7.0)],
                Stroke::new(1.0, p.text.gamma_multiply(0.14)),
            );
        }
    }
    for (i, (r, h, down)) in seg_rects.iter().enumerate() {
        if i != selected && *h > 0.0 {
            let c = lerp_color(p.fill, p.fill_hover, *h);
            let c = if *down { c.gamma_multiply(0.9) } else { c };
            painter.rect_filled(*r, 6.0, c);
        }
    }
    if selected < seg_rects.len() {
        let hl = Rect::from_min_max(pos2(x0, target.top()), pos2(x1, target.bottom()));
        painter.add(egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(30) }.as_shape(hl, 6));
        painter.rect(hl, 6.0, p.segment_on, Stroke::new(0.5, p.text.gamma_multiply(0.08)), StrokeKind::Inside);
    }
    for ((r, ..), g) in seg_rects.iter().zip(galleys) {
        let pos = r.center() - g.size() / 2.0;
        painter.galley(pos, g, p.text);
    }
    clicked
}

// ------------------------------------------------------------------ interruptor y deslizador

/// Interruptor de iOS: verde cuando está encendido.
pub fn switch(ui: &mut Ui, p: &Palette, on: &mut bool) -> Response {
    let size = vec2(40.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_with_time(resp.id, *on, crate::motion::secs(0.2));
        let track = lerp_color(p.switch_off, p.green, t);
        let painter = ui.painter();
        painter.rect_filled(rect, 12.0, track);
        let r = 10.0;
        let cx = egui::lerp((rect.left() + 2.0 + r)..=(rect.right() - 2.0 - r), t);
        let c = pos2(cx, rect.center().y);
        painter.add(egui::Shadow { offset: [0, 2], blur: 5, spread: 0, color: Color32::from_black_alpha(45) }.as_shape(Rect::from_center_size(c, Vec2::splat(2.0 * r)), 10));
        painter.circle_filled(c, r, Color32::WHITE);
    }
    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Deslizador de macOS: pista fina, tramo azul y perilla blanca.
pub fn slider(ui: &mut Ui, p: &Palette, value: &mut f32, range: std::ops::RangeInclusive<f32>, width: f32) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click_and_drag());
    let knob_r = 9.0;
    let (lo, hi) = (*range.start(), *range.end());
    let track = Rect::from_min_max(pos2(rect.left() + knob_r, rect.center().y - 2.0), pos2(rect.right() - knob_r, rect.center().y + 2.0));
    if let Some(pos) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let nv = lo + (hi - lo) * t;
            if (nv - *value).abs() > f32::EPSILON {
                *value = nv;
                resp.mark_changed();
            }
        }
    }
    if ui.is_rect_visible(rect) {
        let t = ((*value - lo) / (hi - lo)).clamp(0.0, 1.0);
        let painter = ui.painter();
        painter.rect_filled(track, 2.0, if p.dark { p.fill_hover } else { p.line_strong });
        let filled = Rect::from_min_max(track.min, pos2(track.left() + track.width() * t, track.max.y));
        painter.rect_filled(filled, 2.0, p.blue);
        let c = pos2(track.left() + track.width() * t, rect.center().y);
        let kr = Rect::from_center_size(c, Vec2::splat(knob_r * 2.0));
        painter.add(egui::Shadow { offset: [0, 1], blur: 4, spread: 0, color: Color32::from_black_alpha(55) }.as_shape(kr, 9));
        let fill = if resp.is_pointer_button_down_on() { Color32::from_gray(242) } else { Color32::WHITE };
        painter.circle(c, knob_r, fill, Stroke::new(0.5, Color32::from_black_alpha(30)));
    }
    resp
}

// ------------------------------------------------------------------ color

/// Muestra de color redonda. Transparente se ve como «sin color» (blanco con diagonal roja).
pub fn swatch(ui: &mut Ui, p: &Palette, color: Color32, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let c = rect.center();
        let r = 10.0;
        if color.a() == 0 {
            painter.circle_filled(c, r, Color32::WHITE);
            let d = r * std::f32::consts::FRAC_1_SQRT_2;
            painter.line_segment([c + vec2(-d, d), c + vec2(d, -d)], Stroke::new(1.5, Color32::from_rgb(0xff, 0x3b, 0x30)));
        } else {
            painter.circle_filled(c, r, color);
        }
        painter.circle_stroke(c, r, Stroke::new(1.0, p.text.gamma_multiply(0.15)));
        let h = hover_amount(ui, resp.id, resp.hovered() && !selected);
        if selected {
            painter.circle_stroke(c, r + 3.0, Stroke::new(2.0, p.blue));
        } else if h > 0.0 {
            painter.circle_stroke(c, r + 3.0, Stroke::new(2.0, p.line_strong.gamma_multiply(h)));
        }
    }
    resp
}

// ------------------------------------------------------------------ listas agrupadas

/// Tarjeta de lista agrupada (gris, 12 px de radio, sin sombra).
pub fn group<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.surface)
        .corner_radius(12)
        .inner_margin(egui::Margin { left: 14, right: 12, top: 6, bottom: 6 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .inner
}

/// Fila de una lista agrupada: etiqueta a la izquierda, control a la derecha.
pub fn row(ui: &mut Ui, p: &Palette, label: &str, add_right: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), Layout::left_to_right(Align::Center), |ui| {
        ui.label(egui::RichText::new(label).color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), add_right);
    });
}

/// Línea fina entre filas de una lista agrupada.
pub fn separator(ui: &mut Ui, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(0.7, p.line));
}

/// Encabezado de sección sobre una lista agrupada.
pub fn section(ui: &mut Ui, p: &Palette, title: &str) {
    ui.add_space(14.0);
    ui.label(egui::RichText::new(title).font(theme::semibold(13.0)).color(p.text));
    ui.add_space(2.0);
}

// ------------------------------------------------------------------ semáforo

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    Close,
}

/// Luces de 14 px con el área de clic de Windows (46 px × alto de la barra),
/// en el orden de Windows (minimizar, ampliar, cerrar) y con los colores de macOS.
pub fn traffic_lights(ui: &mut Ui, p: &Palette, bar: Rect, maximized: bool, focused: bool) -> Option<WindowAction> {
    let w = 46.0;
    let group = Rect::from_min_max(pos2(bar.right() - 3.0 * w, bar.top()), bar.max);
    let group_hover = ui.rect_contains_pointer(group);
    let lights = [
        (WindowAction::Minimize, Color32::from_rgb(0xfe, 0xbc, 0x2e), Icon::Minimize, "Minimizar"),
        (WindowAction::ToggleMaximize, Color32::from_rgb(0x28, 0xc8, 0x40), if maximized { Icon::Restore } else { Icon::Maximize }, if maximized { "Restaurar" } else { "Maximizar" }),
        (WindowAction::Close, Color32::from_rgb(0xff, 0x5f, 0x57), Icon::Close, "Cerrar"),
    ];
    let mut action = None;
    for (i, (act, color, icon, tip)) in lights.into_iter().enumerate() {
        let area = Rect::from_min_size(pos2(group.left() + i as f32 * w, bar.top()), vec2(w, bar.height()));
        let resp = ui.interact(area, ui.scope_id().with(("traffic", i)), Sense::click()).on_hover_text(tip);
        if resp.clicked() {
            action = Some(act);
        }
        let c = area.center();
        let base = if focused || group_hover { color } else if p.dark { Color32::from_rgb(0x4a, 0x4a, 0x4c) } else { Color32::from_rgb(0xd1, 0xd1, 0xd6) };
        let fill = if resp.is_pointer_button_down_on() { base.gamma_multiply(0.82).to_opaque() } else { base };
        let painter = ui.painter();
        painter.circle_filled(c, 7.0, fill);
        painter.circle_stroke(c, 6.6, Stroke::new(0.6, Color32::from_black_alpha(38)));
        if group_hover {
            paint_icon(painter, icon, Rect::from_center_size(c, Vec2::splat(13.0)), Color32::from_black_alpha(140), fill);
        }
        if resp.has_focus() {
            painter.circle_stroke(c, 10.0, Stroke::new(2.0, p.blue));
        }
    }
    action
}
