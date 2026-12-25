//! Lo que cambia entre Windows y el sistema donde se desarrolla la ventana.

use axishub_core::engine::Engine;
use axishub_core::store::Paths;

#[cfg(windows)]
mod imp {
    use super::*;
    use axishub_core::windows::{WinHttp, WindowsSystem};
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    pub use axishub_core::windows::{open_path, open_url};

    pub fn engine(paths: Paths) -> axishub_core::Result<Engine> {
        Ok(Engine::new(Box::new(WindowsSystem), Box::new(WinHttp::new()?), paths))
    }

    pub fn system_is_spanish() -> bool {
        const LANG_SPANISH: u16 = 0x0A;
        // SAFETY: llamada sin argumentos.
        unsafe { GetUserDefaultUILanguage() & 0x3FF == LANG_SPANISH }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// `false` si ya hay otro AxisHub abierto, que pasa a primer plano.
    /// El instalador espera a este mismo mutex: el nombre está también en `AxisHub.iss`.
    pub fn claim_single_instance() -> bool {
        // SAFETY: cadenas terminadas en cero. El mutex se conserva hasta que acaba el
        // proceso, por eso no se guarda ni se cierra el manejador.
        unsafe {
            CreateMutexW(null(), 0, wide("AxisHub.SingleInstance").as_ptr());
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            let window = FindWindowW(null(), wide(crate::TITLE).as_ptr());
            if !window.is_null() {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
            }
            false
        }
    }

    pub fn fatal(message: &str) {
        // SAFETY: cadenas terminadas en cero.
        unsafe {
            MessageBoxW(std::ptr::null_mut(), wide(message).as_ptr(), wide(crate::TITLE).as_ptr(), MB_OK | MB_ICONERROR);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use axishub_core::net::{Method, Response, Transport, Url};
    use axishub_core::system::{Hive, Launch, System, UninstallEntry};
    use axishub_core::{Error, Result};
    use std::path::{Path, PathBuf};

    struct Nothing;

    impl System for Nothing {
        fn uninstall_entry(&self, _: Hive, _: &str) -> Option<UninstallEntry> {
            None
        }
        fn msi_entries(&self, _: Hive) -> Vec<UninstallEntry> {
            Vec::new()
        }
        fn is_file(&self, path: &Path) -> bool {
            path.is_file()
        }
        fn running_in(&self, _: &Path) -> Result<Vec<String>> {
            Ok(Vec::new())
        }
        fn run(&self, _: &Launch) -> Result<u32> {
            Err(Error::Io("solo en Windows".into()))
        }
        fn spawn(&self, launch: &Launch) -> Result<()> {
            self.run(launch).map(|_| ())
        }
        fn program_files(&self) -> Option<PathBuf> {
            None
        }
    }

    impl Transport for Nothing {
        fn request(&self, _: Method, _: &Url) -> Result<Response> {
            Err(Error::Offline("solo en Windows".into()))
        }
    }

    pub fn engine(paths: Paths) -> Result<Engine> {
        Ok(Engine::new(Box::new(Nothing), Box::new(Nothing), paths))
    }
    pub fn system_is_spanish() -> bool {
        std::env::var("LANG").is_ok_and(|l| l.starts_with("es"))
    }
    pub fn claim_single_instance() -> bool {
        true
    }
    pub fn fatal(message: &str) {
        eprintln!("{message}");
    }
    pub fn open_path(_: &Path) -> Result<()> {
        Err(Error::Io("solo en Windows".into()))
    }
    pub fn open_url(_: &str) -> Result<()> {
        Err(Error::Io("solo en Windows".into()))
    }
}

pub use imp::*;
