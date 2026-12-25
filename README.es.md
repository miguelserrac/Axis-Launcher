# AxisHub

*[English](README.md)*

Un launcher de escritorio pequeño para Windows 10/11 (x64) desde el que instalar, actualizar, abrir y desinstalar las cinco aplicaciones de Axis Suite:

| Aplicación | Para qué sirve |
|---|---|
| [BackAxis](https://github.com/miguelserrac/BackAxis) | Backtesting y análisis cuantitativo |
| [StatAxis](https://github.com/miguelserrac/StatAxis) | Estadística, riesgo y optimización |
| [FlowAxis](https://github.com/miguelserrac/FlowAxis) | Simulación de colas y procesos |
| [GraphAxis](https://github.com/miguelserrac/GraphAxis) | Grafos y redes |
| [MathAxis](https://github.com/miguelserrac/MathAxis) | Calculadora gráfica y cálculo |

![AxisHub](docs/img/dark-es.png)

## Instalar

1. Descarga **[AxisHub-Setup.exe](https://github.com/miguelserrac/Axis-Launcher/releases/latest/download/AxisHub-Setup.exe)**.
2. Ábrelo. Se instala solo para tu usuario y nunca pide permiso de administrador.

### ¿Por qué avisa SmartScreen?

El instalador **no está firmado**, así que Windows no conoce a su editor y muestra «Windows protegió su PC». Para continuar, pulsa **Más información → Ejecutar de todas formas**. Si antes quieres comprobar el archivo, compara su hash con el de `SHA256SUMS.txt`, en la [página de la versión](https://github.com/miguelserrac/Axis-Launcher/releases/latest):

```powershell
Get-FileHash .\AxisHub-Setup.exe -Algorithm SHA256
```

En los equipos con el Control inteligente de aplicaciones activado, Windows puede bloquear los programas sin firmar sin dar opción a continuar. AxisHub no intenta esquivarlo.

## Cómo funciona

- **Sin cuentas, telemetría ni servidores.** AxisHub solo habla con GitHub, por HTTPS, con el proxy y los certificados de Windows.
- **Todo lo descargado se verifica** con SHA-256 antes de ejecutarlo. Si el hash no coincide, el archivo se borra y no se ejecuta.
- **Nunca cierra tus programas ni borra tus datos.** Si una aplicación o su servidor MCP están abiertos, AxisHub te pide que los cierres.
- **Lo que hay instalado lo dice el registro de Windows.** AxisHub no lleva una lista propia, así que también ve las aplicaciones que instalaste a mano.
- Las aplicaciones instaladas para todo el equipo siguen así, y Windows pide permiso para actualizarlas.
- Las instaladas con un paquete MSI se pueden abrir, pero se actualizan y se quitan desde Windows.
- Sin conexión se puede abrir lo que ya está instalado.

Los instaladores de las aplicaciones pueden descargar Microsoft WebView2 si tu Windows no lo tiene. Lo hacen ellos, no AxisHub.

Los ajustes, la última comprobación, las descargas temporales y el registro de errores están en `%LOCALAPPDATA%\AxisHub`. Al desinstalar AxisHub se borra esa carpeta y las aplicaciones no se tocan.

## Compilar

Hacen falta Windows, [Rust](https://rustup.rs) estable, Python 3 e [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo test --workspace
cargo run -p axishub
./scripts/package.ps1 -Version 0.1.0   # dist/AxisHub-Setup.exe
```

- `crates/axishub-core`: catálogo, detección, versiones, descargas, verificación e instaladores. Sin interfaz.
- `crates/axishub`: la ventana (egui).
- [docs/arquitectura.md](docs/arquitectura.md): decisiones de diseño.
- [docs/publicar.md](docs/publicar.md): cómo publicar una versión.

## Licencia

[MIT](LICENSE) © 2026 Miguel Serra Cortés. Las fuentes Inter y JetBrains Mono usan la [SIL Open Font License](assets/fonts).
