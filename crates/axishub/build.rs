//! Icono, datos de versión y manifiesto del ejecutable de Windows.

use std::env;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-env-changed=AXISHUB_VERSION");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("AXISHUB_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../assets/icon.ico")
        .set_manifest(MANIFEST)
        .set("ProductName", "AxisHub")
        .set("FileDescription", "AxisHub")
        .set("CompanyName", "Miguel Serra Cortés")
        .set("LegalCopyright", "Copyright (c) 2026 Miguel Serra Cortés")
        .set("OriginalFilename", "AxisHub.exe")
        .set("ProductVersion", &version)
        .set("FileVersion", &version);
    let mut parts = version.split(['.', '-', '+']).map(|p| p.parse::<u16>().unwrap_or(0));
    let mut next = || u64::from(parts.next().unwrap_or(0));
    let number = next() << 48 | next() << 32 | next() << 16;
    resource.set_version_info(winresource::VersionInfo::FILEVERSION, number);
    resource.set_version_info(winresource::VersionInfo::PRODUCTVERSION, number);
    resource.compile().expect("no se han podido añadir los recursos de Windows");
}
