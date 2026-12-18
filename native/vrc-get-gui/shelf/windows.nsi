Unicode true
RequestExecutionLevel user
Name "VRC Shelf"
Icon "..\icons\icon.ico"
OutFile "..\..\outputs\VRC-Shelf-Plus-Setup-0.20.15.exe"
InstallDir "$LOCALAPPDATA\Programs\VRC Shelf Plus"
SetCompressor /SOLID zlib
!include "FileFunc.nsh"
!include "LogicLib.nsh"
VIProductVersion "0.20.15.0"
VIAddVersionKey "ProductName" "VRC Shelf"
VIAddVersionKey "FileDescription" "VRC Shelf Setup"
VIAddVersionKey "FileVersion" "0.20.15"
VIAddVersionKey "LegalCopyright" "VRC Shelf contributors"
Page instfiles
AutoCloseWindow true
Section
 ; Wait for the requesting Shelf process to release its files.
 ${GetParameters} $R0
 ${GetOptions} $R0 "/WAITPID=" $R1
 IfErrors readyToWrite
 System::Call 'kernel32::OpenProcess(i 0x100000, i 0, i $R1) p.r2'
 StrCmp $2 0 readyToWrite
 System::Call 'kernel32::WaitForSingleObject(p r2, i 30000) i.r3'
 System::Call 'kernel32::CloseHandle(p r2)'
 StrCmp $3 0 readyToWrite
 MessageBox MB_OK|MB_ICONSTOP "Close VRC Shelf and retry." /SD IDOK
 Abort
 readyToWrite:
 SetShellVarContext current
 SetOutPath "$INSTDIR"
 !ifndef SHELF_BINARY
 !define SHELF_BINARY "..\..\target\release\shelf-desktop.exe"
 !endif
 File "/oname=VRC Shelf.exe" "${SHELF_BINARY}"
 File "..\LICENSE"
 File "..\..\.scratch\runtime\vcruntime140.dll"
 !include "remove-legacy.nsh"
 ReadRegStr $4 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCShelf" "InstallLocation"
 StrCmp $4 "$LOCALAPPDATA\Programs\VRC Shelf" 0 newShortcuts
 Delete "$DESKTOP\VRC Shelf.lnk"
 Delete "$SMPROGRAMS\VRC Shelf.lnk"
 newShortcuts:
 CreateShortcut "$DESKTOP\VRC Shelf Plus.lnk" "$INSTDIR\VRC Shelf.exe"
 CreateShortcut "$SMPROGRAMS\VRC Shelf Plus.lnk" "$INSTDIR\VRC Shelf.exe"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf" "DisplayName" "VRC Shelf"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf" "DisplayIcon" "$INSTDIR\VRC Shelf.exe"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf" "DisplayVersion" "0.20.15"
 WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 IfSilent +2
 Exec '"$INSTDIR\VRC Shelf.exe"'
SectionEnd
Section "Uninstall"
 DeleteRegValue HKCU "Software\RegisteredApplications" "VRC Shelf"
 DeleteRegKey HKCU "Software\VRCShelfPlus\Capabilities"
 DeleteRegKey HKCU "Software\Classes\VRCShelfPlus.URL"
 DeleteRegKey HKCU "Software\Classes\VRCShelfPlus.Import"
 Delete "$DESKTOP\VRC Shelf Plus.lnk"
 Delete "$SMPROGRAMS\VRC Shelf Plus.lnk"
 Delete "$INSTDIR\VRC Shelf.exe"
 Delete "$INSTDIR\vcruntime140.dll"
 Delete "$INSTDIR\vcruntime140_1.dll"
 Delete "$INSTDIR\LICENSE"
 !include "remove-legacy.nsh"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ALCOMShelf"
SectionEnd

