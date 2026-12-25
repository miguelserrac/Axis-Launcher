//! Las tres páginas y la barra lateral.

use crate::app::{is_msi, App, Command, Op, Page, Row};
use crate::i18n::fill;
use crate::icons::{self, Icon, APP_ICON};
use crate::theme::{self, Palette, CARD_RADIUS};
use crate::titlebar;
use crate::widgets::{self, button, button_width, icon_button, line, menu_item, nav_item, place, Kind, BUTTON_HEIGHT};
use axishub_core::catalog::AppId;
use axishub_core::engine::Progress;
use axishub_core::installer::Action;
use axishub_core::store::{Language, Theme};
use axishub_core::{Error, VERSION};
use egui::{pos2, vec2, Align, Color32, CornerRadius, Label, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

const SIDEBAR: f32 = 200.0;
const MARGIN: f32 = 28.0;
const ROW: f32 = 68.0;
const STATUS_WIDTH: f32 = 172.0;
const BUTTONS_WIDTH: f32 = 212.0;

type Commands = Vec<Command>;

pub fn draw(app: &mut App, ui: &mut Ui) -> Commands {
    let p = theme::palette(ui.ctx());
    let mut commands = Vec::new();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, CornerRadius::ZERO, p.background);

    let bar = full.with_max_y(full.top() + titlebar::HEIGHT);
    let side = Rect::from_min_max(bar.left_bottom(), pos2(full.left() + SIDEBAR, full.bottom()));
    let content = Rect::from_min_max(side.right_top(), full.max);

    titlebar::draw(ui, bar, app.t);
    place(ui, side, Layout::top_down(Align::Min), |ui| sidebar(app, ui, &mut commands));
    place(ui, content, Layout::top_down(Align::Min), |ui| {
        egui::ScrollArea::vertical().id_salt(app.page as u8).auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(MARGIN as i8, 24)).show(ui, |ui| match app.page {
                Page::Apps => apps(app, ui, &mut commands),
                Page::Updates => updates(app, ui, &mut commands),
                Page::Settings => settings(app, ui, &mut commands),
            });
        });
    });
    dialog(app, ui, &mut commands);
    commands
}

fn sidebar(app: &App, ui: &mut Ui, out: &mut Commands) {
    let (p, t) = (theme::palette(ui.ctx()), app.t);
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, CornerRadius::ZERO, p.panel);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, p.border));

    let inner = rect.shrink2(vec2(12.0, 16.0));
    place(ui, inner, Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (page, icon, text, count) in [
            (Page::Apps, Icon::Apps, t.apps, 0),
            (Page::Updates, Icon::Updates, t.updates, app.update_count()),
            (Page::Settings, Icon::Settings, t.settings, 0),
        ] {
            if nav_item(ui, icon, text, app.page == page, count).clicked() {
                out.push(Command::Go(page));
            }
        }
    });

    let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 80.0), inner.max);
    let status = if app.checking {
        t.checking.to_string()
    } else if app.offline {
        // Con la red caída, la fecha de la última comprobación es lo que importa.
        format!("{} · {}", t.offline, lowercase_first(&t.checked(app.state.checked_at)))
    } else {
        t.checked(app.state.checked_at)
    };
    place(ui, foot, Layout::bottom_up(Align::Min), |ui| {
        ui.add_enabled_ui(!app.checking, |ui| {
            if button(ui, t.check_now, Kind::Secondary).clicked() {
                out.push(Command::Check);
            }
        });
        ui.add_space(8.0);
        ui.add(Label::new(RichText::new(status).font(theme::regular(12.0)).color(p.muted)).wrap());
    });
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| c.to_lowercase().chain(chars).collect())
}

fn header(ui: &mut Ui, title: &str, action: Option<(String, bool)>) -> bool {
    let p = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BUTTON_HEIGHT), Sense::hover());
    line(ui, rect, title, theme::semibold(22.0), p.text);
    let mut clicked = false;
    if let Some((text, enabled)) = action {
        let area = rect.with_min_x(rect.right() - button_width(ui, &text));
        place(ui, area, Layout::top_down(Align::Min), |ui| {
            ui.add_enabled_ui(enabled, |ui| clicked = button(ui, &text, Kind::Primary).clicked());
        });
    }
    ui.add_space(18.0);
    clicked
}

