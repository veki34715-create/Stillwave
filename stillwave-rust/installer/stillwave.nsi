Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APPNAME "Stillwave"
!define COMPANY "Stillwave"
!define VERSION "3.1.0"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Stillwave"

Name "${APPNAME} ${VERSION}"
OutFile "..\release\Stillwave_3.1.0_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Stillwave"
InstallDirRegKey HKCU "Software\Stillwave" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "3.1.0.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "CompanyName" "${COMPANY}"
VIAddVersionKey "FileDescription" "Stillwave desktop music player installer"
VIAddVersionKey "FileVersion" "3.1.0.0"
VIAddVersionKey "ProductVersion" "3.1.0"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\Stillwave.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Stillwave"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Stillwave" SecMain
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "/oname=Stillwave.exe" "..\src-tauri\target\release\stillwave.exe"
  File "/oname=yt-dlp.exe" "..\src-tauri\target\release\yt-dlp.exe"
  File "/oname=LICENSE.txt" "..\LICENSE"
  File "/oname=THIRD-PARTY-NOTICES.txt" "THIRD-PARTY-NOTICES.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\Stillwave" "InstallDir" "$INSTDIR"

  CreateDirectory "$SMPROGRAMS\Stillwave"
  CreateShortcut "$SMPROGRAMS\Stillwave\Stillwave.lnk" "$INSTDIR\Stillwave.exe"
  CreateShortcut "$SMPROGRAMS\Stillwave\Uninstall Stillwave.lnk" "$INSTDIR\uninstall.exe"
  CreateShortcut "$DESKTOP\Stillwave.lnk" "$INSTDIR\Stillwave.exe"

  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${COMPANY}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\Stillwave.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  ; Count the installed binaries, without walking unrelated user folders.
  FileOpen $1 "$INSTDIR\Stillwave.exe" r
  FileSeek $1 0 END $0
  FileClose $1
  FileOpen $1 "$INSTDIR\yt-dlp.exe" r
  FileSeek $1 0 END $2
  FileClose $1
  IntOp $0 $0 + $2
  IntOp $0 $0 / 1024
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$DESKTOP\Stillwave.lnk"
  Delete "$SMPROGRAMS\Stillwave\Stillwave.lnk"
  Delete "$SMPROGRAMS\Stillwave\Uninstall Stillwave.lnk"
  RMDir "$SMPROGRAMS\Stillwave"
  Delete "$INSTDIR\Stillwave.exe"
  Delete "$INSTDIR\yt-dlp.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\Stillwave"
SectionEnd
