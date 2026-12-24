Unicode true
!include "MUI2.nsh"

Name "National Interest"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\National Interest"
InstallDirRegKey HKCU "Software\National Interest" "InstallDir"
SetCompressor /SOLID lzma

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\National Interest"
!define MUI_ICON "${SRC}/icon.ico"
!define MUI_UNICON "${SRC}/icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\national-interest.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Polish"

Section "National Interest"
  SetOutPath "$INSTDIR\versions\${BUILD}"
  File /r "${SRC}/*"
  SetOutPath "$INSTDIR"
  CopyFiles /SILENT "$INSTDIR\versions\${BUILD}\icon.ico" "$INSTDIR\icon.ico"
  IfFileExists "$INSTDIR\national-interest.exe" 0 first
    CopyFiles /SILENT "$INSTDIR\versions\${BUILD}\national-interest.exe" "$INSTDIR\national-interest.new"
    FileOpen $0 "$INSTDIR\pending" w
    Goto mark
  first:
    CopyFiles /SILENT "$INSTDIR\versions\${BUILD}\national-interest.exe" "$INSTDIR\national-interest.exe"
    FileOpen $0 "$INSTDIR\current" w
  mark:
  FileWrite $0 "${BUILD}"
  FileClose $0
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\National Interest"
  CreateShortcut "$SMPROGRAMS\National Interest\National Interest.lnk" "$INSTDIR\national-interest.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$DESKTOP\National Interest.lnk" "$INSTDIR\national-interest.exe" "" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\National Interest" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "National Interest"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "build ${BUILD}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  RMDir /r "$INSTDIR\versions"
  Delete "$INSTDIR\national-interest.exe"
  Delete "$INSTDIR\national-interest.new"
  Delete "$INSTDIR\national-interest.old"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\current"
  Delete "$INSTDIR\previous"
  Delete "$INSTDIR\pending"
  Delete "$INSTDIR\trial"
  Delete "$INSTDIR\failed"
  Delete "$INSTDIR\launcher.log"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\National Interest\National Interest.lnk"
  RMDir "$SMPROGRAMS\National Interest"
  Delete "$DESKTOP\National Interest.lnk"
  DeleteRegKey HKCU "${UNINSTALL}"
  DeleteRegKey HKCU "Software\National Interest"
SectionEnd