fn banner(app: &App, ui: &mut Ui, out: &mut Commands) {
    let Some(banner) = &app.banner else { return };
    let p = theme::palette(ui.ctx());
    let color = if banner.warning { p.warning } else { p.ok };
    let close = button_width(ui, app.t.dismiss);
    let text_width = ui.available_width() - close - 52.0;
    let galley = ui.painter().layout(banner.text.clone(), theme::regular(13.5), p.text, text_width);
    let height = (galley.size().y + 24.0).max(48.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    card(ui, rect, p);
    ui.painter().circle_filled(rect.left_center() + vec2(18.0, 0.0), 4.0, color);
    let text = Rect::from_min_size(rect.min + vec2(34.0, 0.0), vec2(text_width, height));
    place(ui, text, Layout::left_to_right(Align::Center), |ui| {
        ui.add(Label::new(RichText::new(&banner.text).font(theme::regular(13.5)).color(p.text)).wrap());
    });
    let area = Rect::from_center_size(rect.right_center() - vec2(close / 2.0 + 8.0, 0.0), vec2(close, BUTTON_HEIGHT));
    place(ui, area, Layout::right_to_left(Align::Center), |ui| {
        if button(ui, app.t.dismiss, Kind::Quiet).clicked() {
            out.push(Command::CloseBanner);
        }
    });
    ui.add_space(18.0);
}

fn card(ui: &Ui, rect: Rect, p: &Palette) {
    ui.painter().rect(rect, CornerRadius::same(CARD_RADIUS), p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
}

fn apps(app: &mut App, ui: &mut Ui, out: &mut Commands) {
    let t = app.t;
    let pending = app.pending_updates();
    let action = (pending > 0).then(|| (fill(t.update_all, &[&pending.to_string()]), !app.busy));
    if header(ui, t.apps, action) {
        out.push(Command::UpdateAll);
    }
    banner(app, ui, out);
    let is_app = |r: &Row| r.id != AppId::AxisHub;
    let installed: Vec<usize> = positions(app, |r| is_app(r) && r.installed.is_some());
    let available: Vec<usize> = positions(app, |r| is_app(r) && r.installed.is_none());
    group(app, ui, Some(t.installed), &installed, out);
    group(app, ui, Some(t.available), &available, out);
}

fn updates(app: &mut App, ui: &mut Ui, out: &mut Commands) {
    let t = app.t;
    let pending = app.pending_updates();
    let action = (pending > 0).then(|| (fill(t.update_all, &[&pending.to_string()]), !app.busy));
    if header(ui, t.updates, action) {
        out.push(Command::UpdateAll);
    }
    banner(app, ui, out);
    let rows = positions(app, |r| app.update_of(r).is_some() || r.op.is_some() || r.notice.is_some());
    if !rows.is_empty() {
        return group(app, ui, None, &rows, out);
    }
    let p = theme::palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 180.0), Sense::hover());
    card(ui, rect, p);
    let icon = Rect::from_center_size(rect.center() - vec2(0.0, 38.0), Vec2::splat(28.0));
    icons::paint(ui.painter(), icon, Icon::Check, p.ok);
    let text = Rect::from_min_max(pos2(rect.left(), rect.center().y - 6.0), rect.max);
    place(ui, text, Layout::top_down(Align::Center), |ui| {
        ui.label(RichText::new(t.all_up_to_date).font(theme::semibold(15.0)).color(p.text));
        ui.add_space(6.0);
        ui.label(RichText::new(t.all_up_to_date_detail).font(theme::regular(13.0)).color(p.muted));
    });
}

fn positions(app: &App, keep: impl Fn(&Row) -> bool) -> Vec<usize> {
    app.rows.iter().enumerate().filter(|(_, r)| keep(r)).map(|(i, _)| i).collect()
}

