; Booki's installer: for one person, with no need of an administrator.
; scripts/package.mjs gives it NAME, ID, VERSION, PROGRAM, ICONS, OUT and SIZE.
;
;   /S                 says nothing
;   /UPDATE            the shortcuts and the start with Windows stay as they are
;   /R                 opens Booki at the end, with what follows /ARGS
;   /NS                no shortcuts
;   /D=folder          always the last, without quotes
;   uninstall: /S, /UPDATE, /DELETEAPPDATA
;
; Every Booki asks its next installer for the same (src/host/renew.rs): what is
; here cannot change its name.
Unicode true
ManifestDPIAware true
ManifestDPIAwareness PerMonitorV2
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh

!define FILE "booki-dock.exe"
!define PLACES "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define LISTED "${PLACES}\${NAME}"
!define OWN "Software\Booki\${NAME}"
!define SITE "https://github.com/punkable/booki"

Name "${NAME}"
OutFile "${OUT}"
; To sign what is inside before it is wrapped (scripts/package.mjs).
!ifdef STEP
  !uninstfinalize '${STEP} "%1"' = 0
!endif
BrandingText "Booki ${VERSION}"
InstallDir "$LOCALAPPDATA\${NAME}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME}"
VIAddVersionKey "CompanyName" "Booki"
VIAddVersionKey "LegalCopyright" "Booki contributors. MIT licensed."
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

Var Args
Var Update
Var Opens
Var Plain
Var Data

!define MUI_ICON "${ICONS}\icon.ico"
!define MUI_UNICON "${ICONS}\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "sidebar.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${OWN}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(onDesktop)"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION OnDesktop
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION OpenIt
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_RESERVEFILE_LANGDLL

LangString onDesktop ${LANG_ENGLISH} "Put a shortcut on the desktop"
LangString onDesktop ${LANG_SPANISH} "Poner un acceso directo en el escritorio"
LangString onDesktop ${LANG_PORTUGUESEBR} "Criar um atalho na área de trabalho"
LangString onDesktop ${LANG_FRENCH} "Mettre un raccourci sur le bureau"
LangString onDesktop ${LANG_GERMAN} "Eine Verknüpfung auf den Desktop legen"
LangString isOpen ${LANG_ENGLISH} "${NAME} is open. It will be closed to go on."
LangString isOpen ${LANG_SPANISH} "${NAME} está abierto. Se cerrará para continuar."
LangString isOpen ${LANG_PORTUGUESEBR} "O ${NAME} está aberto. Ele será fechado para continuar."
LangString isOpen ${LANG_FRENCH} "${NAME} est ouvert. Il va être fermé pour continuer."
LangString isOpen ${LANG_GERMAN} "${NAME} ist geöffnet. Es wird geschlossen, um fortzufahren."
LangString notClosed ${LANG_ENGLISH} "${NAME} could not be closed. Close it and try again."
LangString notClosed ${LANG_SPANISH} "No se pudo cerrar ${NAME}. Ciérralo e inténtalo otra vez."
LangString notClosed ${LANG_PORTUGUESEBR} "Não foi possível fechar o ${NAME}. Feche-o e tente de novo."
LangString notClosed ${LANG_FRENCH} "${NAME} n'a pas pu être fermé. Fermez-le et réessayez."
LangString notClosed ${LANG_GERMAN} "${NAME} konnte nicht geschlossen werden. Schließe es und versuche es noch einmal."
LangString alsoData ${LANG_ENGLISH} "Delete your settings, profiles and notes of ${NAME} too?$\n$\nChoose No to find everything as it was if you install it again."
LangString alsoData ${LANG_SPANISH} "¿Borrar también tus ajustes, perfiles y notas de ${NAME}?$\n$\nElige No para encontrarlo todo igual si vuelves a instalarlo."
LangString alsoData ${LANG_PORTUGUESEBR} "Apagar também suas configurações, perfis e notas do ${NAME}?$\n$\nEscolha Não para encontrar tudo igual se instalar de novo."
LangString alsoData ${LANG_FRENCH} "Supprimer aussi vos réglages, profils et notes de ${NAME} ?$\n$\nChoisissez Non pour tout retrouver si vous le réinstallez."
LangString alsoData ${LANG_GERMAN} "Auch deine Einstellungen, Profile und Notizen von ${NAME} löschen?$\n$\nMit Nein findest du alles wieder vor, wenn du es erneut installierst."
LangString earlier ${LANG_ENGLISH} "There is a ${NAME} for all the users of this PC, from its MSI installer. Remove it, so there are not two? Your settings stay."
LangString earlier ${LANG_SPANISH} "Hay un ${NAME} para todos los usuarios de este PC, de su instalador MSI. ¿Quitarlo, para que no haya dos? Tus ajustes se conservan."
LangString earlier ${LANG_PORTUGUESEBR} "Há um ${NAME} para todos os usuários deste PC, do instalador MSI. Removê-lo, para não haver dois? Suas configurações são mantidas."
LangString earlier ${LANG_FRENCH} "Il y a un ${NAME} pour tous les utilisateurs de ce PC, issu de son installeur MSI. Le retirer, pour ne pas en avoir deux ? Vos réglages sont conservés."
LangString earlier ${LANG_GERMAN} "Es gibt ein ${NAME} für alle Benutzer dieses PCs, aus dem MSI-Installer. Entfernen, damit es nicht zwei gibt? Deine Einstellungen bleiben erhalten."

