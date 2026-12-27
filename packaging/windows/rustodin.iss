; Inno Setup script. CI runs it as:
;   ISCC /DVersion=0.1.0 /DArch=x64 /DSource=dist packaging\windows\rustodin.iss

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef Source
  #define Source "dist"
#endif

[Setup]
AppId={{8E1C6C0B-7B0D-4B5E-9C57-2B6F0D7A9E31}
AppName=Rustodin
AppVersion={#Version}
AppPublisher=Rustodin contributors
AppPublisherURL=https://github.com/xiaowin9556/rustodin
DefaultDirName={autopf}\Rustodin
DefaultGroupName=Rustodin
DisableProgramGroupPage=yes
; Installs for the current user. No administrator rights are needed.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
SourceDir=..\..
OutputDir=out
OutputBaseFilename=Rustodin-setup-{#Arch}
SetupIconFile=assets\icons\rustodin.ico
UninstallDisplayIcon={app}\rustodin.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Rustodin"; Filename: "{app}\rustodin.exe"
Name: "{autodesktop}\Rustodin"; Filename: "{app}\rustodin.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\rustodin.exe"; Description: "{cm:LaunchProgram,Rustodin}"; Flags: nowait postinstall skipifsilent
