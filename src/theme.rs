//! Tema «estilo Apple»: paleta de sistema de iOS/macOS, letra del sistema y estilo de egui.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Vec2, style::ScrollStyle,
};

/// Colores de un modo (claro u oscuro).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// fondo de la página, del inspector y de las losas del estado vacío
    pub bg: Color32,
    /// superficie gris (listas agrupadas, área del lienzo)
    pub surface: Color32,
    /// barra lateral
    pub sidebar: Color32,
    /// mesa de trabajo bajo el collage: más oscura que los paneles para que
    /// el lienzo (a menudo blanco) se despegue
    pub stage: Color32,
    /// líneas finas
    pub line: Color32,
    pub line_strong: Color32,
    /// relleno de controles
    pub fill: Color32,
    pub fill_hover: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub blue: Color32,
    pub blue_hover: Color32,
    /// azul para texto (contraste AA sobre la superficie)
    pub blue_text: Color32,
    pub green: Color32,
    pub red: Color32,
    /// opción elegida del control segmentado
    pub segment_on: Color32,
    /// fondo de menús y del aviso flotante
    pub menu: Color32,
    /// interruptor apagado
    pub switch_off: Color32,
    /// barra superior
    pub bar: Color32,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(0xff, 0xff, 0xff),
    surface: Color32::from_rgb(0xf2, 0xf2, 0xf5),
    sidebar: Color32::from_rgb(0xf7, 0xf7, 0xf9),
    stage: Color32::from_rgb(0xe3, 0xe3, 0xe8),
    line: Color32::from_rgb(0xe5, 0xe5, 0xea),
    line_strong: Color32::from_rgb(0xd2, 0xd2, 0xd7),
    fill: Color32::from_rgb(0xe8, 0xe8, 0xed),
    fill_hover: Color32::from_rgb(0xde, 0xde, 0xe4),
    text: Color32::from_rgb(0x1d, 0x1d, 0x1f),
    text2: Color32::from_rgb(0x6e, 0x6e, 0x73),
    // 4,5:1 sobre blanco y sobre la barra lateral, para que las ayudas se lean
    text3: Color32::from_rgb(0x74, 0x74, 0x7a),
    blue: Color32::from_rgb(0x00, 0x71, 0xe3),
    blue_hover: Color32::from_rgb(0x00, 0x77, 0xed),
    blue_text: Color32::from_rgb(0x00, 0x66, 0xcc),
    green: Color32::from_rgb(0x34, 0xc7, 0x59),
    red: Color32::from_rgb(0xd7, 0x00, 0x15),
    segment_on: Color32::from_rgb(0xff, 0xff, 0xff),
    menu: Color32::from_rgb(0xfb, 0xfb, 0xfd),
    switch_off: Color32::from_rgb(0xdc, 0xdc, 0xe1),
    bar: Color32::from_rgb(0xf7, 0xf7, 0xf9),
};

pub const DARK: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(0x00, 0x00, 0x00),
    surface: Color32::from_rgb(0x1c, 0x1c, 0x1e),
    sidebar: Color32::from_rgb(0x1c, 0x1c, 0x1e),
    stage: Color32::from_rgb(0x00, 0x00, 0x00),
    line: Color32::from_rgb(0x38, 0x38, 0x3a),
    line_strong: Color32::from_rgb(0x48, 0x48, 0x4a),
    // rgba(118,118,128,.24) y .36 ya mezclados sobre #1c1c1e
    fill: Color32::from_rgb(0x34, 0x34, 0x37),
    fill_hover: Color32::from_rgb(0x41, 0x41, 0x45),
    text: Color32::from_rgb(0xff, 0xff, 0xff),
    // rgba(235,235,245,.6) sobre negro
    text2: Color32::from_rgb(0x8d, 0x8d, 0x93),
    text3: Color32::from_rgb(0x8e, 0x8e, 0x93),
    blue: Color32::from_rgb(0x0a, 0x84, 0xff),
    blue_hover: Color32::from_rgb(0x40, 0x9c, 0xff),
    blue_text: Color32::from_rgb(0x40, 0x9c, 0xff),
    green: Color32::from_rgb(0x30, 0xd1, 0x58),
    red: Color32::from_rgb(0xff, 0x45, 0x3a),
    segment_on: Color32::from_rgb(0x63, 0x63, 0x66),
    menu: Color32::from_rgb(0x2c, 0x2c, 0x2e),
    switch_off: Color32::from_rgb(0x39, 0x39, 0x3d),
    bar: Color32::from_rgb(0x16, 0x16, 0x18),
};

impl Palette {
    /// El anillo de 0,5 px que hace de borde (12 % del color del texto).
    pub fn ring(&self) -> Stroke {
        Stroke::new(1.0, self.text.gamma_multiply(if self.dark { 0.16 } else { 0.10 }))
    }

    /// Sombra de lo que flota (menús, avisos).
    pub fn menu_shadow(&self) -> Shadow {
        Shadow { offset: [0, 12], blur: 36, spread: 0, color: Color32::from_black_alpha(if self.dark { 110 } else { 56 }) }
    }

