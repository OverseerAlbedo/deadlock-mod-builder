; Hooks for the Windows (NSIS) installer, included by Tauri's installer template.
;
; Versions up to 0.14.5 were installed under the product name
; "Deadlock Mod Builder Rust". The installer recognises an earlier install only
; by the current product name, so without these hooks a newer version would be
; installed beside the old one instead of replacing it.
;
; Where: when an install under the old name exists and this installer would
; otherwise use its default folder, the suggested folder becomes the old
; install's folder renamed to the new product name, in the same parent folder
; (an old folder with another name is reused as it is). A folder the person
; chooses on the folder page is always kept.
;
; Before any file is installed, the pre-install hook removes the old install:
;   1. it asks to close the old app if it is running, exactly as the installer
;      does for the app it updates;
;   2. it runs the old uninstaller silently and waits for it. A silent uninstall
;      never deletes the app's data: that happens only when the "Delete the
;      application data" box on the uninstaller's confirmation page is ticked,
;      and that page is not shown. Settings, projects and workspaces stay;
;   3. it removes what that uninstaller leaves behind: uninstall.exe, the old
;      install folder when it is empty, the old Start menu and desktop
;      shortcuts, and the old registry keys.
; A desktop shortcut the old install had is made again under the new name.
; When the old uninstaller fails, the installation stops with the template's
; own "unable to uninstall" message and the old install is left as it is.
; When no install under the old name exists, the hooks do nothing.
;
; The old install's names are written out in full: they are what versions up
; to 0.14.5 wrote and do not follow later changes of this product's settings.

!define DMB_OLD_PRODUCTNAME "Deadlock Mod Builder Rust"
!define DMB_OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Deadlock Mod Builder Rust"
!define DMB_OLD_LOCATIONKEY "Software\deadlockmodbuilder\Deadlock Mod Builder Rust"
!define DMB_OLD_BINARY "deadlock-mod-builder.exe"

Var DmbOldDir
Var DmbOldBinary
Var DmbWork
Var DmbWork2
Var DmbOldResult
Var DmbOldDesktop
Var DmbDefaultDir

; Sets $DmbOldDir to the old install's folder, or "" when there is none.
!macro DMB_READ_OLD_INSTALL
  StrCpy $DmbOldDir ""
  StrCpy $DmbOldBinary "${DMB_OLD_BINARY}"
  ReadRegStr $DmbWork SHCTX "${DMB_OLD_UNINSTKEY}" "UninstallString"
  ${If} $DmbWork != ""
    ; The folder as the old installer recorded it, the value the template
    ; restores an install location from; else the uninstall key's (quoted).
    ReadRegStr $DmbOldDir SHCTX "${DMB_OLD_LOCATIONKEY}" ""
    ${If} $DmbOldDir == ""
      ReadRegStr $DmbOldDir SHCTX "${DMB_OLD_UNINSTKEY}" "InstallLocation"
      StrCpy $DmbWork $DmbOldDir 1
      ${If} $DmbWork == '"'
        StrCpy $DmbOldDir $DmbOldDir "" 1
        StrCpy $DmbOldDir $DmbOldDir -1
      ${EndIf}
    ${EndIf}
    ReadRegStr $DmbWork SHCTX "${DMB_OLD_UNINSTKEY}" "MainBinaryName"
    ${If} $DmbWork != ""
      StrCpy $DmbOldBinary $DmbWork
    ${EndIf}
  ${EndIf}
!macroend

