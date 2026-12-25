//! Componentes propios. Todos se pueden usar con el teclado y con lectores de pantalla.

use crate::icons::{self, Icon};
use crate::theme::{self, Palette, BUTTON_RADIUS};
use egui::{
    vec2, Align, Align2, Color32, CornerRadius, FontId, Label, Layout, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind,
    Ui, UiBuilder, Vec2, WidgetInfo,
};

pub const BUTTON_HEIGHT: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// En el color del texto, invertido.
    Primary,
    Secondary,
    /// Sin borde, para acciones menores.
    Quiet,
    Danger,
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub fn focus_ring(ui: &Ui, response: &Response, radius: u8, color: Color32) {
    if response.has_focus() {
        let rect = response.rect.expand(2.5);
        ui.painter().rect_stroke(rect, CornerRadius::same(radius + 2), Stroke::new(1.5, color), StrokeKind::Middle);
    }
}

pub fn button_width(ui: &Ui, text: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::semibold(13.0), Color32::WHITE);
    (galley.size().x + 28.0).ceil()
}

pub fn button(ui: &mut Ui, text: &str, kind: Kind) -> Response {
    let p = theme::palette(ui.ctx());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), theme::semibold(13.0), Color32::PLACEHOLDER);
    let padding = if kind == Kind::Quiet { 10.0 } else { 14.0 };
    let size = vec2((galley.size().x + padding * 2.0).ceil(), BUTTON_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, text));
    let (hover, down) = (response.hovered(), response.is_pointer_button_down_on());
    let (mut fill, mut color, stroke) = match kind {
        Kind::Primary => (p.text, p.card, Color32::TRANSPARENT),
        Kind::Danger => (p.error, p.card, Color32::TRANSPARENT),
        Kind::Secondary => (p.card, p.text, p.border),
        Kind::Quiet => (Color32::TRANSPARENT, p.secondary, Color32::TRANSPARENT),
    };
    if hover || down {
        fill = match kind {
            Kind::Primary | Kind::Danger => mix(fill, p.card, if down { 0.25 } else { 0.14 }),
            _ => mix(p.active, p.border, if down { 0.6 } else { 0.0 }),
        };
        if kind == Kind::Quiet {
            color = p.text;
        }
    }
    if !enabled {
        (fill, color) = match kind {
            Kind::Primary | Kind::Danger => (p.active, p.muted),
            _ => (fill, p.muted),
        };
    }
    let radius = CornerRadius::same(BUTTON_RADIUS);
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
    ui.painter().galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, color);
    focus_ring(ui, &response, BUTTON_RADIUS, p.text);
    response
}

/// Botón cuadrado con un icono. `label` es su nombre para la accesibilidad.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if response.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response)) {
        ui.painter().rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), p.active);
    }
    icons::paint(ui.painter(), rect.shrink(7.0), icon, p.secondary);
    focus_ring(ui, &response, BUTTON_RADIUS, p.text);
    response
}

/// Entrada de un menú desplegable.
pub fn menu_item(ui: &mut Ui, text: &str, danger: bool) -> Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), p.active);
    }
    let color = if danger { p.error } else { p.text };
    ui.painter().text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, text, theme::regular(13.5), color);
    focus_ring_inside(ui, &response, p);
    response
}

fn focus_ring_inside(ui: &Ui, response: &Response, p: &Palette) {
    if response.has_focus() {
        let radius = CornerRadius::same(BUTTON_RADIUS);
        ui.painter().rect_stroke(response.rect.shrink(1.0), radius, Stroke::new(1.5, p.text), StrokeKind::Inside);
    }
}

/// Elemento de la barra lateral, con un contador opcional.
pub fn nav_item(ui: &mut Ui, icon: Icon, text: &str, selected: bool, count: usize) -> Response {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    response.widget_info(|| {
        let label = if count > 0 { format!("{text} ({count})") } else { text.to_owned() };
        WidgetInfo::selected(Role::Tab, true, selected, label)
    });
    if selected || response.hovered() {
        let fill = if selected { p.active } else { mix(p.panel, p.active, 0.6) };
        ui.painter().rect_filled(rect, CornerRadius::same(BUTTON_RADIUS), fill);
    }
    let color = if selected { p.text } else { p.secondary };
    let icon_rect = Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0));
    icons::paint(ui.painter(), icon_rect, icon, color);
    let font = if selected { theme::semibold(13.5) } else { theme::regular(13.5) };
    ui.painter().text(rect.left_center() + vec2(38.0, 0.0), Align2::LEFT_CENTER, text, font, color);
    if count > 0 {
        let galley = ui.painter().layout_no_wrap(count.to_string(), theme::mono(11.5), p.card);
        let size = vec2((galley.size().x + 10.0).max(20.0), 18.0);
        let badge = Rect::from_center_size(rect.right_center() - vec2(10.0 + size.x / 2.0, 0.0), size);
        ui.painter().rect_filled(badge, CornerRadius::same(9), p.text);
        ui.painter().galley(badge.center() - galley.size() / 2.0, galley, p.card);
    }
    focus_ring_inside(ui, &response, p);
    response
}

