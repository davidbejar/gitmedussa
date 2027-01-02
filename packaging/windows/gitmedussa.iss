; Inno Setup script for gitMedussa. Compile with:
;   ISCC /DAppVersion=0.0.0 /DArch=x64|arm64 /DSourceExe=<path to gitmedussa.exe>
;        /DNoticesFile=<path to THIRD-PARTY-NOTICES.txt> /DOutDir=<dir> gitmedussa.iss
#ifndef AppVersion
  #error Pass /DAppVersion=<version>
#endif
#ifndef Arch
  #error Pass /DArch=x64 or /DArch=arm64
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to gitmedussa.exe>
#endif
#ifndef NoticesFile
  #error Pass /DNoticesFile=<path to the file made by packaging/notices/notices.py>
#endif
#ifndef OutDir
  #define OutDir "."
#endif

[Setup]
; Fixed for ever: it names the uninstall entry, so a new version upgrades the old one.
AppId={{E7254BE4-BD86-4A5B-8154-92554C5B60B9}
AppName=gitMedussa
AppVersion={#AppVersion}
AppPublisher=gitMedussa
DefaultDirName={autopf}\gitMedussa
DisableProgramGroupPage=yes
DisableDirPage=auto
; Per user, no administrator rights: {autopf} becomes %LOCALAPPDATA%\Programs, the uninstall
; entry goes to HKCU.
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
SetupIconFile=..\icons\gitmedussa.ico
UninstallDisplayIcon={app}\gitmedussa.exe
UninstallDisplayName=gitMedussa
OutputDir={#OutDir}
OutputBaseFilename=gitmedussa-{#AppVersion}-windows-{#Arch}-setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "gitmedussa.exe"; Flags: ignoreversion
; The third-party notices (ADR-0134), beside the program: the About window opens this file.
Source: "{#NoticesFile}"; DestDir: "{app}"; DestName: "THIRD-PARTY-NOTICES.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\gitMedussa"; Filename: "{app}\gitmedussa.exe"

[Run]
Filename: "{app}\gitmedussa.exe"; Description: "Start gitMedussa"; Flags: nowait postinstall skipifsilent
