; Per-user installer: no administrator rights needed.
[Setup]
AppId={{7C1B6E2A-9F4D-4B8E-A3C5-1D2E8F90AB47}
AppName=Timor
AppVersion={#Version}
AppPublisher=Timor
DefaultDirName={autopf}\Timor
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\out
OutputBaseFilename=TimorSetup
UninstallDisplayIcon={app}\Timor.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "..\out\Timor.exe"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; A fresh install wins over a previously selected update.
Type: files; Name: "{localappdata}\Timor\active.txt"

[Icons]
Name: "{autoprograms}\Timor"; Filename: "{app}\Timor.exe"
Name: "{autodesktop}\Timor"; Filename: "{app}\Timor.exe"

[Registry]
; Remove the autostart entry on uninstall (the app creates it on request).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "TimorDesktop"; ValueType: none; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\Timor.exe"; Description: "Запустить Timor"; Flags: nowait postinstall skipifsilent unchecked

