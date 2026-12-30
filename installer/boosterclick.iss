#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

[Setup]
; Keep AppId unchanged: it is what lets a new installer update the old version.
AppId={{8F4C2A61-7B3E-4D19-9C55-2E6A1B0F7D34}
AppName=BoosterClick
AppVersion={#AppVersion}
DefaultDirName={autopf}\BoosterClick
DefaultGroupName=BoosterClick
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=BoosterClick-Setup
UninstallDisplayIcon={app}\boosterclick.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\boosterclick.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"

[Icons]
Name: "{group}\BoosterClick"; Filename: "{app}\boosterclick.exe"
Name: "{autodesktop}\BoosterClick"; Filename: "{app}\boosterclick.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\boosterclick.exe"; Description: "{cm:LaunchProgram,BoosterClick}"; Flags: nowait postinstall skipifsilent
