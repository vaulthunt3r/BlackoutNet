Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "nsDialogs.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!ifndef VERSION
  !error "Pass VERSION, ROOT, PAYLOAD, RUNTIME and OUTPUT to makensis."
!endif
!ifdef QA
  !define PRODUCT "BlackoutNet Packaging QA"
  !define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BlackoutNetPackagingQA"
  !define MUTEX "Local\BlackoutNetPackagingQA"
!else
  !define PRODUCT "BlackoutNet"
  !define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\BlackoutNet"
  !define MUTEX "Local\BlackoutNetUI030"
!endif
Name "${PRODUCT} ${VERSION}"
OutFile "${OUTPUT}"
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor zlib
SetDatablockOptimize on
BrandingText "Local Wi-Fi without a router or internet source"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${PRODUCT} Setup"
VIAddVersionKey /LANG=1033 "FileDescription" "Install BlackoutNet or extract a portable copy"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "BlackoutNet contributors"
!define MUI_ICON "${ROOT}\icons\icon.ico"
!define MUI_UNICON "${ROOT}\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "BlackoutNet ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Create a local Wi-Fi network when there is no router or internet connection to share.$\r$\n$\r$\nChoose a normal installation or extract a portable copy on the next page.$\r$\n$\r$\nWindows 11 x64 is tested. Windows 10 is not yet verified. Hotspot support depends on your Wi-Fi adapter and driver."
!insertmacro MUI_PAGE_WELCOME
Page custom ModePage ModeLeave
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "BlackoutNet files are ready"
!define MUI_FINISHPAGE_TEXT_LARGE
!define MUI_FINISHPAGE_TEXT "BlackoutNet is ready. Leave the box checked to open it after clicking Finish.$\r$\n$\r$\nLaunching the app does not start a network. Help is in the sidebar."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Launch BlackoutNet"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchBlackoutNet
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishShow
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Remove BlackoutNet program files and its installation shortcuts?$\r$\n$\r$\nYour settings, saved network password and reports will be kept in your Windows user profile. Close BlackoutNet before continuing."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
Var Mode
Var InstallRadio
Var PortableRadio
Var DesktopCheck
Var DesktopShortcut
Var RuntimeVersion
Var PreviousLocation
Var StagedFile
Var DestinationFile
Var ReplaceAttempts

; Extract first, then atomically replace on the same volume. Antivirus and Windows
; image cleanup may briefly hold a just-used EXE. Never report success after a skipped File.
!macro InstallFile SOURCE DESTINATION
  ClearErrors
  GetTempFileName $StagedFile "$OUTDIR"
  ${If} ${Errors}
    Push "Cannot create a temporary file in the selected folder. Check its permissions and free space."
    Call Fail
  ${EndIf}
  File /oname=$StagedFile "${SOURCE}"
  ${If} ${Errors}
    Delete "$StagedFile"
    Push "A program file could not be extracted. Check free space and run Setup again."
    Call Fail
  ${EndIf}
  Push "${DESTINATION}"
  Call CommitFile
!macroend

Function CommitFile
  Pop $DestinationFile
  StrCpy $ReplaceAttempts 0
  replace_retry:
    System::Call 'kernel32::MoveFileExW(w "$StagedFile", w "$DestinationFile", i 9) i.r0 ?e'
    Pop $1
    ${If} $0 != 0
      Return
    ${EndIf}
    ${If} $ReplaceAttempts == 0
      DetailPrint "Waiting for Windows to release $DestinationFile..."
    ${EndIf}
    IntOp $ReplaceAttempts $ReplaceAttempts + 1
    ${If} $ReplaceAttempts < 100
      Sleep 100
      Goto replace_retry
    ${EndIf}
    Delete "$StagedFile"
    Push "Windows could not replace $DestinationFile (error $1). Close the app and try Setup again. The previous file was kept."
    Call Fail
FunctionEnd

Function DefaultDirectory
  ${If} $Mode == "portable"
    StrCpy $INSTDIR "$EXEDIR\${PRODUCT}-${VERSION}"
  ${ElseIf} $PreviousLocation != ""
    StrCpy $INSTDIR $PreviousLocation
  ${Else}
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\${PRODUCT}"
  ${EndIf}
FunctionEnd

