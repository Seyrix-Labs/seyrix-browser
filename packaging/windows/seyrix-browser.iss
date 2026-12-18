; Inno Setup script for the Seyrix Browser Windows installer.
; Build: packaging/windows/build-installer.sh
; Needs WebView2Loader.dll next to the release exe (copied by build.rs).
#define MyAppName "Seyrix Browser"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Seyrix Labs"
#define MyAppExeName "seyrix-browser.exe"

[Setup]
AppId={{8E4C2B1A-7F3D-4A96-9C5E-2D8B1F6A3E70}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\SeyrixBrowser
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\target\release\installer
OutputBaseFilename=SeyrixBrowserSetup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupLogging=yes
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
CloseApplications=yes
AppMutex=SeyrixBrowserSetupMutex

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: checkedonce

[Files]
Source: "..\..\target\release\seyrix-browser.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\target\release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
