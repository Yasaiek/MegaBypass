; Inno Setup: MegaBypass-Setup.exe. Instaluje tylko dla bieżącego użytkownika, bez uprawnień administratora.
; ISCC /DVersion=1.0.0 installer\megabypass.iss   (oczekuje gotowego dist\MegaBypass)
; Z dodatkiem /DLight=1 powstaje MegaBypass-Update.exe: mała aktualizacja bez folderu tools, tylko na już zainstalowany program.
#ifndef Version
  #define Version "0.0.0"
#endif
[Setup]
AppId={{6E0B4E0C-3D5B-4C57-9A1C-6C3A1E5B7F42}
AppName=MegaBypass
AppVersion={#Version}
AppVerName=MegaBypass {#Version}
AppPublisher=Yasaiek
AppPublisherURL=https://github.com/Yasaiek/MegaBypass
AppSupportURL=https://github.com/Yasaiek/MegaBypass/issues
DefaultDirName={autopf}\MegaBypass
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableDirPage=auto
LicenseFile=..\LICENSE
OutputDir=..\dist
#ifdef Light
OutputBaseFilename=MegaBypass-Update
#else
OutputBaseFilename=MegaBypass-Setup
#endif
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\MegaBypass.exe
Compression=lzma2/max
SolidCompression=yes
LZMANumBlockThreads=4
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
RestartApplications=no
WizardStyle=modern
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[InstallDelete]
; wersje 1.x: Python i Qt, już niepotrzebne
Type: filesandordirs; Name: "{app}\_internal"
Type: filesandordirs; Name: "{app}\extensions"
#ifndef Light
; pełny instalator przynosi komplet narzędzi, więc stare nie mają po co zostawać
Type: filesandordirs; Name: "{app}\tools"
#endif

[Files]
#ifdef Light
Source: "..\dist\MegaBypass\*"; Excludes: "\tools"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
#else
Source: "..\dist\MegaBypass\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
#endif
#ifndef Light
Source: "..\dist\webview2.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView
#endif

[Icons]
Name: "{autoprograms}\MegaBypass"; Filename: "{app}\MegaBypass.exe"
Name: "{autodesktop}\MegaBypass"; Filename: "{app}\MegaBypass.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "MegaBypassSowka"; Flags: uninsdeletevalue dontcreatekey

[Run]
#ifndef Light
Filename: "{tmp}\webview2.exe"; Parameters: "/silent /install"; StatusMsg: "Microsoft Edge WebView2"; Flags: waituntilterminated; Check: NeedsWebView
#endif
Filename: "{app}\MegaBypass.exe"; Description: "{cm:LaunchProgram,MegaBypass}"; Flags: nowait postinstall skipifsilent
; po cichej aktualizacji z programu: włącz go z powrotem tak, jak był (okno albo tylko ikona przy zegarze)
Filename: "{app}\MegaBypass.exe"; Parameters: "{code:RelaunchArgs}"; Flags: nowait; Check: Relaunch

[Code]
function OpenProcess(Access: DWORD; Inherit: BOOL; Pid: DWORD): THandle; external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Ms: DWORD): DWORD; external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL; external 'CloseHandle@kernel32.dll stdcall';

{ WebView2 jest w Windows 11 i w aktualnym Windows 10; na starszych trzeba go dołożyć }
function NeedsWebView(): Boolean;
var
  V: String;
begin
  Result := not ((RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', V) and (V <> '') and (V <> '0.0.0.0'))
    or (RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', V) and (V <> '') and (V <> '0.0.0.0')));
end;

function InitializeSetup(): Boolean;
var
  Pid: Integer;
  H: THandle;
begin
  { aktualizacja z programu: poczekaj, aż zapisze kolejkę i się zamknie }
  Pid := StrToIntDef(ExpandConstant('{param:waitpid|0}'), 0);
  if Pid > 0 then begin
    H := OpenProcess($00100000, False, Pid);
    if H <> 0 then begin
      WaitForSingleObject(H, 60000);
      CloseHandle(H);
    end;
    Sleep(1500);
  end;
  Result := True;
end;

#ifdef Light
{ Mała aktualizacja nie ma narzędzi do filmów, więc bez zainstalowanego programu nie ma sensu }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if FileExists(ExpandConstant('{app}\tools\yt-dlp.exe')) then Result := ''
  else Result := 'This is only an update for an installed MegaBypass. Please download MegaBypass-Setup.exe instead.';
end;
#endif

function Relaunch(): Boolean;
begin
  Result := ExpandConstant('{param:relaunch|}') <> '';
end;

function RelaunchArgs(Param: String): String;
begin
  if ExpandConstant('{param:relaunch|}') = 'tray' then Result := '--tray' else Result := '';
end;

[UninstallDelete]
Type: filesandordirs; Name: "{app}\tools"
