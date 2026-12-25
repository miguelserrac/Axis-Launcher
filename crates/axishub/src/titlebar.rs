//! Barra de título propia de 40 px.
//!
//! En Windows, arrastrar, redimensionar, maximizar con doble clic, el menú del
//! sistema y los diseños de ajuste los sigue haciendo Windows (ver `frame.rs`):
//! aquí solo se dibuja y se atienden Minimizar y Cerrar.

use crate::i18n::Texts;
use crate::icons::{self, Icon};
use crate::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, Rect, Role, Sense, Ui, Vec2, ViewportCommand, WidgetInfo};

pub const HEIGHT: f32 = 40.0;
pub const BUTTON_WIDTH: f32 = 46.0;

/// Rectángulos de minimizar, maximizar y cerrar.
fn buttons(bar: Rect) -> [Rect; 3] {
    [3.0, 2.0, 1.0]
        .map(|n| Rect::from_min_size(pos2(bar.right() - BUTTON_WIDTH * n, bar.top()), vec2(BUTTON_WIDTH, bar.height())))
}

pub fn draw(ui: &mut Ui, bar: Rect, t: &Texts) {
    let p = theme::palette(ui.ctx());
    let ctx = ui.ctx().clone();
    ui.painter().rect_filled(bar, CornerRadius::ZERO, p.panel);
    ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, egui::Stroke::new(1.0, p.border));
    let icon = Rect::from_center_size(bar.left_center() + vec2(24.0, 0.0), Vec2::splat(16.0));
    icons::paint(ui.painter(), icon, Icon::Hub, p.text);
    ui.painter().text(bar.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, crate::TITLE, theme::semibold(13.0), p.text);

    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let [minimize, maximize, close] = buttons(bar);

    #[cfg(not(windows))]
    {
        let drag = ui.interact(bar.with_max_x(minimize.left()), ui.scope_id().with("arrastrar"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
    }
    #[cfg(windows)]
    crate::frame::set_layout(&ctx, bar, maximize);

    let button = |rect: Rect, icon: Icon, label: &str| {
        // Con `hover` en vez de `click` no entran en el recorrido del tabulador: para
        // el teclado están Alt+F4 y el menú del sistema (Alt+Espacio).
        let response = ui.interact(rect, ui.scope_id().with(label), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        // El botón de maximizar es de Windows: el ratón no llega a egui.
        #[cfg(windows)]
        let over_native = matches!(icon, Icon::Maximize | Icon::Restore) && crate::frame::maximize_hovered();
        #[cfg(not(windows))]
        let over_native = false;
        let hovered = over_native || response.contains_pointer();
        let down = hovered && ctx.input(|i| i.pointer.primary_down());
        let (fill, color) = match (hovered, icon) {
            (false, _) => (Color32::TRANSPARENT, p.secondary),
            (true, Icon::Close) => (Color32::from_rgb(0xC4, 0x2B, 0x1C), Color32::WHITE),
            (true, _) => (if down { p.border } else { p.active }, p.text),
        };
        ui.painter().rect_filled(rect.with_max_y(rect.bottom() - 1.0), CornerRadius::ZERO, fill);
        icons::paint(ui.painter(), rect, icon, color);
        hovered && ctx.input(|i| i.pointer.primary_clicked())
    };
    if button(minimize, Icon::Minimize, t.minimize) {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
    if button(maximize, if maximized { Icon::Restore } else { Icon::Maximize }, t.maximize) {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    if button(close, Icon::Close, t.close) {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}
