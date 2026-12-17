Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
Name "VRC Shelf"
OutFile "..\outputs\VRC-Shelf-Setup-0.19.0.exe"
InstallDir "$LOCALAPPDATA\Programs\VRC Shelf"
SetCompressor /SOLID lzma
SetCompressorDictSize 16
!define MUI_ICON "..\src\shelf.ico"
!define MUI_UNICON "..\src\shelf.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\outputs\VRC Shelf.exe"
!define REG "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCShelf"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
VIProductVersion "0.19.0.0"
VIAddVersionKey "ProductName" "VRC Shelf"
VIAddVersionKey "FileDescription" "VRC Shelf Setup"
VIAddVersionKey "FileVersion" "0.19.0"
VIAddVersionKey "LegalCopyright" "VRC Shelf contributors"
Section
 SetShellVarContext current
 SetOutPath "$INSTDIR"
 File /r "..\.scratch\win-package\*"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$SMPROGRAMS\VRC Shelf.lnk" "$INSTDIR\outputs\VRC Shelf.exe" "" "$INSTDIR\outputs\VRC Shelf.exe" 0
 CreateShortcut "$DESKTOP\VRC Shelf.lnk" "$INSTDIR\outputs\VRC Shelf.exe" "" "$INSTDIR\outputs\VRC Shelf.exe" 0
 WriteRegStr HKCU "${REG}" "DisplayName" "VRC Shelf"
 WriteRegStr HKCU "${REG}" "DisplayVersion" "0.19.0"
 WriteRegStr HKCU "${REG}" "DisplayIcon" "$INSTDIR\outputs\VRC Shelf.exe"
 WriteRegStr HKCU "${REG}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${REG}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegDWORD HKCU "${REG}" "NoModify" 1
 WriteRegDWORD HKCU "${REG}" "NoRepair" 1
SectionEnd
Section "Uninstall"
 SetShellVarContext current
 Delete "$SMPROGRAMS\VRC Shelf.lnk"
 Delete "$DESKTOP\VRC Shelf.lnk"
 DeleteRegKey HKCU "${REG}"
 !include "..\.scratch\uninstall.nsh"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
SectionEnd
