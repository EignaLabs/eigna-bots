!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.21.2"
!endif
!ifndef BIN_PATH
  !define BIN_PATH "..\target\release\eigna-bots-desktop.exe"
!endif
!ifndef ICON_PATH
  !define ICON_PATH "..\assets\icon.ico"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\dist\Eigna-Bots-${VERSION}-windows-x64-setup.exe"
!endif

Name "Eigna Bots"
OutFile "${OUT_FILE}"
Unicode True
InstallDir "$LOCALAPPDATA\Programs\Eigna Bots"
InstallDirRegKey HKCU "Software\EignaLabs\EignaBots" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\eigna-bots-desktop.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Eigna Bots" SecMain
  ; Close any running instance so in-place upgrades never fail with a locked .exe.
  nsExec::ExecToLog 'taskkill /F /IM eigna-bots-desktop.exe'
  Sleep 500
  SetOutPath "$INSTDIR"
  File "${BIN_PATH}"
  File "/oname=eigna-bots.ico" "${ICON_PATH}"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Eigna Bots"
  CreateShortcut "$SMPROGRAMS\Eigna Bots\Eigna Bots.lnk" "$INSTDIR\eigna-bots-desktop.exe" "" "$INSTDIR\eigna-bots.ico"
  CreateShortcut "$SMPROGRAMS\Eigna Bots\Uninstall Eigna Bots.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Eigna Bots.lnk" "$INSTDIR\eigna-bots-desktop.exe" "" "$INSTDIR\eigna-bots.ico"

  WriteRegStr HKCU "Software\EignaLabs\EignaBots" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "DisplayName" "Eigna Bots"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "Publisher" "Eigna Labs"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "DisplayIcon" "$INSTDIR\eigna-bots.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots" "NoRepair" 1

  WriteRegStr HKCU "Software\Classes\eigna" "" "URL:Eigna Protocol"
  WriteRegStr HKCU "Software\Classes\eigna" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\eigna\DefaultIcon" "" "$INSTDIR\eigna-bots.ico,0"
  WriteRegStr HKCU "Software\Classes\eigna\shell\open\command" "" '"$INSTDIR\eigna-bots-desktop.exe" "%1"'
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Eigna Bots.lnk"
  Delete "$SMPROGRAMS\Eigna Bots\Eigna Bots.lnk"
  Delete "$SMPROGRAMS\Eigna Bots\Uninstall Eigna Bots.lnk"
  RMDir "$SMPROGRAMS\Eigna Bots"
  Delete "$INSTDIR\eigna-bots-desktop.exe"
  Delete "$INSTDIR\eigna-bots.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Classes\eigna"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\EignaBots"
  DeleteRegKey HKCU "Software\EignaLabs\EignaBots"
SectionEnd
