#ifndef AppVersion
  #error AppVersion is required
#endif

[Setup]
AppId=TonyInuma.HoloDesk
AppName=HoloDesk
AppPublisher=tonyinuma
AppPublisherURL=https://github.com/tonyinuma/holodesk
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}.0
AppVerName=HoloDesk {#AppVersion}
DefaultDirName={localappdata}\Programs\HoloDesk
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
DisableWelcomePage=no
AllowNoIcons=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
AppMutex=Local\HoloDesk.Installed.Tray
SetupMutex=Local\HoloDesk.Installer
CloseApplications=no
RestartApplications=no
AlwaysRestart=no
UninstallDisplayIcon={app}\HoloDesk.exe
UninstallDisplayName=HoloDesk
Uninstallable=yes
UsePreviousTasks=yes
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=HoloDesk-Setup
OutputDir=..\dist

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
WelcomeLabel1=Instalar HoloDesk {#AppVersion}
WelcomeLabel2=Esta copia se instala solo para tu usuario. Podrás abrir HoloDesk desde Inicio y quitarlo desde Aplicaciones instaladas.%n%nEl inicio con Windows es opcional. El asistente no abrirá la aplicación al terminar.%n%nSi usas la portable, ciérrala desde su menú antes de abrir la edición instalada.
ReadyLabel1=Revisa los cambios para tu usuario antes de continuar.

[Tasks]
Name: "startup"; Description: "Iniciar HoloDesk en la bandeja al entrar en Windows"; GroupDescription: "Inicio de sesión"; Flags: unchecked

[Files]
Source: "..\target\package\HoloDesk.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\HoloDesk"; Filename: "{app}\HoloDesk.exe"; WorkingDir: "{app}"; Flags: uninsneveruninstall

[Code]
const
  ProductKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TonyInuma.HoloDesk_is1';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  Busy = 'Local\HoloDesk.Installed.Tray';
  ConfigHeader = '# HoloDesk preferences v1';

var
  HadStartup: Boolean;

function Attributes(Path: String): Cardinal;
  external 'GetFileAttributesW@kernel32.dll stdcall';

function SafeEntry(Path: String): Boolean;
var
  Attr: Cardinal;
  Err: Integer;
begin
  Attr := Attributes(Path);
  Err := DLLGetLastError;
  if Attr = $FFFFFFFF then
    Result := (Err = 2) or (Err = 3)
  else
    Result := (Attr and $400) = 0;
end;

function AppDir: String;
begin
  Result := ExpandConstant('{localappdata}\Programs\HoloDesk');
end;

function BinaryPath: String;
begin
  Result := AppDir + '\HoloDesk.exe';
end;

function LinkPath: String;
begin
  Result := ExpandConstant('{userprograms}\HoloDesk.lnk');
end;

function SafePaths: Boolean;
begin
  Result :=
    (CompareText(ExpandConstant('{app}'), AppDir) = 0) and
    SafeEntry(ExpandConstant('{localappdata}')) and
    SafeEntry(ExtractFileDir(AppDir)) and SafeEntry(AppDir) and
    SafeEntry(BinaryPath) and SafeEntry(AppDir + '\unins000.exe') and
    SafeEntry(AppDir + '\unins000.dat') and
    SafeEntry(ExtractFileDir(LinkPath)) and SafeEntry(LinkPath);
end;

function IsRegistered: Boolean;
var
  Previous: String;
begin
  Result := RegQueryStringValue(HKCU, ProductKey, 'InstallLocation', Previous) and
    (CompareText(RemoveBackslashUnlessRoot(Previous), AppDir) = 0);
end;

function OwnedFile(Path, Value: String): Boolean;
var
  Hash: String;
begin
  Result := SafeEntry(Path) and FileExists(Path) and
    RegQueryStringValue(HKCU, ProductKey, Value, Hash) and
    (CompareText(Hash, GetSHA256OfFile(Path)) = 0);
end;

function StartupMatches: Boolean;
var
  Value: String;
begin
  Result := RegQueryStringValue(HKCU, RunKey, 'HoloDesk', Value) and
    (Value = '"' + BinaryPath + '"');
end;

function OwnStartup: Boolean;
var
  Owner: String;
begin
  Result := RegQueryStringValue(HKCU, ProductKey, 'HDStartup', Owner) and
    (Owner = '1') and StartupMatches;
end;

function EmptyFolder(Path: String): Boolean;
var
  Entry: TFindRec;
begin
  Result := True;
  if FindFirst(Path + '\*', Entry) then
  try
    repeat
      if (Entry.Name <> '.') and (Entry.Name <> '..') then begin
        Result := False;
        Break;
      end;
    until not FindNext(Entry);
  finally
    FindClose(Entry);
  end;
end;

function InitializeSetup: Boolean;
begin
  Result := not (WizardSilent and CheckForMutexes(Busy));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := 'Cierra HoloDesk instalado desde la bandeja antes de continuar.';
  if CheckForMutexes(Busy) then Exit;
  Result := 'La ruta de instalación no es la prevista o contiene un enlace. No se hicieron cambios.';
  if not SafePaths then Exit;
  Result := 'Se encontró una instalación desconocida o modificada. Revisa los archivos antes de continuar.';
  if RegKeyExists(HKCU, ProductKey) then begin
    if not IsRegistered then Exit;
    if FileExists(BinaryPath) and not OwnedFile(BinaryPath, 'HDBinary') then Exit;
  end else if not EmptyFolder(AppDir) then Exit;
  Result := 'Ya existe otro acceso HoloDesk en Inicio. No se sustituirá.';
  if FileExists(LinkPath) and not OwnedFile(LinkPath, 'HDLink') then Exit;
  Result := 'La entrada de inicio HoloDesk pertenece a otro programa. Desmarca el inicio con Windows.';
  { Inno may replace the previous uninstall key during an upgrade. }
  HadStartup := OwnStartup;
  if WizardIsTaskSelected('startup') and RegValueExists(HKCU, RunKey, 'HoloDesk') and
    not HadStartup then Exit;
  Result := '';
end;

procedure Remember(Name, Value: String);
begin
  if not RegWriteStringValue(HKCU, ProductKey, Name, Value) then
    RaiseException('No se pudo registrar HoloDesk para este usuario.');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  WasOurs: Boolean;
begin
  if CurStep <> ssPostInstall then Exit;
  WasOurs := HadStartup and StartupMatches;
  Remember('HDBinary', GetSHA256OfFile(BinaryPath));
  Remember('HDLink', GetSHA256OfFile(LinkPath));
  if WizardIsTaskSelected('startup') then begin
    if not WasOurs then begin
      if RegValueExists(HKCU, RunKey, 'HoloDesk') then
        RaiseException('La entrada de inicio está ocupada.');
      if not RegWriteStringValue(HKCU, RunKey, 'HoloDesk', '"' + BinaryPath + '"') then
        RaiseException('No se pudo registrar el inicio opcional.');
    end;
    Remember('HDStartup', '1');
  end else begin
    if WasOurs and not RegDeleteValue(HKCU, RunKey, 'HoloDesk') then
      RaiseException('No se pudo retirar el inicio automático de HoloDesk.');
    Remember('HDStartup', '0');
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := not (UninstallSilent and CheckForMutexes(Busy));
  if not Result then Exit;
  Result := SafePaths and IsRegistered and
    (not FileExists(BinaryPath) or OwnedFile(BinaryPath, 'HDBinary'));
  if not Result and not UninstallSilent then
    MsgBox('La ruta o el ejecutable ya no pertenecen a esta instalación. Por seguridad se canceló la desinstalación.', mbError, MB_OK);
end;

procedure OptionalPreferences;
var
  Dir, Path: String;
  Lines: TArrayOfString;
  Purge: Boolean;
  FileBytes: Int64;
begin
  Dir := ExpandConstant('{userappdata}\HoloDesk');
  Path := Dir + '\config.toml';
  if not SafeEntry(ExtractFileDir(Dir)) or not SafeEntry(Dir) or not SafeEntry(Path) then Exit;
  if not FileSize64(Path, FileBytes) then Exit;
  if (FileBytes > 4096) or not LoadStringsFromFile(Path, Lines) then Exit;
  if GetArrayLength(Lines) = 0 then Exit;
  if Lines[0] <> ConfigHeader then Exit;
  if UninstallSilent then
    Purge := ExpandConstant('{param:PURGEPREFERENCES|0}') = '1'
  else
    Purge := MsgBox('¿Eliminar también tus ajustes de imagen y el atajo guardado de HoloDesk?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  if Purge and SafeEntry(Dir) and SafeEntry(Path) then begin
    if DeleteFile(Path) then RemoveDir(Dir);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usUninstall then Exit;
  if OwnStartup then RegDeleteValue(HKCU, RunKey, 'HoloDesk');
  if OwnedFile(LinkPath, 'HDLink') then DeleteFile(LinkPath);
  OptionalPreferences;
end;
