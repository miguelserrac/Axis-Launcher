# Compara los dos motores gráficos en un equipo sin tarjeta gráfica.
param([string]$Wgpu, [string]$Glow, [string]$Out)
. $PSScriptRoot/common.ps1
New-Item -ItemType Directory -Force $Out | Out-Null
Get-CimInstance Win32_VideoController | Format-Table Name, DriverVersion | Out-Host
$rows = foreach ($case in @(@('wgpu', $Wgpu), @('glow', $Glow))) {
  $env:AXISHUB_SCENE = 'mezcla'; $env:AXISHUB_THEME = 'light'; $env:AXISHUB_LANG = 'es'
  $env:AXISHUB_TEST_DATA = Join-Path $env:RUNNER_TEMP "motor-$($case[0])"
  $p = Start-Process $case[1] -PassThru
  Start-Sleep 12
  $p.Refresh()
  Save-Screen (Join-Path $Out "motor-$($case[0]).png")
  $log = Join-Path $env:AXISHUB_TEST_DATA 'logs/axishub.log'
  $failed = Test-Path $log
  if ($failed) { Get-Content $log | Out-Host }
  if ($p.HasExited -or $failed) {
    [pscustomobject]@{ Motor = $case[0]; Arranca = 'NO'; ResidenteMB = $null; ResidentePrivadaMB = $null; ConfirmadaMB = $null }
  } else {
    $m = Get-Memory $p
    $cpu = $p.TotalProcessorTime; Start-Sleep 5; $p.Refresh()
    Write-Host "$($case[0]): $([math]::Round(($p.TotalProcessorTime - $cpu).TotalMilliseconds)) ms de CPU en 5 s en reposo"
    [pscustomobject]@{ Motor = $case[0]; Arranca = 'sí'; ResidenteMB = $m.ResidenteMB; ResidentePrivadaMB = $m.ResidentePrivadaMB; ConfirmadaMB = $m.ConfirmadaMB }
  }
  if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
}
$rows | Format-Table | Out-String | Tee-Object (Join-Path $Out 'motores.txt') | Out-Host
