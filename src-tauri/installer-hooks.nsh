; Tauri includes this after utils.nsh. Replace its process check in both
; installation and uninstallation, including passive /UPDATE runs.
; A process launched after the app's last check must keep its drafts.
!macroundef CheckIfAppIsRunning
!macro CheckIfAppIsRunning executableName productName
  nsis_tauri_utils::FindProcess "${executableName}"
  Pop $R0
  ${If} $R0 != 1
    nsis_tauri_utils::StrReplace "$(appRunning)" "{{product_name}}" "${productName}"
    Pop $R1
    MessageBox MB_OK|MB_ICONEXCLAMATION "$R1" /SD IDOK
    Abort "$R1"
  ${EndIf}
!macroend
