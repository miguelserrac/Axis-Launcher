//! Prueba de verdad con una aplicación: descarga, instala, actualiza y desinstala.
//!
//! Modifica el equipo, así que solo se ejecuta a propósito (`--ignored`), en GitHub Actions.
//! `AXISHUB_APP` es la aplicación y `AXISHUB_FROM` la etiqueta de una versión anterior.

#![cfg(windows)]

use axishub_core::catalog::{AppSpec, InstallerKind, APPS};
use axishub_core::detect::{Package, Scope};
use axishub_core::engine::{update_for, Engine};
use axishub_core::installer::Action;
use axishub_core::release::Release;
use axishub_core::store::{Known, Paths};
use axishub_core::windows::{WinHttp, WindowsSystem};
use axishub_core::{version, Error};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::thread::sleep;
use std::time::Duration;

static NO: AtomicBool = AtomicBool::new(false);

struct Test {
    engine: Engine,
    app: &'static AppSpec,
    from: Release,
    latest: Known,
    _data: tempfile::TempDir,
}

fn start() -> Test {
    static ALL: [AppSpec; 5] = APPS;
    let name = std::env::var("AXISHUB_APP").expect("AXISHUB_APP");
    let app = ALL.iter().find(|a| a.name == name).expect("aplicación del catálogo");
    let data = tempfile::tempdir().unwrap();
    let engine = Engine::new(Box::new(WindowsSystem), Box::new(WinHttp::new().unwrap()), Paths::new(data.path().to_path_buf()));
    let from = std::env::var("AXISHUB_FROM").expect("AXISHUB_FROM");
    let from = engine.source.by_tag(&*engine.transport, app, &from).unwrap();
    let latest = engine.check(app, &Known::default()).unwrap();
    println!("{name}: de {} a {:?}", from.tag, latest.release.as_ref().map(|r| &r.tag));
    Test { engine, app, from, latest, _data: data }
}

impl Test {
    fn installed_version(&self) -> String {
        self.engine.detect(self.app).and_then(|i| i.version).map_or("ninguna".into(), |v| v.to_string())
    }

    fn install(&self, action: Action) -> axishub_core::Result<axishub_core::detect::Installed> {
        self.engine.install(self.app, action, None, &NO, &mut |_| {})
    }

    fn install_old(&self) {
        let done = self.engine.install_release(self.app, Action::Install, &self.from, &NO, &mut |_| {}).unwrap();
        assert_eq!(done.version.as_ref(), Some(&self.from.version));
        assert!(!done.broken);
        println!("instalada {:?}", done);
    }

    fn uninstall(&self) {
        let dir = self.engine.detect(self.app).unwrap().dir;
        self.engine.uninstall(self.app, &mut |_| {}).unwrap();
        assert!(self.engine.detect(self.app).is_none());
        assert!(!dir.join(self.app.main_exe).exists());
        println!("desinstalada");
    }

    fn latest(&self) -> &Release {
        self.latest.release.as_ref().unwrap()
    }

    fn wait_running(&self, dir: &std::path::Path, wanted: bool) -> bool {
        for _ in 0..60 {
            if self.engine.system.running_in(dir).unwrap().is_empty() != wanted {
                return true;
            }
            sleep(Duration::from_millis(250));
        }
        false
    }
}

/// Un proceso abierto por la prueba, que es quien lo cierra.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn assert_in_use<T: std::fmt::Debug>(result: axishub_core::Result<T>) {
    match result {
        Err(Error::InUse(names)) => println!("en uso: {names:?}"),
        other => panic!("tenía que estar en uso: {other:?}"),
    }
}

