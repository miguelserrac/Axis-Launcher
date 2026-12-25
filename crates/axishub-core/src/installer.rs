//! Argumentos de cada instalador.

use crate::catalog::InstallerKind;
use crate::detect::{Installed, Package, Scope};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Update,
    /// Volver a instalar encima de lo que haya.
    Repair,
}

const INNO_QUIET: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

/// Argumentos para instalar, actualizar o reparar.
pub fn setup_args(kind: InstallerKind, action: Action, scope: Scope) -> Vec<String> {
    let mut args: Vec<&str> = Vec::new();
    match kind {
        InstallerKind::TauriNsis => {
            args.push("/S");
            if action == Action::Update {
                args.push("/UPDATE");
            }
        }
        InstallerKind::Inno => {
            args.extend(INNO_QUIET);
            if action != Action::Install {
                args.push("/NOCLOSEAPPLICATIONS");
            }
            args.push(match scope {
                Scope::User => "/CURRENTUSER",
                Scope::Machine => "/ALLUSERS",
            });
        }
    }
    args.into_iter().map(String::from).collect()
}

pub fn uninstall_args(installed: &Installed) -> Vec<String> {
    match installed.package {
        Package::TauriNsis => vec!["/S".into()],
        Package::Inno => INNO_QUIET.iter().map(|a| a.to_string()).collect(),
        Package::Msi => Vec::new(),
    }
}

/// Argumentos para que AxisHub se actualice a sí mismo: `/RELAUNCH=1` hace que el
/// instalador espere a que se cierre y lo vuelva a abrir al terminar.
pub fn self_update_args() -> Vec<String> {
    INNO_QUIET.iter().copied().chain(["/RELAUNCH=1"]).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_table() {
        let join = |k, a, s| setup_args(k, a, s).join(" ");
        use {Action::*, InstallerKind::*, Scope::*};
        assert_eq!(join(TauriNsis, Install, User), "/S");
        assert_eq!(join(TauriNsis, Update, User), "/S /UPDATE");
        assert_eq!(join(TauriNsis, Repair, User), "/S");
        assert_eq!(join(Inno, Install, User), "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER");
        assert_eq!(join(Inno, Update, User), "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /CURRENTUSER");
        assert_eq!(join(Inno, Update, Machine), "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /ALLUSERS");
    }
}
