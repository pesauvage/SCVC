; SCVC's additions to Tauri's NSIS installer (SPEC §8, Windows).
;
; Tauri's uninstaller already removes the « launch at login » entry
; (HKCU\Software\Microsoft\Windows\CurrentVersion\Run\SCVC). Like
; « Réinitialiser et quitter », SCVC's uninstaller also always removes its
; data folder, %APPDATA%\SCVC (config.toml, token.json, logs): decided on
; 30/11/2026. Not when the uninstaller runs for an update (/UPDATE), which
; keeps the settings.

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    RmDir /r "$APPDATA\SCVC"
  ${EndIf}
!macroend
