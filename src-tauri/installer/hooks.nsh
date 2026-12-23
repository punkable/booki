; Booki — NSIS installer/uninstaller hooks.
; User config lives in %APPDATA%\Booki (not Tauri's bundle-id folder). Preserve
; it across uninstall/reinstall by default; only wipe when the user checks
; "Delete app data" and this is not an updater (/UPDATE) run.

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode = 1
    StrCpy $DeleteAppDataCheckboxState 0
  ${Else}
    ; Coding agents the user connected keep a command that points at Booki:
    ; let Booki take its own entries out while its program is still here.
    nsExec::Exec '"$INSTDIR\${MAINBINARYNAME}.exe" --agent-cleanup'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Clean Explorer "Booki" shell verbs (registry only — never touch config).
  DeleteRegKey HKCU "Software\Classes\*\shell\Booki"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\Booki"

  ; A real uninstall must not leave a broken startup target. Updates retain it.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Booki"
    ; Task Manager's on/off switch for that entry.
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Booki"
  ${EndIf}

  ; Wipe per-user data only when the uninstaller checkbox is checked.
  ; $DeleteAppDataCheckboxState / $UpdateMode come from Tauri's NSIS template.
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; Real Booki data dir (config.json, profiles, clipboard, logs).
    ; The assistant's key lives in Windows' Credential Manager.
    nsExec::Exec 'cmdkey.exe /delete:Booki/OpenCodeGo'
    Pop $0
    RMDir /r "$APPDATA\Booki"
    ; Install dir / local cache leftovers (not used for config, but tidy).
    RMDir /r "$LOCALAPPDATA\Booki"
  ${EndIf}
!macroend
