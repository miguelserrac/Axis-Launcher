# Instala AxisHub, lo actualiza desde sí mismo y prueba los casos que fallan.
# $Old y $New son carpetas con el instalador de prueba de dos versiones.
param([string]$Old, [string]$New, [string]$Out)
. $PSScriptRoot/common.ps1
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{FF70240B-1730-4EFA-841E-8EF703B8EA7F}_is1'
$env:AXISHUB_TEST_DATA = Join-Path $env:RUNNER_TEMP 'hub'
$env:AXISHUB_TEST_SOURCE = 'http://127.0.0.1:8765'
$log = Join-Path $env:AXISHUB_TEST_DATA 'logs/axishub.log'
$exe = "$env:LOCALAPPDATA\Programs\AxisHub\AxisHub.exe"
$quiet = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Get-Version { (Get-ItemProperty $key -ErrorAction SilentlyContinue).DisplayVersion }
function Install-Old {
  $p = Start-Process "$Old/AxisHub-Setup.exe" -ArgumentList $quiet -Wait -PassThru
  Assert ($p.ExitCode -eq 0 -and (Get-Version) -eq '0.1.0') 'se instala la 0.1.0 por usuario'
}
function Start-Releases([string]$Folder) {
  $script:web = Start-Process python -ArgumentList "$PSScriptRoot/releases.py", 8765, 'v0.1.1', $Folder -PassThru -WindowStyle Hidden
  Start-Sleep 2
}
function Get-Hubs { @(Get-Process AxisHub -ErrorAction SilentlyContinue) }
function Stop-Hubs { Get-Hubs | Stop-Process -Force; Wait-Until { (Get-Hubs).Count -eq 0 } 10 'AxisHub cerrado' }

Install-Old
Assert ((Get-ItemProperty $key).Publisher -eq 'Miguel Serra Cortés') 'el editor es Miguel Serra Cortés'
Assert (Test-Path $exe) "se instala en $exe"

# 1. Hash distinto: no se ejecuta y todo sigue igual.
$bad = New-Item -ItemType Directory -Force (Join-Path $env:RUNNER_TEMP 'mala')
Copy-Item "$New/AxisHub-Setup.exe" $bad
[IO.File]::WriteAllText("$bad/SHA256SUMS.txt", ('0' * 64) + "  AxisHub-Setup.exe`r`n")
Start-Releases $bad
$env:AXISHUB_AUTO = 'self-update'
$p = Start-Process $exe -PassThru
Wait-Until { (Test-Path $log) -and (Get-Content $log -Raw) -match 'SHA-256 no coincide' } 30 'se rechaza el hash'
Assert (-not $p.HasExited -and (Get-Version) -eq '0.1.0') 'con un hash distinto no se ejecuta nada'
Assert (@(Get-ChildItem "$env:AXISHUB_TEST_DATA/downloads").Count -eq 0) 'la descarga se borra'
Start-Sleep 1; Save-Screen (Join-Path $Out 'hash.png')
Stop-Hubs; $web.Kill()

# 2. Actualización normal: se cierra, se actualiza y se vuelve a abrir.
Start-Releases (Resolve-Path $New)
$p = Start-Process $exe -PassThru
Assert ($p.WaitForExit(60000)) 'AxisHub se cierra para actualizarse'
Assert ($p.ExitCode -eq 0) 'y termina sin error'
Wait-Until { (Get-Version) -eq '0.1.1' } 60 'el registro dice 0.1.1'
Wait-Until { (Get-Hubs).Count -eq 1 } 30 'AxisHub se vuelve a abrir'
Assert ((Get-Item $exe).VersionInfo.ProductVersion -eq '0.1.1') 'el ejecutable es el 0.1.1'
Wait-Hub | Out-Null; Start-Sleep 4
Save-Screen (Join-Path $Out 'actualizado.png')
Assert (@(Get-ChildItem "$env:AXISHUB_TEST_DATA/downloads").Count -eq 0) 'el instalador descargado se borra'
Assert (-not (Test-Path "$env:AXISHUB_TEST_DATA/self-update.txt")) 'no queda ninguna actualización pendiente'

# 3. Con AxisHub abierto, su instalador en silencio no lo cierra a la fuerza.
$p = Start-Process "$New/AxisHub-Setup.exe" -ArgumentList $quiet -PassThru
Assert ($p.WaitForExit(60000)) 'el instalador deja de esperar'
Assert ($p.ExitCode -ne 0 -and (Get-Hubs).Count -eq 1) 'AxisHub sigue abierto y no se instala nada'
Stop-Hubs

# 4. Archivo bloqueado: la actualización falla y se vuelve a abrir la versión anterior.
$p = Start-Process "$env:LOCALAPPDATA\Programs\AxisHub\unins000.exe" -ArgumentList $quiet -Wait -PassThru
Wait-Until { -not (Test-Path $key) } 60 'se desinstala'
Install-Old
$lock = [IO.File]::Open($exe, 'Open', 'Read', 'Read')
$p = Start-Process $exe -PassThru
Assert ($p.WaitForExit(60000)) 'AxisHub se cierra para actualizarse'
Wait-Until { (Get-Hubs).Count -eq 1 } 60 'se vuelve a abrir la versión anterior'
Wait-Until { (Get-Content $log -Raw) -match 'la actualización a 0.1.1 no se completó' } 30 'y queda anotado'
$env:AXISHUB_AUTO = $null
Start-Sleep 3; Save-Screen (Join-Path $Out 'fallo.png')
Stop-Hubs; $lock.Close(); $web.Kill()
Assert ((Get-Version) -eq '0.1.0') 'sigue la 0.1.0'

