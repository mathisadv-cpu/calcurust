; Installateur Windows de RustCalc (Inno Setup 6).
; Compilation : ISCC /DAppVersion=1.2.3 installer\rustcalc.iss
#ifndef AppVersion
  #error Indiquez la version avec /DAppVersion=X.Y.Z
#endif

[Setup]
AppId={{6B0E3C52-8D5B-4E0B-9C1D-2F6A7C1E9A41}
AppName=RustCalc
AppVersion={#AppVersion}
AppPublisher=mathisadv-cpu
AppPublisherURL=https://github.com/mathisadv-cpu/rustcalc
VersionInfoVersion={#AppVersion}
; Installation par utilisateur : pas de droits administrateur, et l'application
; peut remplacer son propre exécutable lors des mises à jour automatiques.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\RustCalc
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
MinVersion=10.0
OutputDir=..\target\installer
OutputBaseFilename=rustcalc-setup
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\rustcalc.exe
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
fr.CalcKey=Ouvrir RustCalc avec la touche Calculatrice du clavier
en.CalcKey=Open RustCalc with the keyboard's Calculator key

[Tasks]
Name: "calckey"; Description: "{cm:CalcKey}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; Avant la 1.3.0, l'application s'appelait Calcurust (même AppId, donc même dossier).
Type: files; Name: "{app}\calcurust.exe"
Type: files; Name: "{app}\calcurust.old"
Type: files; Name: "{autoprograms}\Calcurust.lnk"
Type: files; Name: "{autodesktop}\Calcurust.lnk"

[Files]
Source: "..\target\release\rustcalc.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\RustCalc"; Filename: "{app}\rustcalc.exe"
Name: "{autodesktop}\RustCalc"; Filename: "{app}\rustcalc.exe"; Tasks: desktopicon

[Registry]
; 18 = APPCOMMAND_LAUNCH_APP2, la touche Calculatrice. Sans cette clé, Windows rouvre la sienne.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\18"; ValueType: string; ValueName: "ShellExecute"; ValueData: "{app}\rustcalc.exe"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: calckey

[Run]
Filename: "{app}\rustcalc.exe"; Description: "{cm:LaunchProgram,RustCalc}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Ancienne version laissée par une mise à jour automatique.
Type: files; Name: "{app}\rustcalc.old"
