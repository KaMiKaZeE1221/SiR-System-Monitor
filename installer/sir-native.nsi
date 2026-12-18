; SiR System Monitor Native installer (NSIS 3, Unicode).
; Built by scripts/build-rust-native-installer.ps1, which passes:
;   /DVERSION=2.0.5 /DVIVERSION=2.0.0.0 /DSRCDIR=<release dir> /DROOTDIR=<repo root> /DOUTFILE=<setup.exe>

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "WordFunc.nsh"

; Version of sensor-host\PawnIO_setup.exe bundled in this installer.
!define PAWNIO_VERSION "2.2.0.0"
!define PAWNIO_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO"

!define APPNAME "SiR System Monitor Native"
!define SHORTCUTNAME "SiR System Monitor"
!define EXENAME "sir-system-monitor-native.exe"
!define PUBLISHER "SiR_KaMiKaZeE"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SiRSystemMonitorNative"
!define APPKEY "Software\SiR System Monitor Native"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APPNAME}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\${APPNAME}"
InstallDirRegKey HKLM "${APPKEY}" "InstallDir"
RequestExecutionLevel admin
BrandingText "${APPNAME} ${VERSION}"

VIProductVersion "${VIVERSION}"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APPNAME} Setup"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "${PUBLISHER}"

!define MUI_ICON "${ROOTDIR}\SiR_SM_Circle.ico"
!define MUI_UNICON "${ROOTDIR}\SiR_SM_Circle.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${SHORTCUTNAME}"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchAsUser

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${ROOTDIR}\LICENSE.txt"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; Ask a running copy to save settings and return fans to BIOS control, then wait for it.
!macro CLOSE_RUNNING_APP
  IfFileExists "$INSTDIR\${EXENAME}" 0 +2
    ExecWait '"$INSTDIR\${EXENAME}" --sir-quit'
  StrCpy $R1 0
  ${Do}
    nsExec::ExecToStack 'cmd.exe /c tasklist /FI "IMAGENAME eq ${EXENAME}" /NH | find /I "${EXENAME}"'
    Pop $R0
    Pop $R2
    ${If} $R0 != 0
      ${Break}
    ${EndIf}
    IntOp $R1 $R1 + 1
    ${If} $R1 > 30
      nsExec::Exec 'taskkill.exe /F /IM "${EXENAME}"'
      Sleep 1500
      ${Break}
    ${EndIf}
    Sleep 500
  ${Loop}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${APPNAME} requires 64-bit Windows 10 or later."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Function LaunchAsUser
  ; Launch through Explorer so the app starts with the user's normal (non-elevated) rights.
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${EXENAME}"'
FunctionEnd

Section "!${SHORTCUTNAME} (required)" SecCore
  SectionIn RO
  !insertmacro CLOSE_RUNNING_APP
  SetOutPath "$INSTDIR"
  File "${SRCDIR}\${EXENAME}"
  File "/oname=LICENSE.txt" "${ROOTDIR}\LICENSE.txt"
  RMDir /r "$INSTDIR\sensor-host"
  SetOutPath "$INSTDIR\sensor-host"
  File /r "${SRCDIR}\sensor-host\*.*"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "${APPKEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKLM "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${EXENAME}"
  WriteRegStr HKLM "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegStr HKLM "${UNINSTKEY}" "URLInfoAbout" "https://github.com/KaMiKaZeE1221/SiR-System-Monitor"
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" "$0"
SectionEnd

Section "Start menu shortcut" SecStartMenu
  SetShellVarContext all
  CreateShortcut "$SMPROGRAMS\${SHORTCUTNAME} (Native).lnk" "$INSTDIR\${EXENAME}" "" "$INSTDIR\${EXENAME}" 0
SectionEnd

Section "Desktop shortcut" SecDesktop
  SetShellVarContext all
  CreateShortcut "$DESKTOP\${SHORTCUTNAME} (Native).lnk" "$INSTDIR\${EXENAME}" "" "$INSTDIR\${EXENAME}" 0
SectionEnd

Section "Install or update the PawnIO hardware driver" SecPawnIO
  SetRegView 64
  ReadRegStr $1 HKLM "${PAWNIO_UNINSTKEY}" "DisplayVersion"
  ReadRegStr $2 HKLM "${PAWNIO_UNINSTKEY}" "QuietUninstallString"
  ${If} $2 == ""
    ReadRegStr $2 HKLM "${PAWNIO_UNINSTKEY}" "UninstallString"
    ${If} $2 != ""
      StrCpy $2 "$2 -silent"
    ${EndIf}
  ${EndIf}
  ${If} $1 != ""
    ; 0 = same version, 1 = installed is newer, 2 = bundled is newer.
    ${VersionCompare} $1 "${PAWNIO_VERSION}" $3
    ${If} $3 != 2
      DetailPrint "PawnIO $1 is already installed and up to date."
      Goto pawnio_done
    ${EndIf}
    ; PawnIO's setup refuses to install over an existing copy, so remove the older one first.
    ; Stop the sensor collector so it releases the driver.
    nsExec::Exec 'taskkill.exe /F /IM "SiR.SensorHost.exe"'
    Sleep 1000
    ${If} $2 != ""
      DetailPrint "Removing PawnIO $1 before installing ${PAWNIO_VERSION}..."
      ExecWait '$2' $0
      DetailPrint "PawnIO uninstaller returned $0."
      Sleep 1500
    ${EndIf}
  ${EndIf}
  DetailPrint "Installing PawnIO ${PAWNIO_VERSION} hardware access driver..."
  ExecWait '"$INSTDIR\sensor-host\PawnIO_setup.exe" -install -silent' $0
  ; PawnIO.Setup 2.2+ returns DOS error codes: 0 success, 3010/1641 success with restart required.
  ${If} $0 == 3010
  ${OrIf} $0 == 1641
    SetRebootFlag true
  ${ElseIf} $0 != 0
    DetailPrint "PawnIO installer returned $0. You can retry later from Settings > Monitoring > Sensor Sources."
  ${EndIf}
  pawnio_done:
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "The native Rust monitor and its bundled sensor collector."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartMenu} "Add a Start menu shortcut."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Add a desktop shortcut."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPawnIO} "Install or update PawnIO 2.2.0 (an older copy is removed first), the signed kernel driver used for CPU package power, motherboard and fan sensors. It can also be installed later from the app."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  !insertmacro CLOSE_RUNNING_APP
  SetShellVarContext all
  Delete "$SMPROGRAMS\${SHORTCUTNAME} (Native).lnk"
  Delete "$DESKTOP\${SHORTCUTNAME} (Native).lnk"
  DeleteRegValue HKCU "${RUNKEY}" "${APPNAME}"
  Delete "$INSTDIR\${EXENAME}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir /r "$INSTDIR\sensor-host"
  RMDir /r "$INSTDIR\Logs"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${UNINSTKEY}"
  DeleteRegKey HKLM "${APPKEY}"
  ; User settings in %APPDATA%\com.sir.systemmonitor.native and the shared PawnIO driver are left in place.
SectionEnd
