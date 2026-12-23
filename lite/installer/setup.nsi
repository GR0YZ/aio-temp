Unicode true
RequestExecutionLevel admin
ManifestSupportedOS all
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "WordFunc.nsh"
!define APP "AIO-Temp Lite"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\AIO-Temp Lite"
!define PIO "Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO"
!define PS "$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe"
Name "AIO-Temp Lite 1.2"
OutFile "..\AIO-Temp-Lite-1.2-Setup.exe"
InstallDir "$PROGRAMFILES64\AIO-Temp Lite"
BrandingText "AIO-Temp Lite   /   Intel x64"
VIProductVersion "1.2.0.0"
VIAddVersionKey "ProductName" "AIO-Temp Lite"
VIAddVersionKey "FileDescription" "AIO-Temp Lite • Установка"
VIAddVersionKey "FileVersion" "1.2.0"
VIAddVersionKey "LegalCopyright" "AIO-Temp (MIT) • PawnIO © namazso"
ShowInstDetails show
ShowUninstDetails show
Var Ready
!define MUI_ICON "..\app.ico"
!define MUI_UNICON "..\app.ico"
!define MUI_WELCOMEPAGE_TITLE "AIO-Temp Lite для Intel"
!define MUI_WELCOMEPAGE_TEXT "Программа показывает температуру процессора в трее и на USB-экране водяного охлаждения.$\r$\n$\r$\nЕсли для чтения датчика нужен драйвер, мастер установит штатную версию PawnIO 2.2.0 от namazso. Интернет не нужен.$\r$\n$\r$\nЗакройте старую программу через меню значка в трее. Во время установки мастер покажет температуру и результат проверки USB."
!insertmacro MUI_PAGE_WELCOME
!define MUI_COMPONENTSPAGE_TEXT_TOP "Выберите параметры установки. При включении автозапуска задача старой версии AIO-Temp будет приостановлена после успешного чтения датчика."
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchLite
!define MUI_FINISHPAGE_RUN_TEXT "Запустить AIO-Temp Lite"
!define MUI_FINISHPAGE_TEXT "Программа установлена. Для повторной проверки откройте «AIO-Temp Lite → Проверка датчика и экрана» в меню «Пуск»."
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishState
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"

!macro CheckRunning
again:
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "AIO-Temp-SingleInstance") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "AIO-Temp запущен. Нажмите правой кнопкой на значок в трее, выберите «Выход» и нажмите «Повторить»." IDRETRY again
    Abort
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${IsNativeAMD64}
    MessageBox MB_ICONSTOP "Нужна Windows x64 на процессоре Intel."
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
  StrCpy $INSTDIR "$PROGRAMFILES64\AIO-Temp Lite"
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  ${If} $0 < 17763
    MessageBox MB_ICONSTOP "Требуется Windows 10 версии 1809 или новее."
    Abort
  ${EndIf}
  ReadRegStr $0 HKLM "HARDWARE\DESCRIPTION\System\CentralProcessor\0" "VendorIdentifier"
  ${If} $0 != "GenuineIntel"
    MessageBox MB_ICONSTOP "Эта сборка поддерживает только Intel."
    Abort
  ${EndIf}
  StrCpy $Ready 0
  !insertmacro CheckRunning
FunctionEnd

Function un.onInit
  SetShellVarContext all
  SetRegView 64
  !insertmacro CheckRunning
FunctionEnd

Function FinishState
  ${If} $Ready != 1
    ShowWindow $mui.FinishPage.Run 0
    ${IfNot} ${RebootFlag}
      SendMessage $mui.FinishPage.Text ${WM_SETTEXT} 0 "STR:Программа установлена, но датчик не подтвердил температуру. Автозапуск не изменён. После перезагрузки повторите установку. Подробности в файле aio-temp.log в папке программы."
    ${EndIf}
  ${EndIf}
FunctionEnd

Function LaunchLite
  ${If} $Ready == 1
    Exec '"$INSTDIR\AIO-Temp.exe"'
  ${EndIf}
FunctionEnd

