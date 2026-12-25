#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
#[cfg(windows)]
mod frame;
mod i18n;
mod icons;
mod platform;
#[cfg(feature = "testing")]
mod testing;
mod theme;
mod titlebar;
mod views;
mod widgets;
mod worker;

use axishub_core::store::Paths;
use std::sync::Arc;

/// También sirve para encontrar la ventana desde una segunda instancia.
pub const TITLE: &str = "AxisHub";

fn main() {
    if !platform::claim_single_instance() {
        return;
    }
    let paths = Paths::new(Paths::default_root());
    paths.clean_downloads();
    let engine = match platform::engine(paths) {
        Ok(engine) => Arc::new(engine),
        Err(e) => return platform::fatal(&format!("AxisHub: {e}")),
    };
    let log = engine.clone();
    std::panic::set_hook(Box::new(move |info| log.log.write(&format!("fallo interno: {info}"))));

    let (_, rgba) = icons::decode(include_bytes!("../../../assets/icon.png"));
    let icon = egui::IconData { rgba, width: 256, height: 256 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_icon(icon)
            .with_inner_size(window_size())
            .with_min_inner_size([760.0, 440.0])
            .with_decorations(false),
        centered: true,
        system_font_fallback: false,
        #[cfg(feature = "wgpu")]
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    let app = engine.clone();
    if let Err(e) = eframe::run_native(TITLE, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, app))))) {
        engine.log.write(&format!("no se ha podido abrir la ventana: {e}"));
        platform::fatal(&format!("AxisHub no ha podido abrir la ventana.\nAxisHub could not open its window.\n\n{e}"));
    }
}

fn window_size() -> [f32; 2] {
    #[cfg(feature = "testing")]
    if let Some(size) = testing::window_size() {
        return size;
    }
    [1040.0, 680.0]
}

/// Direct3D 12 funciona también sin tarjeta gráfica (WARP, incluido en Windows).
#[cfg(feature = "wgpu")]
fn wgpu_options() -> egui_wgpu::WgpuConfiguration {
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    #[cfg(windows)]
    {
        setup.instance_descriptor.backends = wgpu::Backends::DX12;
    }
    setup.power_preference = wgpu::PowerPreference::LowPower;
    setup.device_descriptor = Arc::new(|adapter| wgpu::DeviceDescriptor {
        label: Some("AxisHub"),
        required_limits: wgpu::Limits { max_texture_dimension_2d: 8192, ..wgpu::Limits::downlevel_defaults() }
            .using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    });
    egui_wgpu::WgpuConfiguration { wgpu_setup: egui_wgpu::WgpuSetup::CreateNew(setup), ..Default::default() }
}
