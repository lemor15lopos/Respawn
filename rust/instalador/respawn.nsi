Unicode true
!include MUI2.nsh
!include FileFunc.nsh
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
  File "/oname=Respawn.nuevo.exe" "..\..\programa\Respawn.exe"
  IfErrors 0 +2
    Abort
  StrCpy $1 0
  otra:
  ClearErrors
  Delete "$INSTDIR\Respawn.exe"
  IfErrors 0 listo
    IntOp $1 $1 + 1
    Sleep 500
    IfSilent 0 +2
    IntCmp $1 60 0 otra 0
    MessageBox MB_RETRYCANCEL "Respawn está abierto. Ciérralo desde su icono junto al reloj > Salir y pulsa Reintentar." /SD IDCANCEL IDRETRY otra
    Delete "$INSTDIR\Respawn.nuevo.exe"
    Abort
  listo:
  Rename "$INSTDIR\Respawn.nuevo.exe" "$INSTDIR\Respawn.exe"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  ; Archivo aparte y aviso a Windows: si no, sigue enseñando el icono que tenía guardado
  File "/oname=icono-2.ico" "..\app\icono.ico"
  CreateShortcut "$SMPROGRAMS\Respawn.lnk" "$INSTDIR\Respawn.exe" "" "$INSTDIR\icono-2.ico"
  CreateShortcut "$DESKTOP\Respawn.lnk" "$INSTDIR\Respawn.exe" "" "$INSTDIR\icono-2.ico"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteRegStr HKCU "${CLAVE}" "DisplayName" "Respawn"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "4.3.2"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\icono-2.ico"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/ABRIR" $2
  IfErrors +2
    Exec '"$INSTDIR\Respawn.exe"'
SectionEnd

Section Uninstall
  ClearErrors
  Delete "$INSTDIR\Respawn.exe"
  IfErrors 0 +3
    MessageBox MB_OK "Respawn está abierto. Ciérralo desde su icono junto al reloj > Salir y vuelve a intentarlo." /SD IDOK
    Abort
  Delete "$INSTDIR\Desinstalar.exe"
  Delete "$INSTDIR\icono-2.ico"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Respawn.lnk"
  Delete "$DESKTOP\Respawn.lnk"
  DeleteRegKey HKCU "${CLAVE}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Respawn"
  DeleteRegKey HKCU "Software\Classes\respawn"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\app.respawn.chat"
SectionEnd