; 1 in OUT when the installer was given the flag.
!macro Flag FLAG OUT
  StrCpy ${OUT} 0
  ClearErrors
  ${GetOptions} $Args "${FLAG}" $0
  ${IfNot} ${Errors}
    StrCpy ${OUT} 1
  ${EndIf}
!macroend

; The program cannot be changed while it is open. It is given a while to end by
; itself: an update begins as it goes.
!macro Closed UN
  Function ${UN}Closed
    StrCpy $1 0
    ${Do}
      ${IfNot} ${FileExists} "$INSTDIR\${FILE}"
        Return
      ${EndIf}
      ClearErrors
      FileOpen $2 "$INSTDIR\${FILE}" a
      ${IfNot} ${Errors}
        FileClose $2
        Return
      ${EndIf}
      IntOp $1 $1 + 1
      ${If} $1 = 12
      ${AndIfNot} ${Silent}
        MessageBox MB_OKCANCEL|MB_ICONINFORMATION "$(isOpen)" IDOK +2
        Abort
      ${EndIf}
      ${If} $1 = 13
        ; It is asked first: it puts back what it had changed.
        nsExec::Exec '"$INSTDIR\${FILE}" --leave'
        Pop $3
      ${EndIf}
      ${If} $1 = 24
        ; One that does not answer. Only this person's, and only the one of
        ; this folder. The other PowerShell does not see where programs are.
        StrCpy $4 "$SYSDIR"
        ${If} ${FileExists} "$WINDIR\sysnative\WindowsPowerShell\v1.0\powershell.exe"
          StrCpy $4 "$WINDIR\sysnative"
        ${EndIf}
        nsExec::Exec '"$4\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "Get-Process booki-dock -ErrorAction SilentlyContinue | Where-Object Path -eq \"$INSTDIR\${FILE}\" | Stop-Process -Force"'
        Pop $3
      ${EndIf}
      ${If} $1 > 60
        ${IfNot} ${Silent}
          MessageBox MB_OK|MB_ICONSTOP "$(notClosed)"
        ${EndIf}
        SetErrorLevel 2
        Abort "$(notClosed)"
      ${EndIf}
      Sleep 250
    ${Loop}
  FunctionEnd
!macroend
!insertmacro Closed ""
!insertmacro Closed "un."

Function .onInit
  ${GetParameters} $Args
  !insertmacro Flag "/UPDATE" $Update
  !insertmacro Flag "/NS" $Plain
  !insertmacro Flag "/R" $Opens
  !insertmacro MUI_LANGDLL_DISPLAY
  ; Where it was put the last time, unless it is told where.
  ${If} $INSTDIR == "$LOCALAPPDATA\${NAME}"
    ReadRegStr $0 HKCU "${OWN}" ""
    ${If} $0 != ""
    ${AndIf} ${FileExists} "$0\${FILE}"
      StrCpy $INSTDIR $0
    ${EndIf}
  ${EndIf}
FunctionEnd

; The MSI that Booki had until 2.0 puts it for everyone. Two would be confusing.
Function Earlier
  ${If} $Update = 1
  ${OrIf} ${Silent}
    Return
  ${EndIf}
  SetRegView 64
  StrCpy $1 0
  ${Do}
    EnumRegKey $2 HKLM "${PLACES}" $1
    ${If} $2 == ""
      ${ExitDo}
    ${EndIf}
    IntOp $1 $1 + 1
    ReadRegStr $3 HKLM "${PLACES}\$2" "DisplayName"
    ReadRegDWORD $4 HKLM "${PLACES}\$2" "WindowsInstaller"
    ${If} $3 == "${NAME}"
    ${AndIf} $4 = 1
      MessageBox MB_YESNO|MB_ICONQUESTION "$(earlier)" IDNO +2
      ExecWait '"$SYSDIR\msiexec.exe" /x $2 /passive'
      ${ExitDo}
    ${EndIf}
  ${Loop}
  SetRegView lastused
