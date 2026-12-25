//! Iconos dibujados con trazos y los iconos de las aplicaciones.

use axishub_core::catalog::AppId;
use egui::{pos2, vec2, Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, TextureHandle};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Hub,
    Apps,
    Updates,
    Settings,
    More,
    Check,
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Dibuja el icono en `rect`, sobre una rejilla de 24×24.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let scale = rect.width() / 24.0;
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * scale;
    let width = if icon == Icon::Hub { 2.2 } else { 1.8 };
    let stroke = Stroke::new(width * scale, color);
    // Trazo con los extremos redondeados, que egui no dibuja por sí solo.
    let line = |points: &[(f32, f32)]| {
        let points: Vec<Pos2> = points.iter().map(|p| at(p.0, p.1)).collect();
        for p in &points {
            painter.circle_filled(*p, stroke.width / 2.0, color);
        }
        painter.add(Shape::line(points, stroke));
    };
    let square = |x: f32, y: f32, size: f32, radius: f32| {
        let r = Rect::from_min_size(at(x, y), vec2(size, size) * scale);
        painter.rect_stroke(r, CornerRadius::same((radius * scale).round() as u8), stroke, StrokeKind::Middle);
    };
    match icon {
        Icon::Hub => {
            line(&[(4.0, 3.0), (4.0, 20.0), (21.0, 20.0)]);
            painter.circle_stroke(at(14.0, 10.0), 4.0 * scale, stroke);
        }
        Icon::Apps => {
            for (x, y) in [(4.0, 4.0), (13.5, 4.0), (4.0, 13.5), (13.5, 13.5)] {
                square(x, y, 6.5, 1.5);
            }
        }
        Icon::Updates => {
            line(&[(12.0, 4.0), (12.0, 15.0)]);
            line(&[(7.0, 10.5), (12.0, 15.5), (17.0, 10.5)]);
            line(&[(5.0, 20.0), (19.0, 20.0)]);
        }
        Icon::Settings => {
            line(&[(4.0, 8.0), (11.5, 8.0)]);
            line(&[(18.5, 8.0), (20.0, 8.0)]);
            painter.circle_stroke(at(15.0, 8.0), 3.0 * scale, stroke);
            line(&[(4.0, 16.0), (5.5, 16.0)]);
            line(&[(12.5, 16.0), (20.0, 16.0)]);
            painter.circle_stroke(at(9.0, 16.0), 3.0 * scale, stroke);
        }
        Icon::More => {
            for x in [5.5, 12.0, 18.5] {
                painter.circle_filled(at(x, 12.0), 1.7 * scale, color);
            }
        }
        Icon::Check => line(&[(5.0, 12.5), (10.0, 17.5), (19.5, 7.0)]),
        Icon::Minimize => window_line(painter, rect, color, &[(-5.0, 0.0), (5.0, 0.0)]),
        Icon::Maximize => window_square(painter, rect, color, vec2(0.0, 0.0), 10.0),
        Icon::Restore => {
            window_square(painter, rect, color, vec2(-1.0, 1.0), 8.0);
            window_line(painter, rect, color, &[(-3.0, -3.0), (-3.0, -5.0), (5.0, -5.0), (5.0, 3.0), (3.0, 3.0)]);
        }
        Icon::Close => {
            window_line(painter, rect, color, &[(-5.0, -5.0), (5.0, 5.0)]);
            window_line(painter, rect, color, &[(5.0, -5.0), (-5.0, 5.0)]);
        }
    }
}

// Los botones de la ventana van a 1 píxel lógico, como los de Windows.
fn window_line(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
    let points = points.iter().map(|p| rect.center() + vec2(p.0, p.1)).collect();
    painter.add(Shape::line(points, Stroke::new(1.0, color)));
}

fn window_square(painter: &Painter, rect: Rect, color: Color32, offset: egui::Vec2, size: f32) {
    let r = Rect::from_center_size(rect.center() + offset, vec2(size, size));
    painter.rect_stroke(r, CornerRadius::same(1), Stroke::new(1.0, color), StrokeKind::Middle);
}