/// Una tarjeta con sus filas, separadas por líneas.
fn group(app: &mut App, ui: &mut Ui, title: Option<&str>, rows: &[usize], out: &mut Commands) {
    if rows.is_empty() {
        return;
    }
    let p = theme::palette(ui.ctx());
    if let Some(title) = title {
        ui.label(RichText::new(title).font(theme::semibold(13.0)).color(p.secondary));
        ui.add_space(8.0);
    }
    let width = ui.available_width();
    let heights: Vec<f32> = rows.iter().map(|i| ROW + detail_height(app, &app.rows[*i], ui, width)).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(width, heights.iter().sum()), Sense::hover());
    card(ui, rect, p);
    let mut top = rect.top();
    for (n, (index, height)) in rows.iter().zip(&heights).enumerate() {
        let area = Rect::from_min_size(pos2(rect.left(), top), vec2(width, *height));
        if n > 0 {
            ui.painter().hline(area.shrink2(vec2(16.0, 0.0)).x_range(), top, Stroke::new(1.0, p.border));
        }
        top += height;
        ui.push_id(app.rows[*index].id, |ui| row(app, *index, ui, area, out));
    }
    ui.add_space(22.0);
}

struct Status {
    text: String,
    color: Color32,
}

fn status(app: &App, row: &Row, p: &Palette) -> Status {
    let t = app.t;
    let known = app.known(row.id);
    let (text, color) = if let Some(notice) = &row.notice {
        match &notice.error {
            Error::InUse(_) => (t.in_use, p.warning),
            Error::HashMismatch { .. } => (t.not_verified, p.error),
            Error::Offline(_) | Error::Tls(_) => (t.offline, p.warning),
            Error::Publishing => (t.publishing, p.warning),
            _ => (t.failed, p.error),
        }
    } else if app.update_of(row).is_some() {
        (t.update_available, p.warning)
    } else {
        match &row.installed {
            Some(i) if i.broken => (t.broken, p.error),
            Some(_) if is_msi(row) => (t.msi, p.muted),
            _ if known.publishing => (t.publishing, p.warning),
            Some(_) if known.release.is_some() => (t.up_to_date, p.ok),
            None if known.release.is_some() => (t.not_installed, p.muted),
            _ if app.offline => (t.offline, p.warning),
            Some(_) => (t.unchecked, p.muted),
            None => (t.not_installed, p.muted),
        }
    };
    Status { text: text.into(), color }
}

/// Versión instalada, el cambio que habría («0.8.0 → 0.9.0») o la que se puede instalar.
fn version_text(app: &App, row: &Row) -> String {
    let current = if row.id == AppId::AxisHub {
        Some(VERSION.to_string())
    } else {
        row.installed.as_ref().map(|i| i.version.as_ref().map_or(app.t.no_version.into(), |v| v.to_string()))
    };
    let available = app.known(row.id).release.as_ref().map(|r| r.version.to_string());
    match (current, app.update_of(row)) {
        (Some(current), Some(new)) => format!("{current} → {}", new.version),
        (Some(current), None) => current,
        (None, _) => available.unwrap_or_default(),
    }
}

