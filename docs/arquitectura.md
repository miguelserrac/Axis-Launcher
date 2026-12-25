# Decisiones de diseño

## Las dos partes

- **`axishub-core`** hace el trabajo y no sabe nada de ventanas: catálogo, detección, versiones, descargas, verificación e instaladores. Todo lo que depende de Windows pasa por el trait `System` y toda la red por `Transport`, así que las pruebas simulan un equipo y un GitHub completos.
- **`axishub`** es la ventana. La red y los instaladores corren en otro hilo, que manda su progreso a la interfaz. Hay una sola operación a la vez.

El catálogo (`catalog.rs`) guarda también cómo se arranca el servidor MCP de cada aplicación. AxisHub todavía no lo usa: está ahí para que un futuro `axishub-mcp.exe` pueda apoyarse en `axishub-core` sin cambiarlo.

## Cómo se sabe qué versión hay, sin la API de GitHub

1. Se pide `releases/latest/download/SHA256SUMS.txt`. La primera redirección lleva la etiqueta (`v1.2.3`).
2. Si el archivo contiene el hash del instalador, la versión está lista. Si aún no existe, la release se está publicando, y se sigue ofreciendo la anterior que se conocía.
3. El instalador se pide por su etiqueta, no por `latest`, para que el hash y el archivo sean siempre de la misma versión.

Cada redirección se comprueba: HTTPS y solo `github.com` o `*.githubusercontent.com`.

## Verificación

La descarga va a un archivo `.part` y se calcula su SHA-256. Si coincide, se renombra y se vuelve a leer con el archivo abierto de forma que ningún otro programa pueda cambiarlo hasta que el instalador termine. Si no coincide, se borra.

Esto protege de descargas dañadas o cambiadas por el camino. No protege si alguien se hace con la cuenta de GitHub que publica las versiones: para eso haría falta firmar el código.

Los archivos que descarga AxisHub no llevan la marca de «procede de Internet» que ponen los navegadores, así que SmartScreen puede no preguntar por ellos. El antivirus y el Control inteligente de aplicaciones actúan igual. Los instaladores se lanzan con el mecanismo normal de Windows (`ShellExecuteEx`).

## Detección

Se lee el registro cada vez, sin lista propia:

- BackAxis, StatAxis y FlowAxis (Tauri): su clave de desinstalación en `HKCU`.
- GraphAxis y MathAxis (Inno Setup): su `AppId`, en `HKCU` y en `HKLM`.
- MSI de BackAxis y StatAxis: `HKLM`, de 64 y 32 bits, por nombre y editor. El MSI no rellena `InstallLocation`, así que la carpeta se toma de `Software\Miguel Serra Cortés\<aplicación>\InstallDir`.

Si el registro dice que está instalada pero falta el ejecutable, se ofrece repararla.

## Programas abiertos

En silencio, los instaladores cierran la aplicación sin preguntar. Por eso, justo antes de ejecutarlos, se mira si hay algún proceso cuyo ejecutable esté en la carpeta de la aplicación, incluido su servidor MCP. Si lo hay, AxisHub se detiene y pide que se cierre.

## Autoactualización

AxisHub descarga y verifica su instalador, anota la versión que espera, lo lanza y se cierra. El instalador aguarda a que el programa se haya cerrado (lo sabe por un mutex, no lo cierra a la fuerza), actualiza y lo vuelve a abrir. Si falla, abre la versión anterior, que ve la anotación y lo explica.

## Motor gráfico

Se compararon los dos que ofrece egui en un Windows sin tarjeta gráfica (el de GitHub Actions):

| Motor | ¿Arranca sin tarjeta gráfica? | Memoria privada | Memoria total |
|---|---|---|---|
| `wgpu` con Direct3D 12 | Sí | 21 MB | 61 MB |
| `glow` (OpenGL) | No | – | – |

Se usa **`wgpu`**. `glow` necesita OpenGL 2.0 o superior y Windows, sin un controlador gráfico, solo trae la versión 1.1. Eso pasa en máquinas virtuales, escritorios remotos y equipos con el controlador básico. Direct3D 12 funciona siempre porque Windows incluye un dibujante por software (WARP).

Memoria privada es la que muestra el Administrador de tareas. La total suma las bibliotecas de Windows que se comparten con otros programas. Con una tarjeta gráfica real, su controlador puede añadir memoria. En reposo no se redibuja nada: 0 ms de procesador en 5 segundos.

## Barra de título propia

La ventana conserva su marco nativo y solo cambia lo que se dibuja encima: Windows sigue sabiendo qué zona arrastra, cuál redimensiona y dónde está el botón de maximizar. Así funcionan el doble clic, Win+flechas y los diseños de ajuste de Windows 11.

## Código solo para pruebas

`axishub-core/test-source` permite servir versiones desde `127.0.0.1` y `axishub/testing` añade escenas fijas y capturas. El programa que se publica se compila sin ellas.
