; Instalador do Synapse (Inno Setup). Uso: iscc /DVersao=0.1.0 synapse.iss
[Setup]
AppId={{9D2F6C1E-5B7A-4E55-9C1B-3A8D7F0E2B41}
AppName=Synapse
AppVersion={#Versao}
AppPublisher=Duan Lee
AppPublisherURL=https://github.com/DuanLeeDom/Synapse-Rust
DefaultDirName={autopf}\Synapse
DefaultGroupName=Synapse
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE-MIT
SetupIconFile=..\..\assets\app-icon\synapse.ico
UninstallDisplayIcon={app}\synapse.exe
OutputDir=..\..\dist
OutputBaseFilename=Synapse-{#Versao}-windows-x64-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\..\target\release\synapse.exe"; DestDir: "{app}"
Source: "..\..\target\release\synapse-cli.exe"; DestDir: "{app}"
Source: "..\..\LICENSE-*"; DestDir: "{app}"
Source: "..\..\NOTICE"; DestDir: "{app}"
Source: "..\..\assets\fonts\OFL-*.txt"; DestDir: "{app}"

[Icons]
Name: "{group}\Synapse"; Filename: "{app}\synapse.exe"
Name: "{autodesktop}\Synapse"; Filename: "{app}\synapse.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\synapse.exe"; Description: "{cm:LaunchProgram,Synapse}"; Flags: nowait postinstall skipifsilent
