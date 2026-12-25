//! Textos de la interfaz, en español e inglés.

use axishub_core::catalog::{spec, AppId};
use axishub_core::store::Language;
use axishub_core::Error;
use chrono::{Datelike, Local, TimeZone};

macro_rules! texts {
    ($($name:ident: $es:literal, $en:literal;)*) => {
        pub struct Texts {
            pub spanish: bool,
            $(pub $name: &'static str,)*
        }
        static ES: Texts = Texts { spanish: true, $($name: $es,)* };
        static EN: Texts = Texts { spanish: false, $($name: $en,)* };
        #[cfg(test)]
        const PAIRS: &[(&str, &str, &str)] = &[$((stringify!($name), $es, $en),)*];
    };
}

texts! {
    apps: "Aplicaciones", "Apps";
    updates: "Actualizaciones", "Updates";
    settings: "Ajustes", "Settings";
    installed: "Instaladas", "Installed";
    available: "Disponibles", "Available";
    check_now: "Comprobar ahora", "Check now";
    checking: "Comprobando…", "Checking…";
    never_checked: "Sin comprobar todavía", "Not checked yet";
    checked_today: "Comprobado hoy, {}", "Checked today, {}";
    checked_yesterday: "Comprobado ayer, {}", "Checked yesterday, {}";
    checked_on: "Comprobado el {}", "Checked on {}";

    open: "Abrir", "Open";
    install: "Instalar", "Install";
    update: "Actualizar", "Update";
    update_all: "Actualizar todo ({})", "Update all ({})";
    repair: "Reparar", "Repair";
    uninstall: "Desinstalar", "Uninstall";
    cancel: "Cancelar", "Cancel";
    retry: "Reintentar", "Retry";
    dismiss: "Descartar", "Dismiss";
    whats_new: "Ver novedades", "What's new";
    open_folder: "Abrir carpeta", "Open folder";
    view_log: "Ver registro", "View log";
    download_manually: "Descargar a mano", "Download manually";
    more_options: "Más opciones de {}", "More options for {}";

    not_installed: "No instalada", "Not installed";
    up_to_date: "Al día", "Up to date";
    update_available: "Actualización", "Update available";
    queued: "En cola", "Queued";
    preparing: "Preparando…", "Preparing…";
    downloading: "Descargando", "Downloading";
    of: "de", "of";
    cancelling: "Cancelando…", "Cancelling…";
    installing: "Instalando…", "Installing…";
    uninstalling: "Desinstalando…", "Uninstalling…";
    accept_elevation: "Acepta el permiso", "Accept the prompt";
    in_use: "En uso", "In use";
    publishing: "Publicándose", "Being published";
    offline: "Sin conexión", "Offline";
    not_verified: "No verificada", "Not verified";
    msi: "Instalada con MSI", "Installed with MSI";
    broken: "Falta el programa", "Program missing";
    unchecked: "Sin comprobar", "Not checked";
    failed: "Error", "Error";
    no_version: "Sin versión", "No version";

    all_up_to_date: "Todo está al día", "Everything is up to date";
    all_up_to_date_detail: "Cuando haya una versión nueva aparecerá aquí.", "New versions will show up here.";
    hub_description: "Este programa. Se cerrará y se volverá a abrir.", "This program. It will close and reopen.";

    language: "Idioma", "Language";
    theme: "Tema", "Theme";
    system: "Sistema", "System";
    light: "Claro", "Light";
    dark: "Oscuro", "Dark";
    check_on_start: "Comprobar al abrir", "Check on start";
    check_on_start_detail: "Busca versiones nuevas en GitHub cada vez que se abre AxisHub.", "Looks for new versions on GitHub every time AxisHub opens.";
    logs: "Registros", "Logs";
    logs_detail: "Los errores se guardan solo en este equipo.", "Errors are kept on this computer only.";
    about_detail: "© 2026 Miguel Serra Cortés. Licencia MIT.", "© 2026 Miguel Serra Cortés. MIT License.";
    licenses: "Licencias", "Licenses";
    source_code: "Código fuente", "Source code";

    uninstall_title: "¿Desinstalar {}?", "Uninstall {}?";
    uninstall_detail: "Se quitará el programa. Tus proyectos y tus datos no se borran.", "The program will be removed. Your projects and data are not deleted.";

    offline_banner: "Sin conexión con GitHub. Puedes abrir lo que ya está instalado.", "Can't reach GitHub. You can still open what is already installed.";
    partial_check: "No se ha podido comprobar: {}.", "Could not check: {}.";
    wait_install: "Hay una instalación en marcha. AxisHub se podrá cerrar cuando termine.", "An installation is in progress. You can close AxisHub when it finishes.";
    all_done: "Actualizadas: {}.", "Updated: {}.";
    skipped_in_use: "Sin actualizar por estar en uso: {}.", "Skipped because they are in use: {}.";
    with_errors: "Con errores: {}.", "With errors: {}.";
    self_update_failed: "AxisHub no se ha podido actualizar a la versión {}.", "AxisHub could not be updated to version {}.";
    cannot_open: "No se ha podido abrir {}: {}", "Could not open {}: {}";

    e_in_use: "Cierra {} y vuelve a intentarlo ({}). AxisHub no cierra programas por ti.", "Close {} and try again ({}). AxisHub never closes programs for you.";
    e_in_use_mcp: "El servidor MCP de {} está abierto ({}). Cierra el programa que lo usa y vuelve a intentarlo.", "The {} MCP server is running ({}). Close the program that uses it and try again.";
    e_hash: "La descarga no coincide con el SHA-256 publicado. Se ha borrado y no se ha ejecutado.", "The download does not match the published SHA-256. It was deleted and never run.";
    e_offline: "No hay conexión con GitHub. Comprueba la red y vuelve a intentarlo.", "Can't reach GitHub. Check your network and try again.";
    e_tls: "La conexión con GitHub no es segura, así que no se ha descargado nada.", "The connection to GitHub is not secure, so nothing was downloaded.";
    e_elevation: "No se ha concedido el permiso de administrador. No se ha cambiado nada.", "Administrator permission was not granted. Nothing was changed.";
    e_blocked: "Windows o el antivirus ha bloqueado el instalador. Mira el aviso en Seguridad de Windows antes de volver a intentarlo.", "Windows or your antivirus blocked the installer. Check the alert in Windows Security before trying again.";
    e_installer: "El instalador ha terminado con el código {}.", "The installer finished with code {}.";
    e_version: "El instalador ha terminado, pero la versión no es la esperada ({} en lugar de {}).", "The installer finished, but the version is not the expected one ({} instead of {}).";
    e_uninstall: "La desinstalación no se ha podido confirmar.", "The uninstall could not be confirmed.";
    e_uninstaller: "No se encuentra un desinstalador válido. Repara la aplicación o desinstálala desde Windows.", "No valid uninstaller was found. Repair the app or uninstall it from Windows.";
    e_publishing: "La versión nueva todavía se está publicando. Vuelve a intentarlo en unos minutos.", "The new version is still being published. Try again in a few minutes.";
    e_no_release: "Todavía no hay ninguna versión publicada.", "There is no published version yet.";
    e_downgrade: "Tienes la versión {}, posterior a la publicada ({}). AxisHub no baja de versión.", "You have version {}, newer than the published one ({}). AxisHub never downgrades.";
    e_disk: "No queda espacio en el disco.", "There is no space left on the disk.";
    e_other: "Ha fallado: {}", "It failed: {}";

    minimize: "Minimizar", "Minimize";
    maximize: "Maximizar", "Maximize";
    close: "Cerrar", "Close";
}

pub fn texts(language: Language) -> &'static Texts {
    let spanish = match language {
        Language::System => crate::platform::system_is_spanish(),
        Language::Es => true,
        Language::En => false,
    };
    if spanish {
        &ES
    } else {
        &EN
    }
}