fn row(app: &mut App, index: usize, ui: &mut Ui, area: Rect, out: &mut Commands) {
    let (p, t) = (theme::palette(ui.ctx()), app.t);
    let id = app.rows[index].id;
    let main = area.with_max_y(area.top() + ROW).shrink2(vec2(16.0, 0.0));
    let icon = Rect::from_min_size(pos2(main.left(), main.center().y - APP_ICON / 2.0), Vec2::splat(APP_ICON));
    app.icons.paint(ui, icon, id);
    // Los iconos oscuros se perderían sobre la tarjeta oscura.
    if ui.visuals().dark_mode {
        ui.painter().rect_stroke(icon, CornerRadius::same(9), Stroke::new(1.0, p.border), StrokeKind::Inside);
    }

    let app: &App = app;
    let row = &app.rows[index];
    let actions = Actions::of(app, row, ui);
    let text_left = icon.right() + 14.0;
    let center = main.center().y;
    let strip =
        |left: f32, right: f32, top: f32, bottom: f32| Rect::from_min_max(pos2(left, center + top), pos2(right, center + bottom));
    let status_right = main.right() - BUTTONS_WIDTH - 12.0;
    let status_left = status_right - STATUS_WIDTH;
    if status_left - text_left >= 170.0 {
        let right = status_left - 12.0;
        line(ui, strip(text_left, right, -21.0, 0.0), row.spec().name, theme::semibold(15.0), p.text);
        line(ui, strip(text_left, right, 1.0, 20.0), t.description(id), theme::regular(13.0), p.secondary);
        match &row.op {
            Some(op) => op_status(app, ui, op, strip(status_left, status_right, -34.0, 34.0), p),
            None => {
                let version = strip(status_left, status_right, -21.0, 0.0);
                line(ui, version, version_text(app, row), theme::mono(13.0), p.secondary);
                status_line(ui, strip(status_left, status_right, 1.0, 20.0), status(app, row, p));
            }
        }
    } else {
        // Con poco sitio, el estado ocupa el lugar de la descripción.
        let right = main.right() - actions.width - 12.0;
        line(ui, strip(text_left, right, -21.0, 0.0), row.spec().name, theme::semibold(15.0), p.text);
        line(ui, strip(text_left + 90.0, right, -21.0, 0.0), version_text(app, row), theme::mono(12.5), p.secondary);
        match &row.op {
            Some(op) => {
                let op = describe(app, op);
                let text = if op.detail.is_empty() { op.text } else { format!("{} {}", op.text, op.detail) };
                line(ui, strip(text_left, right, 1.0, 20.0), text.clone(), theme::regular(12.5), p.text);
                if op.active {
                    widgets::progress(ui, strip(text_left, right, 23.0, 26.0), op.fraction, &text);
                }
            }
            None => status_line(ui, strip(text_left, right, 1.0, 20.0), status(app, row, p)),
        }
    }
    actions.draw(app, row, ui, main, out);
    detail(app, row, ui, area.with_min_y(area.top() + ROW), out);
}

fn status_line(ui: &mut Ui, rect: Rect, status: Status) {
    ui.painter().circle_filled(rect.left_center() + vec2(3.5, 0.0), 3.0, status.color);
    line(ui, rect.with_min_x(rect.left() + 14.0), status.text, theme::regular(12.5), status.color);
}

/// Lo que se cuenta de una operación en marcha.
struct OpText {
    text: String,
    detail: String,
    fraction: Option<f32>,
    /// Con barra de progreso. En la cola todavía no.
    active: bool,
}

fn describe(app: &App, op: &Op) -> OpText {
    let t = app.t;
    let simple = |text: &str| OpText { text: text.into(), detail: String::new(), fraction: None, active: true };
    match op {
        Op::Queued => OpText { active: false, ..simple(t.queued) },
        Op::Cancelling => simple(t.cancelling),
        Op::Running(Progress::Preparing) => simple(t.preparing),
        Op::Running(Progress::Installing { elevated: true } | Progress::Uninstalling { elevated: true }) => {
            simple(t.accept_elevation)
        }
        Op::Running(Progress::Installing { .. }) => simple(t.installing),
        Op::Running(Progress::Uninstalling { .. }) => simple(t.uninstalling),
        Op::Running(Progress::Downloading { done, total }) => {
            let total = total.filter(|t| *t > 0);
            let detail = match total {
                Some(total) => format!("{} {} {} MB", t.megabytes(*done), t.of, t.megabytes(total)),
                None => format!("{} MB", t.megabytes(*done)),
            };
            let fraction = total.map(|total| (*done as f32 / total as f32).min(1.0));
            OpText { detail, fraction, ..simple(t.downloading) }
        }
    }
}

