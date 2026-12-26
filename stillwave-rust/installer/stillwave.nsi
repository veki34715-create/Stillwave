Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define APPNAME "Stillwave"
!define COMPANY "Stillwave"
!define VERSION "1.4.4"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Stillwave"

Name "${APPNAME} ${VERSION}"
OutFile "..\release\Stillwave_1.4.4_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Stillwave"
InstallDirRegKey HKCU "Software\Stillwave" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "1.4.4.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "CompanyName" "${COMPANY}"
VIAddVersionKey "FileDescription" "Stillwave desktop music player installer"
VIAddVersionKey "FileVersion" "1.4.4.0"
VIAddVersionKey "ProductVersion" "1.4.4"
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
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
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