FunctionEnd

Section
  Call Earlier
  SetOutPath $INSTDIR
  Call Closed
  File "/oname=${FILE}" "${PROGRAM}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${OWN}" "" $INSTDIR
  WriteRegStr HKCU "${LISTED}" "MainBinaryName" "${FILE}"
  WriteRegStr HKCU "${LISTED}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${LISTED}" "DisplayIcon" '"$INSTDIR\${FILE}"'
  WriteRegStr HKCU "${LISTED}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${LISTED}" "Publisher" "Booki"
  WriteRegStr HKCU "${LISTED}" "InstallLocation" '"$INSTDIR"'
  WriteRegStr HKCU "${LISTED}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${LISTED}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${LISTED}" "NoModify" 1
  WriteRegDWORD HKCU "${LISTED}" "NoRepair" 1
  WriteRegDWORD HKCU "${LISTED}" "EstimatedSize" ${SIZE}
  WriteRegStr HKCU "${LISTED}" "URLInfoAbout" "${SITE}"
  WriteRegStr HKCU "${LISTED}" "HelpLink" "${SITE}/issues"

  ${If} $Update = 0
  ${AndIf} $Plain = 0
    ; Booki makes its own, with the name its notices need.
    nsExec::Exec '"$INSTDIR\${FILE}" --shortcut menu'
    Pop $0
    ${If} ${Silent}
      Call OnDesktop
    ${EndIf}
  ${Else}
    ; Those that are there show the icon of now.
    nsExec::Exec '"$INSTDIR\${FILE}" --shortcut anew'
    Pop $0
  ${EndIf}
SectionEnd

Function OnDesktop
  nsExec::Exec '"$INSTDIR\${FILE}" --shortcut desktop'
  Pop $0
FunctionEnd

; By Explorer, so it is this person's and never an administrator's.
Function OpenIt
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${FILE}"'
FunctionEnd

Function .onInstSuccess
  ${If} ${Silent}
  ${AndIf} $Opens = 1
    ${GetOptions} $Args "/ARGS" $0
    Exec '"$INSTDIR\${FILE}" $0'
  ${EndIf}
FunctionEnd

Function un.onInit
  ${GetParameters} $Args
  !insertmacro Flag "/UPDATE" $Update
  !insertmacro Flag "/DELETEAPPDATA" $Data
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd

Section Uninstall
  ${If} $Update = 0
    ; What Booki put in other programs, and its shortcuts, are taken out by
    ; itself while it is still here.
    nsExec::Exec '"$INSTDIR\${FILE}" --agent-cleanup'
    Pop $0
    nsExec::Exec '"$INSTDIR\${FILE}" --shortcut none'
    Pop $0
    ${If} $Data = 0
    ${AndIfNot} ${Silent}
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(alsoData)" IDNO +2
      StrCpy $Data 1
    ${EndIf}
  ${EndIf}
  Call un.Closed
  Delete "$INSTDIR\${FILE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${LISTED}"
  ; The entries of Explorer's menu.
  DeleteRegKey HKCU "Software\Classes\*\shell\${NAME}"
  DeleteRegKey HKCU "Software\Classes\Directory\shell\${NAME}"

  ${If} $Update = 0
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${NAME}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${NAME}"
    RMDir /r "$LOCALAPPDATA\${ID}"
  ${EndIf}
  ${If} $Data = 1
    ; The assistant's key is with Windows, in its Credential Manager, and so is
    ; the one of Booki's own files, that go with it.
    nsExec::Exec '"$SYSDIR\cmdkey.exe" /delete:${KEYS}/OpenCodeGo'
    Pop $0
    nsExec::Exec '"$SYSDIR\cmdkey.exe" /delete:${KEYS}/Files'
    Pop $0
    RMDir /r "$APPDATA\${NAME}"
    RMDir /r "$LOCALAPPDATA\${NAME}"
    RMDir /r "$APPDATA\${ID}"
    DeleteRegKey HKCU "${OWN}"
    DeleteRegKey /ifempty HKCU "Software\Booki"
  ${EndIf}
SectionEnd
