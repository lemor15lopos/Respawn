Unicode true
!include MUI2.nsh
Name "Respawn"
OutFile "..\..\programa\Respawn-Instalar.exe"
InstallDir "$LOCALAPPDATA\Programs\Respawn 4"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
!define MUI_ICON "..\app\icono.ico"
!define MUI_UNICON "..\app\icono.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Respawn.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"
!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Respawn4"

Section
  SetOutPath "$INSTDIR"
  otra:
  ClearErrors
  Delete "$INSTDIR\Respawn.exe"
  IfErrors 0 +3
    MessageBox MB_RETRYCANCEL "Respawn está abierto. Ciérralo desde su icono junto al reloj > Salir y pulsa Reintentar." /SD IDCANCEL IDRETRY otra
    Abort
  File "..\..\programa\Respawn.exe"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Respawn.lnk" "$INSTDIR\Respawn.exe"
  CreateShortcut "$DESKTOP\Respawn.lnk" "$INSTDIR\Respawn.exe"
  WriteRegStr HKCU "${CLAVE}" "DisplayName" "Respawn"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "4.1.0"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\Respawn.exe"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
SectionEnd

Section Uninstall
  ClearErrors
  Delete "$INSTDIR\Respawn.exe"
  IfErrors 0 +3
    MessageBox MB_OK "Respawn está abierto. Ciérralo desde su icono junto al reloj > Salir y vuelve a intentarlo." /SD IDOK
    Abort
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Respawn.lnk"
  Delete "$DESKTOP\Respawn.lnk"
  DeleteRegKey HKCU "${CLAVE}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Respawn"
  DeleteRegKey HKCU "Software\Classes\respawn"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\app.respawn.chat"
SectionEnd
