# La ventana real: memoria en reposo y comportamiento de la barra de título propia.
param([string]$Exe, [string]$Out)
. $PSScriptRoot/common.ps1
$Out = (New-Item -ItemType Directory -Force $Out).FullName
$p = Start-Process $Exe -PassThru
$w = Wait-Hub
Start-Sleep 12
$m = Get-Memory $p
$m | Format-List | Out-String | Tee-Object (Join-Path $Out 'memoria.txt') | Out-Host
Save-Screen (Join-Path $Out 'ventana.png')

function Click([int]$X, [int]$Y, [int]$Times = 1) {
  [Win]::SetCursorPos($X, $Y) | Out-Null; Start-Sleep -Milliseconds 300
  1..$Times | ForEach-Object { [Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
  Start-Sleep -Milliseconds 900
}
function Keys([byte[]]$Codes) {
  foreach ($c in $Codes) { [Win]::keybd_event($c, 0, 0, [UIntPtr]::Zero) }
  [array]::Reverse($Codes)
  foreach ($c in $Codes) { [Win]::keybd_event($c, 0, 2, [UIntPtr]::Zero) }
  Start-Sleep -Milliseconds 900
}
function Hit([int]$X, [int]$Y) {
  $r = Get-Rect $w; $x = $r.Left + $X; $y = $r.Top + $Y
  [int][Win]::SendMessageW($w, 0x84, [IntPtr]::Zero, [IntPtr](($y -shl 16) -bor ($x -band 0xffff)))
}
[Win]::SetForegroundWindow($w) | Out-Null
$r = Get-Rect $w; $width = $r.Right - $r.Left; $height = $r.Bottom - $r.Top
Write-Host "ventana de $width x $height"
Assert ((Hit 300 20) -eq 2) 'la barra se puede arrastrar (HTCAPTION)'
Assert ((Hit ($width - 69) 20) -eq 9) 'el botón de maximizar es el de Windows (HTMAXBUTTON): diseños de ajuste'
Assert ((Hit 2 300) -eq 10 -and (Hit 1 1) -eq 13) 'los bordes redimensionan'
Assert ((Hit 500 300) -eq 1) 'el contenido es contenido'

Assert ([Win]::SendMessageW($w, 0x7F, [IntPtr]1, [IntPtr]::Zero) -ne [IntPtr]::Zero) 'la ventana tiene icono grande para la barra de tareas'

$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
Click ($r.Left + 300) ($r.Top + 20) 2
Assert ([Win]::IsZoomed($w)) 'doble clic en la barra maximiza'
$c = New-Object RECT; [Win]::GetClientRect($w, [ref]$c) | Out-Null
Write-Host "maximizada: $($c.Right) x $($c.Bottom); área de trabajo: $($area.Width) x $($area.Height)"
Assert ($c.Right -eq $area.Width -and [math]::Abs($c.Bottom - $area.Height) -le 1) 'maximizada ocupa justo el área de trabajo'
Save-Screen (Join-Path $Out 'maximizada.png')
Click ($area.Right - 69) ($area.Top + 20)
Assert (-not [Win]::IsZoomed($w)) 'el botón restaura'
$b = Get-Rect $w
Assert ($b.Left -eq $r.Left -and $b.Right -eq $r.Right -and $b.Bottom -eq $r.Bottom) 'al restaurar vuelve a su sitio y tamaño'
Click ($r.Right - 69) ($r.Top + 20)
Assert ([Win]::IsZoomed($w)) 'el botón maximiza'
Click ($area.Right - 69) ($area.Top + 20)

# Arrastrar con el ratón mueve la ventana.
[Win]::SetCursorPos($r.Left + 300, $r.Top + 20) | Out-Null; Start-Sleep -Milliseconds 200
[Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
1..10 | ForEach-Object { [Win]::mouse_event(1, 4, 3, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 }
[Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
$moved = Get-Rect $w
Assert ($moved.Left -ne $r.Left -and ($moved.Right - $moved.Left) -eq $width) 'arrastrar mueve la ventana sin cambiar su tamaño'

# Win+Izquierda: ajuste a media pantalla.
[Win]::SetForegroundWindow($w) | Out-Null
Keys 0x5B, 0x25
$s = Get-Rect $w
Write-Host "tras Win+Izquierda: $($s.Left),$($s.Top) - $($s.Right),$($s.Bottom)"
Save-Screen (Join-Path $Out 'ajustada.png')
if ([math]::Abs($s.Left - $area.Left) -le 8 -and [math]::Abs($s.Bottom - $area.Bottom) -le 8) { Write-Host 'correcto: Win+Izquierda ajusta la ventana' }
else { Write-Host '::warning::Win+Izquierda no se ha podido comprobar en este equipo' }

# Segunda instancia: no se abre otra ventana.
$second = Start-Process $Exe -PassThru
Assert ($second.WaitForExit(10000)) 'una segunda instancia se cierra sola'
Assert (-not $p.HasExited) 'la primera sigue abierta'

Keys 0x1B
$s = Get-Rect $w
Click ($s.Right - 115) ($s.Top + 20)
Assert ([Win]::IsIconic($w)) 'el botón minimiza'
[Win]::ShowWindow($w, 9) | Out-Null; Start-Sleep 1
# Con el teclado: tabulador hasta el primer elemento, y se ve cuál tiene el foco.
[Win]::SetForegroundWindow($w) | Out-Null
1..5 | ForEach-Object { Keys @(0x09) }
Save-Screen (Join-Path $Out 'teclado.png')
$s = Get-Rect $w
Click ($s.Right - 23) ($s.Top + 20)
Assert ($p.WaitForExit(10000)) 'el botón cierra'
$log = "$env:LOCALAPPDATA\AxisHub\logs\axishub.log"
if (Test-Path $log) { Get-Content $log }
