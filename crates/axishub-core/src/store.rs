//! Datos propios de AxisHub en `%LOCALAPPDATA%\AxisHub`.

use crate::catalog::AppId;
use crate::release::Release;
use crate::Result;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    Es,
    En,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub check_on_start: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: Theme::System, language: Language::System, check_on_start: true }
    }
}

/// Lo que se sabe de una aplicación en GitHub desde la última comprobación.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    /// Última versión completa conocida.
    pub release: Option<Release>,
    /// Hay una versión posterior que todavía no tiene archivos.
    pub publishing: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Segundos desde 1970 de la última comprobación completada.
    pub checked_at: Option<u64>,
    pub apps: BTreeMap<AppId, Known>,
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(root: PathBuf) -> Paths {
        Paths { root }
    }

    /// `%LOCALAPPDATA%\AxisHub`.
    pub fn default_root() -> PathBuf {
        #[cfg(feature = "test-source")]
        if let Some(dir) = std::env::var_os("AXISHUB_TEST_DATA") {
            return PathBuf::from(dir);
        }
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("AxisHub")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }

    fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn state_file(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn load_settings(&self) -> Settings {
        load(&self.settings_file())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        save(&self.settings_file(), settings)
    }

    pub fn load_state(&self) -> State {
        load(&self.state_file())
    }

    pub fn save_state(&self, state: &State) -> Result<()> {
        save(&self.state_file(), state)
    }

    fn pending_file(&self) -> PathBuf {
        self.root.join("self-update.txt")
    }

    /// Anota la versión a la que AxisHub está a punto de actualizarse.
    pub fn set_pending_update(&self, version: &str) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        Ok(fs::write(self.pending_file(), version)?)
    }

    /// Lee esa anotación y la borra.
    pub fn take_pending_update(&self) -> Option<String> {
        let text = fs::read_to_string(self.pending_file()).ok()?;
        let _ = fs::remove_file(self.pending_file());
        Some(text.trim().to_string())
    }

    /// Borra restos de descargas anteriores. Devuelve `false` si alguno sigue en uso.
    pub fn clean_downloads(&self) -> bool {
        let Ok(entries) = fs::read_dir(self.downloads()) else { return true };
        let mut clean = true;
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_some_and(|e| e == "part" || e == "exe") {
                clean &= fs::remove_file(path).is_ok();
            }
        }
        clean
    }
}

/// Un archivo que falta o está dañado equivale a los valores por defecto.
fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Escribe en un archivo aparte y lo renombra, para no dejar nunca uno a medias.
fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec_pretty(value).map_err(|e| crate::Error::Io(e.to_string()))?)?;
    fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_damaged_files() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("AxisHub"));
        assert_eq!(paths.load_settings(), Settings::default());
        let settings = Settings { theme: Theme::Dark, language: Language::En, check_on_start: false };
        paths.save_settings(&settings).unwrap();
        assert_eq!(paths.load_settings(), settings);

        let mut state = State { checked_at: Some(5), ..State::default() };
        state.apps.insert(AppId::MathAxis, Known { release: None, publishing: true });
        paths.save_state(&state).unwrap();
        assert_eq!(paths.load_state(), state);
        fs::write(paths.root.join("state.json"), "{roto").unwrap();
        assert_eq!(paths.load_state(), State::default());
    }

    #[test]
    fn cleans_only_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().to_path_buf());
        fs::create_dir_all(paths.downloads()).unwrap();
        for f in ["a.part", "b.exe", "nota.txt"] {
            fs::write(paths.downloads().join(f), "x").unwrap();
        }
        assert!(paths.clean_downloads());
        let left: Vec<_> = fs::read_dir(paths.downloads()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["nota.txt"]);
    }
}
