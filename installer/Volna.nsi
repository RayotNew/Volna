; Volna — установщик для Windows (NSIS 3.x)
; Сборка: scripts\build_release.ps1 либо makensis /DVOLNA_VERSION=1.0.0 ...
; Параметры сборки:
;   VOLNA_VERSION   — версия приложения (из Cargo.toml)
;   VOLNA_SOURCE    — каталог с готовыми volna.exe и libmpv-2.dll
;   VOLNA_ARCH      — архитектура сборки (x86_64)
;   VOLNA_EXE_SIZE  — ожидаемый размер volna.exe в байтах (проверка целостности)
;   VOLNA_DLL_SIZE  — ожидаемый размер libmpv-2.dll в байтах (проверка целостности)

!ifndef VOLNA_VERSION
  !define VOLNA_VERSION "1.0.0"
!endif
!ifndef VOLNA_SOURCE
  !define VOLNA_SOURCE "..\target_build\release"
!endif
!ifndef VOLNA_ARCH
  !define VOLNA_ARCH "x86_64"
!endif

!define APPNAME "Volna"
!define REG_KEY "Software\Volna"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Volna"

Name "${APPNAME} ${VOLNA_VERSION}"
OutFile "..\dist\Volna-Setup-${VOLNA_VERSION}-${VOLNA_ARCH}.exe"
InstallDir "$LOCALAPPDATA\Programs\Volna"
InstallDirRegKey HKCU "${REG_KEY}" "InstallDir"
RequestExecutionLevel user
Unicode true
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${NSISDIR}\Contrib\Graphics\Icons\modern-install.ico"
!define MUI_UNICON "${NSISDIR}\Contrib\Graphics\Icons\modern-uninstall.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${NSISDIR}\Contrib\Graphics\Wizard\nsis3-metro.bmp"
!define MUI_FINISHPAGE_RUN "$INSTDIR\volna.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Запустить Volna"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"

; === Локализованные названия компонентов =====================================

LangString SEC_CORE_NAME ${LANG_RUSSIAN} "Volna (обязательно)"
LangString SEC_CORE_NAME ${LANG_ENGLISH} "Volna (required)"
LangString SEC_STARTMENU_NAME ${LANG_RUSSIAN} "Ярлыки в меню «Пуск»"
LangString SEC_STARTMENU_NAME ${LANG_ENGLISH} "Start Menu shortcuts"
LangString SEC_DESKTOP_NAME ${LANG_RUSSIAN} "Ярлык на рабочем столе"
LangString SEC_DESKTOP_NAME ${LANG_ENGLISH} "Desktop shortcut"

LangString MSG_ROOT_DIR ${LANG_RUSSIAN} "Выберите отдельную папку для установки, а не корень диска.$\r$\n$\r$\nНапример: $LOCALAPPDATA\Programs\Volna или C:\Program Files\Volna"
LangString MSG_ROOT_DIR ${LANG_ENGLISH} "Please choose a specific folder for installation, not the drive root.$\r$\n$\r$\nFor example: $LOCALAPPDATA\Programs\Volna or C:\Program Files\Volna"

; === Компоненты =============================================================

Section $(SEC_CORE_NAME) SEC_CORE
  SectionIn RO
  SetOutPath "$INSTDIR"

  File "/oname=volna.exe" "${VOLNA_SOURCE}\volna.exe"
  File "/oname=libmpv-2.dll" "${VOLNA_SOURCE}\libmpv-2.dll"
  File "/oname=LICENSE" "..\LICENSE"
  File "/oname=README.md" "..\README.md"

  ; Проверка корректности установки: наличие файлов, PE-заголовок и размеры.
  Call VerifyInstallation

  WriteRegStr HKCU "${REG_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "Volna ${VOLNA_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VOLNA_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Volna"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\unins000.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1

  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"

  WriteUninstaller "$INSTDIR\unins000.exe"
SectionEnd

Section $(SEC_STARTMENU_NAME) SEC_STARTMENU
  CreateShortcut "$SMPROGRAMS\Volna\Volna.lnk" "$INSTDIR\volna.exe"
  CreateShortcut "$SMPROGRAMS\Volna\Удалить Volna.lnk" "$INSTDIR\unins000.exe"
SectionEnd

Section $(SEC_DESKTOP_NAME) SEC_DESKTOP
  CreateShortcut "$DESKTOP\Volna.lnk" "$INSTDIR\volna.exe"
SectionEnd

LangString DESC_CORE ${LANG_RUSSIAN} "Исполняемый файл плеера, библиотека libmpv и документация."
LangString DESC_STARTMENU ${LANG_RUSSIAN} "Пункт меню «Пуск» для запуска и удаления."
LangString DESC_DESKTOP ${LANG_RUSSIAN} "Ярлык Volna на рабочем столе."
LangString DESC_CORE ${LANG_ENGLISH} "Player executable, libmpv runtime and documentation."
LangString DESC_STARTMENU ${LANG_ENGLISH} "Start Menu shortcuts for launching and uninstalling."
LangString DESC_DESKTOP ${LANG_ENGLISH} "Desktop shortcut for Volna."

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_CORE} "$(DESC_CORE)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_STARTMENU} "$(DESC_STARTMENU)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_DESKTOP} "$(DESC_DESKTOP)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; === Проверка целостности ====================================================

