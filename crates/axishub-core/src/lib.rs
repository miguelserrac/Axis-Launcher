//! Núcleo de AxisHub, sin interfaz.
//!
//! Todo lo que toca Windows está detrás de dos traits ([`system::System`] y
//! [`net::Transport`]) para poder probar la lógica en cualquier sistema y para
//! que otros programas (por ejemplo, un servidor MCP) reutilicen el núcleo.

pub mod catalog;
pub mod detect;
pub mod download;
pub mod engine;
pub mod error;
pub mod installer;
pub mod logfile;
pub mod net;
pub mod release;
pub mod store;
pub mod sums;
pub mod system;
pub mod version;

#[cfg(windows)]
pub mod windows;

pub use error::{Error, Result};

/// Versión de este programa. El flujo de publicación la fija con `AXISHUB_VERSION`.
pub const VERSION: &str = match option_env!("AXISHUB_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};
