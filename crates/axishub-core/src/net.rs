//! Peticiones HTTP con las redirecciones bajo control.

use crate::{Error, Result};
use std::io::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
}

pub struct Response {
    pub status: u16,
    pub location: Option<String>,
    pub content_length: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// Hace una sola petición, sin seguir redirecciones.
pub trait Transport: Send + Sync {
    fn request(&self, method: Method, url: &Url) -> Result<Response>;
}

/// Dirección ya comprobada: solo se construye con [`Url::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    pub https: bool,
    pub host: String,
    pub port: u16,
    /// Ruta y consulta, siempre empieza por `/`.
    pub path: String,
}

impl Url {
    pub fn parse(text: &str) -> Result<Url> {
        let bad = || Error::ForbiddenUrl(text.chars().take(200).collect());
        if text.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\') {
            return Err(bad());
        }
        let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
        let https = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return Err(bad()),
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        let path = path.split('#').next().unwrap_or("");
        let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        let (host, port) = match authority.split_once(':') {
            Some((h, p)) => (h, p.parse().map_err(|_| bad())?),
            None => (authority, if https { 443 } else { 80 }),
        };
        let valid = |c: u8| c.is_ascii_alphanumeric() || c == b'-' || c == b'.';
        if host.is_empty() || !host.bytes().all(valid) {
            return Err(bad());
        }
        let url = Url { https, host: host.to_ascii_lowercase(), port, path };
        if url.allowed() {
            Ok(url)
        } else {
            Err(bad())
        }
    }

    fn allowed(&self) -> bool {
        if cfg!(feature = "test-source") && !self.https && self.host == "127.0.0.1" {
            return true;
        }
        self.https && self.port == 443 && (self.host == "github.com" || self.host.ends_with(".githubusercontent.com"))
    }

    /// Resuelve una cabecera `Location`, absoluta o relativa al mismo servidor.
    pub fn join(&self, location: &str) -> Result<Url> {
        if location.starts_with('/') && !location.starts_with("//") {
            let scheme = if self.https { "https" } else { "http" };
            Url::parse(&format!("{scheme}://{}:{}{location}", self.host, self.port))
        } else {
            Url::parse(location)
        }
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Sin la consulta: las direcciones de descarga llevan una firma temporal.
        let path = self.path.split('?').next().unwrap_or("/");
        write!(f, "{}://{}{path}", if self.https { "https" } else { "http" }, self.host)
    }
}

const MAX_REDIRECTS: usize = 8;

/// Sigue las redirecciones comprobando cada salto. `on_hop` ve cada destino.
pub fn fetch(transport: &dyn Transport, method: Method, url: &str, mut on_hop: impl FnMut(&Url)) -> Result<Response> {
    let mut url = Url::parse(url)?;
    for _ in 0..=MAX_REDIRECTS {
        let response = transport.request(method, &url)?;
        if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(response);
        }
        let location = response.location.ok_or_else(|| Error::BadResponse(format!("redirección sin destino en {url}")))?;
        url = url.join(&location)?;
        on_hop(&url);
    }
    Err(Error::BadResponse("demasiadas redirecciones".into()))
}

/// Lee un cuerpo de texto pequeño.
pub fn read_text(body: Box<dyn Read + Send>, limit: u64) -> Result<String> {
    let mut bytes = Vec::new();
    body.take(limit + 1).read_to_end(&mut bytes).map_err(|e| Error::Offline(e.to_string()))?;
    if bytes.len() as u64 > limit {
        return Err(Error::BadResponse("respuesta demasiado grande".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_over_https() {
        for ok in [
            "https://github.com/a/b",
            "https://release-assets.githubusercontent.com/x?sig=1",
            "https://objects.githubusercontent.com:443/x",
        ] {
            assert!(Url::parse(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://github.com/a/b",
            "https://github.com.evil.example/a",
            "https://evilgithubusercontent.com/a",
            "https://github.com@evil.example/a",
            "https://user:pass@github.com/a",
            "https://github.com:8443/a",
            "https://api.github.com/a",
            "https://github.com\\@evil.example/",
            "https:///a",
            "ftp://github.com/a",
            "file:///c:/x",
            "github.com/a",
        ] {
            assert!(Url::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn joins_locations() {
        let base = Url::parse("https://github.com/a/b?c").unwrap();
        assert_eq!(base.join("/x/y").unwrap().path, "/x/y");
        assert!(base.join("//evil.example/x").is_err());
        assert!(base.join("https://evil.example/x").is_err());
        assert_eq!(Url::parse("https://github.com?q=1").unwrap().path, "/?q=1");
    }

    #[test]
    fn display_hides_the_query() {
        let url = Url::parse("https://github.com/a?sig=secreto").unwrap();
        assert_eq!(url.to_string(), "https://github.com/a");
    }
}
