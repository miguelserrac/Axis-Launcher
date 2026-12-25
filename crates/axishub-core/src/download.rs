//! Descarga con progreso y verificación.

use crate::net::{self, Method, Transport};
use crate::{Error, Result};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Tope de seguridad; los instaladores reales ocupan unas decenas de MB.
const MAX_SIZE: u64 = 2 * 1024 * 1024 * 1024;

/// Instalador cuyo SHA-256 coincide.
///
/// Mientras existe mantiene el archivo abierto sin permitir que otro proceso lo
/// escriba o lo borre, para que se ejecute exactamente lo que se ha verificado.
/// Al soltarlo, borra la descarga.
#[derive(Debug)]
pub struct Verified {
    path: PathBuf,
    lock: Option<File>,
    keep: bool,
}

impl Verified {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// No borra el archivo al soltarlo: lo necesita el instalador que se ha dejado en marcha.
    pub fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for Verified {
    fn drop(&mut self) {
        self.lock.take();
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Tamaño según una petición HEAD. Si falla, simplemente no se sabe.
pub fn size(transport: &dyn Transport, url: &str) -> Option<u64> {
    let response = net::fetch(transport, Method::Head, url, |_| {}).ok()?;
    (response.status == 200).then_some(response.content_length).flatten()
}

pub fn download(
    transport: &dyn Transport,
    url: &str,
    sha256: &str,
    target: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<Verified> {
    let part = target.with_extension("part");
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir)?;
    }
    let result = fetch_to(transport, url, sha256, &part, cancel, on_progress);
    if let Err(e) = result {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    let _ = fs::remove_file(target);
    fs::rename(&part, target)?;
    verify(target, sha256)
}

fn fetch_to(
    transport: &dyn Transport,
    url: &str,
    sha256: &str,
    part: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<()> {
    let total = size(transport, url);
    let mut response = net::fetch(transport, Method::Get, url, |_| {})?;
    match response.status {
        200 => {}
        404 => return Err(Error::Publishing),
        status => return Err(Error::Http { status, url: url.to_string() }),
    }
    let mut file = File::create(part)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    on_progress(0, total);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = response.body.read(&mut buffer).map_err(|e| Error::Offline(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])?;
        hasher.update(&buffer[..n]);
        done += n as u64;
        if done > MAX_SIZE {
            return Err(Error::BadResponse("descarga demasiado grande".into()));
        }
        on_progress(done, total);
    }
    file.sync_all()?;
    // Una conexión cortada no es un archivo manipulado: se distingue por el tamaño.
    if response.content_length.is_some_and(|expected| done < expected) {
        return Err(Error::Offline("la descarga se ha cortado".into()));
    }
    compare(sha256, hasher)
}

/// Abre el archivo impidiendo que cambie y comprueba el hash sobre ese mismo archivo abierto.
pub fn verify(path: &Path, sha256: &str) -> Result<Verified> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ
    }
    let mut verified = Verified { path: path.to_path_buf(), lock: None, keep: false };
    let mut file = options.open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    compare(sha256, hasher)?;
    file.rewind()?;
    verified.lock = Some(file);
    Ok(verified)
}

fn compare(expected: &str, hasher: Sha256) -> Result<()> {
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(Error::HashMismatch { expected: expected.to_string(), actual })
    }
}
