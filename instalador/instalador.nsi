; SPDX-FileCopyrightText: 2026 CoreData LLC
; SPDX-License-Identifier: GPL-3.0-or-later
; Instalador de CoreData Wipe (NSIS 3, Unicode).
; Se construye con construir_instalador.sh, que deja en este directorio:
;   bin\CoreDataWipe.exe, bin\coredata-wipe.exe, arranque\..., Licencias\...

Unicode true
ManifestDPIAware true
RequestExecutionLevel admin
SetCompressor lzma

!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.3.0"
!endif
!define PRODUCTO "CoreData Wipe"
!define EMPRESA "CoreData LLC"
!define CLAVE_DESINSTALAR "Software\Microsoft\Windows\CurrentVersion\Uninstall\CoreDataWipe"

Name "${PRODUCTO} ${VERSION}"
OutFile "salida\CoreDataWipe-${VERSION}-setup.exe"
InstallDir "$PROGRAMFILES64\CoreData Wipe"
InstallDirRegKey HKLM "Software\CoreData\Wipe" "Carpeta"
BrandingText "${EMPRESA} · coredata.pro"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1034 "ProductName" "${PRODUCTO}"
VIAddVersionKey /LANG=1034 "CompanyName" "${EMPRESA}"
VIAddVersionKey /LANG=1034 "FileDescription" "Instalador de ${PRODUCTO}"
VIAddVersionKey /LANG=1034 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1034 "LegalCopyright" "(c) 2026 ${EMPRESA}"

!define MUI_ICON "icono.ico"
!define MUI_UNICON "icono.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Instalar ${PRODUCTO} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "CoreData Wipe prepara un equipo Windows para el borrado seguro de todos sus discos internos con nwipe, sin memoria USB de arranque y con Secure Boot activo.$\r$\n$\r$\nLa instalación no modifica los discos. El borrado solo se programa cuando un técnico lo confirma dentro de la aplicación."
!define MUI_FINISHPAGE_RUN "$INSTDIR\CoreDataWipe.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir CoreData Wipe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "AVISO.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "CoreData Wipe necesita Windows de 64 bits."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Section "CoreData Wipe" SecPrincipal
  SectionIn RO
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "bin\CoreDataWipe.exe"
  File "bin\coredata-wipe.exe"
  File "AVISO.txt"
  RMDir /r "$INSTDIR\arranque"
  SetOutPath "$INSTDIR\arranque"
  ; El sistema de borrado ya viene comprimido: volver a comprimirlo solo hace más lenta la instalación
  SetCompress off
  File /r "arranque\*"
  SetCompress auto
  SetOutPath "$INSTDIR\Licencias"
  File /r "Licencias\*"
  SetOutPath "$INSTDIR"

  CreateDirectory "$APPDATA\CoreDataWipe\plantillas"
  CreateDirectory "$APPDATA\CoreDataWipe\informes"

  CreateShortcut "$SMPROGRAMS\CoreData Wipe.lnk" "$INSTDIR\CoreDataWipe.exe"
  CreateShortcut "$DESKTOP\CoreData Wipe.lnk" "$INSTDIR\CoreDataWipe.exe"

  WriteRegStr HKLM "Software\CoreData\Wipe" "Carpeta" "$INSTDIR"
  WriteRegStr HKLM "Software\CoreData\Wipe" "Version" "${VERSION}"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayName" "${PRODUCTO}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "Publisher" "${EMPRESA}"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "URLInfoAbout" "https://coredata.pro"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "DisplayIcon" "$INSTDIR\CoreDataWipe.exe"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKLM "${CLAVE_DESINSTALAR}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "NoModify" 1
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "NoRepair" 1
  WriteRegDWORD HKLM "${CLAVE_DESINSTALAR}" "EstimatedSize" 85000
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext all
  ; Si quedó un borrado preparado, se revierte antes de quitar el programa
  ${If} ${FileExists} "$APPDATA\CoreDataWipe\estado.json"
    DetailPrint "Revirtiendo la preparación pendiente..."
    ExecWait '"$INSTDIR\coredata-wipe.exe" deshacer --si' $0
    DetailPrint "Resultado: $0"
  ${EndIf}
  Delete "$SMPROGRAMS\CoreData Wipe.lnk"
  Delete "$DESKTOP\CoreData Wipe.lnk"
  Delete "$INSTDIR\CoreDataWipe.exe"
  Delete "$INSTDIR\coredata-wipe.exe"
  Delete "$INSTDIR\AVISO.txt"
  RMDir /r "$INSTDIR\arranque"
  RMDir /r "$INSTDIR\Licencias"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${CLAVE_DESINSTALAR}"
  DeleteRegKey HKLM "Software\CoreData\Wipe"
  ; Las plantillas y los informes en ProgramData\CoreDataWipe se conservan
SectionEnd
