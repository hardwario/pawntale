; Copyright (C) 2026 HARDWARIO a.s.
; SPDX-License-Identifier: GPL-3.0-or-later
; How the Windows installer looks. packaging/windows_parts.py puts this in front of the pages of the packager's own script,
; which knows neither the picture for each language nor the icon of the uninstaller.

; Windows would enlarge the finished window like a photo on screens with small dots, which makes the letters blurred.
ManifestDPIAware true

!define MUI_ICON "look\icon.ico"
!define MUI_UNICON "look\icon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "look\head.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "look\side-English.bmp"

; The words in the picture are in the language of the installer. And Windows makes a picture smaller by leaving out dots, which
; shows most on ordinary screens. For those there are pictures of exactly the right size.
!macro PICTURE PLACE NAME
  ${If} $0 == 96
    File "/oname=$PLUGINSDIR\modern-${PLACE}.bmp" "look\${NAME}-small.bmp"
  ${Else}
    File "/oname=$PLUGINSDIR\modern-${PLACE}.bmp" "look\${NAME}.bmp"
  ${EndIf}
!macroend
!macro PICTURES UN
  Function ${UN}Pictures
    System::Call 'user32::GetDC(p 0) p .r1'
    System::Call 'gdi32::GetDeviceCaps(p r1, i 88) i .r0' ; dots per inch
    System::Call 'user32::ReleaseDC(p 0, p r1)'
    !insertmacro PICTURE header head
    SetBrandingImage /IMGID=1046 /RESIZETOFIT "$PLUGINSDIR\modern-header.bmp"
    !if "${UN}" == ""
      ${If} $LANGUAGE == 1029
        !insertmacro PICTURE wizard side-Czech
      ${Else}
        !insertmacro PICTURE wizard side-English
      ${EndIf}
    !endif
  FunctionEnd
!macroend
; Setup.exe /LANG=1029 speaks Czech on every Windows. For tests, otherwise it takes the language of Windows.
!macro LANGUAGE_SWITCH
  ${GetOptions} $CMDLINE "/LANG=" $0
  ${IfNot} ${Errors}
    StrCpy $LANGUAGE $0
  ${EndIf}
!macroend
!define MUI_CUSTOMFUNCTION_GUIINIT Pictures
!insertmacro PICTURES ""
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.Pictures
!insertmacro PICTURES "un."
