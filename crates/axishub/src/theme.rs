//! Colores, fuentes y estilo base.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, Theme};

pub const BUTTON_RADIUS: u8 = 6;
pub const CARD_RADIUS: u8 = 10;

pub struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub active: Color32,
    pub border: Color32,
    pub text: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub ok: Color32,
    pub warning: Color32,
    pub error: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub static LIGHT: Palette = Palette {
    background: hex(0xF3F4F6),
    panel: hex(0xFFFFFF),
    card: hex(0xFFFFFF),
    active: hex(0xECEEF1),
    border: hex(0xD9DDE3),
    text: hex(0x15181D),
    secondary: hex(0x454D59),
    muted: hex(0x5D6573),
    ok: hex(0x12784F),
    warning: hex(0x8A5A00),
    error: hex(0xA8322B),
};

pub static DARK: Palette = Palette {
    background: hex(0x0B0D10),
    panel: hex(0x111418),
    card: hex(0x171B21),
    active: hex(0x1E242C),
    border: hex(0x262D36),
    text: hex(0xE6EAF0),
    secondary: hex(0xA3ACB8),
    muted: hex(0x8B95A2),
    ok: hex(0x3FBF8A),
    warning: hex(0xE3A246),
    error: hex(0xEF6A60),
};

pub fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        Theme::Light => &LIGHT,
        Theme::Dark => &DARK,
    }
}

const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// Para versiones y cifras.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    let all: [(&str, &'static [u8], FontFamily); 3] = [
        ("Inter", include_bytes!("../../../assets/fonts/Inter-Regular.ttf"), FontFamily::Proportional),
        ("Inter SemiBold", include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"), FontFamily::Name(SEMIBOLD.into())),
        ("JetBrains Mono", include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"), FontFamily::Monospace),
    ];
    for (name, data, family) in all {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(data).into());
        fonts.families.insert(family, vec![name.into()]);
    }
    ctx.set_fonts(fonts);

    for (theme, p) in [(Theme::Light, &LIGHT), (Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (egui::TextStyle::Small, regular(12.0)),
                (egui::TextStyle::Body, regular(14.0)),
                (egui::TextStyle::Button, regular(13.5)),
                (egui::TextStyle::Heading, semibold(22.0)),
                (egui::TextStyle::Monospace, mono(13.0)),
            ]
            .into();
            style.interaction.selectable_labels = false;
            style.interaction.tooltip_delay = 0.6;
            style.spacing.item_spacing = egui::vec2(8.0, 0.0);
            style.spacing.scroll = egui::style::ScrollStyle::thin();
            let v = &mut style.visuals;
            v.panel_fill = p.background;
            v.window_fill = p.card;
            v.window_stroke = Stroke::new(1.0, p.border);
            v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
            v.menu_corner_radius = CornerRadius::same(CARD_RADIUS);
            v.override_text_color = Some(p.text);
            v.selection.bg_fill = p.active;
            v.selection.stroke = Stroke::new(1.0, p.text);
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
                &mut v.widgets.noninteractive,
            ] {
                w.bg_stroke = Stroke::new(1.0, p.border);
                w.fg_stroke = Stroke::new(1.0, p.text);
            }
            // La barra de desplazamiento usa estos rellenos.
            v.widgets.inactive.bg_fill = p.border;
            v.widgets.hovered.bg_fill = p.muted;
            v.widgets.active.bg_fill = p.secondary;
            v.extreme_bg_color = p.background;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Todos los textos cumplen el nivel AA (4,5:1) sobre los fondos en los que se usan.
    #[test]
    fn text_contrast() {
        for p in [&LIGHT, &DARK] {
            for text in [p.text, p.secondary, p.muted, p.ok, p.warning, p.error] {
                for back in [p.background, p.panel, p.card, p.active] {
                    assert!(contrast(text, back) >= 4.5, "{text:?} sobre {back:?}: {}", contrast(text, back));
                }
            }
        }
    }
}
