# Capturas de todas las escenas, hechas por el propio programa.
param([string]$Exe, [string]$Out)
. $PSScriptRoot/common.ps1
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$cases = @(
  'mezcla light es 1', 'mezcla dark es 1', 'mezcla light en 1.5', 'mezcla dark en 2', 'actividad light es 1', 'actividad dark en 1',
  'problemas light es 1', 'problemas dark es 1.25', 'actualizaciones light es 1', 'actualizaciones dark en 1', 'ajustes light es 1',
  'ajustes dark en 1', 'dialogo light es 1', 'dialogo dark es 1', 'menu light es 1', 'menu dark es 1', 'vacio light en 1'
)
foreach ($case in $cases) {
  $scene, $theme, $lang, $scale = $case -split ' '
  $env:AXISHUB_SCENE = $scene; $env:AXISHUB_THEME = $theme; $env:AXISHUB_LANG = $lang; $env:AXISHUB_SCALE = $scale
  $env:AXISHUB_TEST_DATA = Join-Path $env:RUNNER_TEMP 'capturas'
  $env:AXISHUB_SHOT = Join-Path $Out "$scene-$theme-$lang-$scale.png"
  $p = Start-Process $Exe -PassThru
  if (-not $p.WaitForExit(20000)) { $p.Kill(); throw "La captura «$case» no termina" }
  if (-not (Test-Path $env:AXISHUB_SHOT)) { throw "Falta la captura «$case»" }
}
Get-ChildItem $Out | Format-Table Name, Length
