//! Operaciones completas: comprobar, instalar, actualizar, reparar y desinstalar.

use crate::catalog::{AppSpec, HUB};
use crate::detect::{self, Installed, Package, Scope};
use crate::download::{self, Verified};
use crate::installer::{self, Action};
use crate::logfile::Log;
use crate::net::Transport;
use crate::release::{Latest, Release, Source};
use crate::store::{Known, Paths};
use crate::system::{Launch, System};
use crate::{version, Error, Result};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Buscando la versión y comprobando que la aplicación está cerrada.
    Preparing,
    Downloading {
        done: u64,
        total: Option<u64>,
    },
    /// Desde aquí ya no se puede cancelar. `elevated`: Windows pedirá permiso.
    Installing {
        elevated: bool,
    },
    Uninstalling {
        elevated: bool,
    },
}

const POLL: Duration = Duration::from_millis(250);
/// Margen para que el registro refleje una instalación ya terminada.
const CONFIRM_INSTALL: u32 = 5 * 4;
/// Los desinstaladores siguen trabajando después de que termine el primer proceso.
const CONFIRM_UNINSTALL: u32 = 180 * 4;

pub struct Engine {
    pub system: Box<dyn System>,
    pub transport: Box<dyn Transport>,
    pub source: Source,
    pub paths: Paths,
    pub log: Log,
}

impl Engine {
    pub fn new(system: Box<dyn System>, transport: Box<dyn Transport>, paths: Paths) -> Engine {
        let log = Log::new(&paths.logs());
        Engine { system, transport, source: Source::default(), paths, log }
    }

    pub fn detect(&self, app: &AppSpec) -> Option<Installed> {
        detect::detect(&*self.system, app)
    }

    /// Consulta la última versión. Si se está publicando, conserva la que se conocía.
    pub fn check(&self, app: &AppSpec, previous: &Known) -> Result<Known> {
        let known = match self.source.latest(&*self.transport, app) {
            Ok(Latest::Ready(release)) => Known { release: Some(release), publishing: false },
            Ok(Latest::Publishing(_)) => Known { release: previous.release.clone(), publishing: true },
            Ok(Latest::None) => Known::default(),
            Err(e) => {
                self.log.write(&format!("{}: comprobación fallida: {e}", app.name));
                return Err(e);
            }
        };
        Ok(known)
    }

