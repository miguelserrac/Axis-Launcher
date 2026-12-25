//! Catálogo de aplicaciones, compilado en el binario.

use serde::{Deserialize, Serialize};

/// Editor que firma las entradas del registro de todas las aplicaciones.
pub const PUBLISHER: &str = "Miguel Serra Cortés";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AppId {
    BackAxis,
    StatAxis,
    FlowAxis,
    GraphAxis,
    MathAxis,
    AxisHub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallerKind {
    /// Instalador NSIS generado por Tauri, siempre por usuario.
    TauriNsis,
    /// Instalador Inno Setup, por usuario o para todo el equipo.
    Inno,
}

/// Servidor MCP que trae la aplicación, relativo a su carpeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpCommand {
    pub exe: &'static str,
    pub args: &'static [&'static str],
}

#[derive(Debug, PartialEq, Eq)]
pub struct AppSpec {
    pub id: AppId,
    pub name: &'static str,
    /// `propietario/repositorio` en GitHub.
    pub repo: &'static str,
    pub installer: InstallerKind,
    /// Nombre de la clave bajo `...\CurrentVersion\Uninstall`.
    pub uninstall_key: &'static str,
    /// Ejecutable principal, por si el registro no lo dice.
    pub main_exe: &'static str,
    /// También se publica como MSI.
    pub has_msi: bool,
    pub mcp: Option<McpCommand>,
}

impl AppSpec {
    /// Nombre del instalador en las releases.
    pub fn setup_name(&self) -> String {
        format!("{}-Setup.exe", self.name)
    }

    pub fn releases_url(&self) -> String {
        format!("https://github.com/{}/releases", self.repo)
    }

    /// Página de una versión concreta, con sus novedades.
    pub fn release_page(&self, tag: Option<&str>) -> String {
        match tag {
            Some(tag) => format!("{}/tag/{tag}", self.releases_url()),
            None => format!("{}/latest", self.releases_url()),
        }
    }
}

pub const APPS: [AppSpec; 5] = [
    AppSpec {
        id: AppId::BackAxis,
        name: "BackAxis",
        repo: "miguelserrac/BackAxis",
        installer: InstallerKind::TauriNsis,
        uninstall_key: "BackAxis",
        main_exe: "backaxis.exe",
        has_msi: true,
        mcp: Some(McpCommand { exe: r"engine\backaxis-engine.exe", args: &["--mcp"] }),
    },
    AppSpec {
        id: AppId::StatAxis,
        name: "StatAxis",
        repo: "miguelserrac/StatAxis",
        installer: InstallerKind::TauriNsis,
        uninstall_key: "StatAxis",
        main_exe: "StatAxis.exe",
        has_msi: true,
        mcp: Some(McpCommand { exe: "stataxis-mcp.exe", args: &[] }),
    },
    AppSpec {
        id: AppId::FlowAxis,
        name: "FlowAxis",
        repo: "miguelserrac/FlowAxis",
        installer: InstallerKind::TauriNsis,
        uninstall_key: "FlowAxis",
        main_exe: "flowaxis.exe",
        has_msi: false,
        mcp: Some(McpCommand { exe: "flowaxis.exe", args: &["--mcp-bridge"] }),
    },
    AppSpec {
        id: AppId::GraphAxis,
        name: "GraphAxis",
        repo: "miguelserrac/GraphAxis",
        installer: InstallerKind::Inno,
        uninstall_key: "{7C1B5B0E-6E0D-4C0B-9B7A-3F1D5A2E9C47}_is1",
        main_exe: "GraphAxis.exe",
        has_msi: false,
        mcp: Some(McpCommand { exe: "graphaxis-mcp.exe", args: &[] }),
    },
    AppSpec {
        id: AppId::MathAxis,
        name: "MathAxis",
        repo: "miguelserrac/MathAxis",
        installer: InstallerKind::Inno,
        uninstall_key: "{717A9173-27AF-4586-90D3-8A72FC2003B8}_is1",
        main_exe: "MathAxis.exe",
        has_msi: false,
        mcp: Some(McpCommand { exe: "mathaxis-mcp.exe", args: &[] }),
    },
];

/// El propio AxisHub. El AppId es el de `installer/AxisHub.iss` y no cambia nunca.
pub const HUB: AppSpec = AppSpec {
    id: AppId::AxisHub,
    name: "AxisHub",
    repo: "miguelserrac/Axis-Launcher",
    installer: InstallerKind::Inno,
    uninstall_key: "{FF70240B-1730-4EFA-841E-8EF703B8EA7F}_is1",
    main_exe: "AxisHub.exe",
    has_msi: false,
    mcp: None,
};

pub fn spec(id: AppId) -> &'static AppSpec {
    static ALL: [AppSpec; 5] = APPS;
    static HUB_SPEC: AppSpec = HUB;
    ALL.iter().find(|a| a.id == id).unwrap_or(&HUB_SPEC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_resolves_to_itself() {
        for app in &APPS {
            assert_eq!(spec(app.id).name, app.name);
            assert!(app.mcp.is_some());
        }
        assert_eq!(spec(AppId::AxisHub).name, "AxisHub");
    }

    #[test]
    fn names_and_pages() {
        let app = spec(AppId::GraphAxis);
        assert_eq!(app.setup_name(), "GraphAxis-Setup.exe");
        assert_eq!(app.release_page(Some("v0.2.0")), "https://github.com/miguelserrac/GraphAxis/releases/tag/v0.2.0");
        assert_eq!(app.release_page(None), "https://github.com/miguelserrac/GraphAxis/releases/latest");
    }
}
