//! Última versión publicada, sin usar la API de GitHub.

use crate::catalog::AppSpec;
use crate::net::{self, Method, Transport};
use crate::{sums, version, Error, Result};
use semver::Version;
use serde::{Deserialize, Serialize};

pub const SUMS: &str = "SHA256SUMS.txt";
const MAX_SUMS: u64 = 256 * 1024;

/// Una versión completa: tiene instalador y se conoce su hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub version: Version,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Latest {
    Ready(Release),
    /// La release existe, pero su instalador todavía no.
    Publishing(String),
    /// El repositorio no tiene ninguna release.
    None,
}

/// De dónde salen las releases. Siempre GitHub, salvo en las pruebas.
#[derive(Clone, Debug)]
pub struct Source {
    base: String,
}

impl Default for Source {
    fn default() -> Self {
        #[cfg(feature = "test-source")]
        if let Ok(base) = std::env::var("AXISHUB_TEST_SOURCE") {
            return Source { base };
        }
        Source { base: "https://github.com".into() }
    }
}

impl Source {
    pub fn asset_url(&self, app: &AppSpec, tag: &str, file: &str) -> String {
        format!("{}/{}/releases/download/{tag}/{file}", self.base, app.repo)
    }

    pub fn latest(&self, transport: &dyn Transport, app: &AppSpec) -> Result<Latest> {
        let url = format!("{}/{}/releases/latest/download/{SUMS}", self.base, app.repo);
        let mut tag = None;
        let response = net::fetch(transport, Method::Get, &url, |hop| {
            // La primera redirección que lleva a una etiqueta es la que manda. Si el
            // repositorio cambió de nombre, antes hay otra hacia el nombre nuevo.
            if tag.is_none() {
                tag = tag_in_path(&hop.path);
            }
        })?;
        let Some(tag) = tag else {
            return match response.status {
                404 => Ok(Latest::None),
                status => Err(Error::Http { status, url }),
            };
        };
        match response.status {
            200 => Ok(match parse_release(&tag, &net::read_text(response.body, MAX_SUMS)?, app)? {
                Some(release) => Latest::Ready(release),
                None => Latest::Publishing(tag),
            }),
            404 => Ok(Latest::Publishing(tag)),
            status => Err(Error::Http { status, url }),
        }
    }

    /// Una versión concreta, por su etiqueta.
    pub fn by_tag(&self, transport: &dyn Transport, app: &AppSpec, tag: &str) -> Result<Release> {
        let url = self.asset_url(app, tag, SUMS);
        let response = net::fetch(transport, Method::Get, &url, |_| {})?;
        match response.status {
            200 => parse_release(tag, &net::read_text(response.body, MAX_SUMS)?, app)?.ok_or(Error::Publishing),
            404 => Err(Error::Publishing),
            status => Err(Error::Http { status, url }),
        }
    }
}

fn parse_release(tag: &str, text: &str, app: &AppSpec) -> Result<Option<Release>> {
    let version = version::parse(&tag.replace("%2B", "+"))
        .ok_or_else(|| Error::BadResponse(format!("etiqueta no reconocida: {tag}")))?;
    Ok(sums::find(text, &app.setup_name()).map(|sha256| Release { tag: tag.to_string(), version, sha256 }))
}

fn tag_in_path(path: &str) -> Option<String> {
    let path = path.split('?').next()?;
    let (_, rest) = path.split_once("/releases/download/")?;
    let (tag, _) = rest.split_once('/')?;
    let valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | '%');
    (!tag.is_empty() && tag.chars().all(valid)).then(|| tag.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_from_location() {
        let p = "/miguelserrac/BackAxis/releases/download/v0.9.0/SHA256SUMS.txt";
        assert_eq!(tag_in_path(p).as_deref(), Some("v0.9.0"));
        assert_eq!(tag_in_path("/otro/nombre/releases/latest/download/SHA256SUMS.txt"), None);
        assert_eq!(tag_in_path("/a/b/releases/download/../x"), Some("..".into()));
        assert_eq!(tag_in_path("/a/b/releases/download/v1 0/x"), None);
        // "..", como cualquier otra cosa que no sea una versión, se descarta aquí:
        assert!(parse_release("..", "", &crate::catalog::HUB).is_err());
    }
}
