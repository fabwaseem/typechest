; SPDX-License-Identifier: AGPL-3.0-only
; Copyright (C) 2026 Waseem Anjum
; Removing Typechest must not leave its fonts switched on. An update keeps them.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --deactivate-all'
  ${EndIf}
!macroend
