//! Couleurs, polices et touche de clavier dessinée sur mesure.

use egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Rect, Sense,
    Stroke, StrokeKind, Theme, Ui, WidgetInfo, Role,
};
use std::sync::Arc;

/// Glyphes de la police d'icônes de Windows (Segoe Fluent Icons / MDL2).
pub mod icon {
    pub const MENU: &str = "\u{e700}";
    pub const HISTORY: &str = "\u{e81c}";
    pub const PIN: &str = "\u{e718}";
    pub const PINNED: &str = "\u{e840}";
    pub const BACKSPACE: &str = "\u{e750}";
    pub const DELETE: &str = "\u{e74d}";
    pub const SWAP: &str = "\u{e8cb}";
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub digit: Color32,
    pub func: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub text: Color32,
    pub dim: Color32,
}

const DARK: Palette = Palette {
    bg: Color32::from_rgb(30, 28, 28),
    digit: Color32::from_rgb(62, 58, 57),
    func: Color32::from_rgb(47, 44, 43),
    accent: Color32::from_rgb(240, 122, 74),
    on_accent: Color32::from_rgb(35, 14, 6),
    text: Color32::from_rgb(246, 243, 241),
    dim: Color32::from_rgb(176, 168, 164),
};

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(244, 240, 238),
    digit: Color32::from_rgb(255, 255, 255),
    func: Color32::from_rgb(234, 228, 225),
    accent: Color32::from_rgb(180, 62, 24),
    on_accent: Color32::WHITE,
    text: Color32::from_rgb(32, 26, 24),
    dim: Color32::from_rgb(104, 94, 89),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == Theme::Dark { DARK } else { LIGHT }
}

/// Partage la police déjà présente dans Windows au lieu d'en faire une copie privée.
fn map_file(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    // SAFETY: les polices système ne sont pas modifiées pendant l'exécution (Windows
    // refuse d'écrire dans un fichier projeté), et la projection n'est jamais libérée.
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    Some(Box::leak(Box::new(map)))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\";
    let mut names = Vec::new();
    for files in [&["segoeui.ttf", "arial.ttf"][..], &["SegoeIcons.ttf", "segmdl2.ttf"], &["seguisym.ttf"]] {
        for f in files {
            if let Some(data) = map_file(&format!("{dir}{f}")) {
                fonts.font_data.insert((*f).into(), Arc::new(FontData::from_static(data)));
                names.push(f.to_string());
                break;
            }
        }
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, names.clone());
    }
    ctx.set_fonts(fonts);

    for (theme, p) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            let v = &mut s.visuals;
            v.panel_fill = p.bg;
            v.window_fill = p.bg;
            v.extreme_bg_color = p.digit;
            v.override_text_color = Some(p.text);
            v.selection.bg_fill = p.accent.gamma_multiply(0.45);
            v.selection.stroke = Stroke::new(1.0, p.accent);
            v.hyperlink_color = p.accent;
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(5);
                w.bg_fill = p.func;
                w.weak_bg_fill = p.func;
            }
            v.widgets.hovered.weak_bg_fill = p.digit;
            s.spacing.button_padding = egui::vec2(10.0, 6.0);
            s.spacing.interact_size.y = 30.0;
            for (_, f) in s.text_styles.iter_mut() {
                f.size = f.size.max(14.0);
            }
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Digit,
    Func,
    Accent,
    /// Sans fond tant qu'elle n'est pas survolée.
    Flat,
}

pub struct Key<'a> {
    pub label: &'a str,
    /// Nom complet, lu par les lecteurs d'écran et affiché en infobulle.
    pub name: &'a str,
    pub kind: Kind,
    pub size: f32,
    pub enabled: bool,
    pub selected: bool,
}

impl<'a> Key<'a> {
    pub fn new(label: &'a str, name: &'a str, kind: Kind, size: f32) -> Self {
        Self { label, name, kind, size, enabled: true, selected: false }
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn show(self, ui: &mut Ui, rect: Rect) -> bool {
        let p = palette(ui.ctx());
        let id = ui.scope_id().with((self.label, self.name, rect.min.x as i32, rect.min.y as i32));
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let r = ui.interact(rect, id, sense);
        let name = if self.name.is_empty() { self.label } else { self.name };
        r.widget_info(|| WidgetInfo::selected(Role::Button, self.enabled, self.selected, name));

        let mut fill = match self.kind {
            Kind::Digit => p.digit,
            Kind::Func => p.func,
            Kind::Accent => p.accent,
            Kind::Flat => p.bg,
        };
        let mut text = if self.kind == Kind::Accent { p.on_accent } else { p.text };
        if self.selected {
            text = p.accent;
        }
        if !self.enabled {
            fill = fill.lerp_to_gamma(p.bg, 0.5);
            text = p.dim.gamma_multiply(0.5);
        } else if r.is_pointer_button_down_on() {
            fill = fill.lerp_to_gamma(p.bg, 0.45);
        } else if r.hovered() {
            fill = fill.lerp_to_gamma(p.text, 0.1);
        }
        let painter = ui.painter();
        painter.rect_filled(rect, 5, fill);
        if r.has_focus() {
            painter.rect_stroke(rect, 5, Stroke::new(2.0, p.text), StrokeKind::Inside);
        }
        // Les polices d'icônes de Windows sont dessinées plus haut que le texte.
        let is_icon = self.label.starts_with(|c| ('\u{e700}'..='\u{f8ff}').contains(&c));
        let center = rect.center() + egui::vec2(0.0, if is_icon { self.size * 0.17 } else { 0.0 });
        painter.text(center, Align2::CENTER_CENTER, self.label, FontId::proportional(self.size), text);
        let clicked = r.clicked();
        if !self.name.is_empty() {
            r.on_hover_text(self.name);
        }
        clicked
    }
}

/// Rectangle de la case (colonne, ligne) d'une grille avec un petit espacement.
pub fn cell(area: Rect, cols: usize, rows: usize, c: usize, r: usize) -> Rect {
    let size = egui::vec2(area.width() / cols as f32, area.height() / rows as f32);
    Rect::from_min_size(area.min + egui::vec2(c as f32 * size.x, r as f32 * size.y), size).shrink(1.5)
}