/// Dibuja dentro de `rect` sin mover el cursor del `ui` que lo contiene.
pub fn place<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    add(&mut ui.new_child(UiBuilder::new().max_rect(rect).layout(layout)))
}

/// Texto de una línea dentro de `rect`, centrado en vertical y recortado con puntos suspensivos.
pub fn line(ui: &mut Ui, rect: Rect, text: impl Into<String>, font: FontId, color: Color32) {
    if rect.width() >= 1.0 {
        let label = Label::new(RichText::new(text).font(font).color(color)).truncate();
        place(ui, rect, Layout::left_to_right(Align::Center), |ui| ui.add(label));
    }
}

/// Barra de progreso fina. Sin `fraction` solo indica que hay actividad.
pub fn progress(ui: &mut Ui, rect: Rect, fraction: Option<f32>, label: &str) {
    if rect.width() < rect.height() {
        return;
    }
    let p = theme::palette(ui.ctx());
    let response = ui.interact(rect, ui.scope_id().with(("progress", label)), Sense::hover());
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ProgressIndicator, true, label);
        info.value = fraction.map(|f| f64::from(f * 100.0));
        info
    });
    let radius = CornerRadius::same((rect.height() / 2.0) as u8);
    ui.painter().rect_filled(rect, radius, p.border);
    let filled = match fraction {
        Some(f) => rect.with_max_x(rect.left() + (rect.width() * f.clamp(0.0, 1.0)).max(rect.height())),
        None => {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            let t = (ui.input(|i| i.time) / 1.6).fract() as f32;
            let x = rect.left() + rect.width() * (t * 1.35 - 0.35);
            Rect::from_min_max(
                egui::pos2(x.max(rect.left()), rect.top()),
                egui::pos2((x + rect.width() * 0.35).clamp(rect.left(), rect.right()), rect.bottom()),
            )
        }
    };
    ui.painter().rect_filled(filled, radius, p.text);
}

/// Grupo de opciones excluyentes.
pub fn segmented<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let p = theme::palette(ui.ctx());
    let mut changed = false;
    let widths: Vec<f32> = options.iter().map(|o| button_width(ui, o.1).max(76.0)).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 4.0, BUTTON_HEIGHT), Sense::hover());
    let radius = CornerRadius::same(BUTTON_RADIUS);
    ui.painter().rect(rect, radius, p.background, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut x = rect.left() + 2.0;
    for ((option, text), width) in options.iter().zip(widths) {
        let cell = Rect::from_min_size(egui::pos2(x, rect.top() + 2.0), vec2(width, rect.height() - 4.0));
        x += width;
        let selected = *value == *option;
        let response = ui.interact(cell, ui.scope_id().with(("segment", *text, cell.left() as i32)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, *text));
        if selected {
            let inner = CornerRadius::same(BUTTON_RADIUS - 2);
            ui.painter().rect(cell, inner, p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
        let color = if selected || response.hovered() { p.text } else { p.muted };
        let font = if selected { theme::semibold(13.0) } else { theme::regular(13.0) };
        ui.painter().text(cell.center(), Align2::CENTER_CENTER, *text, font, color);
        focus_ring(ui, &response, BUTTON_RADIUS - 2, p.text);
        if response.clicked() && !selected {
            *value = *option;
            changed = true;
        }
    }
    changed
}

pub fn toggle(ui: &mut Ui, value: &mut bool, label: &str) -> bool {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *value = !*value;
    }
    let on = *value;
    response.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, label));
    let t = ui.ctx().animate_bool_with_time(response.id, on, 0.12);
    let radius = CornerRadius::same(11);
    let border = mix(p.muted, p.text, t);
    ui.painter().rect(rect, radius, mix(p.card, p.text, t), Stroke::new(1.0, border), StrokeKind::Inside);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 7.0, mix(p.muted, p.card, t));
    focus_ring(ui, &response, 11, p.text);
    response.clicked()
}