pub const APP_ICON: f32 = 40.0;

/// Iconos de las aplicaciones al tamaño exacto en píxeles de la pantalla actual.
#[derive(Default)]
pub struct AppIcons {
    pixels: usize,
    textures: HashMap<AppId, TextureHandle>,
}

impl AppIcons {
    pub fn paint(&mut self, ui: &egui::Ui, rect: Rect, app: AppId) {
        let pixels = (APP_ICON * ui.ctx().pixels_per_point()).round() as usize;
        if pixels != self.pixels {
            self.pixels = pixels;
            self.textures.clear();
        }
        let texture = self
            .textures
            .entry(app)
            .or_insert_with(|| ui.ctx().load_texture(format!("{app:?}"), load(app, pixels), egui::TextureOptions::LINEAR));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
    }
}

fn load(app: AppId, pixels: usize) -> ColorImage {
    let bytes: &[u8] = match app {
        AppId::BackAxis => include_bytes!("../../../assets/icons/backaxis.png"),
        AppId::StatAxis => include_bytes!("../../../assets/icons/stataxis.png"),
        AppId::FlowAxis => include_bytes!("../../../assets/icons/flowaxis.png"),
        AppId::GraphAxis => include_bytes!("../../../assets/icons/graphaxis.png"),
        AppId::MathAxis => include_bytes!("../../../assets/icons/mathaxis.png"),
        AppId::AxisHub => include_bytes!("../../../assets/icon.png"),
    };
    let (size, rgba) = decode(bytes);
    let source: Vec<Color32> =
        rgba.as_chunks().0.iter().map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(*r, *g, *b, *a)).collect();
    ColorImage::new([pixels, pixels], resize(&source, size, pixels))
}

/// PNG de 8 bits RGBA (así son todos los de `assets`).
pub fn decode(bytes: &[u8]) -> (usize, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("icono incluido en el programa");
    let mut buffer = vec![0; reader.output_buffer_size().expect("tamaño del icono")];
    let info = reader.next_frame(&mut buffer).expect("icono incluido en el programa");
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    (info.width as usize, buffer)
}

/// Reduce promediando el área que cubre cada píxel (en alfa premultiplicado).
fn resize(source: &[Color32], from: usize, to: usize) -> Vec<Color32> {
    let ratio = from as f32 / to as f32;
    let weights = |i: usize| {
        let (start, end) = (i as f32 * ratio, (i + 1) as f32 * ratio);
        let last = (end.ceil() as usize).min(from);
        (start as usize..last).map(move |s| (s, (end.min(s as f32 + 1.0) - start.max(s as f32)).max(0.0)))
    };
    let mut out = Vec::with_capacity(to * to);
    for y in 0..to {
        for x in 0..to {
            let (mut sum, mut total) = ([0.0f32; 4], 0.0);
            for (sy, wy) in weights(y) {
                for (sx, wx) in weights(x) {
                    let w = wx * wy;
                    let p = source[sy * from + sx].to_array();
                    for c in 0..4 {
                        sum[c] += f32::from(p[c]) * w;
                    }
                    total += w;
                }
            }
            let [r, g, b, a] = sum.map(|c| (c / total).round() as u8);
            out.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_decode_and_resize() {
        for app in axishub_core::catalog::APPS.iter().map(|a| a.id).chain([AppId::AxisHub]) {
            for pixels in [40, 50, 60, 80, 200] {
                let image = load(app, pixels);
                assert_eq!(image.resolution(), [pixels, pixels]);
                assert_eq!(image.pixels()[pixels * pixels / 2 + pixels / 2].a(), 255);
            }
        }
    }

    #[test]
    fn resizing_keeps_flat_colors() {
        let c = Color32::from_rgb(10, 200, 30);
        assert!(resize(&[c; 160 * 160], 160, 50).iter().all(|p| *p == c));
    }
}
