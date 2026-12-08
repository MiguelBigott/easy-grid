Unicode true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!define APP "Easy Grid"
!define EXE "EasyGrid.exe"
!define REGAPP "Software\${APP}"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"

Name "${APP}"
OutFile "..\dist\EasyGrid-Setup-${VERSION}.exe"
; Por defecto en C:\Program Files\Easy Grid. Codex lo instala en C:\Program Files\Codex\Easy Grid (/D=).
InstallDir "$PROGRAMFILES64\${APP}"
RequestExecutionLevel admin
; Nítido con la escala de pantalla de Windows (125 %, 150 %...).
ManifestDPIAware true
BrandingText "${APP} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1034 "ProductName" "${APP}"
VIAddVersionKey /LANG=1034 "FileDescription" "Instalador de ${APP}"
VIAddVersionKey /LANG=1034 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "LegalCopyright" "© 2026 Miguel Bigott"
VIAddVersionKey /LANG=1034 "CompanyName" "Miguel Bigott"

!define MUI_ICON "..\assets\app.ico"
!define MUI_UNICON "..\assets\app.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "lateral.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "lateral.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TITLE "Instalar ${APP}"
!define MUI_WELCOMEPAGE_TEXT "Collages de fotos y recortes.$\r$\n$\r$\nArrastra fotos o pega recortes con Ctrl+V y Easy Grid arma el collage. Cópialo al portapapeles o expórtalo en PNG o JPG."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES

; Casillas finales: abrir la app y crear el acceso directo del escritorio.
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Abrir ${APP}"
!define MUI_FINISHPAGE_RUN_FUNCTION AbrirApp
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Crear acceso directo en el escritorio"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CrearAccesoEscritorio
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

Function .onInit
  ${If} ${RunningX64}
    SetRegView 64
  ${EndIf}
  SetShellVarContext all
FunctionEnd

Function un.onInit
  ${If} ${RunningX64}
    SetRegView 64
  ${EndIf}
  SetShellVarContext all
FunctionEnd

; El instalador corre como administrador: la app se abre a través del Explorador
; para que arranque con los permisos normales del usuario.
Function AbrirApp
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${EXE}"'
FunctionEnd

; En el escritorio del usuario (no en el público), para que pueda borrarlo sin permisos.
Function CrearAccesoEscritorio
  SetShellVarContext current
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}"
  SetShellVarContext all
FunctionEnd

Section "Instalar"
  ; ¿Ya estaba instalada? (antes de reescribir el registro)
  ReadRegStr $R9 HKLM "${REGAPP}" "InstallDir"

  ; Cierra la app si estaba abierta para poder reemplazarla.
  nsExec::Exec 'taskkill /IM "${EXE}" /F'
  Sleep 500

  SetOutPath "$INSTDIR"
  File "..\dist\${EXE}"
  ; Licencia MIT de la app y las de terceros que van dentro del .exe.
  File "..\dist\LICENSE.txt"
  File "..\dist\LICENCIAS-TERCEROS.txt"

  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${EXE}"

  ; Codex instala en silencio y la página final (con la casilla del acceso directo) no
  ; aparece: en la primera instalación el acceso directo del escritorio se crea igual. Las
  ; actualizaciones no lo vuelven a crear si lo borraste.
  ${If} ${Silent}
  ${AndIf} $R9 == ""
    Call CrearAccesoEscritorio
  ${EndIf}

  WriteRegStr HKLM "${REGAPP}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINST}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST}" "Publisher" "Miguel Bigott"
  WriteRegStr HKLM "${UNINST}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKLM "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKLM "${UNINST}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKLM "${UNINST}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKLM "${UNINST}" "EstimatedSize" "$0"

  ; Windows guarda una copia de los iconos y no la renueva al reemplazar el .exe: se le pide
  ; que la refresque, para que el escritorio y la barra de tareas muestren el icono nuevo.
  ${DisableX64FSRedirection}
  nsExec::Exec '"$WINDIR\System32\ie4uinit.exe" -show'
  ${EnableX64FSRedirection}
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM "${EXE}" /F'
  Sleep 500
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\Desinstalar.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\LICENCIAS-TERCEROS.txt"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}.lnk"
  DeleteRegKey HKLM "${UNINST}"
  DeleteRegKey HKLM "${REGAPP}"
  SetShellVarContext current
  Delete "$DESKTOP\${APP}.lnk"
  ; Borra los ajustes (tema y bordes); tus fotos y collages no se tocan.
  RMDir /r "$APPDATA\EasyGrid"
SectionEnd
