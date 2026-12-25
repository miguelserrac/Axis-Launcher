# Compila AxisHub y su instalador en dist/.
#   ./scripts/package.ps1 -Version 0.1.0
# -Features y -NoDefaultFeatures son solo para las pruebas.
param(
  [Parameter(Mandatory)][string]$Version,
  [string]$Features = '',
  [switch]$NoDefaultFeatures,
  [switch]$SkipInstaller
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') { throw "Versión no válida: $Version" }
Set-Location (Join-Path $PSScriptRoot '..')
New-Item -ItemType Directory -Force dist | Out-Null

$env:AXISHUB_VERSION = $Version
$cargo = @('build', '--release', '--locked', '-p', 'axishub')
if ($NoDefaultFeatures) { $cargo += '--no-default-features' }
if ($Features) { $cargo += @('--features', $Features) }
cargo @cargo
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item -Force target/release/AxisHub.exe dist
$info = (Get-Item dist/AxisHub.exe).VersionInfo
if ($info.ProductVersion -ne $Version) { throw "El ejecutable dice ser la versión $($info.ProductVersion)" }
if ($info.CompanyName -ne 'Miguel Serra Cortés') { throw "Autor inesperado en el ejecutable: $($info.CompanyName)" }
if ($SkipInstaller) { return }

python scripts/licenses.py dist/LICENSES.txt
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { choco install innosetup --version=6.4.3 -y --no-progress | Out-Host }
& $iscc /Qp "/DAppVersion=$Version" installer/AxisHub.iss
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$hash = (Get-FileHash dist/AxisHub-Setup.exe -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$PWD/dist/SHA256SUMS.txt", "$hash  AxisHub-Setup.exe`n")
Get-ChildItem dist | Format-Table Name, Length
