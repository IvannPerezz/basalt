; The default folder of the installer, %LOCALAPPDATA%\<name>, is where the app keeps its data.
; The program goes to %LOCALAPPDATA%\Programs\<name>, so they are never mixed.
!macro LEAVE_DATA_FOLDER
  ${If} $INSTDIR == "$LOCALAPPDATA\$(^Name)"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\$(^Name)"
  ${EndIf}
!macroend

; Before the pages, so the one with the folder already shows it.
!define MUI_CUSTOMFUNCTION_GUIINIT LeaveDataFolder
Function LeaveDataFolder
  !insertmacro LEAVE_DATA_FOLDER
FunctionEnd

; A silent installation has no pages, and it has already created the other folder.
!macro NSIS_HOOK_PREINSTALL
  !insertmacro LEAVE_DATA_FOLDER
  SetOutPath $INSTDIR
  ; Only if it is empty.
  RMDir "$LOCALAPPDATA\$(^Name)"
!macroend
