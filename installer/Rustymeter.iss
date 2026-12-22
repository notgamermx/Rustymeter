#ifndef MyAppVersion
  #define MyAppVersion "0.2.0"
#endif

[Setup]
AppId={{8D6B4F6A-2F2A-4D7F-9D6E-2E31E8E4A7C1}
AppName=Rustymeter
AppVersion={#MyAppVersion}
AppMutex=Rustymeter_SingleInstance_Mutex
CloseApplications=yes
CloseApplicationsFilter=*.exe,*.dll
AppPublisher=notgamermx
AppPublisherURL=https://github.com/notgamermx/Rustymeter
AppSupportURL=https://github.com/notgamermx/Rustymeter/issues
AppUpdatesURL=https://github.com/notgamermx/Rustymeter/releases
DefaultDirName={autopf}\Rustymeter
DefaultGroupName=Rustymeter
AllowNoIcons=yes
DisableWelcomePage=no
DisableDirPage=no
DisableProgramGroupPage=no
DisableReadyPage=no
LicenseFile=..\README.md
OutputDir=..\dist
OutputBaseFilename=Rustymeter-{#MyAppVersion}-setup
SetupIconFile=..\assets\Rustymeter.ico
UninstallDisplayIcon={app}\Rustymeter.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "startup"; Description: "Start Rustymeter automatically with &Windows"; GroupDescription: "Startup options:"
Name: "assocrmskin"; Description: "Associate &.rmskin files with Rustymeter (double-click to install and launch)"; GroupDescription: "File associations:"

[Files]
Source: "..\dist\Rustymeter\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Rustymeter"; Filename: "{app}\Rustymeter.exe"
Name: "{group}\Uninstall Rustymeter"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Rustymeter"; Filename: "{app}\Rustymeter.exe"; Tasks: desktopicon

[Registry]
; Optional start with Windows
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Rustymeter"; ValueData: """{app}\Rustymeter.exe"""; Flags: uninsdeletevalue; Tasks: startup

; Associate .rmskin so double-clicking launches Rustymeter directly
Root: HKA; Subkey: "Software\Classes\.rmskin"; ValueType: string; ValueName: ""; ValueData: "Rustymeter.SkinPackage"; Flags: uninsdeletevalue; Tasks: assocrmskin
Root: HKA; Subkey: "Software\Classes\.rmskin\OpenWithProgids"; ValueType: string; ValueName: "Rustymeter.SkinPackage"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assocrmskin
Root: HKA; Subkey: "Software\Classes\Rustymeter.SkinPackage"; ValueType: string; ValueName: ""; ValueData: "Rustymeter Skin Package"; Flags: uninsdeletekey; Tasks: assocrmskin
Root: HKA; Subkey: "Software\Classes\Rustymeter.SkinPackage\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\SkinInstaller.exe,0"; Tasks: assocrmskin
Root: HKA; Subkey: "Software\Classes\Rustymeter.SkinPackage\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Rustymeter.exe"" ""%1"""; Tasks: assocrmskin
Root: HKA; Subkey: "Software\Classes\Applications\Rustymeter.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Rustymeter.exe"" ""%1"""; Flags: uninsdeletekey; Tasks: assocrmskin

[Run]
Filename: "{app}\Rustymeter.exe"; Description: "Launch Rustymeter"; Flags: nowait postinstall skipifsilent
