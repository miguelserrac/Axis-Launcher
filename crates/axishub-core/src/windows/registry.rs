use super::wide;
use crate::system::{Hive, UninstallEntry};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::*;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: la clave se abrió en `open` y solo se cierra aquí.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open(hive: Hive, path: &str) -> Option<Key> {
    let (root, view) = match hive {
        Hive::User => (HKEY_CURRENT_USER, 0),
        Hive::Machine64 => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        Hive::Machine32 => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
    };
    let mut key: HKEY = null_mut();
    // SAFETY: `path` termina en cero y `key` es un puntero de salida válido.
    let status = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ | view, &mut key) };
    (status == ERROR_SUCCESS).then_some(Key(key))
}

fn string(key: &Key, name: &str) -> Option<String> {
    let name = wide(name);
    let mut size = 0u32;
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    // SAFETY: primera llamada solo para conocer el tamaño en bytes.
    let status = unsafe { RegGetValueW(key.0, null(), name.as_ptr(), flags, null_mut(), null_mut(), &mut size) };
    if status != ERROR_SUCCESS || size == 0 || size > 64 * 1024 {
        return None;
    }
    let mut buffer = vec![0u16; size as usize / 2 + 1];
    size = (buffer.len() * 2) as u32;
    // SAFETY: `buffer` tiene `size` bytes.
    let status = unsafe { RegGetValueW(key.0, null(), name.as_ptr(), flags, null_mut(), buffer.as_mut_ptr().cast(), &mut size) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
}

fn dword(key: &Key, name: &str) -> Option<u32> {
    let (mut value, mut size) = (0u32, 4u32);
    // SAFETY: `value` tiene los 4 bytes que se anuncian.
    let status = unsafe {
        RegGetValueW(key.0, null(), wide(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&raw mut value).cast(), &mut size)
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn read(key: &Key) -> UninstallEntry {
    UninstallEntry {
        display_name: string(key, "DisplayName"),
        display_version: string(key, "DisplayVersion"),
        publisher: string(key, "Publisher"),
        install_location: string(key, "InstallLocation"),
        main_binary_name: string(key, "MainBinaryName"),
        uninstall_string: string(key, "UninstallString"),
        display_icon: string(key, "DisplayIcon"),
        windows_installer: dword(key, "WindowsInstaller") == Some(1),
    }
}

pub fn uninstall_entry(hive: Hive, name: &str) -> Option<UninstallEntry> {
    open(hive, &format!("{UNINSTALL}\\{name}")).map(|k| read(&k))
}

pub fn msi_entries(hive: Hive) -> Vec<UninstallEntry> {
    let Some(root) = open(hive, UNINSTALL) else { return Vec::new() };
    let mut found = Vec::new();
    for index in 0.. {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: `name` tiene `len` caracteres.
        let status = unsafe {
            RegEnumKeyExW(root.0, index, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut())
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let name = String::from_utf16_lossy(&name[..len as usize]);
        // Las claves de Windows Installer son siempre un GUID.
        if name.starts_with('{') {
            found.extend(uninstall_entry(hive, &name).filter(|e| e.windows_installer));
        }
    }
    for entry in &mut found {
        if entry.install_location.as_deref().is_none_or(str::is_empty) {
            entry.install_location = tauri_msi_dir(entry);
        }
    }
    found
}

/// Los MSI de Tauri no rellenan `InstallLocation`: guardan la carpeta en una clave propia.
fn tauri_msi_dir(entry: &UninstallEntry) -> Option<String> {
    let path = format!("Software\\{}\\{}", entry.publisher.as_ref()?, entry.display_name.as_ref()?);
    [Hive::Machine64, Hive::Machine32, Hive::User]
        .into_iter()
        .find_map(|hive| string(&open(hive, &path)?, "InstallDir").filter(|d| !d.is_empty()))
}
