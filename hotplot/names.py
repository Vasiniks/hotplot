"""The names: names.txt gives every old graph name (J_{Owned}) its source name (ownedJokers), and the graph has the names of the source,
for values, functions and actions alike:

    a           ->  a
    roundMoney  ->  r_{oundMoney}      Desmos writes a longer name as one letter with an index; it reads the same

Every letter was tried in Desmos (API v1.13) as the start of such a name. Only x, y and e can't be names by themselves.

names.txt (only needed to give a graph that is taken over better names than it has), one per line (# starts a comment):
    = src-file | Folder title                            the folders in their order; what follows belongs there
    = src-file | Folder title | open                     ... a folder that stands open
    J_Owned ownedJokers                                  a name
    J_Sell.j slot                                        a parameter / for / with name inside one definition, by the
                                                         whole name or its first letter
    ~j joker                                             what such a name is called when nothing else is said (by letter)
    > Old folder title                                   pictures, shapes and leftovers of this old folder go here
    #1f0a93bc sell button                                the name of a picture or shape, by the stamp of its content
                                                         (`hotplot import` lists the stamps of those without a name)
"""
import re
from pathlib import Path

from .signs import LETTER, OBJECT
from .syntax import FRAGILE, RESERVED

SYMBOL = rf"[{LETTER}]_\{{[A-Za-z0-9]+\}}"


def sym(s):
    """J_Owned -> J_{Owned}; one letter stays"""
    return s if len(s) == 1 or "{" in s else f"{s[0]}_{{{s[2:]}}}"


def desmos(name):
    """the graph name of a source name"""
    return name if len(name) == 1 else f"{name[0]}_{{{name[1:]}}}"


class Locals:
    """the graph names of parameters, loops' and `with` names: the name itself where a word is used for the first time, with a number
    after that (locals that share a name slow each other down in Desmos). Never the name of a definition (taken)"""

    def __init__(self, taken):
        self.taken, self.given, self.numbers = {*taken, "e"}, {}, {}

    def __call__(self, key, name):
        if name in ("x", "y", "t", "theta"):
            return "θ" if name == "theta" else name
        if key not in self.given:
            g = desmos(name)
            while g in self.taken:
                self.numbers[name] = self.numbers.get(name, 1) + 1
                g = f"{name[0]}_{{{name[1:]}{self.numbers[name]}}}"
            self.taken.add(g)
            self.given[key] = g
        return self.given[key]


def guess(old, what=None):
    """a source name for a graph name nobody has named: R_{oundMoney} -> roundMoney, J_{Owned} -> jOwned"""
    if old[0] == OBJECT:                                      # \\token{12}, a point: point12
        return (what or "object") + old[3:-1]
    name = old[0].lower() + old[3:-1] if len(old) > 1 else old
    return name + "Value" if name in RESERVED or name in FRAGILE else name


def guess_local(old):
    """the same for a parameter or loop name, without the number Locals gave it: s_{lot12} -> slot"""
    if old == "θ":
        return "theta"
    return guess(re.sub(r"(?<=[A-Za-z])\d+(?=\}$)", "", old) if old[0].islower() else old)


class Names:
    def __init__(self, path):
        self.new, self.where, self.local, self.letter, self.item = {}, {}, {}, {}, {}
        self.folders, self.old_folder, self.seen, self.open = [], {}, set(), set()
        here = None
        for n, line in enumerate(Path(path).read_text("utf-8").splitlines(), 1):
            line = line.split(" # ")[0].strip()
            if not line or line.startswith("# "):
                continue
            head, _, rest = line.partition(" ")
            rest = rest.strip()
            if head == "=":
                parts = [x.strip() for x in rest.split("|")]
                here = tuple(parts[:2])
                if parts[2:] == ["open"]:
                    self.open.add(here[1])
                if here not in self.folders:
                    self.folders.append(here)
            elif head == ">":
                self.old_folder[rest] = here
            elif head[0] == "~":
                self.letter[head[1:]] = rest
            elif head[0] == "#":
                self.item[head[1:]] = rest
            elif "." in head:
                d, _, s = head.partition(".")
                self.local[sym(d), sym(s)] = rest
            else:
                if sym(head) in self.new:
                    raise SystemExit(f"{path}:{n}: {head} is named twice")
                if not re.fullmatch(r"[a-z][A-Za-z0-9]*", rest):
                    raise SystemExit(f"{path}:{n}: {rest!r} is not a source name (a small letter, then letters and digits)")
                self.new[sym(head)] = rest
                self.where[sym(head)] = here

    def of_local(self, definition, name):
        """the source name of a parameter / for / with name of one definition (or None)"""
        for s in (name, name[0]):
            if (definition, s) in self.local:
                return self.local[definition, s]
        return self.letter.get(name) or self.letter.get(name[0])