fn op_status(app: &App, ui: &mut Ui, op: &Op, area: Rect, p: &Palette) {
    let op = describe(app, op);
    let y = area.center().y;
    let strip = |from: f32, to: f32| Rect::from_min_max(pos2(area.left(), y + from), pos2(area.right(), y + to));
    if !op.active {
        return line(ui, strip(-10.0, 10.0), op.text, theme::regular(12.5), p.muted);
    }
    let shift = if op.detail.is_empty() { 7.0 } else { 0.0 };
    let title = strip(-25.0 + shift, -7.0 + shift);
    line(ui, title, op.text.clone(), theme::regular(12.5), p.text);
    if let Some(f) = op.fraction {
        let percent = Rect::from_min_max(pos2(title.right() - 44.0, title.top()), title.max);
        let space = if app.t.spanish { " " } else { "" };
        place(ui, percent, Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format!("{:.0}{space}%", f * 100.0)).font(theme::mono(12.0)).color(p.text));
        });
    }
    widgets::progress(ui, strip(-3.0 + shift, 1.0 + shift), op.fraction, &op.text);
    if !op.detail.is_empty() {
        line(ui, strip(6.0, 24.0), op.detail, theme::mono(12.0), p.secondary);
    }
}

/// Botones de una fila, ya decididos y medidos.
struct Actions {
    buttons: Vec<(&'static str, Kind, bool, Command)>,
    menu: bool,
    width: f32,
}

impl Actions {
    fn of(app: &App, row: &Row, ui: &Ui) -> Actions {
        let (t, id, free) = (app.t, row.id, !app.busy);
        let mut buttons = Vec::new();
        let mut menu = true;
        // Con un aviso delante, la acción principal es «Reintentar», que está en el propio aviso.
        let main = row.notice.is_none();
        match (&row.op, &row.installed) {
            (Some(op), _) => {
                menu = false;
                if matches!(op, Op::Running(Progress::Preparing | Progress::Downloading { .. })) {
                    buttons.push((t.cancel, Kind::Secondary, true, Command::Cancel));
                }
            }
            _ if id == AppId::AxisHub => {
                if main && app.can_self_update {
                    buttons.push((t.update, Kind::Primary, free, Command::SelfUpdate));
                } else if main {
                    buttons.push((t.download_manually, Kind::Secondary, true, Command::WhatsNew(id)));
                }
            }
            (None, None) => {
                if main {
                    let ready = app.known(id).release.is_some();
                    buttons.push((t.install, Kind::Secondary, free && ready, Command::Setup(id, Action::Install)));
                }
            }
            (None, Some(i)) if i.broken => {
                if main {
                    buttons.push((t.repair, Kind::Primary, free, Command::Setup(id, Action::Repair)));
                }
            }
            (None, Some(_)) => {
                if main && app.update_of(row).is_some() {
                    buttons.push((t.update, Kind::Primary, free, Command::Setup(id, Action::Update)));
                }
                buttons.push((t.open, Kind::Secondary, true, Command::Open(id)));
            }
        }
        let mut widths: Vec<f32> = buttons.iter().map(|b| button_width(ui, b.0)).collect();
        widths.extend(menu.then_some(BUTTON_HEIGHT));
        let width = widths.iter().sum::<f32>() + 8.0 * widths.len().saturating_sub(1) as f32;
        Actions { buttons, menu, width }
    }