#[test]
#[ignore = "instala programas de verdad"]
fn full_cycle() {
    let t = start();
    assert!(t.engine.detect(t.app).is_none(), "el equipo tiene que estar limpio");

    // Un hash que no coincide: no se instala nada.
    let forged = Release { sha256: "0".repeat(64), ..t.latest().clone() };
    let result = t.engine.install_release(t.app, Action::Install, &forged, &NO, &mut |_| {});
    assert!(matches!(result, Err(Error::HashMismatch { .. })), "{result:?}");
    assert!(t.engine.detect(t.app).is_none());

    t.install_old();
    let installed = t.engine.detect(t.app).unwrap();
    assert_eq!(installed.scope, Scope::User);
    assert!(update_for(&installed, &t.latest).is_some());

    // Un archivo ajeno en la carpeta de datos del usuario tiene que sobrevivir a todo.
    let data = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join(t.app.name);
    std::fs::create_dir_all(&data).unwrap();
    let project = data.join("proyecto-de-prueba.txt");
    std::fs::write(&project, "no borrar").unwrap();

    // Con el servidor MCP abierto no se actualiza ni se desinstala, y el MCP sigue vivo.
    let mcp = t.app.mcp.unwrap();
    let mcp_exe = installed.dir.join(mcp.exe);
    assert!(mcp_exe.is_file(), "falta {}", mcp_exe.display());
    let child = Command::new(&mcp_exe).args(mcp.args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let mut server = Running(child.unwrap());
    sleep(Duration::from_secs(2));
    match server.0.try_wait().unwrap() {
        None => {
            assert_in_use(t.install(Action::Update));
            assert_in_use(t.engine.uninstall(t.app, &mut |_| {}));
            assert!(server.0.try_wait().unwrap().is_none(), "AxisHub no puede cerrar el MCP");
            assert_eq!(t.installed_version(), t.from.version.to_string());
            println!("MCP: comprobado");
        }
        Some(code) => println!("MCP: SIN COMPROBAR, terminó solo con {code}"),
    }
    drop(server);
    assert!(t.wait_running(&installed.dir, false));

    // Lo mismo con la ventana abierta.
    let window = Running(Command::new(&installed.exe).spawn().unwrap());
    if t.wait_running(&installed.dir, true) {
        sleep(Duration::from_secs(3));
        let mut window = window;
        if window.0.try_wait().unwrap().is_none() {
            assert_in_use(t.install(Action::Update));
            assert!(window.0.try_wait().unwrap().is_none(), "AxisHub no puede cerrar la aplicación");
            println!("ventana: comprobado");
        } else {
            println!("ventana: SIN COMPROBAR, la aplicación no se mantuvo abierta");
        }
        drop(window);
    }
    // La aplicación puede haber abierto otros procesos de su carpeta, como el motor.
    for name in t.engine.system.running_in(&installed.dir).unwrap() {
        let _ = Command::new("taskkill").args(["/F", "/IM", &name]).status();
    }
    assert!(t.wait_running(&installed.dir, false));

    let updated = t.install(Action::Update).unwrap();
    assert_eq!(updated.version.as_ref(), Some(&t.latest().version));
    assert_eq!(updated.dir, installed.dir);
    println!("actualizada a {}", t.installed_version());

    // El ejecutable desaparece: se detecta y se repara.
    std::fs::remove_file(&updated.exe).unwrap();
    assert!(t.engine.detect(t.app).unwrap().broken);
    assert!(!t.install(Action::Repair).unwrap().broken);
    println!("reparada");

    // Nunca se baja de versión.
    let result = t.engine.install_release(t.app, Action::Repair, &t.from, &NO, &mut |_| {});
    assert!(matches!(result, Err(Error::Downgrade { .. })), "{result:?}");

    t.uninstall();
    // Instalación normal, desde cero.
    assert_eq!(t.install(Action::Install).unwrap().version.as_ref(), Some(&t.latest().version));
    t.uninstall();
    assert_eq!(std::fs::read_to_string(&project).unwrap(), "no borrar");
    assert_eq!(std::fs::read_dir(t.engine.paths.downloads()).unwrap().count(), 0, "quedan descargas sin borrar");
}

/// Instalación para todo el equipo hecha a mano, como la haría quien use el asistente.
#[test]
#[ignore = "instala programas de verdad"]
fn machine_wide() {
    let t = start();
    if t.app.installer != InstallerKind::Inno {
        return;
    }
    let url = t.engine.source.asset_url(t.app, &t.from.tag, &t.app.setup_name());
    let target = t.engine.paths.downloads().join("manual.exe");
    let setup =
        axishub_core::download::download(&*t.engine.transport, &url, &t.from.sha256, &target, &NO, &mut |_, _| {}).unwrap();
    let args = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/ALLUSERS"];
    assert!(Command::new(setup.path()).args(args).status().unwrap().success());
    drop(setup);
    let installed = t.engine.detect(t.app).unwrap();
    assert_eq!((installed.scope, installed.version.as_ref()), (Scope::Machine, Some(&t.from.version)));
    let updated = t.install(Action::Update).unwrap();
    assert_eq!((updated.scope, updated.version.as_ref()), (Scope::Machine, Some(&t.latest().version)));
    t.uninstall();
}

/// El MSI se detecta y se puede abrir, pero no se toca.
#[test]
#[ignore = "instala programas de verdad"]
fn msi() {
    let t = start();
    if !t.app.has_msi {
        return;
    }
    let file = format!("{}-{}-x64.msi", t.app.name, t.from.version);
    let url = t.engine.source.asset_url(t.app, &t.from.tag, &file);
    let sums = t.engine.source.asset_url(t.app, &t.from.tag, "SHA256SUMS.txt");
    let page = axishub_core::net::fetch(&*t.engine.transport, axishub_core::net::Method::Get, &sums, |_| {}).unwrap();
    let hash = axishub_core::sums::find(&axishub_core::net::read_text(page.body, 1 << 20).unwrap(), &file).unwrap();
    let target = t.engine.paths.downloads().join("paquete.msi");
    let package = axishub_core::download::download(&*t.engine.transport, &url, &hash, &target, &NO, &mut |_, _| {}).unwrap();
    let msiexec = |action: &str| Command::new("msiexec").arg(action).arg(package.path()).args(["/qn", "/norestart"]).status();
    assert!(msiexec("/i").unwrap().success());
    let installed = t.engine.detect(t.app).unwrap();
    println!("{installed:?}");
    assert_eq!((installed.package, installed.broken), (Package::Msi, false));
    assert_eq!(installed.version, version::parse(&t.from.version.to_string()));
    assert!(update_for(&installed, &t.latest).is_none());
    assert!(matches!(t.install(Action::Update), Err(Error::ManagedByMsi)));
    assert!(matches!(t.engine.uninstall(t.app, &mut |_| {}), Err(Error::ManagedByMsi)));
    assert!(msiexec("/x").unwrap().success());
    assert!(t.engine.detect(t.app).is_none());
}
