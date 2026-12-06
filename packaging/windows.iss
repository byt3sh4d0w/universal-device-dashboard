#ifndef DashboardVersion
  #define DashboardVersion "0.1.0"
#endif

#define DashboardName "Universal Device Dashboard"
#define DashboardExe "universal-device-dashboard.exe"

[Setup]
AppId=io.universal-device-dashboard.desktop
AppName={#DashboardName}
AppVersion={#DashboardVersion}
DefaultDirName={localappdata}\Programs\{#DashboardName}
UninstallDisplayIcon={app}\{#DashboardExe}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
SetupIconFile=..\src-tauri\icons\icon.ico
OutputDir=..\build\windows
OutputBaseFilename=universal-device-dashboard-{#DashboardVersion}-x64-setup
Compression=lzma2
SolidCompression=yes

[Files]
Source: "..\src-tauri\target\release\{#DashboardExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\src-tauri\target\release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Icons]
Name: "{autoprograms}\{#DashboardName}"; Filename: "{app}\{#DashboardExe}"
Name: "{autodesktop}\{#DashboardName}"; Filename: "{app}\{#DashboardExe}"; Tasks: desktopicon