    /// Se dibujan de izquierda a derecha, para que el tabulador siga ese orden.
    fn draw(self, app: &App, row: &Row, ui: &mut Ui, area: Rect, out: &mut Commands) {
        let area = area.with_min_x(area.right() - self.width);
        place(ui, area, Layout::left_to_right(Align::Center), |ui| {
            for (text, kind, enabled, command) in self.buttons {
                if ui.add_enabled_ui(enabled, |ui| button(ui, text, kind).clicked()).inner {
                    out.push(command);
                }
            }
            if self.menu {
                let more = icon_button(ui, Icon::More, &fill(app.t.more_options, &[row.spec().name]));
                #[cfg(feature = "testing")]
                crate::testing::open_menu(&more, row.id);
                row_menu(app, row, &more, out);
            }
        });
    }
}

fn row_menu(app: &App, row: &Row, anchor: &egui::Response, out: &mut Commands) {
    let (t, id) = (app.t, row.id);
    let p = theme::palette(&anchor.ctx);
    let frame = egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(48) })
        .inner_margin(6);
    let popup = egui::Popup::menu(anchor).align(egui::RectAlign::BOTTOM_END).gap(4.0).frame(frame).width(188.0);
    popup.show(|ui| {
        ui.set_width(188.0);
        let mut item = |ui: &mut Ui, text: &str, danger: bool, enabled: bool, command: Command| {
            ui.add_enabled_ui(enabled, |ui| {
                if menu_item(ui, text, danger).clicked() {
                    out.push(command);
                    ui.close();
                }
            });
        };
        item(ui, t.whats_new, false, true, Command::WhatsNew(id));
        if let (Some(installed), false) = (&row.installed, id == AppId::AxisHub) {
            item(ui, t.open_folder, false, !installed.broken, Command::OpenFolder(id));
            if !is_msi(row) {
                item(ui, t.repair, false, !app.busy, Command::Setup(id, Action::Repair));
                item(ui, t.uninstall, true, !app.busy, Command::AskUninstall(id));
            }
        }
    });
}

fn detail_width(width: f32) -> f32 {
    width - 16.0 - APP_ICON - 14.0 - 16.0
}

fn detail_height(app: &App, row: &Row, ui: &Ui, width: f32) -> f32 {
    let Some(notice) = &row.notice else { return 0.0 };
    let text = app.t.explain(row.id, &notice.error);
    let galley = ui.painter().layout(text, theme::regular(13.0), Color32::WHITE, detail_width(width));
    galley.size().y + 8.0 + BUTTON_HEIGHT + 12.0
}

/// Explicación del último problema, con lo que se puede hacer.
fn detail(app: &App, row: &Row, ui: &mut Ui, area: Rect, out: &mut Commands) {
    let Some(notice) = &row.notice else { return };
    let (p, t, id) = (theme::palette(ui.ctx()), app.t, row.id);
    let area = Rect::from_min_size(
        pos2(area.left() + 16.0 + APP_ICON + 14.0, area.top()),
        vec2(detail_width(area.width()), area.height()),
    );
    place(ui, area, Layout::top_down(Align::Min), |ui| {
        let text = t.explain(id, &notice.error);
        ui.add(Label::new(RichText::new(text).font(theme::regular(13.0)).color(p.secondary)).wrap());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!app.busy, |ui| {
                if button(ui, t.retry, Kind::Secondary).clicked() {
                    out.push(Command::Retry(id));
                }
            });
            let simple = matches!(notice.error, Error::InUse(_) | Error::ElevationDenied | Error::Offline(_) | Error::Publishing);
            if !simple {
                if button(ui, t.view_log, Kind::Quiet).clicked() {
                    out.push(Command::OpenLogs);
                }
                if button(ui, t.download_manually, Kind::Quiet).clicked() {
                    out.push(Command::WhatsNew(id));
                }
            }
            if button(ui, t.dismiss, Kind::Quiet).clicked() {
                out.push(Command::Dismiss(id));
            }
        });
    });
}

