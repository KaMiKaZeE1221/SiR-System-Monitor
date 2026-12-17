!macro customHeader
  ShowInstDetails show
  ShowUninstDetails show
!macroend

!macro customInit
  SetDetailsView show
  SetDetailsPrint both
!macroend

!macro customUnInit
  SetDetailsView show
  SetDetailsPrint both
!macroend

!macro customInstall
  SetDetailsView show
  SetDetailsPrint both
  DetailPrint "Installing SiR System Monitor..."
!macroend

!macro customFinishPage
  !define MUI_FINISHPAGE_RUN
  !define MUI_FINISHPAGE_RUN_TEXT "Run SiR System Monitor"
  !define MUI_FINISHPAGE_RUN_FUNCTION "SiRFinishRunNormal"
  !define MUI_FINISHPAGE_SHOWREADME
  !define MUI_FINISHPAGE_SHOWREADME_TEXT "Run SiR System Monitor as administrator"
  !define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION "SiRFinishRunAdmin"
  !insertmacro MUI_PAGE_FINISH

  Function SiRFinishRunNormal
    ; Treat the administrator option as the higher-priority choice if both
    ; boxes are selected, preventing two copies from being launched.
    SendMessage $mui.FinishPage.ShowReadme ${BM_GETCHECK} 0 0 $0
    ${If} $0 = ${BST_CHECKED}
      Return
    ${EndIf}
    ${If} ${isUpdated}
      StrCpy $1 "--updated"
    ${Else}
      StrCpy $1 ""
    ${EndIf}
    ${StdUtils.ExecShellAsUser} $0 "$launchLink" "open" "$1"
  FunctionEnd

  Function SiRFinishRunAdmin
    ${If} ${isUpdated}
      StrCpy $1 "--updated --sir-require-admin"
    ${Else}
      StrCpy $1 "--sir-require-admin"
    ${EndIf}
    ; Launch through the original desktop user, explicitly request elevation,
    ; and retain an application-side fallback through --sir-require-admin.
    ${StdUtils.ExecShellAsUser} $0 "$appExe" "runas" "$1"
  FunctionEnd
!macroend
