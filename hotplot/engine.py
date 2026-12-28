"""Opens a graph in the engine's own window (engine/, docs/engine.md)."""
import json
import os
import subprocess
import tempfile
from pathlib import Path

BUILT = Path(__file__).parents[1] / "engine" / "target" / "release" / ("hotplot-engine.exe" if os.name == "nt" else "hotplot-engine")
running = None                                                # the window that is open: a new one takes its place


def close(program):
    """as if its cross was pressed: a graph with changes asks whether to save them, and stays until that is answered"""
    if os.name != "nt":
        return program.terminate()
    import ctypes
    from ctypes import wintypes
    user = ctypes.WinDLL("user32")

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(window, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == program.pid and user.IsWindowVisible(window):
            user.PostMessageW(window, 0x10, 0, 0)             # WM_CLOSE
        return True
    user.EnumWindows(each, 0)


def show(graph):
    """graph: a file, or the graph itself. Returns None, or what is wrong in words"""
    global running
    if not BUILT.exists():
        return "The engine isn't built yet: cargo build --release in the folder engine"
    if running and running.poll() is None:
        close(running)
    folder = Path(tempfile.gettempdir(), "hotplot-engine")
    folder.mkdir(exist_ok=True)
    if isinstance(graph, dict):
        file = folder / "graph.json"
        file.write_text(json.dumps(graph), "utf-8")
    else:
        file = Path(graph)
    with open(folder / "said.txt", "wb") as said:
        running = subprocess.Popen([str(BUILT), "run", str(file), "--pictures", str(folder / "pictures")], stdin=subprocess.DEVNULL, stdout=said, stderr=said,
                                   creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    try:
        running.wait(1.5)                                     # what it can't do it says at once
    except subprocess.TimeoutExpired:
        return None
    return None if running.returncode == 0 else (folder / "said.txt").read_text("utf-8", "replace").strip()[-400:] or "The engine stopped without a word"