fn settings(app: &mut App, ui: &mut Ui, out: &mut Commands) {
    let t = app.t;
    header(ui, t.settings, None);
    banner(app, ui, out);
    let mut changed = false;

    settings_card(ui, 3, |ui, area, n| match n {
        0 => setting(ui, area, t.language, None, |ui| {
            let options = [(Language::System, t.system), (Language::Es, "Español"), (Language::En, "English")];
            changed |= widgets::segmented(ui, &mut app.settings.language, &options);
        }),
        1 => setting(ui, area, t.theme, None, |ui| {
            let options = [(Theme::System, t.system), (Theme::Light, t.light), (Theme::Dark, t.dark)];
            changed |= widgets::segmented(ui, &mut app.settings.theme, &options);
        }),
        _ => setting(ui, area, t.check_on_start, Some(t.check_on_start_detail), |ui| {
            changed |= widgets::toggle(ui, &mut app.settings.check_on_start, t.check_on_start);
        }),
    });
    settings_card(ui, 2, |ui, area, n| match n {
        0 => setting(ui, area, t.logs, Some(t.logs_detail), |ui| {
            if button(ui, t.open_folder, Kind::Secondary).clicked() {
                out.push(Command::OpenLogs);
            }
        }),
        _ => setting(ui, area, &format!("AxisHub {VERSION}"), Some(t.about_detail), |ui| {
            if button(ui, t.source_code, Kind::Secondary).clicked() {
                out.push(Command::SourceCode);
            }
            if button(ui, t.licenses, Kind::Secondary).clicked() {
                out.push(Command::Licenses);
            }
        }),
    });
    if changed {
        out.push(Command::SaveSettings);
    }
}

fn settings_card(ui: &mut Ui, count: usize, mut item: impl FnMut(&mut Ui, Rect, usize)) {
    let p = theme::palette(ui.ctx());
    let height = 64.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height * count as f32), Sense::hover());
    card(ui, rect, p);
    for n in 0..count {
        let area =
            Rect::from_min_size(rect.min + vec2(0.0, height * n as f32), vec2(rect.width(), height)).shrink2(vec2(16.0, 0.0));
        if n > 0 {
            ui.painter().hline(area.x_range(), area.top(), Stroke::new(1.0, p.border));
        }
        item(ui, area, n);
    }
    ui.add_space(18.0);
}

fn setting(ui: &mut Ui, area: Rect, title: &str, detail: Option<&str>, control: impl FnOnce(&mut Ui)) {
    let p = theme::palette(ui.ctx());
    // El control se coloca primero para saber cuánto sitio queda para el texto.
    let left = place(ui, area, Layout::right_to_left(Align::Center), |ui| {
        control(ui);
        ui.min_rect().left()
    });
    let text = area.with_max_x(left - 16.0);
    let c = area.center().y;
    let title_area = match detail {
        Some(_) => Rect::from_min_max(pos2(text.left(), c - 21.0), pos2(text.right(), c - 1.0)),
        None => text,
    };
    line(ui, title_area, title, theme::regular(14.0), p.text);
    if let Some(detail) = detail {
        let rect = Rect::from_min_max(pos2(text.left(), c + 1.0), pos2(text.right(), c + 20.0));
        line(ui, rect, detail, theme::regular(12.5), p.muted);
    }
}

fn dialog(app: &App, ui: &mut Ui, out: &mut Commands) {
    let Some(id) = app.confirm else { return };
    let (p, t) = (theme::palette(ui.ctx()), app.t);
    let name = axishub_core::catalog::spec(id).name;
    let frame = egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(24);
    let modal = egui::Modal::new(egui::Id::unique("desinstalar")).frame(frame).backdrop_color(Color32::from_black_alpha(120));
    let response = modal.show(ui.ctx(), |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(fill(t.uninstall_title, &[name])).font(theme::semibold(17.0)).color(p.text));
        ui.add_space(10.0);
        ui.add(Label::new(RichText::new(t.uninstall_detail).font(theme::regular(13.5)).color(p.secondary)).wrap());
        ui.add_space(22.0);
        let width = button_width(ui, t.cancel) + button_width(ui, t.uninstall) + 8.0;
        ui.horizontal(|ui| {
            ui.add_space(ui.available_width() - width);
            let cancel = button(ui, t.cancel, Kind::Secondary);
            if ui.memory(|m| m.focused().is_none()) {
                cancel.request_focus();
            }
            if cancel.clicked() {
                out.push(Command::CloseDialog);
            }
            if button(ui, t.uninstall, Kind::Danger).clicked() {
                out.push(Command::Uninstall(id));
            }
        });
    });
    if response.should_close() {
        out.push(Command::CloseDialog);
    }
}
