//! Operaciones completas contra un Windows y un GitHub simulados.

use axishub_core::catalog::{spec, AppId, AppSpec, HUB, PUBLISHER};
use axishub_core::detect::{Package, Scope};
use axishub_core::engine::{update_for, Engine, Progress};
use axishub_core::installer::Action;
use axishub_core::net::{Method, Response, Transport, Url};
use axishub_core::release::Release;
use axishub_core::store::{Known, Paths};
use axishub_core::system::{Hive, Launch, System, UninstallEntry};
use axishub_core::{Error, Result};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type OnRun = Box<dyn FnMut(&mut Machine, &Launch) -> Result<u32> + Send>;

#[derive(Default)]
struct Machine {
    entries: BTreeMap<(Hive, String), UninstallEntry>,
    msi: Vec<(Hive, UninstallEntry)>,
    files: HashSet<String>,
    running: Vec<(String, String)>,
    launches: Vec<Launch>,
    on_run: Option<OnRun>,
}

#[derive(Clone, Default)]
struct FakeSystem(Arc<Mutex<Machine>>);

fn text(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl System for FakeSystem {
    fn uninstall_entry(&self, hive: Hive, key: &str) -> Option<UninstallEntry> {
        self.0.lock().unwrap().entries.get(&(hive, key.to_string())).cloned()
    }
    fn msi_entries(&self, hive: Hive) -> Vec<UninstallEntry> {
        self.0.lock().unwrap().msi.iter().filter(|(h, _)| *h == hive).map(|(_, e)| e.clone()).collect()
    }
    fn is_file(&self, path: &Path) -> bool {
        self.0.lock().unwrap().files.contains(&text(path))
    }
    fn running_in(&self, dir: &Path) -> Result<Vec<String>> {
        let m = self.0.lock().unwrap();
        Ok(m.running.iter().filter(|(d, _)| *d == text(dir)).map(|(_, n)| n.clone()).collect())
    }
    fn run(&self, launch: &Launch) -> Result<u32> {
        let mut m = self.0.lock().unwrap();
        m.launches.push(launch.clone());
        let Some(mut f) = m.on_run.take() else { return Ok(0) };
        let result = f(&mut m, launch);
        m.on_run = Some(f);
        result
    }
    fn spawn(&self, launch: &Launch) -> Result<()> {
        self.run(launch).map(|_| ())
    }
    fn program_files(&self) -> Option<PathBuf> {
        Some(r"C:\Program Files".into())
    }
    fn sleep(&self, _: Duration) {}
}

/// Estado, destino de la redirección y cuerpo.
type Page = (u16, Option<String>, Vec<u8>);

/// GitHub simulado: páginas por ruta.
#[derive(Clone, Default)]
struct FakeWeb {
    pages: Arc<Mutex<BTreeMap<String, Page>>>,
    offline: Arc<AtomicBool>,
    /// Bytes que se pierden al final de cada descarga.
    cut: Arc<Mutex<usize>>,
    head_fails: Arc<AtomicBool>,
}

impl Transport for FakeWeb {
    fn request(&self, method: Method, url: &Url) -> Result<Response> {
        if self.offline.load(Ordering::Relaxed) {
            return Err(Error::Offline("prueba".into()));
        }
        if method == Method::Head && self.head_fails.load(Ordering::Relaxed) {
            return Err(Error::Offline("prueba".into()));
        }
        let page = self.pages.lock().unwrap().get(&url.path).cloned();
        let (status, location, body) = page.unwrap_or((404, None, Vec::new()));
        let content_length = Some(body.len() as u64);
        let sent = body.len() - (*self.cut.lock().unwrap()).min(body.len());
        Ok(Response { status, location, content_length, body: Box::new(Cursor::new(body[..sent].to_vec())) })
    }
}

fn sha(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

impl FakeWeb {
    fn put(&self, path: String, page: Page) {
        self.pages.lock().unwrap().insert(path, page);
    }
    fn latest(&self, app: &AppSpec, tag: &str) {
        let target = format!("https://github.com/{}/releases/download/{tag}/SHA256SUMS.txt", app.repo);
        self.put(format!("/{}/releases/latest/download/SHA256SUMS.txt", app.repo), (302, Some(target), Vec::new()));
    }
    fn files(&self, app: &AppSpec, tag: &str, sums: &str, setup: &[u8]) {
        let base = format!("/{}/releases/download/{tag}", app.repo);
        self.put(format!("{base}/SHA256SUMS.txt"), (200, None, sums.into()));
        self.put(format!("{base}/{}", app.setup_name()), (200, None, setup.into()));
    }
    fn publish(&self, app: &AppSpec, tag: &str) {
        let setup = format!("instalador {} {tag}", app.name).into_bytes();
        self.latest(app, tag);
        self.files(app, tag, &format!("{}  otro.zip\r\n{}  {}\r\n", sha(b"x"), sha(&setup), app.setup_name()), &setup);
    }
}

struct World {
    engine: Engine,
    system: FakeSystem,
    web: FakeWeb,
    _dir: tempfile::TempDir,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let (system, web) = (FakeSystem::default(), FakeWeb::default());
    let engine = Engine::new(Box::new(system.clone()), Box::new(web.clone()), Paths::new(dir.path().to_path_buf()));
    World { engine, system, web, _dir: dir }
}

const USER_DIR: &str = r"C:\Users\Ana\AppData\Local";

fn put_app(m: &mut Machine, app: &AppSpec, hive: Hive, version: &str) {
    let base = if hive == Hive::User { USER_DIR } else { r"C:\Program Files" };
    let dir = format!(r"{base}\{}", app.name);
    let tauri = app.id <= AppId::FlowAxis;
    let uninstaller = format!(r"{dir}\{}", if tauri { "uninstall.exe" } else { "unins000.exe" });
    m.files.insert(format!(r"{dir}\{}", app.main_exe).to_lowercase());
    m.files.insert(uninstaller.to_lowercase());
    let entry = UninstallEntry {
        display_name: Some(app.name.into()),
        display_version: Some(version.into()),
        publisher: Some(PUBLISHER.into()),
        install_location: Some(if tauri { format!("\"{dir}\"") } else { format!(r"{dir}\") }),
        main_binary_name: tauri.then(|| app.main_exe.into()),
        uninstall_string: Some(format!("\"{uninstaller}\"")),
        ..Default::default()
    };
    m.entries.insert((hive, app.uninstall_key.into()), entry);
}

impl World {
    fn installed(&self, app: &AppSpec, hive: Hive, version: &str) {
        put_app(&mut self.system.0.lock().unwrap(), app, hive, version);
    }
    /// Un instalador que funciona y deja esa versión.
    fn setup_installs(&self, app: &'static AppSpec, hive: Hive, version: &'static str) {
        self.on_run(move |m, _| {
            put_app(m, app, hive, version);
            Ok(0)
        });
    }
    fn on_run(&self, f: impl FnMut(&mut Machine, &Launch) -> Result<u32> + Send + 'static) {
        self.system.0.lock().unwrap().on_run = Some(Box::new(f));
    }
    fn run(&self, app: &AppSpec, action: Action) -> Result<axishub_core::detect::Installed> {
        self.engine.install(app, action, None, &AtomicBool::new(false), &mut |_| {})
    }
    fn launches(&self) -> Vec<Launch> {
        self.system.0.lock().unwrap().launches.clone()
    }
    fn downloads_left(&self) -> usize {
        std::fs::read_dir(self.engine.paths.downloads()).map_or(0, |d| d.count())
    }
}

fn args(launch: &Launch) -> String {
    launch.args.join(" ")
}

#[test]
fn installs_and_cleans_up() {
    for id in [AppId::FlowAxis, AppId::MathAxis] {
        let (w, app) = (world(), spec(id));
        w.web.publish(app, "v0.2.0");
        w.setup_installs(app, Hive::User, "0.2.0");
        let mut seen = Vec::new();
        let done = w.engine.install(app, Action::Install, None, &AtomicBool::new(false), &mut |p| seen.push(p)).unwrap();
        assert_eq!(done.version.unwrap().to_string(), "0.2.0");
        assert_eq!(done.scope, Scope::User);
        let launches = w.launches();
        assert_eq!(launches.len(), 1);
        assert!(!launches[0].elevated);
        assert!(launches[0].exe.ends_with(app.setup_name()));
        assert_eq!(args(&launches[0]).contains("/CURRENTUSER"), id == AppId::MathAxis);
        assert_eq!(w.downloads_left(), 0);
        assert_eq!(seen[0], Progress::Preparing);
        assert!(matches!(seen[1], Progress::Downloading { done: 0, total: Some(_) }));
        assert_eq!(*seen.last().unwrap(), Progress::Installing { elevated: false });
    }
}

#[test]
fn updates_with_the_right_arguments() {
    let (w, app) = (world(), spec(AppId::BackAxis));
    w.installed(app, Hive::User, "0.9.0");
    w.web.publish(app, "v0.10.0");
    w.setup_installs(app, Hive::User, "0.10.0");
    w.run(app, Action::Update).unwrap();
    assert_eq!(args(&w.launches()[0]), "/S /UPDATE");

    let (w, app) = (world(), spec(AppId::GraphAxis));
    w.installed(app, Hive::Machine64, "0.1.0");
    w.web.publish(app, "v0.2.0");
    w.setup_installs(app, Hive::Machine64, "0.2.0");
    let done = w.run(app, Action::Update).unwrap();
    assert_eq!(done.scope, Scope::Machine);
    assert!(w.launches()[0].elevated);
    assert!(args(&w.launches()[0]).ends_with("/NOCLOSEAPPLICATIONS /ALLUSERS"));
}

#[test]
fn wrong_hash_never_runs() {
    let (w, app) = (world(), spec(AppId::StatAxis));
    w.web.publish(app, "v1.0.0");
    w.web.put(format!("/{}/releases/download/v1.0.0/{}", app.repo, app.setup_name()), (200, None, b"otra cosa".to_vec()));
    assert!(matches!(w.run(app, Action::Install), Err(Error::HashMismatch { .. })));
    assert!(w.launches().is_empty());
    assert_eq!(w.downloads_left(), 0);
}

#[test]
fn cut_download_is_a_network_error() {
    let (w, app) = (world(), spec(AppId::StatAxis));
    w.web.publish(app, "v1.0.0");
    *w.web.cut.lock().unwrap() = 3;
    let release = Release { tag: "v1.0.0".into(), version: "1.0.0".parse().unwrap(), sha256: sha(b"instalador StatAxis v1.0.0") };
    let result = w.engine.install_release(app, Action::Install, &release, &AtomicBool::new(false), &mut |_| {});
    assert!(matches!(result, Err(Error::Offline(_))), "{result:?}");
    assert_eq!(w.downloads_left(), 0);
}

#[test]
fn refuses_while_the_app_is_open() {
    for id in [AppId::BackAxis, AppId::GraphAxis] {
        let (w, app) = (world(), spec(id));
        w.installed(app, Hive::User, "0.1.0");
        w.web.publish(app, "v0.2.0");
        let dir = format!(r"{USER_DIR}\{}", app.name).to_lowercase();
        w.system.0.lock().unwrap().running = vec![(dir.clone(), "mcp.exe".into()), (dir, "mcp.exe".into())];
        match w.run(app, Action::Update) {
            Err(Error::InUse(names)) => assert_eq!(names, ["mcp.exe"]),
            other => panic!("{other:?}"),
        }
        assert!(matches!(w.engine.uninstall(app, &mut |_| {}), Err(Error::InUse(_))));
        assert!(w.launches().is_empty());
    }
}

#[test]
fn refuses_if_the_app_is_opened_during_the_download() {
    let (w, app) = (world(), spec(AppId::MathAxis));
    w.installed(app, Hive::User, "0.1.0");
    w.web.publish(app, "v0.2.0");
    let system = w.system.clone();
    let result = w.engine.install(app, Action::Update, None, &AtomicBool::new(false), &mut |p| {
        if matches!(p, Progress::Downloading { .. }) {
            let dir = format!(r"{USER_DIR}\MathAxis").to_lowercase();
            system.0.lock().unwrap().running = vec![(dir, "MathAxis.exe".into())];
        }
    });
    assert!(matches!(result, Err(Error::InUse(_))));
    assert!(w.launches().is_empty());
    assert_eq!(w.downloads_left(), 0);
}

#[test]
fn never_downgrades() {
    let (w, app) = (world(), spec(AppId::FlowAxis));
    w.installed(app, Hive::User, "0.3.0");
    w.web.publish(app, "v0.2.0");
    for action in [Action::Install, Action::Update, Action::Repair] {
        assert!(matches!(w.run(app, action), Err(Error::Downgrade { .. })));
    }
    assert!(w.launches().is_empty());
}

#[test]
fn update_when_already_current_does_nothing() {
    let (w, app) = (world(), spec(AppId::FlowAxis));
    w.installed(app, Hive::User, "0.2.0");
    w.web.publish(app, "v0.2.0");
    w.run(app, Action::Update).unwrap();
    assert!(w.launches().is_empty());
}

#[test]
fn repairs_a_missing_executable() {
    let (w, app) = (world(), spec(AppId::GraphAxis));
    w.installed(app, Hive::User, "0.2.0");
    w.system.0.lock().unwrap().files.clear();
    assert!(w.engine.detect(app).unwrap().broken);
    assert!(matches!(w.engine.open(app), Err(Error::NotInstalled)));
    w.web.publish(app, "v0.2.0");
    w.setup_installs(app, Hive::User, "0.2.0");
    assert!(!w.run(app, Action::Repair).unwrap().broken);
}

#[test]
fn installer_failures_are_reported() {
    let (w, app) = (world(), spec(AppId::MathAxis));
    w.installed(app, Hive::User, "0.1.0");
    w.web.publish(app, "v0.2.0");
    w.on_run(|_, _| Ok(5));
    assert!(matches!(w.run(app, Action::Update), Err(Error::InstallerFailed(5))));
    w.on_run(|_, _| Ok(0));
    match w.run(app, Action::Update) {
        Err(Error::VersionUnchanged { expected, found }) => assert_eq!((&*expected, &*found), ("0.2.0", "0.1.0")),
        other => panic!("{other:?}"),
    }
    w.on_run(|_, _| Err(Error::ElevationDenied));
    assert!(matches!(w.run(app, Action::Update), Err(Error::ElevationDenied)));
    assert_eq!(w.downloads_left(), 0);
    let log = std::fs::read_to_string(w.engine.log.path()).unwrap();
    assert!(log.contains("MathAxis: Update: el instalador terminó con el código 5"));
}

#[test]
fn cancelling_leaves_nothing() {
    let (w, app) = (world(), spec(AppId::FlowAxis));
    w.web.publish(app, "v0.2.0");
    let cancel = AtomicBool::new(true);
    let result = w.engine.install(app, Action::Install, None, &cancel, &mut |_| {});
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(w.downloads_left(), 0);
    assert!(w.launches().is_empty());
}

#[test]
fn size_is_optional() {
    let (w, app) = (world(), spec(AppId::FlowAxis));
    w.web.publish(app, "v0.2.0");
    w.web.head_fails.store(true, Ordering::Relaxed);
    w.setup_installs(app, Hive::User, "0.2.0");
    let mut totals = Vec::new();
    w.engine
        .install(app, Action::Install, None, &AtomicBool::new(false), &mut |p| {
            if let Progress::Downloading { total, .. } = p {
                totals.push(total);
            }
        })
        .unwrap();
    assert!(totals.iter().all(Option::is_none));
}

#[test]
fn publishing_keeps_the_last_known_version() {
    let (w, app) = (world(), spec(AppId::GraphAxis));
    w.web.publish(app, "v0.2.0");
    let known = w.engine.check(app, &Known::default()).unwrap();
    assert_eq!(known.release.as_ref().unwrap().version.to_string(), "0.2.0");
    assert!(!known.publishing);

    // La 0.3.0 existe, pero sin archivos.
    w.web.latest(app, "v0.3.0");
    let next = w.engine.check(app, &known).unwrap();
    assert!(next.publishing);
    assert_eq!(next.release, known.release);
    // Y mientras tanto se puede instalar la conocida.
    w.setup_installs(app, Hive::User, "0.2.0");
    let no = AtomicBool::new(false);
    assert!(matches!(w.run(app, Action::Install), Err(Error::Publishing)));
    w.engine.install(app, Action::Install, next.release.as_ref(), &no, &mut |_| {}).unwrap();

    // Con el archivo de hashes subido, pero sin el instalador en la lista.
    w.web.files(app, "v0.3.0", &format!("{}  otro.zip\n", sha(b"x")), b"");
    assert!(w.engine.check(app, &known).unwrap().publishing);
    w.web.publish(app, "v0.3.0");
    let last = w.engine.check(app, &next).unwrap();
    assert_eq!((last.publishing, last.release.unwrap().tag.as_str()), (false, "v0.3.0"));
}

#[test]
fn renamed_repository_and_missing_releases() {
    let (w, app) = (world(), spec(AppId::MathAxis));
    assert_eq!(w.engine.check(app, &Known::default()).unwrap(), Known::default());
    w.web.publish(app, "v0.2.0");
    // GitHub redirige primero al nombre nuevo, todavía sin etiqueta.
    let old = format!("/{}/releases/latest/download/SHA256SUMS.txt", app.repo);
    let page = w.web.pages.lock().unwrap().remove(&old).unwrap();
    w.web.put("/miguelserrac/Nuevo/releases/latest/download/SHA256SUMS.txt".into(), page);
    let hop = "https://github.com/miguelserrac/Nuevo/releases/latest/download/SHA256SUMS.txt";
    w.web.put(old, (301, Some(hop.into()), Vec::new()));
    assert_eq!(w.engine.check(app, &Known::default()).unwrap().release.unwrap().tag, "v0.2.0");
}

#[test]
fn foreign_redirects_are_refused() {
    let (w, app) = (world(), spec(AppId::MathAxis));
    let url = format!("/{}/releases/latest/download/SHA256SUMS.txt", app.repo);
    w.web.put(url, (302, Some("https://example.com/releases/download/v9.9.9/SHA256SUMS.txt".into()), Vec::new()));
    assert!(matches!(w.engine.check(app, &Known::default()), Err(Error::ForbiddenUrl(_))));
}

#[test]
fn offline_still_opens_what_is_installed() {
    let (w, app) = (world(), spec(AppId::FlowAxis));
    w.installed(app, Hive::User, "0.2.0");
    w.web.offline.store(true, Ordering::Relaxed);
    assert!(matches!(w.engine.check(app, &Known::default()), Err(Error::Offline(_))));
    w.engine.open(app).unwrap();
    assert_eq!(w.launches()[0].exe.to_string_lossy(), r"C:\Users\Ana\AppData\Local\FlowAxis\flowaxis.exe");
}

#[test]
fn uninstalls_and_waits_for_the_registry() {
    for id in [AppId::StatAxis, AppId::GraphAxis] {
        let (w, app) = (world(), spec(id));
        w.installed(app, Hive::User, "0.2.0");
        w.on_run(|m, _| {
            m.entries.clear();
            m.files.clear();
            Ok(0)
        });
        w.engine.uninstall(app, &mut |_| {}).unwrap();
        let expected = if id == AppId::StatAxis { "/S" } else { "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART" };
        assert_eq!(args(&w.launches()[0]), expected);

        w.installed(app, Hive::User, "0.2.0");
        w.on_run(|_, _| Ok(0));
        assert!(matches!(w.engine.uninstall(app, &mut |_| {}), Err(Error::UninstallNotConfirmed)));
        w.system.0.lock().unwrap().entries.clear();
        assert!(matches!(w.engine.uninstall(app, &mut |_| {}), Err(Error::NotInstalled)));
    }
}

#[test]
fn strange_uninstallers_are_not_run() {
    let (w, app) = (world(), spec(AppId::GraphAxis));
    for bad in [r"C:\Windows\System32\cmd.exe", r"C:\Users\Ana\AppData\Local\GraphAxis\otro.exe", r"C:\Otra\unins000.exe"] {
        w.installed(app, Hive::User, "0.2.0");
        let mut m = w.system.0.lock().unwrap();
        m.files.insert(bad.to_lowercase());
        m.entries.values_mut().next().unwrap().uninstall_string = Some(format!("\"{bad}\""));
        drop(m);
        assert!(matches!(w.engine.uninstall(app, &mut |_| {}), Err(Error::BadUninstaller(_))), "{bad}");
    }
    assert!(w.launches().is_empty());
}

#[test]
fn msi_is_shown_but_not_managed() {
    let (w, app) = (world(), spec(AppId::BackAxis));
    let entry = |publisher: &str| UninstallEntry {
        display_name: Some("BackAxis".into()),
        display_version: Some("0.8.0".into()),
        publisher: Some(publisher.into()),
        windows_installer: true,
        ..Default::default()
    };
    w.system.0.lock().unwrap().msi.push((Hive::Machine64, entry("Otra empresa")));
    assert!(w.engine.detect(app).is_none());
    {
        let mut m = w.system.0.lock().unwrap();
        m.msi.push((Hive::Machine32, entry(PUBLISHER)));
        m.files.insert(r"c:\program files\backaxis\backaxis.exe".into());
    }
    let found = w.engine.detect(app).unwrap();
    assert_eq!((found.package, found.broken), (Package::Msi, false));
    w.web.publish(app, "v0.9.0");
    let known = w.engine.check(app, &Known::default()).unwrap();
    assert!(update_for(&found, &known).is_none());
    assert!(matches!(w.run(app, Action::Update), Err(Error::ManagedByMsi)));
    assert!(matches!(w.engine.uninstall(app, &mut |_| {}), Err(Error::ManagedByMsi)));
    w.engine.open(app).unwrap();

    // Una instalación normal que funcione tiene preferencia.
    w.installed(app, Hive::User, "0.9.0");
    assert_eq!(w.engine.detect(app).unwrap().package, Package::TauriNsis);
}

#[test]
fn a_working_copy_wins_over_a_broken_one() {
    let (w, app) = (world(), spec(AppId::MathAxis));
    w.installed(app, Hive::User, "0.2.0");
    w.system.0.lock().unwrap().files.clear();
    w.installed(app, Hive::Machine64, "0.1.0");
    let found = w.engine.detect(app).unwrap();
    assert_eq!((found.scope, found.broken), (Scope::Machine, false));
}

#[test]
fn self_update_launches_and_remembers() {
    let w = world();
    let no = AtomicBool::new(false);
    w.web.publish(&HUB, &format!("v{}", axishub_core::VERSION));
    assert!(!w.engine.self_update(None, &no, &mut |_| {}).unwrap());
    assert!(w.launches().is_empty());

    w.web.publish(&HUB, "v99.0.0");
    assert!(w.engine.self_update(None, &no, &mut |_| {}).unwrap());
    assert!(args(&w.launches()[0]).ends_with("/RELAUNCH=1"));
    assert_eq!(w.downloads_left(), 1, "el instalador lanzado no se puede borrar todavía");

    // Al volver a arrancar con la versión antigua se avisa una sola vez.
    assert_eq!(w.engine.finish_self_update().as_deref(), Some("99.0.0"));
    assert_eq!(w.engine.finish_self_update(), None);
    assert!(w.engine.paths.clean_downloads());
    assert_eq!(w.downloads_left(), 0);
}