/// Sustituye cada `{}` por el valor que toca.
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or("").to_string();
    let mut values = values.iter();
    for part in parts {
        out.push_str(values.next().unwrap_or(&""));
        out.push_str(part);
    }
    out
}

impl Texts {
    pub fn description(&self, app: AppId) -> &'static str {
        let (es, en) = match app {
            AppId::BackAxis => ("Backtesting y análisis cuantitativo", "Backtesting and quantitative analysis"),
            AppId::StatAxis => ("Estadística, riesgo y optimización", "Statistics, risk and optimization"),
            AppId::FlowAxis => ("Simulación de colas y procesos", "Queue and process simulation"),
            AppId::GraphAxis => ("Grafos y redes", "Graphs and networks"),
            AppId::MathAxis => ("Calculadora gráfica y cálculo", "Graphing calculator and calculus"),
            AppId::AxisHub => return self.hub_description,
        };
        if self.spanish {
            es
        } else {
            en
        }
    }

    /// Tamaño en MB con una cifra decimal.
    pub fn megabytes(&self, bytes: u64) -> String {
        let text = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0));
        if self.spanish {
            text.replace('.', ",")
        } else {
            text
        }
    }

    pub fn checked(&self, at: Option<u64>) -> String {
        let Some(time) = at.and_then(|s| Local.timestamp_opt(s as i64, 0).single()) else {
            return self.never_checked.into();
        };
        self.checked_between(time, Local::now())
    }

    fn checked_between<Z: TimeZone>(&self, time: chrono::DateTime<Z>, now: chrono::DateTime<Z>) -> String
    where
        Z::Offset: std::fmt::Display,
    {
        let clock = time.format("%H:%M").to_string();
        match (now.date_naive() - time.date_naive()).num_days() {
            0 => fill(self.checked_today, &[&clock]),
            1 => fill(self.checked_yesterday, &[&clock]),
            _ => {
                let date = if self.spanish {
                    format!("{}/{}/{}", time.day(), time.month(), time.year())
                } else {
                    time.format("%b %-d, %Y").to_string()
                };
                fill(self.checked_on, &[&date])
            }
        }
    }

    /// Explicación de un error para quien usa el programa.
    pub fn explain(&self, app: AppId, error: &Error) -> String {
        let name = spec(app).name;
        match error {
            Error::InUse(names) => {
                let mcp = spec(app).mcp.map(|m| m.exe.rsplit('\\').next().unwrap_or(m.exe));
                let only_mcp = !names.is_empty()
                    && names
                        .iter()
                        .all(|n| mcp.is_some_and(|m| m.eq_ignore_ascii_case(n)) && !n.eq_ignore_ascii_case(spec(app).main_exe));
                fill(if only_mcp { self.e_in_use_mcp } else { self.e_in_use }, &[name, &names.join(", ")])
            }
            Error::HashMismatch { .. } => self.e_hash.into(),
            Error::Offline(_) => self.e_offline.into(),
            Error::Tls(_) => self.e_tls.into(),
            Error::ElevationDenied => self.e_elevation.into(),
            Error::Blocked(_) => self.e_blocked.into(),
            Error::InstallerFailed(code) => fill(self.e_installer, &[&code.to_string()]),
            Error::VersionUnchanged { expected, found } => fill(self.e_version, &[found, expected]),
            Error::UninstallNotConfirmed => self.e_uninstall.into(),
            Error::BadUninstaller(_) => self.e_uninstaller.into(),
            Error::Publishing => self.e_publishing.into(),
            Error::NoRelease => self.e_no_release.into(),
            Error::Downgrade { installed, published } => fill(self.e_downgrade, &[installed, published]),
            Error::DiskFull => self.e_disk.into(),
            other => fill(self.e_other, &[&other.to_string()]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn both_languages_have_the_same_gaps() {
        for (name, es, en) in PAIRS {
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{name}");
            assert!(!es.is_empty() && !en.is_empty(), "{name}");
        }
    }

    #[test]
    fn fills_in_order() {
        assert_eq!(fill("{} y {}", &["a", "b"]), "a y b");
        assert_eq!(fill("sin huecos", &["a"]), "sin huecos");
        assert_eq!(fill("{}{}", &["a"]), "a");
    }

    #[test]
    fn dates_and_sizes() {
        let at = |d, h| Utc.with_ymd_and_hms(2026, 12, d, h, 2, 0).unwrap();
        assert_eq!(ES.checked_between(at(25, 16), at(25, 18)), "Comprobado hoy, 16:02");
        assert_eq!(ES.checked_between(at(24, 23), at(25, 0)), "Comprobado ayer, 23:02");
        assert_eq!(ES.checked_between(at(3, 9), at(25, 0)), "Comprobado el 3/12/2026");
        assert_eq!(EN.checked_between(at(3, 9), at(25, 0)), "Checked on Dec 3, 2026");
        assert_eq!(ES.megabytes(12_792_207), "12,2");
        assert_eq!(EN.megabytes(12_792_207), "12.2");
    }

    #[test]
    fn in_use_tells_the_app_from_its_mcp() {
        let names = |n: &str| Error::InUse(vec![n.into()]);
        assert!(ES.explain(AppId::GraphAxis, &names("graphaxis-mcp.exe")).contains("servidor MCP"));
        assert!(ES.explain(AppId::GraphAxis, &names("GraphAxis.exe")).starts_with("Cierra GraphAxis"));
        assert!(ES.explain(AppId::BackAxis, &names("backaxis-engine.exe")).contains("servidor MCP"));
        // FlowAxis usa el mismo ejecutable para todo: no se puede distinguir.
        assert!(ES.explain(AppId::FlowAxis, &names("flowaxis.exe")).starts_with("Cierra FlowAxis"));
    }
}
