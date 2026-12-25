# Publicar una versión

No hace falta cambiar ningún número en el código: la versión sale de la etiqueta.

1. En `CHANGELOG.md`, cambia «Sin publicar» por la fecha y revisa la lista de cambios.
2. En GitHub, abre **Releases → Draft a new release**.
3. En **Choose a tag** escribe la versión nueva con una `v` delante, por ejemplo `v0.1.0`, y pulsa **Create new tag: v0.1.0 on publish**. Comprueba que en **Target** pone `main`.
4. Pon el título (`AxisHub v0.1.0`) y pega los cambios.
5. Pulsa **Publish release**.
6. En la pestaña **Actions** verás en marcha **Publicar**. Cuando termine, la release tendrá `AxisHub-Setup.exe` y `SHA256SUMS.txt`.

Mientras tanto, los AxisHub ya instalados no ofrecen la versión nueva: esperan a que exista `SHA256SUMS.txt`, que se sube el último.

## Si algo falla

- **Falla la compilación**: abre la ejecución en **Actions**, mira el paso en rojo y, si fue un fallo pasajero, pulsa **Re-run failed jobs**.
- **La etiqueta no es válida**: tiene que ser `v` y tres números (`v1.2.3`). Borra la release y la etiqueta y vuelve a empezar.
- **La versión tiene un error grave**: publica otra con un número mayor. AxisHub nunca baja de versión, así que borrar la release no arregla los equipos que ya se actualizaron.

## Lo que no se puede cambiar

- El `AppKey` de `installer/AxisHub.iss`: Windows dejaría de reconocer las instalaciones anteriores.
- Los nombres `AxisHub-Setup.exe` y `SHA256SUMS.txt`.
- El nombre del repositorio se puede cambiar (GitHub redirige), siempre que no se cree después otro con el nombre antiguo.