Function .onInit
  SetShellVarContext current
  SetRegView 64
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "This package requires 64-bit Windows." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "Windows 10 or later is required." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  StrCpy $Mode "install"
  StrCpy $DesktopShortcut 0
  ReadRegStr $PreviousLocation HKCU "${KEY}" "InstallLocation"
  ${GetParameters} $0
  ${GetOptions} $0 "/MODE=" $1
  ${If} $1 != ""
    StrCpy $Mode $1
  ${EndIf}
  ${If} $Mode != "install"
  ${AndIf} $Mode != "portable"
    MessageBox MB_OK|MB_ICONSTOP "Use /MODE=install or /MODE=portable." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
  ${GetOptions} $0 "/DESKTOP=" $1
  ${If} $1 == "1"
    StrCpy $DesktopShortcut 1
  ${EndIf}
  ${If} $INSTDIR == ""
    Call DefaultDirectory
  ${EndIf}
FunctionEnd

Function ModePage
  !insertmacro MUI_HEADER_TEXT "How would you like to use BlackoutNet?" "Choose where the app keeps its settings."
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateRadioButton} 0 0 100% 12u "Install for this user"
  Pop $InstallRadio
  ${NSD_OnClick} $InstallRadio ModeChanged
  ${NSD_CreateLabel} 12u 15u 95% 25u "Adds a Start menu shortcut and an uninstall entry. Settings stay in your Windows profile and survive updates and uninstall."
  Pop $0
  ${NSD_CreateRadioButton} 0 45u 100% 12u "Extract portable"
  Pop $PortableRadio
  ${NSD_OnClick} $PortableRadio ModeChanged
  ${NSD_CreateLabel} 12u 60u 95% 25u "Keeps settings beside the EXE. No installation entry or shortcuts. Choose a folder on your computer or USB drive on the next page."
  Pop $0
  ${NSD_CreateCheckBox} 12u 91u 95% 12u "Create a desktop shortcut (installed mode only)"
  Pop $DesktopCheck
  ${NSD_SetState} $DesktopCheck $DesktopShortcut
  ${NSD_CreateLabel} 0 111u 100% 29u "WebView2 is included for offline setup. Install mode adds it only if missing. Portable mode places the installer in prerequisites; run it manually if needed."
  Pop $0
  ${If} $Mode == "portable"
    ${NSD_Check} $PortableRadio
  ${Else}
    ${NSD_Check} $InstallRadio
  ${EndIf}
  Push 0
  Call ModeChanged
  nsDialogs::Show
FunctionEnd

Function ModeChanged
  Pop $0
  ${NSD_GetState} $PortableRadio $0
  ${If} $0 == ${BST_CHECKED}
    EnableWindow $DesktopCheck 0
  ${Else}
    EnableWindow $DesktopCheck 1
  ${EndIf}
FunctionEnd

Function ModeLeave
  StrCpy $1 $Mode
  ${NSD_GetState} $PortableRadio $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Mode "portable"
  ${Else}
    StrCpy $Mode "install"
  ${EndIf}
  ${NSD_GetState} $DesktopCheck $DesktopShortcut
  ${If} $1 != $Mode
    Call DefaultDirectory
  ${EndIf}
FunctionEnd

Function Fail
  Pop $0
  DetailPrint $0
  MessageBox MB_OK|MB_ICONSTOP "$0" /SD IDOK
  SetErrorLevel 2
  Abort
FunctionEnd

Function CheckClosed
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "${MUTEX}") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    Push "Exit BlackoutNet first (including its tray icon), then run Setup again. Exiting also stops its network."
    Call Fail
  ${EndIf}
FunctionEnd

Function FindRuntime
  StrCpy $RuntimeVersion ""
  SetRegView 32
  ReadRegStr $RuntimeVersion HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $RuntimeVersion == ""
  ${OrIf} $RuntimeVersion == "0.0.0.0"
    ReadRegStr $RuntimeVersion HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  SetRegView 64
  ${If} $RuntimeVersion == ""
  ${OrIf} $RuntimeVersion == "0.0.0.0"
    ReadRegStr $RuntimeVersion HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
FunctionEnd

Function FinishShow
  Call FindRuntime
  ${If} $RuntimeVersion == ""
  ${OrIf} $RuntimeVersion == "0.0.0.0"
    ${NSD_Uncheck} $mui.FinishPage.Run
    EnableWindow $mui.FinishPage.Run 0
    ${NSD_SetText} $mui.FinishPage.Text "Portable files are ready.$\r$\n$\r$\nBefore opening BlackoutNet.exe, install WebView2 from the prerequisites folder."
  ${EndIf}
