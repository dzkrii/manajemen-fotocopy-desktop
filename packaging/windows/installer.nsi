Unicode true

!include "MUI2.nsh"
!include "x64.nsh"

!define PRODUCT "Manajemen Fotocopy"
!define APP_EXE "fotocopy-app.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\id.fotocopy.manajemen"
!define APP_ICON "${__FILEDIR__}\..\..\src-tauri\icons\icon.ico"

Name "${PRODUCT}"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${PRODUCT}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=1033 "FileDescription" "Installer ${PRODUCT}"
VIAddVersionKey /LANG=1033 "FileVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${APP_VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" ""

!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_NOTCHECKED

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Indonesian"

Function .onInit
    ${IfNot} ${RunningX64}
        MessageBox MB_OK|MB_ICONSTOP "Manajemen Fotocopy membutuhkan Windows 64-bit." /SD IDOK
        SetErrorLevel 2
        Abort
    ${EndIf}
    SetRegView 64
    SetShellVarContext current
FunctionEnd

Section "Aplikasi"
    ClearErrors
    SetOutPath "$INSTDIR"
    IfErrors failed
    File "/oname=${APP_EXE}" "${APP_BINARY}"
    IfErrors failed

    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${APP_EXE}"
    IfErrors failed

    ClearErrors
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${APP_EXE}",0'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    IfErrors failed
    Goto done

    failed:
        MessageBox MB_OK|MB_ICONSTOP "Pemasangan belum selesai. Tutup ${PRODUCT} jika sedang terbuka, lalu jalankan installer lagi." /SD IDOK
        SetErrorLevel 2
        Abort
    done:
SectionEnd

Function un.onInit
    SetRegView 64
    SetShellVarContext current
FunctionEnd

Section "Uninstall"
    IfFileExists "$INSTDIR\${APP_EXE}" 0 remove_registration
    ClearErrors
    Delete "$INSTDIR\${APP_EXE}"
    IfErrors busy

    remove_registration:
        Delete "$SMPROGRAMS\${PRODUCT}.lnk"
        DeleteRegKey HKCU "${UNINSTALL_KEY}"
        Delete "$INSTDIR\Uninstall.exe"
        SetOutPath "$TEMP"
        RMDir "$INSTDIR"
        Goto done

    busy:
        MessageBox MB_OK|MB_ICONSTOP "Tutup ${PRODUCT} sebelum menghapus aplikasi." /SD IDOK
        SetErrorLevel 2
        Abort
    done:
SectionEnd
