//! Escenas de ejemplo y capturas para las pruebas. No está en el binario que se publica.
//!
//! - `AXISHUB_SCENE`: `mezcla`, `actividad`, `problemas`, `actualizaciones`, `ajustes`, `dialogo`, `menu`, `vacio`.
//! - `AXISHUB_THEME` (`light`/`dark`), `AXISHUB_LANG` (`es`/`en`), `AXISHUB_SCALE`, `AXISHUB_SIZE` (`1040x680`).
//! - `AXISHUB_AUTO`: después de comprobar, hace sola `self-update`, `update-all` o `install:<App>`.
//! - `AXISHUB_SHOT`: guarda una captura en esa ruta y termina.

use crate::app::{App, Command, Notice, Op, Page};
use crate::worker::{Summary, Task};
use axishub_core::catalog::{spec, AppId};
use axishub_core::detect::{Installed, Package, Scope};
use axishub_core::engine::Progress;
use axishub_core::installer::Action;
use axishub_core::release::Release;
use axishub_core::store::{Known, Language, Theme};
use axishub_core::Error;
use std::env::var;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct Testing {
    frames: u32,
    acted: bool,
}

pub fn window_size() -> Option<[f32; 2]> {
    let size = var("AXISHUB_SIZE").unwrap_or("1040x680".into());
    let (w, h) = size.split_once('x')?;
    // La escala simulada no cambia la del monitor: la ventana tiene que crecer con ella.
    let scale: f32 = var("AXISHUB_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    Some([w, h].map(|v| v.parse::<f32>().unwrap() * scale))
}

/// Prepara la escena pedida. `true` si no hay que consultar ni el registro ni la red.
pub fn scene(app: &mut App, ctx: &egui::Context) -> bool {
    match var("AXISHUB_THEME").as_deref() {
        Ok("light") => app.settings.theme = Theme::Light,
        Ok("dark") => app.settings.theme = Theme::Dark,
        _ => {}
    }
    match var("AXISHUB_LANG").as_deref() {
        Ok("es") => app.settings.language = Language::Es,
        Ok("en") => app.settings.language = Language::En,
        _ => {}
    }
    app.t = crate::i18n::texts(app.settings.language);
    app.apply_theme(ctx);
    if let Some(scale) = var("AXISHUB_SCALE").ok().and_then(|s| s.parse().ok()) {
        ctx.set_pixels_per_point(scale);
    }
    let Ok(name) = var("AXISHUB_SCENE") else { return false };
    app.state.checked_at = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs());
    use AppId::*;
    for (id, latest) in [
        (BackAxis, "0.9.0"),
        (StatAxis, "0.3.0"),
        (FlowAxis, "0.2.0"),
        (GraphAxis, "0.2.0"),
        (MathAxis, "0.2.0"),
        (AxisHub, "0.1.0"),
    ] {
        know(app, id, latest);
    }
    app.can_self_update = true;
    match name.as_str() {
        "vacio" => {}
        "mezcla" | "menu" | "dialogo" => {
            install(app, BackAxis, "0.8.0");
            install(app, StatAxis, "0.3.0");
            install(app, GraphAxis, "0.2.0");
            app.confirm = (name == "dialogo").then_some(StatAxis);
        }
        "actividad" => {
            install(app, BackAxis, "0.8.0");
            install(app, StatAxis, "0.2.0");
            install(app, GraphAxis, "0.1.0");
            app.busy = true;
            op(app, BackAxis, Op::Running(Progress::Installing { elevated: false }));
            op(app, StatAxis, Op::Queued);
            op(app, GraphAxis, Op::Running(Progress::Installing { elevated: true }));
            op(app, FlowAxis, Op::Running(Progress::Downloading { done: 5_347_737, total: Some(12_792_207) }));
            app.state.apps.insert(MathAxis, Known { release: None, publishing: true });
        }
        "problemas" => {
            install(app, BackAxis, "0.8.0");
            install(app, StatAxis, "0.3.0");
            install(app, FlowAxis, "0.2.0");
            install(app, GraphAxis, "0.1.0");
            app.rows[1].installed.as_mut().unwrap().package = Package::Msi;
            app.rows[2].installed.as_mut().unwrap().broken = true;
            notice(app, BackAxis, Error::InUse(vec!["backaxis-engine.exe".into()]));
            notice(app, MathAxis, Error::HashMismatch { expected: String::new(), actual: String::new() });
            app.summarize(&Summary { updated: vec![GraphAxis], in_use: vec![BackAxis], failed: vec![] });
        }
        "actualizaciones" => {
            install(app, BackAxis, "0.8.0");
            install(app, GraphAxis, "0.1.0");
            know(app, AxisHub, "0.2.0");
            app.page = Page::Updates;
        }
        "ajustes" => app.page = Page::Settings,
        other => panic!("escena desconocida: {other}"),
    }
    true
}

fn position(app: &App, id: AppId) -> usize {
    app.rows.iter().position(|r| r.id == id).unwrap()
}

fn know(app: &mut App, id: AppId, version: &str) {
    let release = Release { tag: format!("v{version}"), version: version.parse().unwrap(), sha256: String::new() };
    app.state.apps.insert(id, Known { release: Some(release), publishing: false });
}

fn install(app: &mut App, id: AppId, version: &str) {
    let n = position(app, id);
    app.rows[n].installed = Some(Installed {
        version: version.parse().ok(),
        dir: spec(id).name.into(),
        exe: spec(id).main_exe.into(),
        scope: Scope::User,
        package: Package::TauriNsis,
        uninstaller: None,
        broken: false,
    });
}

fn op(app: &mut App, id: AppId, op: Op) {
    let n = position(app, id);
    app.rows[n].op = Some(op);
}

fn notice(app: &mut App, id: AppId, error: Error) {
    let n = position(app, id);
    app.rows[n].notice = Some(Notice { error, task: Task::Setup(Action::Update) });
}

/// En una escena no se mira lo que hay instalado de verdad.
pub fn is_scene() -> bool {
    var("AXISHUB_SCENE").is_ok()
}

pub fn frame(app: &mut App, ctx: &egui::Context) {
    app.testing.frames += 1;
    // Con un aviso de actualización fallida no se repite, o no acabaría nunca.
    let busy = app.testing.acted || app.checking || app.banner.is_some();
    if let (Ok(action), false, Some(_)) = (var("AXISHUB_AUTO"), busy, app.state.checked_at) {
        app.testing.acted = true;
        let command = match action.split_once(':') {
            Some((_, name)) => {
                let id = app.rows.iter().find(|r| r.spec().name == name).unwrap().id;
                Command::Setup(id, Action::Install)
            }
            None if action == "self-update" => Command::SelfUpdate,
            None => Command::UpdateAll,
        };
        app.run(ctx, command);
    }
    let Ok(path) = var("AXISHUB_SHOT") else { return };
    let wait: u32 = var("AXISHUB_SHOT_FRAMES").ok().and_then(|f| f.parse().ok()).unwrap_or(12);
    if app.testing.frames == wait {
        ctx.request_screenshot(move |image| {
            let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
            let mut encoder = png::Encoder::new(file, image.width() as u32, image.height() as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.write_header().unwrap().write_image_data(image.as_raw()).unwrap();
            std::process::exit(0);
        });
    }
    ctx.request_repaint();
}

/// Deja abierto el menú de una aplicación en la escena `menu`.
pub fn open_menu(button: &egui::Response, id: AppId) {
    if id == AppId::BackAxis && var("AXISHUB_SCENE").as_deref() == Ok("menu") {
        egui::Popup::open_id(&button.ctx, egui::Popup::default_response_id(button));
    }
}
