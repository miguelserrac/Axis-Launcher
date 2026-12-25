; Instalador de AxisHub (Inno Setup 6)
; ISCC.exe /DAppVersion=0.1.0 installer\AxisHub.iss

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName "AxisHub"
#define AppPublisher "Miguel Serra Cortés"
#define AppURL "https://github.com/miguelserrac/Axis-Launcher"
; AxisHub conserva este mutex mientras está abierto (crates/axishub/src/platform.rs).
#define AppMutexName "AxisHub.SingleInstance"
; Este identificador no cambia nunca: de él depende encontrar la instalación anterior.
#define AppKey "{FF70240B-1730-4EFA-841E-8EF703B8EA7F}"

[Setup]
AppId={{#AppKey}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
AppCopyright=Copyright (c) 2026 Miguel Serra Cortés
VersionInfoCompany={#AppPublisher}
VersionInfoCopyright=Copyright (c) 2026 Miguel Serra Cortés
VersionInfoDescription=AxisHub Setup
VersionInfoProductName={#AppName}
VersionInfoProductTextVersion={#AppVersion}
DefaultDirName={autopf}\AxisHub
DisableProgramGroupPage=yes
DisableDirPage=auto
LicenseFile=..\LICENSE
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\AxisHub.exe
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=AxisHub-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; Siempre por usuario: nunca pide permiso de administrador.
PrivilegesRequired=lowest
; De esperar a que AxisHub se cierre se encarga el código de abajo. No se cierra a la fuerza.
CloseApplications=no

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
spanish.CloseFirst=AxisHub está abierto. Ciérralo para continuar.
english.CloseFirst=AxisHub is running. Close it to continue.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\dist\AxisHub.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AxisHub"; Filename: "{app}\AxisHub.exe"
Name: "{autodesktop}\AxisHub"; Filename: "{app}\AxisHub.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\AxisHub.exe"; Description: "{cm:LaunchProgram,AxisHub}"; Flags: nowait postinstall skipifsilent
; Actualización lanzada por el propio AxisHub (/RELAUNCH=1): se vuelve a abrir al terminar.
Filename: "{app}\AxisHub.exe"; Flags: nowait; Check: MustRelaunch

; Datos propios de AxisHub. Las aplicaciones de Axis Suite y sus proyectos no se tocan.
[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\AxisHub"

[Code]
var
  Finished: Boolean;

function MustRelaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;

{ Espera a que AxisHub se cierre, hasta Seconds segundos. }
function WaitForExit(Seconds: Integer): Boolean;
var
  I: Integer;
begin
  for I := 1 to Seconds * 5 do
  begin
    if not CheckForMutexes('{#AppMutexName}') then
      Break;
    Sleep(200);
  end;
  Result := not CheckForMutexes('{#AppMutexName}');
end;

function InitializeSetup: Boolean;
begin
  { En silencio lo ha lanzado AxisHub, que se está cerrando. }
  if WizardSilent then
    Result := WaitForExit(30)
  else
  begin
    Result := WaitForExit(0);
    while not Result do
    begin
      if MsgBox(CustomMessage('CloseFirst'), mbInformation, MB_OKCANCEL) = IDCANCEL then
        Exit;
      Result := WaitForExit(1);
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssDone then
    Finished := True;
end;

{ Si la actualización falla, se vuelve a abrir la versión que había, que lo explicará. }
procedure DeinitializeSetup;
var
  Exe: String;
  Code: Integer;
begin
  if Finished or not MustRelaunch then
    Exit;
  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppKey}_is1', 'InstallLocation', Exe) then
  begin
    Exe := AddBackslash(Exe) + 'AxisHub.exe';
    if FileExists(Exe) then
      Exec(Exe, '', '', SW_SHOWNORMAL, ewNoWait, Code);
  end;
end;

function InitializeUninstall: Boolean;
begin
  if UninstallSilent then
    Result := WaitForExit(5)
  else
  begin
    Result := WaitForExit(0);
    while not Result do
    begin
      if MsgBox(CustomMessage('CloseFirst'), mbInformation, MB_OKCANCEL) = IDCANCEL then
        Exit;
      Result := WaitForExit(1);
    end;
  end;
end;
