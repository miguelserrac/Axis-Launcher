//! Estado de la ventana y reacción a lo que pasa.

use crate::i18n::{self, fill, Texts};
use crate::icons::AppIcons;
use crate::platform;
use crate::worker::{everything, Event, Job, Summary, Task, Worker};
use axishub_core::catalog::{spec, AppId, AppSpec, HUB};
use axishub_core::detect::{is_inside, Installed, Package};
use axishub_core::engine::{update_for, Engine, Progress};
use axishub_core::installer::Action;
use axishub_core::release::Release;
use axishub_core::store::{Known, Settings, State, Theme};
use axishub_core::{version, Error, VERSION};
use egui::ViewportCommand;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Apps,
    Updates,
    Settings,
}

pub enum Op {
    Queued,
    Running(Progress),
    Cancelling,
}

pub struct Notice {
    pub error: Error,
    pub task: Task,
}

pub struct Row {
    pub id: AppId,
    pub installed: Option<Installed>,
    pub op: Option<Op>,
    pub notice: Option<Notice>,
}

impl Row {
    pub fn spec(&self) -> &'static AppSpec {
        spec(self.id)
    }
}

pub struct Banner {
    pub text: String,
    pub warning: bool,
}

/// Lo que se puede pedir desde las vistas. Se ejecuta después de dibujar.
pub enum Command {
    Go(Page),
    Check,
    Open(AppId),
    Setup(AppId, Action),
    UpdateAll,
    SelfUpdate,
    Cancel,
    AskUninstall(AppId),
    Uninstall(AppId),
    CloseDialog,
    Retry(AppId),
    Dismiss(AppId),
    CloseBanner,
    WhatsNew(AppId),
    OpenFolder(AppId),
    OpenLogs,
    SaveSettings,
    Licenses,
    SourceCode,
}

