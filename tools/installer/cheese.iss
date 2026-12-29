; The Windows installer, made by tools/bundle.py: iscc /DVersion=1.2.3 /DFolder=... /DOut=... cheese.iss
; Installs for one player only, so that neither installing nor updating ever needs administrator rights.
#define Name "Cheese Wheelie"
[Setup]
; never change this: it is how an update finds the installed game
AppId={{8D1B5C0E-6B0B-4E0C-9C55-0C6C3E8F7A21}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher={#Name}
AppPublisherURL=https://github.com/AyushChauhan9389/cheese-wheelie
VersionInfoVersion={#Version}
DefaultDirName={autopf}\{#Name}
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\{#Name}.exe
UninstallDisplayName={#Name}
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
OutputDir={#Out}
OutputBaseFilename=Cheese-Wheelie-{#Version}-Setup
[Tasks]
Name: desktop; Description: "Put a shortcut on the desktop"
[InstallDelete]
; files that a new version no longer has
Type: filesandordirs; Name: "{app}\assets"
[Files]
Source: "{#Folder}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Name}.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Name}.exe"; Tasks: desktop
[Run]
Filename: "{app}\{#Name}.exe"; Description: "Play now"; Flags: nowait postinstall skipifsilent
; after an update started by the game
Filename: "{app}\{#Name}.exe"; Flags: nowait; Check: Reopen
[UninstallDelete]
; downloaded files; best times and settings in %APPDATA% stay
Type: filesandordirs; Name: "{localappdata}\{#Name}"
[Code]
function Reopen: Boolean; begin Result := WizardSilent and (ExpandConstant('{param:REOPEN|0}') = '1'); end;
