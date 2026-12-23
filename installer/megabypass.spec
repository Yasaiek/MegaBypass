# PyInstaller: składa MegaBypass.exe (folder dist/MegaBypass). Uruchamiane z głównego folderu:
#   pyinstaller installer/megabypass.spec --noconfirm
import os
import re
ROOT = os.path.abspath(os.path.join(SPECPATH, ".."))
src = open(os.path.join(ROOT, "MegaBypass.pyw"), encoding="utf-8").read()
VERSION = re.search(r'^VERSION = "([\d.]+)"', src, re.M).group(1)
nums = tuple(int(x) for x in VERSION.split(".")) + (0,)

from PyInstaller.utils.win32.versioninfo import (FixedFileInfo, StringFileInfo, StringStruct, StringTable, VarFileInfo,
                                                 VarStruct, VSVersionInfo)
info = VSVersionInfo(ffi=FixedFileInfo(filevers=nums, prodvers=nums), kids=[
    StringFileInfo([StringTable("040904B0", [StringStruct(k, v) for k, v in {
        "CompanyName": "Yasaiek", "FileDescription": "MegaBypass", "FileVersion": VERSION, "ProductName": "MegaBypass",
        "ProductVersion": VERSION, "LegalCopyright": "GPL-3.0", "OriginalFilename": "MegaBypass.exe"}.items()])]),
    VarFileInfo([VarStruct("Translation", [1033, 1200])])])

# proxy_tester.pyw jest ładowany jako plik, więc to, z czego korzysta, wymieniam sam
hidden = ["tkinter", "tkinter.ttk", "tkinter.filedialog", "tkinter.messagebox", "tkinter.simpledialog", "queue", "http.client", "hashlib", "ssl"]
a = Analysis([os.path.join(ROOT, "MegaBypass.pyw")], pathex=[ROOT], hiddenimports=hidden,
             datas=[(os.path.join(ROOT, "MegaBypass"), "MegaBypass"), (os.path.join(ROOT, "jezyki"), "jezyki"), (os.path.join(ROOT, "proxy_tester.pyw"), "."),
                    (os.path.join(ROOT, "CHANGELOG.md"), "."), (os.path.join(ROOT, "CHANGELOG.pl.md"), ".")],
             excludes=["PySide6.QtQuick3D", "PySide6.Qt3DCore", "PySide6.QtCharts", "PySide6.QtDataVisualization", "PySide6.QtDesigner", "numpy", "PIL", "pytest"])
# paczki językowe Chromium: tylko te, które ma program
keep = ("en-US", "pl", "de", "fr", "es", "it", "pt-BR", "ru", "uk", "tr", "ja", "zh-CN")
a.datas = [d for d in a.datas if not (re.search(r"qtwebengine_locales", d[0]) and os.path.splitext(os.path.basename(d[0]))[0] not in keep)
           and not re.search(r"qtwebengine_devtools_resources|PySide6[\\/]translations[\\/](?!qtwebengine)", d[0])]
# qml nie jest potrzebny (interfejs to strona, nie Qt Quick)
a.datas = [d for d in a.datas if not re.match(r"PySide6[\\/]qml[\\/]", d[0])]
a.binaries = [d for d in a.binaries if not re.match(r"PySide6[\\/]qml[\\/]", d[0])]
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, exclude_binaries=True, name="MegaBypass", console=False, icon=os.path.join(ROOT, "installer", "icon.ico"), version=info, upx=False)
COLLECT(exe, a.binaries, a.datas, name="MegaBypass", upx=False)
