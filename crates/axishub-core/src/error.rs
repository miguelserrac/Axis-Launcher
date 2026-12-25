use std::io;

pub type Result<T> = std::result::Result<T, Error>;

/// Todo lo que puede salir mal, ya clasificado para que la interfaz lo explique.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sin conexión: {0}")]
    Offline(String),
    #[error("conexión no segura: {0}")]
    Tls(String),
    #[error("respuesta HTTP {status} de {url}")]
    Http { status: u16, url: String },
    #[error("dirección no permitida: {0}")]
    ForbiddenUrl(String),
    #[error("respuesta inesperada: {0}")]
    BadResponse(String),
    #[error("la versión todavía se está publicando")]
    Publishing,
    #[error("no hay ninguna versión publicada")]
    NoRelease,
    #[error("el SHA-256 no coincide: se esperaba {expected} y es {actual}")]
    HashMismatch { expected: String, actual: String },
    #[error("en uso: {}", .0.join(", "))]
    InUse(Vec<String>),
    #[error("permiso de administrador denegado")]
    ElevationDenied,
    #[error("Windows o el antivirus lo ha bloqueado (error {0})")]
    Blocked(u32),
    #[error("el instalador terminó con el código {0}")]
    InstallerFailed(u32),
    #[error("la versión instalada no es la esperada: se esperaba {expected} y hay {found}")]
    VersionUnchanged { expected: String, found: String },
    #[error("la desinstalación no se ha podido confirmar")]
    UninstallNotConfirmed,
    #[error("no está instalada")]
    NotInstalled,
    #[error("instalada con MSI: se gestiona desde Windows")]
    ManagedByMsi,
    #[error("la versión publicada ({published}) es anterior a la instalada ({installed})")]
    Downgrade { installed: String, published: String },
    #[error("desinstalador no válido: {0}")]
    BadUninstaller(String),
    #[error("cancelado")]
    Cancelled,
    #[error("no queda espacio en el disco")]
    DiskFull,
    #[error("{0}")]
    Io(String),
}

/// Códigos de Windows con los que el sistema o el antivirus impide abrir un archivo.
pub fn is_block_code(code: u32) -> bool {
    matches!(
        code,
        225    // ERROR_VIRUS_INFECTED
        | 226  // ERROR_VIRUS_DELETED
        | 1260 // ERROR_ACCESS_DISABLED_BY_POLICY
        | 4551 // ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION (Control inteligente de aplicaciones)
        | 577  // ERROR_INVALID_IMAGE_HASH
    )
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::StorageFull {
            return Error::DiskFull;
        }
        match e.raw_os_error() {
            Some(code) if cfg!(windows) && is_block_code(code as u32) => Error::Blocked(code as u32),
            _ => Error::Io(e.to_string()),
        }
    }
}
