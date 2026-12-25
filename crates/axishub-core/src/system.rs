//! Lo que el núcleo necesita del sistema operativo.

use crate::Result;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Hive {
    /// HKEY_CURRENT_USER.
    User,
    /// HKEY_LOCAL_MACHINE, vista de 64 bits.
    Machine64,
    /// HKEY_LOCAL_MACHINE, vista de 32 bits.
    Machine32,
}

/// Valores que interesan de una clave de `...\CurrentVersion\Uninstall`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UninstallEntry {
    pub display_name: Option<String>,
    pub display_version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub main_binary_name: Option<String>,
    pub uninstall_string: Option<String>,
    pub display_icon: Option<String>,
    pub windows_installer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub exe: PathBuf,
    pub args: Vec<String>,
    /// Pide permiso de administrador (aviso de Windows).
    pub elevated: bool,
}

pub trait System: Send + Sync {
    fn uninstall_entry(&self, hive: Hive, key: &str) -> Option<UninstallEntry>;
    /// Entradas creadas por Windows Installer (MSI) en esa rama.
    fn msi_entries(&self, hive: Hive) -> Vec<UninstallEntry>;
    fn is_file(&self, path: &Path) -> bool;
    /// Nombres de los ejecutables en marcha cuyo archivo está dentro de `dir`.
    fn running_in(&self, dir: &Path) -> Result<Vec<String>>;
    /// Ejecuta y espera a que termine. Devuelve el código de salida.
    fn run(&self, launch: &Launch) -> Result<u32>;
    /// Ejecuta sin esperar.
    fn spawn(&self, launch: &Launch) -> Result<()>;
    fn program_files(&self) -> Option<PathBuf>;
    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }
}
