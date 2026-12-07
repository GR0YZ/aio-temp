; ---------------------------------------------------------------------------
;  AIO-Temp — установщик (Inno Setup 6)
;  Сборка:  iscc.exe aio-temp.iss
; ---------------------------------------------------------------------------

#define AppName        "AIO-Temp"
#define AppVersion     "1.0.1"
#define AppPublisher   "Groyz-soft"
#define AppURL         "https://github.com/Groyz-soft/aio-temp"

; Ищем папку с готовыми бинарниками: в репозитории это корень проекта,
; в рабочей папке сборки — release-src.
#if FileExists(AddBackslash(SourcePath) + "..\LICENSE")
  #define SrcDir ".."
#else
  #define SrcDir "..\release-src"
#endif

#define AssetsDir AddBackslash(SourcePath) + "assets"
#define ToolsDir  AddBackslash(SourcePath) + "tools"

[Setup]
AppId={{A7F3C1D2-5B84-4E96-8C2A-1D9E6F4B7A35}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
AppCopyright=MIT License, 2026 {#AppPublisher}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
LicenseFile={#SrcDir}\LICENSE
OutputDir=output
OutputBaseFilename={#AppName}-{#AppVersion}-setup
SetupIconFile={#SrcDir}\app.ico
UninstallDisplayIcon={app}\AIO-Temp.exe
UninstallDisplayName={#AppName} {#AppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
WizardImageFile={#AssetsDir}\wizard.bmp
WizardSmallImageFile={#AssetsDir}\wizard-small.bmp
WizardImageStretch=no
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=no
RestartApplications=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
AllowNoIcons=yes
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
VersionInfoCopyright=MIT License, 2026 {#AppPublisher}

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
russian.WelcomeLabel1=Установка [name]
russian.WelcomeLabel2=Эта программа выводит температуру процессора на экран водянки и в системный трей.%n%nЗамена LOVINGCOOL Display: 2 процесса вместо 5, около 40 МБ ОЗУ вместо 330 МБ и почти без нагрузки на процессор.%n%nДля работы нужны Windows 10/11 x64 и права администратора.
russian.FinishedLabel=Установка [name] завершена.%n%nЗначок в трее показывает температуру, экран водянки обновляется каждые 0,2 секунды. Открыть папку программы можно из контекстного меню значка.
russian.ConfirmUninstall=Удалить [name] и остановить программу?

[Tasks]
Name: "autostart"; Description: "Запускать AIO-Temp при входе в Windows (рекомендуется)"; GroupDescription: "Автозапуск:"; Flags: checkedonce
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Ярлыки:"; Flags: unchecked

[Files]
Source: "{#SrcDir}\AIO-Temp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\Newtonsoft.Json.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\app.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\app.manifest"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SrcDir}\SDK\VC#\SystemInfos\vs2008\bin\x64\Release\*"; DestDir: "{app}\SDK\VC#\SystemInfos\vs2008\bin\x64\Release"; Flags: ignoreversion recursesubdirs
Source: "{#ToolsDir}\register-task.ps1"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#ToolsDir}\unregister-task.ps1"; DestDir: "{app}\tools"; Flags: ignoreversion

[InstallDelete]
; Старые версии могли оставить лишние файлы — папку SDK перезаписываем целиком.
Type: filesandordirs; Name: "{app}\SDK"

[Icons]
Name: "{group}\AIO-Temp"; Filename: "{app}\AIO-Temp.exe"; Comment: "Температура CPU в трее"
Name: "{group}\Справка (README)"; Filename: "{sys}\notepad.exe"; Parameters: """{app}\README.md"""
Name: "{group}\Удалить AIO-Temp"; Filename: "{uninstallexe}"
Name: "{autodesktop}\AIO-Temp"; Filename: "{app}\AIO-Temp.exe"; Tasks: desktopicon

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\tools\register-task.ps1"""; StatusMsg: "Настраиваю автозапуск при входе..."; Flags: runhidden waituntilterminated; Tasks: autostart
Filename: "{app}\AIO-Temp.exe"; Description: "Запустить AIO-Temp"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\aio-temp.log"
Type: dirifempty; Name: "{app}"

[UninstallRun]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\tools\unregister-task.ps1"""; Flags: runhidden waituntilterminated; RunOnceId: "RemoveScheduledTask"

[Code]
procedure StopApp;
var
  ResultCode: Integer;
  Taskkill: String;
begin
  Taskkill := ExpandConstant('{sys}\taskkill.exe');
  Exec(Taskkill, '/F /IM AIO-Temp.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(Taskkill, '/F /IM SystemInfos.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(400);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    StopApp;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    StopApp;
end;
