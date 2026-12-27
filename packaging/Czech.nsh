; Copyright (C) 2026 HARDWARIO a.s.
; SPDX-License-Identifier: GPL-3.0-or-later
; What the installer says beyond the texts of NSIS itself. The packager has no Czech for it.
; This file needs its mark at the beginning (UTF-8 with BOM), otherwise Windows reads the letters wrongly.
; A missing text stops the build. Without this, it would only be empty.
!pragma warning error 6040
LangString addOrReinstall ${LANG_CZECH} "Přidat součásti nebo přeinstalovat"
LangString alreadyInstalled ${LANG_CZECH} "Už je nainstalováno"
LangString alreadyInstalledLong ${LANG_CZECH} "${PRODUCTNAME} ${VERSION} už je nainstalován. Vyberte, co chcete udělat, a pokračujte tlačítkem Další."
LangString appRunning ${LANG_CZECH} "${PRODUCTNAME} právě běží. Nejdřív ho zavřete a pak to zkuste znovu."
LangString appRunningOkKill ${LANG_CZECH} "${PRODUCTNAME} právě běží.$\nTlačítkem OK ho ukončíte."
LangString chooseMaintenanceOption ${LANG_CZECH} "Vyberte, co chcete udělat."
LangString choowHowToInstall ${LANG_CZECH} "Vyberte, jak chcete ${PRODUCTNAME} nainstalovat."
LangString createDesktop ${LANG_CZECH} "Vytvořit zástupce na ploše"
LangString dontUninstall ${LANG_CZECH} "Neodinstalovat"
LangString dontUninstallDowngrade ${LANG_CZECH} "Neodinstalovat (přechod na starší verzi bez odinstalování tento instalátor neumožňuje)"
LangString failedToKillApp ${LANG_CZECH} "${PRODUCTNAME} se nepodařilo ukončit. Zavřete ho a pak to zkuste znovu."
LangString installingWebview2 ${LANG_CZECH} "Instaluje se WebView2..."
LangString newerVersionInstalled ${LANG_CZECH} "Už máte nainstalovanou novější verzi hry ${PRODUCTNAME}. Instalovat starší nedoporučujeme. Pokud ji opravdu chcete, je lepší nejdřív odinstalovat tu současnou. Vyberte, co chcete udělat, a pokračujte tlačítkem Další."
LangString older ${LANG_CZECH} "starší"
LangString olderOrUnknownVersionInstalled ${LANG_CZECH} "V počítači už je jiná verze hry ${PRODUCTNAME} ($R4). Doporučujeme ji před instalací odinstalovat. Vyberte, co chcete udělat, a pokračujte tlačítkem Další."
LangString silentDowngrades ${LANG_CZECH} "Přechod na starší verzi tento instalátor neumožňuje, proto nemůže pokračovat bez dotazů. Spusťte ho prosím normálně.$\n"
LangString unableToUninstall ${LANG_CZECH} "Odinstalování se nepodařilo."
LangString uninstallApp ${LANG_CZECH} "Odinstalovat ${PRODUCTNAME}"
LangString uninstallBeforeInstalling ${LANG_CZECH} "Před instalací odinstalovat"
LangString unknown ${LANG_CZECH} "neznámá"
LangString deleteAppData ${LANG_CZECH} "Smazat data aplikace"
