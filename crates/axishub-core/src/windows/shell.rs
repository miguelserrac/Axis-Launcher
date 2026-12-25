use super::wide;
use crate::error::is_block_code;
use crate::system::Launch;
use crate::{Error, Result};
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Lanza con el mecanismo normal de Windows, así que SmartScreen, el antivirus y
/// el aviso de administrador actúan como siempre.
fn execute(file: &Path, args: &str, dir: Option<&Path>, elevated: bool) -> Result<HANDLE> {
    let verb = wide(if elevated { "runas" } else { "open" });
    let (file, args) = (wide(file), wide(args));
    let dir = dir.map(wide);
    // SAFETY: SHELLEXECUTEINFOW es un tipo plano y cero es un valor válido.
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = args.as_ptr();
    info.lpDirectory = dir.as_ref().map_or(null(), |d| d.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    // SAFETY: todas las cadenas de `info` viven hasta después de la llamada, y COM
    // se cierra solo si se ha abierto aquí.
    unsafe {
        let com = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        let ok = ShellExecuteExW(&mut info);
        let error = GetLastError();
        if com >= 0 {
            CoUninitialize();
        }
        if ok != 0 {
            Ok(info.hProcess)
        } else {
            Err(classify(error, elevated))
        }
    }
}

fn classify(code: u32, elevated: bool) -> Error {
    match code {
        ERROR_CANCELLED if elevated => Error::ElevationDenied,
        ERROR_CANCELLED | ERROR_ACCESS_DENIED => Error::Blocked(code),
        code if is_block_code(code) => Error::Blocked(code),
        code => Error::Io(std::io::Error::from_raw_os_error(code as i32).to_string()),
    }
}

fn command_line(args: &[String]) -> String {
    let quote = |a: &String| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() };
    args.iter().map(quote).collect::<Vec<_>>().join(" ")
}

pub fn run(launch: &Launch) -> Result<u32> {
    let process = execute(&launch.exe, &command_line(&launch.args), launch.exe.parent(), launch.elevated)?;
    if process.is_null() {
        return Err(Error::Io("Windows no ha devuelto el proceso del instalador".into()));
    }
    let mut code = 0u32;
    // SAFETY: `process` es un manejador válido que se cierra una sola vez. Se espera sin
    // límite: interrumpir un instalador a medias sería peor.
    unsafe {
        WaitForSingleObject(process, INFINITE);
        let ok = GetExitCodeProcess(process, &mut code);
        let error = std::io::Error::last_os_error();
        CloseHandle(process);
        if ok == 0 {
            Err(error.into())
        } else {
            Ok(code)
        }
    }
}

pub fn spawn(launch: &Launch) -> Result<()> {
    let process = execute(&launch.exe, &command_line(&launch.args), launch.exe.parent(), launch.elevated)?;
    close(process);
    Ok(())
}

/// Abre una carpeta o un documento con el programa que tenga asociado.
pub fn open_path(path: &Path) -> Result<()> {
    execute(path, "", None, false).map(close)
}

/// Abre una página de GitHub en el navegador.
pub fn open_url(url: &str) -> Result<()> {
    if !url.starts_with("https://github.com/") {
        return Err(Error::ForbiddenUrl(url.into()));
    }
    execute(Path::new(url), "", None, false).map(close)
}

fn close(process: HANDLE) {
    if !process.is_null() {
        // SAFETY: manejador válido devuelto por ShellExecuteExW.
        unsafe { CloseHandle(process) };
    }
}