; With an old install and the default folder in $INSTDIR, moves $INSTDIR
; beside the old install. The default folder is the local application data
; folder plus the product name, so the product name is $INSTDIR's last part.
!macro DMB_PLACE_BESIDE_OLD_INSTALL
  !insertmacro DMB_READ_OLD_INSTALL
  ${If} $DmbOldDir != ""
    ${GetParent} $INSTDIR $DmbWork
    ${If} $DmbWork == $LOCALAPPDATA
      ${GetFileName} $INSTDIR $DmbWork2
      ${GetFileName} $DmbOldDir $DmbWork
      ${If} $DmbWork == "${DMB_OLD_PRODUCTNAME}"
        ${GetParent} $DmbOldDir $DmbWork
        StrCpy $INSTDIR "$DmbWork\$DmbWork2"
      ${Else}
        StrCpy $INSTDIR $DmbOldDir
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; Runs after .onInit (which sets the default folder) and before the first
; page, so the folder page already suggests the place beside the old install.
!define MUI_CUSTOMFUNCTION_GUIINIT DmbGuiInit
Function DmbGuiInit
  !insertmacro DMB_PLACE_BESIDE_OLD_INSTALL
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  StrCpy $DmbOldDesktop 0

  ; A silent install shows no pages, so the folder is placed here instead.
  ${If} ${Silent}
    StrCpy $DmbDefaultDir $INSTDIR
    !insertmacro DMB_PLACE_BESIDE_OLD_INSTALL
    ${If} $DmbDefaultDir != $INSTDIR
      RMDir $DmbDefaultDir
      SetOutPath $INSTDIR
    ${EndIf}
  ${EndIf}

  !insertmacro DMB_READ_OLD_INSTALL
  ${If} $DmbOldDir != ""
    DetailPrint "Removing ${DMB_OLD_PRODUCTNAME} from $DmbOldDir"

    ; Remembered so that the new name gets a desktop shortcut too.
    !insertmacro IsShortcutTarget "$DESKTOP\${DMB_OLD_PRODUCTNAME}.lnk" "$DmbOldDir\$DmbOldBinary"
    Pop $DmbOldDesktop

    ${If} ${FileExists} "$DmbOldDir\uninstall.exe"
      ; Ask to close the old app as an update does, before the silent
      ; uninstaller would close it without asking.
      !insertmacro CheckIfAppIsRunning "$DmbOldDir\$DmbOldBinary" "${DMB_OLD_PRODUCTNAME}"

      ; Run in place (_?=) so that ExecWait waits for it; no /UPDATE, so the
      ; old shortcuts and the old uninstall entry are removed too.
      ClearErrors
      ExecWait '"$DmbOldDir\uninstall.exe" /S _?=$DmbOldDir' $DmbOldResult
      ${IfThen} ${Errors} ${|} StrCpy $DmbOldResult 2 ${|}

      ${If} $DmbOldResult <> 0
      ${OrIf} ${FileExists} "$DmbOldDir\$DmbOldBinary"
        MessageBox MB_ICONEXCLAMATION "$(unableToUninstall)" /SD IDOK
        Abort
      ${EndIf}

      ; An uninstaller run in place cannot delete itself or its folder.
      Delete "$DmbOldDir\uninstall.exe"
      RMDir "$DmbOldDir"
    ${ElseIf} ${FileExists} "$DmbOldDir\$DmbOldBinary"
      ; The old app is there without its uninstaller: leave it alone.
      StrCpy $DmbOldDir ""
    ${EndIf}
  ${EndIf}

  ${If} $DmbOldDir != ""
    ; Whatever the uninstaller left (or everything, if it was missing).
    !insertmacro IsShortcutTarget "$SMPROGRAMS\${DMB_OLD_PRODUCTNAME}.lnk" "$DmbOldDir\$DmbOldBinary"
    Pop $DmbWork
    ${If} $DmbWork = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\${DMB_OLD_PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\${DMB_OLD_PRODUCTNAME}.lnk"
    ${EndIf}
    !insertmacro IsShortcutTarget "$DESKTOP\${DMB_OLD_PRODUCTNAME}.lnk" "$DmbOldDir\$DmbOldBinary"
    Pop $DmbWork
    ${If} $DmbWork = 1
      !insertmacro UnpinShortcut "$DESKTOP\${DMB_OLD_PRODUCTNAME}.lnk"
      Delete "$DESKTOP\${DMB_OLD_PRODUCTNAME}.lnk"
    ${EndIf}

    DeleteRegKey SHCTX "${DMB_OLD_UNINSTKEY}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${DMB_OLD_PRODUCTNAME}"
    ; Only the old product's own key: the new install writes beside it.
    DeleteRegKey SHCTX "${DMB_OLD_LOCATIONKEY}"
    DeleteRegKey HKCU "${DMB_OLD_LOCATIONKEY}"
  ${EndIf}

  ; The old folder may have been the folder chosen for this install.
  SetOutPath $INSTDIR
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $DmbOldDesktop = 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
!macroend