# 5. Cerrar AxisHub a mitad de una instalación real: se impide.
$env:AXISHUB_TEST_SOURCE = $null
$env:AXISHUB_AUTO = 'install:MathAxis'
$p = Start-Process $exe -PassThru
$w = Wait-Hub
Wait-Until { @(Get-Process 'MathAxis-Setup*' -ErrorAction SilentlyContinue).Count -gt 0 } 90 'empieza el instalador de MathAxis'
[Win]::PostMessageW($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Start-Sleep 1; Save-Screen (Join-Path $Out 'cerrar.png')
$math = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{717A9173-27AF-4586-90D3-8A72FC2003B8}_is1'
Wait-Until { Test-Path $math } 60 'MathAxis queda instalada'
Assert (-not $p.HasExited) 'AxisHub no se cierra mientras instala'
Wait-Until { (Get-Content $log -Raw) -match 'MathAxis: Install: correcto' } 30 'AxisHub lo confirma'
Start-Sleep 1; Save-Screen (Join-Path $Out 'instalada.png')
[Win]::PostMessageW($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Assert ($p.WaitForExit(10000)) 'después sí se cierra'
$env:AXISHUB_AUTO = $null

# 6. «Actualizar todo»: actualiza lo que está libre y salta lo que está en uso, sin cerrarlo.
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$flow = "$uninstall\FlowAxis"; $graph = "$uninstall\{7C1B5B0E-6E0D-4C0B-9B7A-3F1D5A2E9C47}_is1"
function Get-AppVersion([string]$Key) { (Get-ItemProperty $Key -ErrorAction SilentlyContinue).DisplayVersion }
foreach ($item in @(@('FlowAxis', @('/S')), @('GraphAxis', ($quiet + '/CURRENTUSER')))) {
  $setup = Join-Path $env:RUNNER_TEMP "$($item[0])-0.1.0.exe"
  Invoke-WebRequest "https://github.com/miguelserrac/$($item[0])/releases/download/v0.1.0/$($item[0])-Setup.exe" -OutFile $setup
  Start-Process $setup -ArgumentList $item[1] -Wait
}
Assert ((Get-AppVersion $flow) -eq '0.1.0' -and (Get-AppVersion $graph) -eq '0.1.0') 'FlowAxis y GraphAxis están en la 0.1.0'
$info = New-Object System.Diagnostics.ProcessStartInfo "$env:LOCALAPPDATA\Programs\GraphAxis\graphaxis-mcp.exe"
$info.UseShellExecute = $false; $info.RedirectStandardInput = $true; $info.RedirectStandardOutput = $true
$mcp = [System.Diagnostics.Process]::Start($info)
$env:AXISHUB_AUTO = 'update-all'
$p = Start-Process $exe -PassThru
Wait-Until { (Get-Content $log -Raw) -match 'FlowAxis: Update: correcto' -and (Get-Content $log -Raw) -match 'GraphAxis: Update: ' } 120 'termina «Actualizar todo»'
Start-Sleep 2; Save-Screen (Join-Path $Out 'actualizar-todo.png')
Assert ((Get-AppVersion $flow) -ne '0.1.0') "FlowAxis pasa a la $(Get-AppVersion $flow)"
Assert ((Get-AppVersion $graph) -eq '0.1.0' -and -not $mcp.HasExited) 'GraphAxis se salta y su MCP sigue abierto'
Stop-Hubs; $mcp.Kill(); $env:AXISHUB_AUTO = $null

# 7. Sin conexión: se avisa y se sigue viendo lo instalado.
$env:AXISHUB_TEST_SOURCE = 'http://127.0.0.1:9'
$p = Start-Process $exe -PassThru
Wait-Until { (Get-Content $log -Raw) -match 'MathAxis: comprobación fallida' } 60 'la comprobación falla'
Start-Sleep 3; Save-Screen (Join-Path $Out 'sin-conexion.png')
Assert (-not $p.HasExited) 'sin conexión AxisHub sigue abierto'
Stop-Hubs; $env:AXISHUB_TEST_SOURCE = $null

# 8. Desinstalar AxisHub no toca las aplicaciones.
Start-Process "$env:LOCALAPPDATA\Programs\AxisHub\unins000.exe" -ArgumentList $quiet -Wait
Wait-Until { -not (Test-Path $key) -and -not (Test-Path $exe) } 60 'AxisHub se desinstala'
Assert ((Test-Path $math) -and (Test-Path "$env:LOCALAPPDATA\Programs\MathAxis\MathAxis.exe")) 'MathAxis sigue instalada'
Get-Content $log
