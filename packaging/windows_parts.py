#!/usr/bin/env python3
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Collects everything that the Windows installer is made of in one folder.

The programs are signed in a job of its own on GitHub, where no build tools may run. NSIS alone can make the installer there
from this folder:

  makensis "/DUNINSTALLERSIGNCOMMAND=cmd /c copy /y %1 uninstall.exe" installer.nsi    gives out the uninstaller
  makensis "/DUNINSTALLERSIGNCOMMAND=cmd /c copy /y uninstall.exe %1" installer.nsi    takes it back, signed

The commands must not contain quotation marks.

  windows_parts.py <installer.nsi from the packager> <new folder>
"""
import pathlib, re, shutil, sys

script, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
files = out / "files"
files.mkdir(parents=True)
text = script.read_text("utf-16")


def once(old, new):
    global text
    assert text.count(old) == 1, f"the packager writes its script differently now: {old}"
    text = text.replace(old, new)


def take(match):
    source = pathlib.Path(match[1])
    # Some names appear more than once, such as LICENSE.txt. Our own program keeps its name, because it gets signed.
    name = source.name if source.name == "pawntale.exe" else f"{len(list(files.iterdir())):02}-{source.name}"
    shutil.copyfile(source, files / name)
    return f'"files\\{name}"'


plugins = re.search(r'!define PLUGINSPATH "(/[^"]+)"', text)[1]
shutil.copytree(plugins, out / "plugins")
once(plugins, "plugins")
once('!define UNINSTALLERSIGNCOMMAND ""', '!define /ifndef UNINSTALLERSIGNCOMMAND ""')
once("; installer icon\n", '!include "look.nsh"\n\n; installer icon\n')
once("Function .onInit\n", "Function .onInit\n  !insertmacro LANGUAGE_SWITCH\n")
look = pathlib.Path(__file__).parent / "installer"
(out / "look").mkdir()
for picture in [*look.glob("*.bmp"), look.parent / "icons/icon.ico"]:
    shutil.copyfile(picture, out / "look" / picture.name)
text = re.sub(r'"(/(?:project|build)/[^"]+)"', take, text)  # the two folders that packaging/build.sh works in
assert not re.search(r'"/(project|build|root)/', text)
assert (files / "pawntale.exe").exists()
(out / "installer.nsi").write_text(text, "utf-16")
for part in [*script.parent.glob("*.nsh"), look / "look.nsh"]:
    shutil.copyfile(part, out / part.name)
print(f"{len(list(files.iterdir()))} files for the installer")
