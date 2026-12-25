use crate::detect::is_inside;
use crate::{Error, Result};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::*;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: el manejador es válido y solo se cierra aquí.
        unsafe { CloseHandle(self.0) };
    }
}

/// Solo mira: AxisHub nunca cierra procesos.
pub fn running_in(dir: &Path) -> Result<Vec<String>> {
    let real_dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut names_in_dir: Option<HashSet<String>> = None;
    let mut found = Vec::new();
    for (pid, name) in all()? {
        let inside = match image_path(pid) {
            Some(path) => {
                is_inside(dir, &path) || is_inside(&real_dir, &fs::canonicalize(&path).unwrap_or(path))
            }
            // De otro usuario o protegido: no se sabe dónde está, así que en caso de
            // duda se considera en uso si se llama como un ejecutable de la carpeta.
            None => names_in_dir.get_or_insert_with(|| executables(dir, 2)).contains(&name.to_lowercase()),
        };
        if inside {
            found.push(name);
        }
    }
    Ok(found)
}

fn executables(dir: &Path, depth: u8) -> HashSet<String> {
    let mut names = HashSet::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 1 {
                names.extend(executables(&path, depth - 1));
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            names.insert(entry.file_name().to_string_lossy().to_lowercase());
        }
    }
    names
}

fn all() -> Result<Vec<(u32, String)>> {
    // SAFETY: llamada sin punteros; el resultado se comprueba.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(Error::from(io::Error::last_os_error()));
    }
    let snapshot = Handle(snapshot);
    // SAFETY: PROCESSENTRY32W es un tipo plano y cero es un valor válido.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut list = Vec::new();
    // SAFETY: `entry` es válida y lleva su tamaño.
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    while more {
        let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
        list.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
        // SAFETY: igual que arriba.
        more = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    if list.is_empty() {
        return Err(Error::Io("no se han podido enumerar los procesos".into()));
    }
    Ok(list)
}

fn image_path(pid: u32) -> Option<PathBuf> {
    // SAFETY: llamada sin punteros; el resultado se comprueba.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let process = Handle(process);
    let mut buffer = vec![0u16; 32 * 1024];
    let mut len = buffer.len() as u32;
    // SAFETY: `buffer` tiene `len` caracteres.
    let ok = unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len) };
    (ok != 0).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize])))
}