FunctionEnd

Function LaunchBlackoutNet
  ; Only the interactive Finish checkbox calls this. Silent setup never launches.
  SetOutPath "$INSTDIR"
  ClearErrors
  Exec '$\"$INSTDIR\BlackoutNet.exe$\"'
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "BlackoutNet could not be opened. You can start BlackoutNet.exe from the selected folder."
  ${EndIf}
FunctionEnd

Section "BlackoutNet"
  ${GetRoot} "$INSTDIR" $0
  ${If} $INSTDIR == $0
  ${OrIf} $INSTDIR == "$0\"
  ${OrIf} $INSTDIR == "$WINDIR"
  ${OrIf} $INSTDIR == "$SYSDIR"
  ${OrIf} $INSTDIR == "$PROFILE"
  ${OrIf} $INSTDIR == "$LOCALAPPDATA"
    Push "Choose a dedicated BlackoutNet folder, not a drive root or system folder."
    Call Fail
  ${EndIf}
  ${If} $Mode == "install"
    Call CheckClosed
    ${If} $PreviousLocation != ""
    ${AndIf} $PreviousLocation != $INSTDIR
      Push "An installed copy already exists. Update it in its current folder or uninstall it first. Your profile settings will be kept."
      Call Fail
    ${EndIf}
    IfFileExists "$INSTDIR\portable.mode" mixed_mode
    IfFileExists "$INSTDIR\installed.mode" directory_ready
    IfFileExists "$INSTDIR\data\*.*" mixed_mode
    IfFileExists "$INSTDIR\BlackoutNet.exe" mixed_mode
  ${Else}
    IfFileExists "$INSTDIR\installed.mode" mixed_mode
    IfFileExists "$INSTDIR\BlackoutNet.exe" 0 directory_ready
    Call CheckClosed
  ${EndIf}
  Goto directory_ready
  mixed_mode:
    Push "This folder contains a different installation mode or an older portable copy. Choose a new folder; existing settings will not be moved or overwritten."
    Call Fail
  directory_ready:
  Call FindRuntime
  InitPluginsDir
  ${If} $Mode == "portable"
    SetOutPath "$INSTDIR\prerequisites"
  ${Else}
    SetOutPath "$PLUGINSDIR"
  ${EndIf}
  ${If} $Mode == "portable"
  ${OrIf} $RuntimeVersion == ""
  ${OrIf} $RuntimeVersion == "0.0.0.0"
    SetCompress off
    File /oname=MicrosoftEdgeWebView2RuntimeInstallerX64.exe "${RUNTIME}"
    SetCompress auto
    ${If} $Mode == "install"
      DetailPrint "Installing Microsoft WebView2 Runtime from the offline package..."
      ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebView2RuntimeInstallerX64.exe" /silent /install' $0
      Call FindRuntime
      ${If} $RuntimeVersion == ""
      ${OrIf} $RuntimeVersion == "0.0.0.0"
        Push "WebView2 installation could not be confirmed. Restart Windows if required and run Setup again. BlackoutNet has not been installed."
        Call Fail
      ${EndIf}
    ${EndIf}
  ${Else}
    DetailPrint "Using installed WebView2 Runtime $RuntimeVersion."
  ${EndIf}
  SetOutPath "$INSTDIR"
  SetOverwrite on
  ClearErrors
  !insertmacro InstallFile "${PAYLOAD}\BlackoutNet.exe" "$INSTDIR\BlackoutNet.exe"
  !if /FileExists "${PAYLOAD}\WebView2Loader.dll"
    !insertmacro InstallFile "${PAYLOAD}\WebView2Loader.dll" "$INSTDIR\WebView2Loader.dll"
  !endif
  !insertmacro InstallFile "${PAYLOAD}\LICENSE" "$INSTDIR\LICENSE"
  !insertmacro InstallFile "${PAYLOAD}\README.md" "$INSTDIR\README.md"
  SetOutPath "$INSTDIR\licenses"
  !insertmacro InstallFile "${PAYLOAD}\licenses\react-bits.txt" "$INSTDIR\licenses\react-bits.txt"
  !insertmacro InstallFile "${PAYLOAD}\licenses\third-party.txt" "$INSTDIR\licenses\third-party.txt"
  !insertmacro InstallFile "${PAYLOAD}\licenses\silkscreen-OFL.txt" "$INSTDIR\licenses\silkscreen-OFL.txt"
  !insertmacro InstallFile "${PAYLOAD}\licenses\nsis.txt" "$INSTDIR\licenses\nsis.txt"
  SetOutPath "$INSTDIR"
  ${If} $Mode == "portable"
    FileOpen $0 "$INSTDIR\portable.mode" w
    FileWrite $0 "BlackoutNet portable ${VERSION}$\r$\n"
    FileClose $0
    DetailPrint "Portable copy extracted. Settings will be stored beside BlackoutNet.exe."
  ${Else}
    FileOpen $0 "$INSTDIR\installed.mode" w
    FileWrite $0 "BlackoutNet installed ${VERSION}$\r$\n"
    FileClose $0
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateDirectory "$SMPROGRAMS\${PRODUCT}"
    CreateShortcut "$SMPROGRAMS\${PRODUCT}\BlackoutNet.lnk" "$INSTDIR\BlackoutNet.exe"
    ${If} $DesktopShortcut == 1
      CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\BlackoutNet.exe"
    ${EndIf}
    WriteRegStr HKCU "${KEY}" "DisplayName" "${PRODUCT}"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "Publisher" "BlackoutNet contributors"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\BlackoutNet.exe,0"
    WriteRegStr HKCU "${KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegStr HKCU "${KEY}" "QuietUninstallString" '$\"$INSTDIR\Uninstall.exe$\" /S'
    WriteRegDWORD HKCU "${KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
    WriteRegDWORD HKCU "${KEY}" "EstimatedSize" 16000
    DetailPrint "Installed. Profile settings are preserved; launch with Windows is unchanged."
  ${EndIf}