pub struct App {
    pub engine: Arc<Engine>,
    worker: Worker,
    events: Receiver<Event>,
    pub settings: Settings,
    pub state: State,
    pub t: &'static Texts,
    pub page: Page,
    /// Las cinco aplicaciones y, al final, el propio AxisHub.
    pub rows: Vec<Row>,
    pub busy: bool,
    pub checking: bool,
    pub offline: bool,
    pub banner: Option<Banner>,
    pub confirm: Option<AppId>,
    pub icons: AppIcons,
    /// AxisHub se ejecuta desde donde lo dejó su instalador, así que puede actualizarse solo.
    pub can_self_update: bool,
    focused: bool,
    quitting: bool,
    #[cfg(feature = "testing")]
    pub testing: crate::testing::Testing,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, engine: Arc<Engine>) -> App {
        let ctx = &cc.egui_ctx;
        crate::theme::setup(ctx);
        #[cfg(windows)]
        crate::frame::install(cc);

        let settings = engine.paths.load_settings();
        let state = engine.paths.load_state();
        let (worker, events) = Worker::start(engine.clone(), ctx.clone());
        let own_exe = std::env::current_exe().unwrap_or_default();
        let mut app = App {
            t: i18n::texts(settings.language),
            can_self_update: engine.detect(&HUB).is_some_and(|i| is_inside(&i.dir, &own_exe)),
            rows: everything().map(|id| Row { id, installed: None, op: None, notice: None }).collect(),
            engine,
            worker,
            events,
            settings,
            state,
            page: Page::Apps,
            busy: false,
            checking: false,
            offline: false,
            banner: None,
            confirm: None,
            icons: AppIcons::default(),
            focused: true,
            quitting: false,
            #[cfg(feature = "testing")]
            testing: Default::default(),
        };
        app.apply_theme(ctx);
        #[cfg(feature = "testing")]
        if crate::testing::scene(&mut app, ctx) {
            return app;
        }
        app.detect();
        if let Some(wanted) = app.engine.finish_self_update() {
            app.warn(fill(app.t.self_update_failed, &[&wanted]));
        }
        if app.settings.check_on_start {
            app.check();
        }
        app
    }

    pub fn apply_theme(&mut self, ctx: &egui::Context) {
        ctx.set_theme(match self.settings.theme {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        });
    }

    fn warn(&mut self, text: String) {
        self.banner = Some(Banner { text, warning: true });
    }

    fn row(&mut self, id: AppId) -> &mut Row {
        let index = self.rows.iter().position(|r| r.id == id).expect("todas las aplicaciones tienen fila");
        &mut self.rows[index]
    }

    pub fn known(&self, id: AppId) -> &Known {
        static NOTHING: Known = Known { release: None, publishing: false };
        self.state.apps.get(&id).unwrap_or(&NOTHING)
    }

    /// Versión nueva que se le puede poner, si la hay.
    pub fn update_of(&self, row: &Row) -> Option<&Release> {
        let known = self.known(row.id);
        if row.id == AppId::AxisHub {
            let release = known.release.as_ref()?;
            return version::is_newer(&release.version, &version::parse(VERSION)?).then_some(release);
        }
        update_for(row.installed.as_ref().filter(|i| !i.broken)?, known)
    }

    /// Aplicaciones con versión nueva, sin contar AxisHub.
    pub fn pending_updates(&self) -> usize {
        self.rows.iter().filter(|r| r.id != AppId::AxisHub && self.update_of(r).is_some()).count()
    }

    pub fn update_count(&self) -> usize {
        self.rows.iter().filter(|r| self.update_of(r).is_some()).count()
    }

    /// Relee el registro. Es lo único que dice qué hay instalado.
    fn detect(&mut self) {
        #[cfg(feature = "testing")]
        if crate::testing::is_scene() {
            return;
        }
        for row in &mut self.rows {
            if row.id == AppId::AxisHub || row.op.is_some() {
                continue;
            }
            row.installed = self.engine.detect(spec(row.id));
            // Si ya se ha cerrado la aplicación, el aviso de «En uso» sobra.
            let in_use = row.notice.as_ref().is_some_and(|n| matches!(n.error, Error::InUse(_)));
            let still_open = |i: &Installed| self.engine.system.running_in(&i.dir).is_ok_and(|r| !r.is_empty());
            if in_use && !row.installed.as_ref().is_some_and(still_open) {
                row.notice = None;
            }
        }
    }

    fn check(&mut self) {
        if !self.checking {
            self.checking = true;
            self.worker.check(everything().map(|id| (id, self.known(id).clone())).collect());
        }
    }

    fn checked(&mut self, results: Vec<(AppId, axishub_core::Result<Known>)>) {
        self.checking = false;
        let total = results.len();
        let mut failed = Vec::new();
        for (id, result) in results {
            match result {
                Ok(known) => {
                    self.state.apps.insert(id, known);
                }
                Err(_) => failed.push(spec(id).name),
            }
        }
        let was_offline = std::mem::replace(&mut self.offline, failed.len() == total);
        if self.offline {
            self.warn(self.t.offline_banner.into());
        } else if !failed.is_empty() {
            self.warn(fill(self.t.partial_check, &[&failed.join(", ")]));
        } else {
            self.state.checked_at = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs());
            if was_offline {
                self.banner = None;
            }
        }
        self.save_state();
        self.detect();
    }

    fn save_state(&self) {
        if let Err(e) = self.engine.paths.save_state(&self.state) {
            self.engine.log.write(&format!("no se ha podido guardar el estado: {e}"));
        }
    }

    fn event(&mut self, ctx: &egui::Context, event: Event) {
        match event {
            Event::Progress(id, progress) => {
                let row = self.row(id);
                let cancelling = matches!(row.op, Some(Op::Cancelling)) && matches!(progress, Progress::Downloading { .. });
                if !cancelling {
                    row.op = Some(Op::Running(progress));
                }
            }
            Event::Finished(id, task, result) => {
                let row = self.row(id);
                row.op = None;
                row.notice = match result {
                    Ok(()) | Err(Error::Cancelled) => None,
                    Err(error) => Some(Notice { error, task }),
                };
                self.detect();
            }
            Event::Idle(summary) => {
                self.busy = false;
                for row in &mut self.rows {
                    row.op = None;
                }
                // Ya se puede cerrar: el aviso que lo impedía sobra.
                if self.banner.as_ref().is_some_and(|b| b.text == self.t.wait_install) {
                    self.banner = None;
                }
                if let Some(summary) = summary {
                    self.summarize(&summary);
                }
                self.detect();
            }
            Event::Checked(results) => self.checked(results),
            Event::OpenFailed(id, error) => {
                self.warn(fill(self.t.cannot_open, &[spec(id).name, &error.to_string()]));
                self.detect();
            }
            Event::Quit => {
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    pub fn summarize(&mut self, summary: &Summary) {
        let names = |ids: &[AppId]| ids.iter().map(|i| spec(*i).name).collect::<Vec<_>>().join(", ");
        let parts: Vec<String> = [
            (self.t.all_done, &summary.updated),
            (self.t.skipped_in_use, &summary.in_use),
            (self.t.with_errors, &summary.failed),
        ]
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(text, ids)| fill(text, &[&names(ids)]))
        .collect();
        if !parts.is_empty() {
            let warning = !(summary.in_use.is_empty() && summary.failed.is_empty());
            self.banner = Some(Banner { text: parts.join(" "), warning });
        }
    }

    fn start(&mut self, ids: &[AppId], job: Job) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.banner = None;
        for id in ids {
            let row = self.row(*id);
            row.notice = None;
            row.op = Some(if ids.len() == 1 { Op::Running(Progress::Preparing) } else { Op::Queued });
        }
        self.worker.send(job);
    }

    fn setup(&mut self, id: AppId, action: Action) {
        let known = self.known(id).release.clone();
        self.start(&[id], Job::Install { app: id, action, known });
    }

    fn self_update(&mut self) {
        let known = self.known(AppId::AxisHub).release.clone();
        self.start(&[AppId::AxisHub], Job::SelfUpdate(known));
    }

    fn release_page(&self, id: AppId) -> String {
        spec(id).release_page(self.known(id).release.as_ref().map(|r| r.tag.as_str()))
    }

    pub fn run(&mut self, ctx: &egui::Context, command: Command) {
        match command {
            Command::Go(page) => self.page = page,
            Command::Check => self.check(),
            Command::Open(id) => self.worker.open(id),
            Command::Setup(id, action) => self.setup(id, action),
            Command::UpdateAll => {
                let apps: Vec<_> = self
                    .rows
                    .iter()
                    .filter(|r| r.id != AppId::AxisHub)
                    .filter_map(|r| self.update_of(r).map(|release| (r.id, Some(release.clone()))))
                    .collect();
                let ids: Vec<AppId> = apps.iter().map(|a| a.0).collect();
                if !ids.is_empty() {
                    self.start(&ids, Job::UpdateAll(apps));
                }
            }
            Command::SelfUpdate => self.self_update(),
            Command::Cancel => {
                self.worker.cancel();
                for row in &mut self.rows {
                    if matches!(row.op, Some(Op::Running(_))) {
                        row.op = Some(Op::Cancelling);
                    }
                }
            }
            Command::AskUninstall(id) => self.confirm = Some(id),
            Command::CloseDialog => self.confirm = None,
            Command::Uninstall(id) => {
                self.confirm = None;
                self.start(&[id], Job::Uninstall(id));
            }
            Command::Retry(id) => match self.row(id).notice.as_ref().map(|n| n.task) {
                Some(Task::Setup(action)) => self.setup(id, action),
                Some(Task::Uninstall) => self.start(&[id], Job::Uninstall(id)),
                Some(Task::SelfUpdate) => self.self_update(),
                None => {}
            },
            Command::Dismiss(id) => self.row(id).notice = None,
            Command::CloseBanner => self.banner = None,
            Command::WhatsNew(id) => open_url(self.release_page(id)),
            Command::SourceCode => open_url(format!("https://github.com/{}", HUB.repo)),
            Command::OpenFolder(id) => {
                if let Some(dir) = self.row(id).installed.as_ref().map(|i| i.dir.clone()) {
                    open_path(dir);
                }
            }
            Command::OpenLogs => {
                let dir = self.engine.paths.logs();
                let _ = std::fs::create_dir_all(&dir);
                open_path(dir);
            }
            Command::Licenses => {
                let file = std::env::current_exe().unwrap_or_default().with_file_name("LICENSES.txt");
                if file.is_file() {
                    open_path(file);
                } else {
                    open_url(format!("https://github.com/{}/blob/main/LICENSE", HUB.repo));
                }
            }
            Command::SaveSettings => {
                self.t = i18n::texts(self.settings.language);
                self.apply_theme(ctx);
                if let Err(e) = self.engine.paths.save_settings(&self.settings) {
                    self.engine.log.write(&format!("no se han podido guardar los ajustes: {e}"));
                }
            }
        }
    }

    /// No se puede cerrar a mitad de una instalación.
    fn guard_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.worker.is_installing() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.warn(self.t.wait_install.into());
            } else {
                self.worker.cancel();
            }
        }
    }
}

// Abrir algo puede tardar un momento: nunca en el hilo de la ventana.
fn open_url(url: String) {
    std::thread::spawn(move || platform::open_url(&url));
}

fn open_path(path: PathBuf) {
    std::thread::spawn(move || platform::open_path(&path));
}

pub fn is_msi(row: &Row) -> bool {
    row.installed.as_ref().is_some_and(|i| i.package == Package::Msi)
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        while let Ok(event) = self.events.try_recv() {
            self.event(ctx, event);
        }
        self.guard_close(ctx);
        // Al volver a la ventana puede haber cambiado lo instalado o lo que está abierto.
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused && !self.focused {
            self.detect();
        }
        self.focused = focused;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(feature = "testing")]
        crate::testing::frame(self, &ctx);
        for command in crate::views::draw(self, ui) {
            self.run(&ctx, command);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}
