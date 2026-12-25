$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public struct RECT { public int Left, Top, Right, Bottom; }
public static class Win {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w, out RECT r);
  [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr w, uint m, IntPtr wp, IntPtr lp);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w, uint m, IntPtr wp, IntPtr lp);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int c);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[Win]::SetProcessDPIAware() | Out-Null

function Wait-Until([scriptblock]$Condition, [int]$Seconds, [string]$What) {
  $limit = (Get-Date).AddSeconds($Seconds)
  while (-not (& $Condition)) {
    if ((Get-Date) -gt $limit) { throw "No ha ocurrido en $Seconds s: $What" }
    Start-Sleep -Milliseconds 200
  }
}
function Assert($Condition, [string]$What) {
  if (-not $Condition) { throw "FALLA: $What" }
  Write-Host "correcto: $What"
}
function Get-Hub { [Win]::FindWindowW([NullString]::Value, 'AxisHub') }
function Wait-Hub { Wait-Until { (Get-Hub) -ne [IntPtr]::Zero } 30 'la ventana de AxisHub se abre'; Get-Hub }
function Get-Rect($Window) { $r = New-Object RECT; [Win]::GetWindowRect($Window, [ref]$r) | Out-Null; $r }
function Save-Screen([string]$Path) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save($Path)
}
function Get-Memory($Process) {
  $Process.Refresh()
  $c = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($Process.Id)"
  [pscustomobject]@{
    ResidenteMB = [math]::Round($Process.WorkingSet64 / 1MB, 1)
    ResidentePrivadaMB = [math]::Round($c.WorkingSetPrivate / 1MB, 1)
    ConfirmadaMB = [math]::Round($Process.PrivateMemorySize64 / 1MB, 1)
  }
}