    /// Instala, actualiza o repara, según `action` y lo que haya instalado.
    pub fn install(
        &self,
        app: &AppSpec,
        action: Action,
        known: Option<&Release>,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Installed> {
        on_progress(Progress::Preparing);
        let result = self.latest_or_known(app, known).and_then(|r| self.install_release(app, action, &r, cancel, on_progress));
        self.record(app, &format!("{action:?}"), &result);
        result
    }

    fn latest_or_known(&self, app: &AppSpec, known: Option<&Release>) -> Result<Release> {
        match self.source.latest(&*self.transport, app)? {
            Latest::Ready(release) => Ok(release),
            // El hash se vuelve a pedir: nunca se confía en el guardado en disco.
            Latest::Publishing(_) => self.source.by_tag(&*self.transport, app, &known.ok_or(Error::Publishing)?.tag),
            Latest::None => Err(Error::NoRelease),
        }
    }

    /// Instala una versión concreta. Nunca baja de versión.
    pub fn install_release(
        &self,
        app: &AppSpec,
        action: Action,
        release: &Release,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Installed> {
        let installed = self.detect(app);
        if let Some(installed) = &installed {
            self.ensure_replaceable(installed, release)?;
            let current = installed.version.as_ref().is_some_and(|v| !version::is_newer(&release.version, v));
            if action == Action::Update && current && !installed.broken {
                return Ok(installed.clone());
            }
        }
        let setup = self.download(app, release, cancel, on_progress)?;

        // La descarga puede haber durado minutos: se vuelve a mirar todo justo antes de ejecutar.
        let installed = self.detect(app);
        let (action, scope) = match &installed {
            None => (Action::Install, Scope::User),
            Some(i) => {
                self.ensure_replaceable(i, release)?;
                (if action == Action::Repair || i.broken { Action::Repair } else { Action::Update }, i.scope)
            }
        };
        let elevated = scope == Scope::Machine;
        on_progress(Progress::Installing { elevated });
        let args = installer::setup_args(app.installer, action, scope);
        let code = self.system.run(&Launch { exe: setup.path().to_path_buf(), args, elevated })?;
        drop(setup);
        if code != 0 {
            if let Some(i) = &installed {
                self.ensure_closed(&i.dir)?;
            }
            return Err(Error::InstallerFailed(code));
        }
        self.confirm_install(app, release)
    }

    fn ensure_replaceable(&self, installed: &Installed, release: &Release) -> Result<()> {
        if installed.package == Package::Msi {
            return Err(Error::ManagedByMsi);
        }
        if let Some(v) = installed.version.as_ref().filter(|v| version::is_newer(v, &release.version)) {
            return Err(Error::Downgrade { installed: v.to_string(), published: release.version.to_string() });
        }
        self.ensure_closed(&installed.dir)
    }

    /// Imprescindible: en modo silencioso los instaladores cierran la aplicación sin preguntar.
    fn ensure_closed(&self, dir: &Path) -> Result<()> {
        let mut running = self.system.running_in(dir)?;
        running.sort();
        running.dedup();
        if running.is_empty() {
            Ok(())
        } else {
            Err(Error::InUse(running))
        }
    }

    fn download(
        &self,
        app: &AppSpec,
        release: &Release,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Verified> {
        let url = self.source.asset_url(app, &release.tag, &app.setup_name());
        let target = self.paths.downloads().join(app.setup_name());
        download::download(&*self.transport, &url, &release.sha256, &target, cancel, &mut |done, total| {
            on_progress(Progress::Downloading { done, total })
        })
    }

    fn confirm_install(&self, app: &AppSpec, release: &Release) -> Result<Installed> {
        let mut last = None;
        for _ in 0..CONFIRM_INSTALL {
            last = self.detect(app);
            if let Some(i) = &last {
                if !i.broken && i.version.as_ref().is_some_and(|v| !version::is_newer(&release.version, v)) {
                    return Ok(i.clone());
                }
            }
            self.system.sleep(POLL);
        }
        let found = last.and_then(|i| i.version).map_or("ninguna".to_string(), |v| v.to_string());
        Err(Error::VersionUnchanged { expected: release.version.to_string(), found })
    }

    /// Desinstala la aplicación. Los datos y proyectos del usuario no se tocan.
    pub fn uninstall(&self, app: &AppSpec, on_progress: &mut dyn FnMut(Progress)) -> Result<()> {
        let result = self.uninstall_inner(app, on_progress);
        self.record(app, "Uninstall", &result);
        result
    }

    fn uninstall_inner(&self, app: &AppSpec, on_progress: &mut dyn FnMut(Progress)) -> Result<()> {
        on_progress(Progress::Preparing);
        let installed = self.detect(app).ok_or(Error::NotInstalled)?;
        if installed.package == Package::Msi {
            return Err(Error::ManagedByMsi);
        }
        let exe = installed.uninstaller.clone().unwrap_or_default();
        if !detect::uninstaller_is_valid(&installed) || !self.system.is_file(&exe) {
            return Err(Error::BadUninstaller(exe.display().to_string()));
        }
        self.ensure_closed(&installed.dir)?;
        let elevated = installed.scope == Scope::Machine;
        on_progress(Progress::Uninstalling { elevated });
        let code = self.system.run(&Launch { exe, args: installer::uninstall_args(&installed), elevated })?;
        if code != 0 {
            return Err(Error::InstallerFailed(code));
        }
        for _ in 0..CONFIRM_UNINSTALL {
            // Podría quedar otra copia (por ejemplo, un MSI): solo importa la que se ha quitado.
            let same = |i: Installed| i.dir == installed.dir && i.scope == installed.scope && i.package == installed.package;
            if !self.detect(app).is_some_and(same) && !self.system.is_file(&installed.exe) {
                return Ok(());
            }
            self.system.sleep(POLL);
        }
        Err(Error::UninstallNotConfirmed)
    }

    /// Descarga la versión nueva de AxisHub y lanza su instalador, que espera a que
    /// este programa se cierre. Si devuelve `Ok(true)`, hay que cerrar ya.
    pub fn self_update(
        &self,
        known: Option<&Release>,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<bool> {
        on_progress(Progress::Preparing);
        let result = (|| {
            let release = self.latest_or_known(&HUB, known)?;
            let current = version::parse(crate::VERSION);
            if current.is_some_and(|v| !version::is_newer(&release.version, &v)) {
                return Ok(false);
            }
            let setup = self.download(&HUB, &release, cancel, on_progress)?;
            on_progress(Progress::Installing { elevated: false });
            self.paths.set_pending_update(&release.version.to_string())?;
            let launch = Launch { exe: setup.path().to_path_buf(), args: installer::self_update_args(), elevated: false };
            if let Err(e) = self.system.spawn(&launch) {
                self.paths.take_pending_update();
                return Err(e);
            }
            setup.keep();
            Ok(true)
        })();
        self.record(&HUB, "SelfUpdate", &result);
        result
    }

    /// Al arrancar: ¿salió bien la autoactualización que estaba pendiente?
    /// Devuelve la versión a la que no se pudo llegar.
    pub fn finish_self_update(&self) -> Option<String> {
        let wanted = self.paths.take_pending_update()?;
        let failed = match (version::parse(&wanted), version::parse(crate::VERSION)) {
            (Some(wanted), Some(current)) => version::is_newer(&wanted, &current),
            _ => false,
        };
        if failed {
            self.log.write(&format!("AxisHub: la actualización a {wanted} no se completó"));
        }
        failed.then_some(wanted)
    }

    pub fn open(&self, app: &AppSpec) -> Result<()> {
        let result = match self.detect(app) {
            Some(i) if !i.broken => self.system.spawn(&Launch { exe: i.exe, args: Vec::new(), elevated: false }),
            _ => Err(Error::NotInstalled),
        };
        if let Err(e) = &result {
            self.log.write(&format!("{}: no se ha podido abrir: {e}", app.name));
        }
        result
    }

    fn record<T>(&self, app: &AppSpec, what: &str, result: &Result<T>) {
        match result {
            Ok(_) => self.log.write(&format!("{}: {what}: correcto", app.name)),
            Err(e) => self.log.write(&format!("{}: {what}: {e}", app.name)),
        }
    }
}

/// Versión nueva que se puede instalar encima de lo que hay, si la hay.
pub fn update_for<'a>(installed: &Installed, known: &'a Known) -> Option<&'a Release> {
    if installed.package == Package::Msi {
        return None;
    }
    let release = known.release.as_ref()?;
    version::is_newer(&release.version, installed.version.as_ref()?).then_some(release)
}
