"""cx_Freeze build script for Brain Workshop (compatible with cx_Freeze 6/7/8+)."""

import os
import sys

ROOT_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)
os.chdir(ROOT_DIR)

import cx_Freeze
from cx_Freeze import Executable, setup

try:
    _cx_major = int(str(getattr(cx_Freeze, "__version__", "8")).split(".")[0])
except Exception:
    _cx_major = 8

if sys.platform == "win32":
    base = "gui" if _cx_major >= 7 else "Win32GUI"
    target_name = "brainworkshop.exe"
else:
    base = None
    target_name = "brainworkshop"

build_exe_options = {
    "build_exe": os.path.join(ROOT_DIR, "dist"),
    "packages": ["ui", "pyglet"],
    "includes": [
        "pyglet.resource",
        "pyglet.clock",
        "pyglet.graphics",
        "pyglet.sprite",
        "ui.theme",
        "ui.dashboard",
        "ui.menus",
        "ui.settings",
        "ui.graph",
    ],
    "excludes": [
        "numpy",
        "PIL",
        "tkinter",
        "_tkinter",
        "sqlite3",
        "test",
        "unittest",
        "pydoc_data",
    ],
    "include_files": [(os.path.join(ROOT_DIR, "res"), "res")],
}

setup(
    name="Brain Workshop",
    version="5.1.0",
    description="Dual N-Back mental exercise",
    options={"build_exe": build_exe_options},
    executables=[
        Executable(
            os.path.join(ROOT_DIR, "brainworkshop.py"),
            base=base,
            target_name=target_name,
        )
    ],
)