Function VerifyInstallation
  IfFileExists "$INSTDIR\volna.exe" 0 missing_exe
  IfFileExists "$INSTDIR\libmpv-2.dll" 0 missing_dll
  IfFileExists "$INSTDIR\LICENSE" 0 missing_license

  ; PE-заголовок MZ у volna.exe
  ClearErrors
  FileOpen $0 "$INSTDIR\volna.exe" r
  IfErrors 0 +2
    Goto corrupt_exe
  FileReadByte $0 $1
  FileClose $0
  IntCmp $1 77 0 corrupt_exe  ; 'M' = 77

  ClearErrors
  FileOpen $0 "$INSTDIR\volna.exe" r
  IfErrors 0 +2
    Goto corrupt_exe
  FileSeek $0 0 END $0
  FileClose $0
  IntCmp $0 0 corrupt_exe
  !ifdef VOLNA_EXE_SIZE
    IntCmp $0 ${VOLNA_EXE_SIZE} 0 size_mismatch
  !endif

  ClearErrors
  FileOpen $0 "$INSTDIR\libmpv-2.dll" r
  IfErrors 0 +2
    Goto corrupt_dll
  FileSeek $0 0 END $0
  FileClose $0
  IntCmp $0 0 corrupt_dll
  !ifdef VOLNA_DLL_SIZE
    IntCmp $0 ${VOLNA_DLL_SIZE} 0 size_mismatch
  !endif

  DetailPrint "Проверка установки пройдена: volna.exe и libmpv-2.dll на месте."
  Return

missing_exe:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: volna.exe не найден."
  Quit
missing_dll:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: libmpv-2.dll не найден."
  Quit
missing_license:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: LICENSE не найден."
  Quit
corrupt_exe:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: volna.exe повреждён."
  Quit
corrupt_dll:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: libmpv-2.dll имеет нулевой размер."
  Quit
size_mismatch:
  MessageBox MB_ICONSTOP|MB_OK "Ошибка установки: размер файлов не совпадает с ожидаемым."
  Quit
FunctionEnd

; === Инициализация и проверка каталога =======================================

Function .onInit
  ; Параметр /D= уже установил $INSTDIR — не перезаписываем его.
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\Volna" 0 init_done
  ReadRegStr $0 HKCU "${REG_KEY}" "InstallDir"
  IfErrors init_done
  StrCpy $INSTDIR "$0"
init_done:
FunctionEnd

Function .onVerifyInstDir
  ; Блокируем установку в корень диска (C:\, D:\ и т.п.).
  ; Путь вроде C:\Program Files\Volna разрешён.
  StrLen $0 "$INSTDIR"
  IntCmp $0 3 bad_dir bad_dir valid_dir

bad_dir:
  MessageBox MB_OK|MB_ICONEXCLAMATION "$(MSG_ROOT_DIR)"
  Abort

valid_dir:
FunctionEnd

; === Удаление ===============================================================

Section "Uninstall"
  Delete "$INSTDIR\volna.exe"
  Delete "$INSTDIR\libmpv-2.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\unins000.exe"

  Delete "$SMPROGRAMS\Volna\Volna.lnk"
  Delete "$SMPROGRAMS\Volna\Удалить Volna.lnk"
  RMDir "$SMPROGRAMS\Volna"
  Delete "$DESKTOP\Volna.lnk"

  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "${REG_KEY}"
  RMDir "$INSTDIR"
SectionEnd
