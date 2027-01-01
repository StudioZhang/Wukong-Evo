; Wukong Evo 安装脚本（Inno Setup 7）
; 编译（在 installer 目录）：
;   x64:   ISCC.exe wukong-evo.iss
;   arm64: ISCC.exe /DBuildArch=arm64 wukong-evo.iss

#ifndef BuildArch
#define BuildArch "x64"
#endif

#if BuildArch == "arm64"
#define SrcDir "..\target\aarch64-pc-windows-msvc\release"
#define ArchId "arm64"
#else
#define SrcDir "..\target\release"
#define ArchId "x64compatible"
#endif

#define MyAppName "Wukong Evo"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "XYZ Studio"
#define MyAppExeName "wukong-evo.exe"

[Setup]
AppId={{3AF733F1-F832-4415-929F-3CEFD383BE2F
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\WukongEvo
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
; 按用户安装，无需管理员权限
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=WukongEvo-{#MyAppVersion}-{#BuildArch}-Setup
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\assets\app.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
ArchitecturesAllowed={#ArchId}
ArchitecturesInstallIn64BitMode={#ArchId}

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加图标："; Flags: checkedonce

[Files]
Source: "{#SrcDir}\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\app.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\app.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 {#MyAppName}"; Flags: nowait postinstall skipifsilent
