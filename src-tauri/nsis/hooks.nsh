!macro NSIS_HOOK_POSTINSTALL
  ; Check for Visual C++ 2015-2022 Redistributable (x64)
  ReadRegDWORD $0 HKLM "SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64" "Installed"
  ${If} $0 != 1
    IfFileExists "$INSTDIR\resources\vc_redist.x64.exe" 0 check_root_vcredist
      ExecWait '"$INSTDIR\resources\vc_redist.x64.exe" /install /quiet /norestart'
      Delete "$INSTDIR\resources\vc_redist.x64.exe"
      Goto vcredist_done
    check_root_vcredist:
    IfFileExists "$INSTDIR\vc_redist.x64.exe" 0 missing_vcredist
      ExecWait '"$INSTDIR\vc_redist.x64.exe" /install /quiet /norestart'
      Delete "$INSTDIR\vc_redist.x64.exe"
      Goto vcredist_done
    missing_vcredist:
    MessageBox MB_OK|MB_ICONINFORMATION "Voca requires the Microsoft Visual C++ 2015-2022 Redistributable (x64) if local speech workers fail to launch."
  ${EndIf}
  vcredist_done:
!macroend