    /// Sombra suave de una tarjeta al pasar el mouse / del lienzo.
    pub fn card_shadow(&self) -> Shadow {
        if self.dark {
            Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(90) }
        } else {
            Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(30) }
        }
    }
}

// ------------------------------------------------------------------ letra

pub const SEMIBOLD: &str = "semibold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Lee la letra del sistema: Inter si está instalada; si no, Segoe UI.
pub fn install_fonts(ctx: &egui::Context) {
    let mut dirs = vec![std::path::PathBuf::from(r"C:\Windows\Fonts")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(std::path::PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
    }
    let read = |names: &[&str]| {
        names.iter().find_map(|n| dirs.iter().find_map(|d| std::fs::read(d.join(n)).ok()))
    };
    let pair = match (read(&["Inter-Regular.ttf"]), read(&["Inter-SemiBold.ttf"])) {
        (Some(r), Some(s)) => Some((r, s)),
        _ => read(&["segoeui.ttf"]).zip(read(&["seguisb.ttf"])),
    };

    let mut fonts = FontDefinitions::default();
    let fallbacks = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some((reg, sb)) = pair {
        fonts.font_data.insert("ui".into(), FontData::from_owned(reg).into());
        fonts.font_data.insert("ui-sb".into(), FontData::from_owned(sb).into());
        if let Some(sym) = read(&["seguisym.ttf"]) {
            fonts.font_data.insert("ui-sym".into(), FontData::from_owned(sym).into());
        }
        let mut prop = vec!["ui".to_string()];
        let mut bold = vec!["ui-sb".to_string()];
        if fonts.font_data.contains_key("ui-sym") {
            prop.push("ui-sym".into());
            bold.push("ui-sym".into());
        }
        prop.extend(fallbacks.iter().cloned());
        bold.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Proportional, prop);
        fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), bold);
    } else {
        fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), fallbacks.clone());
    }

    // letra de los textos del collage (la misma que se usa al exportar)
    for (family, key, bold) in [(crate::marks::FAMILY, "nota-r", false), (crate::marks::FAMILY_BOLD, "nota-b", true)] {
        let mut list = Vec::new();
        if let Some(bytes) = crate::marks::font_bytes(bold) {
            fonts.font_data.insert(key.into(), FontData::from_static(bytes).into());
            list.push(key.to_string());
        }
        list.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(family.into()), list);
    }
    ctx.set_fonts(fonts);
}

// ------------------------------------------------------------------ estilo egui

pub fn apply(ctx: &egui::Context, p: &Palette) {
    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, regular(11.5)),
            (TextStyle::Body, regular(13.5)),
            (TextStyle::Button, regular(13.5)),
            (TextStyle::Heading, semibold(15.0)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        s.animation_time = 0.2;

        let sp = &mut s.spacing;
        sp.item_spacing = Vec2::new(8.0, 8.0);
        sp.button_padding = Vec2::new(12.0, 5.0);
        sp.interact_size = Vec2::new(40.0, 26.0);
        sp.menu_margin = Margin::same(5);
        sp.window_margin = Margin::same(10);
        sp.scroll = ScrollStyle {
            bar_width: 7.0,
            floating_width: 3.0,
            floating_allocated_width: 0.0,
            ..ScrollStyle::floating()
        };

        let v = &mut s.visuals;
        *v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.dark_mode = p.dark;
        v.panel_fill = p.bg;
        v.window_fill = p.menu;
        v.window_stroke = p.ring();
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_shadow = Shadow { offset: [0, 30], blur: 80, spread: 0, color: Color32::from_black_alpha(90) };
        v.popup_shadow = p.menu_shadow();
        v.extreme_bg_color = p.fill;
        v.text_edit_bg_color = Some(p.bg);
        v.faint_bg_color = p.surface;
        v.hyperlink_color = p.blue_text;
        v.selection.bg_fill = p.blue;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.slider_trailing_fill = true;
        v.button_frame = true;
        v.error_fg_color = p.red;
        v.weak_text_color = Some(p.text2);
        v.override_text_color = None;
        v.text_cursor.stroke = Stroke::new(2.0, p.blue);

        let r8 = CornerRadius::same(8);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = p.bg;
        w.noninteractive.weak_bg_fill = p.bg;
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
        w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        w.noninteractive.corner_radius = r8;
        for (wv, fill) in [
            (&mut w.inactive, p.fill),
            (&mut w.hovered, p.fill_hover),
            (&mut w.active, p.fill_hover),
            (&mut w.open, p.fill_hover),
        ] {
            wv.bg_fill = fill;
            wv.weak_bg_fill = fill;
            wv.bg_stroke = Stroke::NONE;
            wv.fg_stroke = Stroke::new(1.5, p.text);
            wv.corner_radius = r8;
            wv.expansion = 0.0; // nada crece ni se hunde
        }
    });
}
