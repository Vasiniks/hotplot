"""A project: a folder with the source of one graph.

    project.json    what is special here (below)          names.txt    names and folders for taking a graph over (names.py)
    main.plot, *.plot  the source                         memory.json  how the graph was written: ids, old names, spellings
    graph.settings  the graph's own settings (settings.py)  graph.json  the rest of what Desmos keeps with it
    pictures/       pictures that sit inside the graph

project.json, all of it optional:
    "output"        the graph file to make                                          "graph.txt" in the project folder
    "root"          the folder the paths of "output" and "builds" start from        "." (the project folder)
    "graphNames"    "source": the graph gets the names of the source; "kept": those it had before (memory.json)
    "webPictures"   what stands before the picture addresses of the source
    "formulaNotes"  how notes start that hold a definition for a later step
    "builds"        [{"run": ["python", "tool.py", "{in}", "{out}"], "file": "other.txt"}]: other versions, made by tools
                    that read the graph with its kept names and places; afterwards they get the new names too
    "extraNames"    [["X_\\\\{W(\\\\d+)\\\\}", "wakeFlag\\\\1"]]: names those tools make up, and what to call them
    "hooks"         a python file with any of: before(state) (a graph to take over -> the graph the source describes),
                    after(state) (the opposite), names(facts) (more names, by rule: importer.py calls it),
                    rows({}) ({table: the names of its rows}, for tables an import finds)
"""
import base64
import importlib.util
import json
import os
import sys
from pathlib import Path

from .names import Names

DEFAULTS = {"output": "graph.txt", "root": ".", "graphNames": "source", "webPictures": "", "formulaNotes": None,
            "builds": [], "extraNames": [], "hooks": None}
# the folder of a graph in a notebook that holds the names of the page (notebook.py); it is never in the finished graph
NOTEBOOK = "**notebook**"
EMPTY = {"items": [], "names": {}, "locals": {}, "spelling": {}}


class Project:
    def __init__(self, folder):
        self.folder = os.path.abspath(folder)
        path = self.path("project.json")
        self.known = os.path.exists(path)
        own = json.loads(Path(path).read_text("utf-8")) if self.known else {}
        strange = set(own) - set(DEFAULTS) - {"about"}
        if strange:
            raise SystemExit(f"{path}: unknown settings: {', '.join(sorted(strange))}")
        self.set = {**DEFAULTS, **own}
        self.root = os.path.normpath(self.path(self.set["root"]))
        self.names = Names(self.path("names.txt")) if os.path.exists(self.path("names.txt")) else None
        self.hooks = None
        if self.set["hooks"]:
            sys.path.insert(0, self.root)
            spec = importlib.util.spec_from_file_location("project_hooks", self.path(self.set["hooks"]))
            self.hooks = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(self.hooks)

    def path(self, *parts):
        return os.path.join(self.folder, *parts)

    def memory(self):
        path = self.path("memory.json")
        return json.loads(Path(path).read_text("utf-8")) if os.path.exists(path) else json.loads(json.dumps(EMPTY))

    def hook(self, name, value):
        f = getattr(self.hooks, name, None)
        return f(value) if f else value


def lay_out(files, folder, main="main.plot"):
    """{name: text} as a folder; a picture's text is its data address (data:image/png;base64,...)"""
    for name, text in files.items():
        path = Path(folder, "main.plot" if name == main else name)
        if not path.resolve().is_relative_to(Path(folder).resolve()):
            raise SystemExit(f"{name} is outside of the project")
        path.parent.mkdir(parents=True, exist_ok=True)
        if "pictures" in name.split("/")[:-1]:
            path.write_bytes(base64.b64decode(text.partition(",")[2]))
        else:
            path.write_text(text, "utf-8", newline="\n")


def data_address(name, raw):
    end = name.rsplit(".", 1)[-1]
    return f"data:image/{ {'jpg': 'jpeg', 'svg': 'svg+xml'}.get(end, end)};base64," + base64.b64encode(raw).decode()
