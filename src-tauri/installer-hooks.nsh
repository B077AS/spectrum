; Uninstall hook for the Tauri NSIS installer.
; Skipped during an update (the new version registers its own entries): it only runs for a real uninstall.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ${IfNot} ${Silent}
      MessageBox MB_YESNO|MB_ICONQUESTION "Also set every folder you colored with Spectrum back to its default color?$\r$\n$\r$\nChoose No to keep the colors: they are saved in the folders and keep working." IDNO +2
      ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --reset-all'
    ${EndIf}
    DeleteRegKey HKCU "Software\Classes\Directory\shell\Spectrum"
    DeleteRegKey HKCU "Software\Classes\Directory\ContextMenus\Spectrum"
  ${EndIf}
!macroend