SectionEnd

Function un.onInit
  SetShellVarContext current
  SetRegView 64
  IfFileExists "$INSTDIR\installed.mode" +4
    MessageBox MB_OK|MB_ICONSTOP "The installation marker is missing. No files were removed." /SD IDOK
    SetErrorLevel 2
    Abort
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "${MUTEX}") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OK|MB_ICONSTOP "Exit BlackoutNet, including its tray icon, before uninstalling. Exiting stops its network." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
FunctionEnd

Section "Uninstall"
  ; Delete only known program files. Never recursively remove the installation folder or user data.
  Delete "$INSTDIR\BlackoutNet.exe"
  IfFileExists "$INSTDIR\BlackoutNet.exe" 0 +4
    MessageBox MB_OK|MB_ICONSTOP "BlackoutNet.exe is still in use. Close the app and run Uninstall again." /SD IDOK
    SetErrorLevel 2
    Abort
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\installed.mode"
  Delete "$INSTDIR\licenses\react-bits.txt"
  Delete "$INSTDIR\licenses\third-party.txt"
  Delete "$INSTDIR\licenses\silkscreen-OFL.txt"
  Delete "$INSTDIR\licenses\nsis.txt"
  RMDir "$INSTDIR\licenses"
  Delete "$SMPROGRAMS\${PRODUCT}\BlackoutNet.lnk"
  RMDir "$SMPROGRAMS\${PRODUCT}"
  Delete "$DESKTOP\${PRODUCT}.lnk"
  ReadRegStr $0 HKCU "${KEY}" "InstallLocation"
  ${If} $0 == $INSTDIR
    DeleteRegKey HKCU "${KEY}"
  ${EndIf}
!ifndef QA
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BlackoutNet"
  ${If} $0 == '$\"$INSTDIR\BlackoutNet.exe$\" --background'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BlackoutNet"
  ${EndIf}
  ; A different portable copy may own the toast/protocol registration; leave it alone.
  ReadRegStr $0 HKCU "Software\Classes\blackoutnet\shell\open\command" ""
  ${If} $0 == '$\"$INSTDIR\BlackoutNet.exe$\" --notification'
    DeleteRegKey HKCU "Software\Classes\blackoutnet"
    DeleteRegKey HKCU "Software\Classes\AppUserModelId\dev.blackoutnet.desktop"
  ${EndIf}
!endif
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DetailPrint "Program removed. Settings, reports and WebView2 Runtime were kept."
SectionEnd
