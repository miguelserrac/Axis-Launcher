//! Implementación para Windows.

mod http;
mod process;
mod registry;
mod shell;

pub use http::WinHttp;
pub use shell::{open_path, open_url};

use crate::system::{Hive, Launch, System, UninstallEntry};
use crate::Result;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub struct WindowsSystem;

impl System for WindowsSystem {
    fn uninstall_entry(&self, hive: Hive, key: &str) -> Option<UninstallEntry> {
        registry::uninstall_entry(hive, key)
    }

    fn msi_entries(&self, hive: Hive) -> Vec<UninstallEntry> {
        registry::msi_entries(hive)
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn running_in(&self, dir: &Path) -> Result<Vec<String>> {
        process::running_in(dir)
    }

    fn run(&self, launch: &Launch) -> Result<u32> {
        shell::run(launch)
    }

    fn spawn(&self, launch: &Launch) -> Result<()> {
        shell::spawn(launch)
    }

    fn program_files(&self) -> Option<PathBuf> {
        std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")).map(PathBuf::from)
    }
}

/// Texto UTF-16 terminado en cero, como lo quiere Windows.
pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
