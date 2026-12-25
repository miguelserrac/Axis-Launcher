//! Qué hay instalado, según el registro de Windows.

use crate::catalog::{AppSpec, InstallerKind, PUBLISHER};
use crate::system::{Hive, System, UninstallEntry};
use crate::version;
use semver::Version;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    TauriNsis,
    Inno,
    Msi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    User,
    Machine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub version: Option<Version>,
    pub dir: PathBuf,
    pub exe: PathBuf,
    pub scope: Scope,
    pub package: Package,
    pub uninstaller: Option<PathBuf>,
    /// El registro apunta a un ejecutable que no existe.
    pub broken: bool,
}

/// Busca la aplicación. Si hay varias copias, gana la primera que funcione.
pub fn detect(system: &dyn System, app: &AppSpec) -> Option<Installed> {
    let mut found = Vec::new();
    match app.installer {
        InstallerKind::TauriNsis => {
            if let Some(entry) = system.uninstall_entry(Hive::User, app.uninstall_key).filter(|e| !e.windows_installer) {
                found.extend(from_entry(system, app, &entry, Scope::User, Package::TauriNsis));
            }
        }
        InstallerKind::Inno => {
            for hive in [Hive::User, Hive::Machine64, Hive::Machine32] {
                let scope = if hive == Hive::User { Scope::User } else { Scope::Machine };
                if let Some(entry) = system.uninstall_entry(hive, app.uninstall_key) {
                    found.extend(from_entry(system, app, &entry, scope, Package::Inno));
                }
            }
        }
    }
    if app.has_msi {
        for hive in [Hive::Machine64, Hive::Machine32] {
            for entry in system.msi_entries(hive) {
                if entry.display_name.as_deref() == Some(app.name) && entry.publisher.as_deref() == Some(PUBLISHER) {
                    found.extend(from_entry(system, app, &entry, Scope::Machine, Package::Msi));
                }
            }
        }
    }
    let best = found.iter().position(|i| !i.broken).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(best))
}

fn from_entry(system: &dyn System, app: &AppSpec, entry: &UninstallEntry, scope: Scope, package: Package) -> Option<Installed> {
    let uninstaller = match package {
        Package::Msi => None,
        _ => entry.uninstall_string.as_deref().and_then(executable_of),
    };
    let dir = entry
        .install_location
        .as_deref()
        .map(unquote)
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(trim_separator(d)))
        .or_else(|| uninstaller.as_deref().and_then(parent))
        .or_else(|| {
            // El icono de un MSI está en C:\Windows\Installer, no en su carpeta.
            let icon = entry.display_icon.as_deref().filter(|_| package != Package::Msi)?;
            parent(Path::new(unquote(icon.split(',').next()?)))
        })
        // Si el MSI no dice dónde está, se prueba la carpeta de por defecto.
        .or_else(|| (package == Package::Msi).then(|| system.program_files().map(|p| join(&p, app.name))).flatten())?;
    let exe_name = entry.main_binary_name.as_deref().map(unquote).filter(|n| plain_name(n)).unwrap_or(app.main_exe);
    let mut exe = join(&dir, exe_name);
    if !exe_name.to_ascii_lowercase().ends_with(".exe") {
        exe = join(&dir, &format!("{exe_name}.exe"));
    }
    let broken = !system.is_file(&exe);
    Some(Installed {
        version: entry.display_version.as_deref().and_then(version::parse),
        dir,
        exe,
        scope,
        package,
        uninstaller,
        broken,
    })
}

/// Une con `\` aunque se ejecute (en las pruebas) fuera de Windows.
fn join(dir: &Path, name: &str) -> PathBuf {
    PathBuf::from(format!("{}\\{name}", trim_separator(&dir.to_string_lossy())))
}

fn parent(path: &Path) -> Option<PathBuf> {
    let text = path.to_string_lossy();
    text.rfind(['\\', '/']).map(|i| PathBuf::from(&text[..i])).filter(|p| !p.as_os_str().is_empty())
}

fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['\\', '/', ':'])
}

fn unquote(text: &str) -> &str {
    text.trim().trim_matches('"').trim()
}

fn trim_separator(dir: &str) -> &str {
    let trimmed = dir.trim_end_matches(['\\', '/']);
    // "C:\" no puede quedarse en "C:", que significa otra cosa.
    if trimmed.ends_with(':') {
        dir
    } else {
        trimmed
    }
}

/// Ejecutable de una línea de órdenes, con o sin comillas y con o sin argumentos.
fn executable_of(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let exe = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = command.to_ascii_lowercase().find(".exe")? + 4;
            &command[..end]
        }
    };
    (!exe.is_empty()).then(|| PathBuf::from(exe))
}

/// El desinstalador es de fiar si está en la carpeta de la aplicación y se llama como debe.
pub fn uninstaller_is_valid(installed: &Installed) -> bool {
    let Some(exe) = &installed.uninstaller else { return false };
    let text = exe.to_string_lossy();
    let name = text.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    let expected = match installed.package {
        Package::TauriNsis => name == "uninstall.exe",
        Package::Inno => name
            .strip_prefix("unins")
            .and_then(|n| n.strip_suffix(".exe"))
            .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit())),
        Package::Msi => false,
    };
    let same_dir = parent(exe).is_some_and(|p| same_path(&p, &installed.dir));
    expected && same_dir
}

fn same_path(a: &Path, b: &Path) -> bool {
    normalize(a) == normalize(b)
}

fn normalize(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    trim_separator(text).to_string()
}

/// ¿Está `path` dentro de `dir`? Compara sin distinguir mayúsculas y por componentes.
pub fn is_inside(dir: &Path, path: &Path) -> bool {
    let (dir, path) = (normalize(dir), normalize(path));
    let dir = dir.trim_end_matches('\\');
    !dir.is_empty() && path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_folder() {
        let dir = Path::new(r"C:\Users\Ana\AppData\Local\FlowAxis");
        assert!(is_inside(dir, Path::new(r"c:\users\ana\appdata\local\flowaxis\flowaxis.exe")));
        assert!(is_inside(dir, Path::new(r"\\?\C:\Users\Ana\AppData\Local\FlowAxis\engine\x.exe")));
        assert!(!is_inside(dir, Path::new(r"C:\Users\Ana\AppData\Local\FlowAxis2\x.exe")));
        assert!(!is_inside(dir, dir));
        assert!(is_inside(Path::new("C:\\"), Path::new(r"C:\x.exe")));
    }

    #[test]
    fn executables() {
        let p = |s: &str| executable_of(s).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(p(r#""C:\a b\uninstall.exe" /S"#).as_deref(), Some(r"C:\a b\uninstall.exe"));
        assert_eq!(p(r"C:\a b\unins000.exe /x").as_deref(), Some(r"C:\a b\unins000.exe"));
        assert_eq!(p("MsiExec"), None);
    }
}