Section "AIO-Temp Lite и проверка PawnIO" SEC_APP
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "..\AIO-Temp.exe"
  File "..\LICENSE"
  File "..\README.md"
  File "..\THIRD-PARTY.md"
  File "..\measure.ps1"
  File "startup.ps1"
  File /oname=PawnIO_setup.exe "PawnIO_setup.exe"
  SetOutPath "$INSTDIR\third-party\PawnIO.Modules"
  File /r "..\third-party\PawnIO.Modules\*"
  SetOutPath "$INSTDIR\third-party\PawnIO.Setup"
  File "..\third-party\PawnIO.Setup\COPYING"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "${UNINST}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST}" "DisplayVersion" "1.2.0"
  WriteRegStr HKLM "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST}" "DisplayIcon" "$INSTDIR\AIO-Temp.exe"
  WriteRegStr HKLM "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST}" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\AIO-Temp.exe"
  CreateShortcut "$SMPROGRAMS\${APP}\Проверка датчика и экрана.lnk" "$INSTDIR\AIO-Temp.exe" "--check"
  DetailPrint "Проверка доступа к температуре Intel…"
  StrCpy $0 1
  ExecWait '"$INSTDIR\AIO-Temp.exe" --probe' $0
  ${If} $0 != 0
    ReadRegStr $1 HKLM "${PIO}" "DisplayVersion"
    ${If} $1 == ""
      SetRegView 32
      ReadRegStr $1 HKLM "${PIO}" "DisplayVersion"
      SetRegView 64
    ${EndIf}
    ${VersionCompare} "$1" "2.2.0" $2
    ${If} $1 == ""
    ${OrIf} $2 == 2
      DetailPrint "Установка официального драйвера PawnIO 2.2.0…"
      StrCpy $0 -1
      ClearErrors
      ExecWait '"$INSTDIR\PawnIO_setup.exe" -install -silent' $0
      ${If} $0 == 3010
        SetRebootFlag true
        MessageBox MB_ICONINFORMATION "Для запуска PawnIO требуется перезагрузка. После неё повторите установку для проверки датчика и настройки автозапуска."
        Goto done
      ${ElseIf} $0 != 0
        MessageBox MB_ICONEXCLAMATION "Установщик PawnIO вернул код $0. Если стоит старая версия, запустите PawnIO_setup.exe из архива вручную. Мастер проверит доступ к датчику."
      ${EndIf}
      Sleep 1200
    ${EndIf}
  ${EndIf}
  DetailPrint "Проверка температуры CPU и USB-экрана…"
  StrCpy $0 -1
  ClearErrors
  ExecWait '"$INSTDIR\AIO-Temp.exe" --check' $0
  ${If} ${Errors}
    MessageBox MB_ICONSTOP "Не удалось запустить AIO-Temp.exe. Проверьте доступность .NET Framework и права на запуск."
  ${ElseIf} $0 == 0
    StrCpy $Ready 1
  ${EndIf}
done:
SectionEnd

Section "Запускать при входе в Windows" SEC_AUTO
  ${If} $Ready == 1
    StrCpy $0 -1
    FileOpen $1 "$INSTDIR\startup.requested" w
    FileClose $1
    ExecWait '"${PS}" -NoLogo -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\startup.ps1" Enable' $0
    ${If} $0 != 0
      MessageBox MB_ICONEXCLAMATION "Не удалось настроить автозапуск. Программу можно запустить через меню «Пуск»."
    ${EndIf}
  ${EndIf}
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_APP} "Программа для Intel, драйвер при необходимости, диагностика USB и датчиков."
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_AUTO} "Запускать Lite с правами администратора. Старую задачу AIO-Temp можно будет восстановить при удалении."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ${If} ${FileExists} "$INSTDIR\startup.requested"
  StrCpy $0 -1
  ExecWait '"${PS}" -NoLogo -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "$INSTDIR\startup.ps1" Remove' $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Не удалось проверить автозапуск. Удаление остановлено, файлы сохранены."
    Abort
  ${EndIf}
    Delete "$INSTDIR\startup.requested"
  ${EndIf}
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Проверка датчика и экрана.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  DeleteRegKey HKLM "${UNINST}"
  Delete "$INSTDIR\AIO-Temp.exe"
  Delete "$INSTDIR\PawnIO_setup.exe"
  Delete "$INSTDIR\aio-temp.log"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY.md"
  Delete "$INSTDIR\measure.ps1"
  Delete "$INSTDIR\startup.ps1"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$INSTDIR\third-party\PawnIO.Modules\COPYING"
  Delete "$INSTDIR\third-party\PawnIO.Modules\IntelMSR.bin"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\.github\workflows\ci.yml"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\IntelMSR.p"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\core.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\extra.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\native.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\ntstatus.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\pawnio.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\registry.inc"
  Delete "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include\util.inc"
  Delete "$INSTDIR\third-party\PawnIO.Setup\COPYING"
  RMDir "$INSTDIR\third-party\PawnIO.Setup"
  RMDir "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\include"
  RMDir "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\.github\workflows"
  RMDir "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12\.github"
  RMDir "$INSTDIR\third-party\PawnIO.Modules\PawnIO.Modules-0.2.12"
  RMDir "$INSTDIR\third-party\PawnIO.Modules"
  RMDir "$INSTDIR\third-party"
  RMDir "$INSTDIR"
  DetailPrint "Общий драйвер PawnIO оставлен в системе."
SectionEnd
