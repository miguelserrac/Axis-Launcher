//! Red e instaladores, fuera del hilo de la ventana.

use axishub_core::catalog::{spec, AppId, APPS};
use axishub_core::engine::{Engine, Progress};
use axishub_core::installer::Action;
use axishub_core::release::Release;
use axishub_core::store::Known;
use axishub_core::{Error, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

pub enum Job {
    Install { app: AppId, action: Action, known: Option<Release> },
    UpdateAll(Vec<(AppId, Option<Release>)>),
    Uninstall(AppId),
    SelfUpdate(Option<Release>),
}

pub enum Event {
    Progress(AppId, Progress),
    /// Una aplicación ha terminado, bien o mal.
    Finished(AppId, Task, Result<()>),
    /// Ha terminado todo el encargo y se puede pedir otro.
    Idle(Option<Summary>),
    Checked(Vec<(AppId, Result<Known>)>),
    OpenFailed(AppId, Error),
    /// El instalador de la versión nueva espera a que AxisHub se cierre.
    Quit,
}

/// Qué se estaba haciendo, para poder reintentarlo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Setup(Action),
    Uninstall,
    SelfUpdate,
}

/// Resultado de «Actualizar todo».
#[derive(Default)]
pub struct Summary {
    pub updated: Vec<AppId>,
    pub in_use: Vec<AppId>,
    pub failed: Vec<AppId>,
}

pub struct Worker {
    engine: Arc<Engine>,
    jobs: Sender<Job>,
    events: Sender<Event>,
    ctx: egui::Context,
    cancel: Arc<AtomicBool>,
    installing: Arc<AtomicBool>,
}

/// Tras actualizar AxisHub, su instalador tarda un momento en terminar y se puede borrar.
fn clean_leftovers(engine: &Engine) {
    for _ in 0..20 {
        if engine.paths.clean_downloads() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
}

impl Worker {
    pub fn start(engine: Arc<Engine>, ctx: egui::Context) -> (Worker, Receiver<Event>) {
        let (jobs, job_queue) = channel::<Job>();
        let (events, event_queue) = channel();
        let worker = Worker {
            engine: engine.clone(),
            jobs,
            events: events.clone(),
            ctx: ctx.clone(),
            cancel: Arc::default(),
            installing: Arc::default(),
        };
        let run = Run { engine, events, ctx, cancel: worker.cancel.clone(), installing: worker.installing.clone() };
        // Un solo hilo: nunca hay dos operaciones a la vez.
        thread::spawn(move || {
            clean_leftovers(&run.engine);
            for job in job_queue {
                run.job(job);
            }
        });
        (worker, event_queue)
    }

    pub fn send(&self, job: Job) {
        self.cancel.store(false, Ordering::SeqCst);
        let _ = self.jobs.send(job);
    }

    /// Cancela la descarga en curso.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// Hay un instalador o un desinstalador en marcha.
    pub fn is_installing(&self) -> bool {
        self.installing.load(Ordering::SeqCst)
    }

    /// Consulta todas las versiones a la vez.
    pub fn check(&self, known: Vec<(AppId, Known)>) {
        let (engine, events, ctx) = (self.engine.clone(), self.events.clone(), self.ctx.clone());
        thread::spawn(move || {
            let results = thread::scope(|scope| {
                let tasks: Vec<_> =
                    known.iter().map(|(app, previous)| (*app, scope.spawn(|| engine.check(spec(*app), previous)))).collect();
                tasks
                    .into_iter()
                    .map(|(app, t)| (app, t.join().unwrap_or_else(|_| Err(Error::BadResponse("fallo interno".into())))))
                    .collect()
            });
            let _ = events.send(Event::Checked(results));
            ctx.request_repaint();
        });
    }

    /// Abre la aplicación sin esperar a lo que esté haciendo el otro hilo.
    pub fn open(&self, app: AppId) {
        let (engine, events, ctx) = (self.engine.clone(), self.events.clone(), self.ctx.clone());
        thread::spawn(move || {
            if let Err(e) = engine.open(spec(app)) {
                let _ = events.send(Event::OpenFailed(app, e));
                ctx.request_repaint();
            }
        });
    }
}

struct Run {
    engine: Arc<Engine>,
    events: Sender<Event>,
    ctx: egui::Context,
    cancel: Arc<AtomicBool>,
    installing: Arc<AtomicBool>,
}

impl Run {
    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }

    fn job(&self, job: Job) {
        let mut summary = None;
        match job {
            Job::Install { app, action, known } => {
                self.setup(app, action, known.as_ref());
            }
            Job::UpdateAll(apps) => {
                let mut done = Summary::default();
                for (app, known) in apps {
                    // Cancelar una descarga no cancela las que vienen después.
                    self.cancel.store(false, Ordering::SeqCst);
                    match self.setup(app, Action::Update, known.as_ref()) {
                        Outcome::Done => done.updated.push(app),
                        Outcome::InUse => done.in_use.push(app),
                        Outcome::Failed => done.failed.push(app),
                        Outcome::Cancelled => {}
                    }
                }
                summary = Some(done);
            }
            Job::Uninstall(app) => {
                let result = self.engine.uninstall(spec(app), &mut self.reporter(app));
                self.finish(app, Task::Uninstall, result);
            }
            Job::SelfUpdate(known) => {
                let app = AppId::AxisHub;
                let result = self.engine.self_update(known.as_ref(), &self.cancel, &mut self.reporter(app));
                let quit = matches!(result, Ok(true));
                self.finish(app, Task::SelfUpdate, result.map(|_| ()));
                if quit {
                    self.emit(Event::Quit);
                }
            }
        }
        self.emit(Event::Idle(summary));
    }

    fn setup(&self, app: AppId, action: Action, known: Option<&Release>) -> Outcome {
        let result = self.engine.install(spec(app), action, known, &self.cancel, &mut self.reporter(app));
        let outcome = match &result {
            Ok(_) => Outcome::Done,
            Err(Error::InUse(_)) => Outcome::InUse,
            Err(Error::Cancelled) => Outcome::Cancelled,
            Err(_) => Outcome::Failed,
        };
        self.finish(app, Task::Setup(action), result.map(|_| ()));
        outcome
    }

    fn finish(&self, app: AppId, action: Task, result: Result<()>) {
        self.installing.store(false, Ordering::SeqCst);
        self.emit(Event::Finished(app, action, result));
    }

    /// Avisa a la ventana del progreso, como mucho unas quince veces por segundo.
    fn reporter(&self, app: AppId) -> impl FnMut(Progress) + '_ {
        let mut last: Option<Instant> = None;
        move |progress| {
            let critical = matches!(progress, Progress::Installing { .. } | Progress::Uninstalling { .. });
            if critical {
                self.installing.store(true, Ordering::SeqCst);
            }
            let is_download = matches!(progress, Progress::Downloading { .. });
            if is_download && last.is_some_and(|t| t.elapsed() < Duration::from_millis(66)) {
                return;
            }
            if is_download {
                last = Some(Instant::now());
            }
            self.emit(Event::Progress(app, progress));
        }
    }
}

enum Outcome {
    Done,
    InUse,
    Failed,
    Cancelled,
}

pub fn everything() -> impl Iterator<Item = AppId> {
    APPS.iter().map(|a| a.id).chain([AppId::AxisHub])
}
