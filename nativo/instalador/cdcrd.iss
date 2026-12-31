; Instalador de la aplicación nativa de CDCRD-Digital (Inno Setup 6).
; Se compila con construir.ps1, que pasa la versión y la carpeta de los ejecutables.

#ifndef VersionApp
  #error Compile con construir.ps1: falta /DVersionApp
#endif

#define Nombre "CDCRD-Digital"
#define Ventana "cdcrd-ventana.exe"
#define Consola "cdcrd.exe"
#define Extension ".cdcrd"
#define TipoArchivo "CDCRD.Proyecto"
#define Sitio "https://github.com/dashy2004/CDCRD-Digital"

[Setup]
; No cambiar AppId: es lo que permite actualizar encima de una versión anterior.
AppId={{1B73E14C-577D-4429-9356-40FFCB7147D5}
AppName={#Nombre}
AppVersion={#VersionApp}
AppVerName={#Nombre} {#VersionApp}
AppPublisher={#Nombre}
AppPublisherURL={#Sitio}
AppSupportURL={#Sitio}
VersionInfoVersion={#VersionNumerica}

; Por usuario: sin administrador y sin opción de pedirlo.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Nombre}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no

UninstallDisplayName={#Nombre}
UninstallDisplayIcon={app}\{#Ventana}
OutputBaseFilename=CDCRD-Instalador
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#DirBin}\{#Ventana}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#DirBin}\{#Consola}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENCIA.txt"; Flags: ignoreversion
Source: "..\..\NOTICE"; DestDir: "{app}"; DestName: "AVISO.txt"; Flags: ignoreversion

[Icons]
; Se arranca en Documentos para que los proyectos no caigan en la carpeta del programa.
Name: "{autoprograms}\{#Nombre}"; Filename: "{app}\{#Ventana}"; WorkingDir: "{userdocs}"
Name: "{autodesktop}\{#Nombre}"; Filename: "{app}\{#Ventana}"; WorkingDir: "{userdocs}"; Tasks: escritorio

[Registry]
; Con PrivilegesRequired=lowest, HKA es siempre HKCU.
Root: HKA; Subkey: "Software\Classes\{#Extension}"; ValueType: string; ValueName: ""; ValueData: "{#TipoArchivo}"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\{#Extension}\OpenWithProgids"; ValueType: string; ValueName: "{#TipoArchivo}"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\{#TipoArchivo}"; ValueType: string; ValueName: ""; ValueData: "Proyecto de CDCRD"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#TipoArchivo}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#Ventana}"" ""%1"""

[Run]
Filename: "{app}\{#Ventana}"; Description: "{cm:LaunchProgram,{#Nombre}}"; WorkingDir: "{userdocs}"; Flags: nowait postinstall skipifsilent

; Sin [UninstallDelete]: solo se borra lo que se instaló. Los proyectos y documentos
; del usuario quedan donde estén, aunque alguno esté en la carpeta del programa.

[Code]
// CloseApplications solo actúa al instalar. Al desinstalar, un .exe abierto no se puede
// borrar y sin administrador quedaría en el equipo, ya sin entrada para quitarlo.
function EnUso(const Nombre: String): Boolean;
var
  Ruta: String;
  Archivo: TFileStream;
begin
  Result := False;
  Ruta := ExpandConstant('{app}\') + Nombre;
  if not FileExists(Ruta) then
    Exit;
  try
    Archivo := TFileStream.Create(Ruta, fmOpenReadWrite or fmShareDenyNone);
    Archivo.Free;
  except
    Result := True;
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  while Result and (EnUso('{#Ventana}') or EnUso('{#Consola}')) do
    Result := SuppressibleMsgBox('{#Nombre} está abierto. Ciérrelo y pulse Reintentar.',
      mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;
