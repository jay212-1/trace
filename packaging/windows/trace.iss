#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{99D65547-4645-4F92-935C-27F9549C5BF7}
AppName=Trace
AppVersion={#AppVersion}
AppPublisher=Cheter
DefaultDirName={autopf}\Showtime Suite\Trace
DefaultGroupName=Trace
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=Trace-Setup-{#AppVersion}
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\trace.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\stage\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Trace"; Filename: "{app}\trace.exe"
Name: "{autodesktop}\Trace"; Filename: "{app}\trace.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\.sigtrace"; ValueType: string; ValueData: "Trace.Plan"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Trace.Plan"; ValueType: string; ValueData: "Trace plan"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Trace.Plan\DefaultIcon"; ValueType: string; ValueData: "{app}\trace.exe,0"
Root: HKA; Subkey: "Software\Classes\Trace.Plan\shell\open\command"; ValueType: string; ValueData: """{app}\trace.exe"" ""%1"""

[Run]
Filename: "{app}\trace.exe"; Description: "{cm:LaunchProgram,Trace}"; Flags: nowait postinstall; Check: StartAfterwards

[Code]
// Showtime Suite passes /START=0 so that "Update all" does not open every app.
function StartAfterwards: Boolean;
begin
  Result := ExpandConstant('{param:START|1}') <> '0';
end;
