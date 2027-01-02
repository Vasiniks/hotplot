"""The source of a project -> its graph.

source -> checks (check.py) -> the graph with its kept names and places (memory.json: ids, places, how a formula was
spelled) -> the tools of "builds" -> the places of the source, and the names of the source if project.json says so.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import threading
from pathlib import Path

from .signs import LETTER, OBJECT, for_desmos, write_greek
from . import settings, syntax
from .check import both_ways, check, overwritten, rings, slow
from .formula import normal, read, show
from .fragile import FRAGILE
from .functions import about
from .graphs import CONSTRUCTION, FORMULAS, GEOMETRY, MOVES, SPACE, SURFACE, Kinds, letters, product, save, spots, tint
from .groups import apart, doings, joined
from .names import Locals, desmos
from .parts import NAMED, put_in_place
from .parts import walk as within
from .project import NOTEBOOK, Project, data_address
from .rename import rename
from .short import ONE, expand_all, writes
from .steps import Cannot, late, merged, nested
from .tree import Held, bound_in, children, curve_of, each_formula, is_action, names_in, over, transposed
from .tree import rename as rename_tree

FIELD_OF = {"color": "colorLatex", "hideFromStudents": "secret", "showInFront": "inFrontOfEverything"}                            # the property of the source that Desmos calls otherwise
WORD = re.compile(r"\$\[([A-Za-z][A-Za-z0-9]*)\]|\$([A-Za-z][A-Za-z0-9]*)")            # names in notes
IN_LABEL = re.compile(rf"\$\{{([{LETTER}][A-Za-z0-9]*)\}}")                                 # names in labels and in json
ESCAPED = re.compile(r"\$\\(\\*)\{")                            # $\{ in json is ${ itself, and $\\{ is $\{
LOOPS = ("LOOP_FORWARD_REVERSE", "LOOP_FORWARD", "PLAY_ONCE", "PLAY_INDEFINITELY")
LOOK = ("color", "pointSize", "lineWidth", "pointStyle", "lineStyle", "fill")
FREE = set("exytr")                                           # letters that mean something to Desmos by themselves


def is_complex(rest):
    """does a graph calculate with complex numbers? Then i is their unit everywhere"""
    return bool(((rest or {}).get("graph") or {}).get("complex"))


def bound(x):
    """the names of the loops, steps, `with` and curves in a formula"""
    return {n for _, n in bound_in(x)}


def products(x, values):
    """size(a + 1)^2 with a value `size`: size * (a + 1)^2. What can be read in two ways stays, and check.py says so"""
    def is_one(y):
        return y[0] == "call" and y[1] in values and y[2]

    def go(y, whole=True):
        whole = whole or isinstance(y, Held)
        if whole and y[0] == "op" and y[1] == "^" and is_one(y[2]) and not isinstance(y[2], Held):
            return ("op", "*", ("name", y[2][1]), ("op", "^", inside(y[2]), go(y[3])))
        if whole and is_one(y):
            return ("op", "*", ("name", y[1]), inside(y))
        if y[0] == "op" and y[1] in ("/", "^"):
            return (*y[:2], go(y[2], y[1] == "/"), go(y[3], False))
        return over(y, lambda z: go(z, y[0] not in ("at", "member")))

    def inside(y):
        xs = [go(z) for z in y[2]]
        return xs[0] if len(xs) == 1 else ("group", xs)
    return go(x)


def unseen(decls, names):
    """notes: a look for something that isn't shown, and the old way to say that it is"""
    out = [f"{d['file']}:{d['line']}: {d['name']} has a {k}, but isn't shown: `show: yes` under it shows it" for d in decls
           if d["kind"] == "define" and not d.get("shown") and "label" not in d["fields"] for k in LOOK if k in d["fields"]]
    out += [f"{d['file']}:{d['line']}: Desmos ignores the click of a point that can be dragged: leave out dragMode" for d in decls
            if d["kind"] in ("define", "draw") and "click" in d["fields"] and d["body"][0] == "group" and d["fields"].get("dragMode", "NONE") != "NONE"]
    for d in (d for d in decls if "fields" in d):
        if "click" in d["fields"] and "description" in d["fields"]:
            out.append(f"{d['file']}:{d['line']}: a screen reader says the clickDescription of what can be clicked, not its description")
        for n in re.findall(r"\$\{([^{}]*)\}", d["fields"]["label"]) if isinstance(d["fields"].get("label"), str) else ():
            if n.replace("_", "") not in names and not re.fullmatch(r"(\\[A-Za-z]+|\w)(_[A-Za-z0-9]+)?", n):  # m_up is a name as Desmos has it
                out.append(f"{d['file']}:{d['line']}: ${{{n}}} in a label takes the name of a number: this is shown as it is written")
    return out + [f"{d['file']}:{d['line']}: instead of `draw`, write `show: yes` under the name (Tidy up does it)" for d in decls if d.get("old")][:1]


def lost(decls, space=False):
    """what compiles, but can't be meant: a formula with x or y in it is a curve and no value, and yes is no place in a list"""
    out = [told(d, f"{n or 'a yes/no value'} stands in list[ ] as a place, 1 or 0. To pick those that are yes, write list[{n or '...'} == 1]") for d in decls for n in d.get("yesPlaces", ())]
    out += [told(d, m) for d, m, wrong in matrices(decls) if wrong]
    known = {d["name"] for d in decls if d["kind"] == "define"}
    for d in decls:
        if d["kind"] != "define" or not named(d) or d.get("params") is not None or not isinstance(d.get("body"), tuple) or d["body"][0] == "latex":
            continue
        free = [n for n in ("x", "y", "z", "r")[:4 if space else 2] + ("r",) * (not space) if n in set(names_in(d["body"])) - bound(d["body"]) and not (n == "r" and n in known)]
        if free:
            n, own = free[0], d.get("own") or d["name"]
            out.append(told(d, f"{own} has no value: nothing defines r" if n == "r" else f"{own} has no value of its own: with {n} in it, it is a curve. For a curve write y = ... without a name, for a function fcn {own}({n}) = ..."))
    return once(out)


MOST, BY_HAND = 32, 9                                         # so many rows or columns a matrix can have in Desmos (API v1.13), and so many Desmos's own handle gives it


def matrices(decls):
    """[(declaration, what is odd about a matrix in it, does Desmos refuse it)]"""
    those = [d for d in decls if d["kind"] in ("define", "action", "draw") and isinstance(d.get("body"), tuple)]
    kinds = Kinds({d["name"]: d["body"] for d in those if named(d)}, {d["name"]: d.get("params") for d in those if named(d)})
    out = []

    def size(x):
        """(rows, columns) where they can be seen, else (0, 0)"""
        if x[0] == "matrix":
            return (len(x[1]), max(map(len, x[1]))) if all(kinds.kind(y) == "number" for y in children(x)) else (0, 0)      # not of blocks
        ends = [v[1][0][1:] if v[0] == "list" and len(v[1]) == 1 and v[1][0][0] == "range" else () for _, v in x[1][2]]
        return tuple(int(e[1][1]) if len(e) == 2 and e[0] == ONE and e[1] and e[1][0] == "num" and e[1][1].isdigit() else 0 for e in ends)

    def look(x, d, own):
        k = x[0]
        if k in ("matrix", "grid"):
            a, b = size(x)
            if max(a, b) > MOST:
                out.append((d, f"a matrix of {a} by {b}: Desmos takes no more than {MOST} rows or columns", True))
            elif max(a, b) > BY_HAND:
                out.append((d, f"a matrix of {a} by {b} works, and its cells can be edited in Desmos, but by hand nobody can make one of this size there: Desmos's own handle ends at {BY_HAND} by {BY_HAND}", False))
        if k == "list" and len(x[1]) > 1 and all(y[0] == "list" for y in x[1]):
            out.append((d, "Desmos has no lists of lists. A matrix has ; between its rows: [1, 2; 3, 4]", True))
        if k == "at" and not (x[2] and x[2][0][0] == "cell") and not own & set(names_in(x[1])) and not kinds.unsure(x[1]) and kinds.kind(x[1]) == "matrix" and not kinds.many(x[1]):
            s = syntax.show(x[1])
            out.append((d, f"{s if len(s) < 40 else 'this'} is a matrix: one cell of it is {s if len(s) < 40 else 'matrix'}[row; column], a row [row;], a column [; column]", True))
        if k == "call" and x[1] == "\\inverse" and len(x[2]) == 1 and not own & set(names_in(x[2][0])) and kinds.kind(x[2][0]) == "matrix":
            out.append((d, "inverse is for turns and stretches (rotation, dilation). Of a matrix write A^(-1)", True))
        own = own | {n for n, _ in x[2]} if k in ("for", "with") else own
        for y in children(x):
            look(y, d, own)
        return x
    for d in decls:
        each_formula(d, lambda x, d=d: look(x, d, set(d.get("params") or ())))
    return out


def called_curves(decls):
    """notes: y(3) beside a curve y(t) = 2 * t"""
    those = {d["body"][1][0][1] for d in decls if d["kind"] == "draw" and isinstance(d.get("body"), tuple) and curve_of(unbound(d["body"]))}
    out = []

    def look(x, d, first=False):
        if x[0] == "call" and x[1] in those and not first:
            s = syntax.show(x)
            out.append(told(d, f"{s} is {x[1]} times what stands in the brackets: Desmos draws the curve {x[1]}(...) = ..., but no formula can call it. Write a function (fcn height(t) = ...) and draw that"))
        for n, y in enumerate(children(x)):
            look(y, d, bool(curve_of(x)) and n == 0)
        return x
    for d in decls if those else ():
        each_formula(d, lambda x, d=d: look(x, d))
    return once(out)


def unbound(x):
    return unbound(x[1]) if x[0] in ("for", "with") else x


INSTEAD = {"circle": "write (x - 1)^2 + (y - 2)^2 = 9", "triangle": "write polygon(P, Q, R)", **dict.fromkeys(("segment", "line", "vector"), "write \"side\": [P, Q] with `lines: yes` under it")}


NOT_IN_SPACE = set("""line ray circle arc polygon glider parallel perpendicular anglebisector angle directedangle angles directedangles supplement coterminal intersection
strictintersection translate rotate dilate reflect histogram dotplot boxplot""".split())       # tried in Desmos 3D, which refuses them
ONLY_IN_SPACE = {"sphere", "triangle"}


def geometry(decls, of=None):
    """notes: functions of Desmos's geometry tool, which its graphing calculator refuses. of: the product"""
    those, out = NOT_IN_SPACE if of == SPACE else ONLY_IN_SPACE if of == GEOMETRY else {n for n, card in about().items() if card.get("geometry")}, []

    def why(n):
        if of == SPACE:
            return f"Desmos 3D has no {n}" + (": write triangle(P, Q, R)" if n == "polygon" else "")
        return f"{n} works only in Desmos 3D" if n in ONLY_IN_SPACE else f"{n} works only in Desmos's geometry tool, the graphing calculator refuses it"

    def used(x):
        return ([x[1][1:]] if x[0] == "call" and x[1][1:] in those and x[1][0] == "\\" else []) + [n for y in children(x) for n in used(y)]
    for d in decls:
        if isinstance(d.get("body"), tuple) and (found := used(d["body"])):
            out.append(told(d, why(found[0]) + (f": {INSTEAD[found[0]]}" if not of and found[0] in INSTEAD else "")))
    return once(out)


def rings_of(defs):
    """[functions that call themselves, or each other]"""
    fns = {n for n, d in defs.items() if d.get("params") is not None}
    return rings({n: {m for m in names_in(defs[n]["body"]) if m in fns and m not in defs[n]["params"]} for n in defs if n in fns})


class Refused(SystemExit):
    pass


def told(d, message):
    """a message with its place; of a part: also where that is used"""
    return f"{d['file']}:{d['line']}: {message}" + (f" (used in {d['used']})" if d.get("used") else "")


def a_type(what, many):
    """the word in front of a name: what a list holds, only its formula says"""
    return "list" if many else syntax.TODAY.get(what, what)


def once(messages):
    """a mistake in a part is one mistake, however often the part is used"""
    out = {}
    for m in messages:
        out.setdefault(re.sub(r" \(used in [^()]*\)$", "", m), m)
    return list(out.values())


def named(d):
    """is it a definition others can read or run?"""
    return d["kind"] == "define" or d["kind"] == "action" and not d.get("nameless")


def hidden_used(decls):
    """the hidden functions of Desmos the source calls, sorted"""
    found = set()

    def look(x):
        if x[0] == "call" and x[1][0] == "\\" and x[1][1:] in FRAGILE:
            found.add(x[1][1:])
        for y in children(x):
            look(y)
        return x
    for d in decls:
        each_formula(d, look)
    return sorted(found)


def written_in(x):
    """the names a tree writes with ->  (held.price is heldPrice)"""
    out = {joined(*x[1].split(".")) if x[1].count(".") == 1 else x[1]} if x[0] == "set" else set()
    return out.union(*map(written_in, children(x)))


def given_back(items):
    """rank(3) is Desmos's rank, unless the program itself calls something so: a definition, a parameter, a name of a loop"""
    def names(ds):
        return {n for d in within(ds) for n in [d.get("name")] * (d["kind"] in NAMED and not d.get("nameless")) + list(d.get("defines", ()))}

    def go(x, own):
        k = x[0]
        if k in ("for", "with"):
            return (k, go(x[1], own | {n for n, _ in x[2]}), [(n, go(v, own)) for n, v in x[2]])
        x = over(x, lambda y: go(y, own))
        return type(x)((k, x[1][1:], x[2])) if k == "call" and x[1][0] == "\\" and x[1][1:] in own and x[1][1:] in syntax.YIELDS else x

    def all_of(ds, own):
        for d in within(ds):
            mine = own | set(d["params"] if d["kind"] != "part" else ()) if d.get("params") else own
            f = lambda x: x and go(x, mine)  # noqa: E731, B023
            each_formula(d, f)
            if d["kind"] == "part":
                d["params"] = [(n, f(v)) for n, v in d["params"]]
                all_of(d["items"], own | names(d["items"]) | {n for n, _ in d["params"]})
            if "args" in d:
                d["args"] = [(n, f(v)) for n, v in d["args"]]
            if "steps" in d:
                d["steps"] = [(f(w), f(b)) for w, b in d["steps"]]
            if d.get("repeat"):
                d["repeat"] = f(d["repeat"])
    all_of(items, names(items))


def load(project):
    """every declaration of the source in order (d["home"]: its folder or None); the ticker or None; graph.json; its parts (parts.py)"""
    decls, tickers = [], []
    in_notebook = os.path.exists(project.path("..", "notebook.json"))

    def file(name, asked):
        """[declaration] of a file and those it includes"""
        path = project.path(name)
        if name in seen or not os.path.exists(path):
            raise Refused(f"{asked}: " + ("included twice: " if name in seen else "no such file: ") + name)
        seen.add(name)
        out = []
        for d in syntax.read(Path(path).read_text("utf-8"), name):
            if d["kind"] != "include":
                out.append(d)
            elif name.startswith("../") or not in_notebook or not d["name"].startswith("../"):
                out += file("../" * (in_notebook and name.startswith("../")) + d["name"], f"{d['file']}:{d['line']}")
            else:                                             # the names of its page
                around = syntax.read(f'folder "{NOTEBOOK}"\n    p = 0\n', d["file"])[0]
                around["items"], around["line"] = file(d["name"], f"{d['file']}:{d['line']}"), d["line"]
                out.append(around)
        return out

    def walk(ds, home):
        for d in ds:
            at = f"{d['file']}:{d['line']}"
            if d["kind"] == "include":
                raise Refused(f"{at}: include stands outside of folders")
            if d["kind"] == "every":
                tickers.append(d)
                if len(tickers) > 1:
                    raise Refused(f"{at}: a second `ticker` (Desmos has one; the first: {tickers[0]['file']}:{tickers[0]['line']})")
            else:
                d["home"] = home
                decls.append(d)
                if d["kind"] == "folder":
                    if home:
                        raise Refused(f"{at}: a folder inside a folder (Desmos has none)")
                    walk(d["items"], d)

    seen = set()
    try:
        items = file("main.plot", "project")
        loops = sorted({(d["file"], n) for d in items for n in d.get("loops", ())})
        words = sorted({(d["file"], n, w) for d in items for n, w in d.get("words", ())})
        given_back(items)
        built = [d for d in items if d.get("built")]
        if len(built) > 1:
            raise Refused(f"{built[1]['file']}:{built[1]['line']}: a second construction (Desmos has one; the first: {built[0]['file']}:{built[0]['line']})")
        items, parts = put_in_place(items)
        parts.loops, parts.words = loops, words
        walk([y for d in items for y in apart(d)], None)
        if in_notebook:                                       # a name of the page that this graph defines once more is its own here
            page = lambda d: d["home"] and d["home"]["name"] == NOTEBOOK  # noqa: E731
            own = {d["name"] for d in decls if named(d) and not page(d)}
            decls[:] = [d for d in decls if not page(d) or named(d) and d["name"] not in own]
    except syntax.SourceError as e:
        raise Refused(str(e))
    defined = {d["name"] for d in decls if named(d)}
    ours = defined & {*FRAGILE, *syntax.OWN}
    if ours:                                                  # a definition called hypot: hypot(3, 4) means that one
        def give_back(x):
            x = over(x, give_back) if isinstance(x, tuple) else x
            return type(x)(("call", x[1][1:], x[2])) if isinstance(x, tuple) and x[0] == "call" and x[1][1:] in ours else x
        for d in decls + tickers:
            each_formula(d, give_back)
    for d in decls:                                           # color: red is Desmos's red, unless red is defined here
        c = d.get("fields", {}).get("color")
        if c and c[0] == "name" and c[1] in syntax.COLORS and c[1] not in defined:
            d["fields"]["color"] = syntax.COLORS[c[1]]
    if "T" not in defined:                                    # A^T
        for d in decls + tickers:
            each_formula(d, lambda x, own=frozenset(d.get("params") or ()): transposed(x, defined, own))
    words = syntax.COLORS.keys() - defined

    def paint(x, own):                                        # and inside a formula, too: if hot then red else blue
        if x[0] == "name" and x[1] in words and x[1] not in own:
            return syntax.colored(syntax.COLORS[x[1]])
        if x[0] in ("for", "with"):
            return (x[0], paint(x[1], own | {n for n, _ in x[2]}), [(n, paint(v, own)) for n, v in x[2]])
        return over(x, lambda y: paint(y, own))
    for d in decls + tickers:
        each_formula(d, lambda x, own=frozenset(d.get("params") or ()): paint(x, own))
    actions, found = {d["name"] for d in decls if d["kind"] == "action" and named(d)}, True
    while found:                                              # stop = reset   does something when reset does
        found = [d for d in decls if d["kind"] == "define" and not d.get("shown") and is_action(d["body"], actions - set(d.get("params") or ()))]
        for d in found:
            d["kind"] = "action"
            actions.add(d["name"])
    values = {d["name"] for d in decls if d["kind"] == "define" and d.get("params") is None}
    for d in decls + tickers:                                 # size(a + 1) with a value `size` is a product, as in Desmos
        own = set(d.get("params") or ())
        each_formula(d, lambda x: own.update(bound(x)) or x)
        each_formula(d, lambda x: products(x, values | own))
    changing = set()                                          # what an action writes can change, whether or not it says `var`
    for d in decls + tickers:
        each_formula(d, lambda x: changing.update(written_in(x)) or x)
    for d in decls:
        if d["kind"] == "define" and d["name"] in changing and not d.get("var") and d.get("params") is None and \
                (d.get("group") or ("",))[0] != "enum":
            d["var"] = "found"
    path = project.path("graph.json")
    if os.path.exists(path):
        rest = json.loads(Path(path).read_text("utf-8"))
    else:
        rest = {"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}}, "expressions": None}
    path = project.path(settings.FILE)
    if os.path.exists(path):
        told, wrong = settings.read(Path(path).read_text("utf-8"))
        if wrong:
            raise Refused(f"{settings.FILE}:{wrong[0]}: {wrong[1]}")
        rest = settings.put(rest, told)
    if product(rest) == SPACE:
        syntax.surfaces(decls, SURFACE)
    if built and product(rest) != GEOMETRY:
        raise Refused(f"{built[0]['file']}:{built[0]['line']}: a construction is for Desmos Geometry: write `product: \"{GEOMETRY}\"` in {settings.FILE} (a folder with this name: folder \"construction\")")
    return decls, tickers[0] if tickers else None, rest, parts


class Builder:
    """declarations -> items of the graph, with the names and ids memory.json has for them"""

    def __init__(self, project, decls, memory, rest=None):
        self.project, self.memory, self.decls = project, memory, decls
        self.complex = is_complex(rest)
        self.space = product(rest) == SPACE
        self.free = FREE | ({"i"} if self.complex else set()) | letters(rest, [d["name"] for d in decls if named(d)])
        self.was = {x["key"]: x for x in memory["items"] if "key" in x}
        self.names, self.locals, self.tints = {}, {}, None
        for d in decls:
            for n in [d["name"]] if named(d) else d.get("defines", ()):
                self.names[n] = memory["names"].get(n) or desmos(n)
        self.number_objects()
        self.fns = {self.names[d["name"]] for d in decls if d.get("params") is not None}
        self.count, self.ids = {}, {}
        self.local = Locals({*self.names.values(), *({"i"} & self.free), *(old for own in memory["locals"].values() for old in own.values())})

    def number_objects(self):
        r"""the objects of a construction are \token{1}, \token{2} ... for Desmos: the number they had, or the one their name ends with (point12), or the first that is free"""
        objects = [n for d in self.decls if d.get("object") for n in ([d["name"]] if named(d) else d.get("defines", ()))]
        others = {n: g for n, g in self.names.items() if n not in objects}
        for n, g in others.items():
            if g[0] == OBJECT:                                # it was one, and stands outside now
                self.names[n] = desmos(n)
        taken = {self.names[n] for n in objects if self.names[n][0] == OBJECT}
        new = [n for n in objects if self.names[n][0] != OBJECT]
        for n in new:
            m = re.search(r"[1-9][0-9]*$", n)
            g = f"{OBJECT}_{{{m.group()}}}" if m else None
            self.names[n] = None if g in taken else g
            taken.add(g)
        k = 1
        for n in new:
            if self.names[n] is None:
                while f"{OBJECT}_{{{k}}}" in taken:
                    k += 1
                self.names[n] = f"{OBJECT}_{{{k}}}"
                taken.add(self.names[n])

    def key(self, d):
        """what memory.json knows a declaration by"""
        k, name = d["kind"], d.get("name")
        if named(d):
            return name
        if d.get("built"):
            return "folder:" + CONSTRUCTION
        if name is None:                                      # a note, a drawing without a title: by what it says
            name = "#" + hashlib.sha1((d["text"] if k == "note" else repr(d["body"])).encode()).hexdigest()[:12]
        base = f"{k}:{name}"
        self.count[base] = self.count.get(base, 0) + 1
        return base if self.count[base] == 1 else f"{base}:{self.count[base]}"

    def id(self, key):
        if key in self.was:
            return self.was[key]["id"]
        if key in self.ids:
            return self.ids[key]
        if key in ("folder:" + CONSTRUCTION, "folder:" + NOTEBOOK):
            return key[7:]
        base = i = "src-" + re.sub(r"[^A-Za-z0-9]+", "-", key).strip("-")
        k = 2
        while i in self.ids.values():
            i, k = f"{base}-{k}", k + 1
        self.ids[key] = i
        return i

    def old(self, key):
        """source name -> graph name inside one declaration"""
        mine = self.memory["locals"].get(key, {})
        used = self.locals.setdefault(key, {})

        def f(n):
            if n in mine:
                used[n] = mine[n]
                return mine[n]
            if n in self.names:
                return self.names[n]
            if n in self.free:
                return n
            used[n] = self.local((key, n), n)
            return used[n]
        return f

    def words(self, text):
        """$name and $[name] of a note"""
        def f(m):
            n = self.names.get(m.group(1) or m.group(2))
            return m.group() if n is None else n if m.group(1) else n.replace("{", "").replace("}", "")
        return WORD.sub(f, text)

    def label(self, text):
        """${name} of a label"""
        def f(m):
            n = self.names.get(m.group(1).replace("_", ""))
            return m.group() if n is None else "${" + write_greek(n).replace("{", "").replace("}", "") + "}"
        return re.sub(rf"\$\{{([{LETTER}]_[A-Za-z0-9]+|[{LETTER}][A-Za-z0-9]*)\}}", f, text)

    def inside(self, where, f):
        """json from the source: ${name} in its formulas"""
        where = json.loads(json.dumps(where))
        for d, k in spots(where):
            d[k] = ESCAPED.sub(r"$\1{", IN_LABEL.sub(lambda m: f(m.group(1)), d[k]))
        return where

    def moving(self, x, v, f, at):
        """how a slider moves, as Desmos has it; None: as it is in the beginning"""
        if x in ("playing", "reversed"):
            if v not in (("json", True), ("json", False)):
                raise Refused(f"{at}: {x} is yes or no")
            return (-1 if x == "reversed" else True) if v[1] else None
        if x == "loopMode":
            if v not in LOOPS:
                raise Refused(f"{at}: loopMode is one of {', '.join(LOOPS)}, in quotes")
            return v
        if isinstance(v, str) or v[0] == "json":
            raise Refused(f"{at}: period is a number: so many milliseconds from one end to the other")
        t = show(rename_tree(v, f))
        return t if not re.fullmatch(r"[0-9]*\.?[0-9]+", t) else float(t) if "." in t else int(t)

    def item(self, d, key):
        k, w, f = d["kind"], self.was.get(key, {}), self.old(key)
        at = f"{d.get('file')}:{d.get('line')}"
        fields = dict(d.get("fields") or {})
        e = {"id": self.id(key)}
        if d.get("built"):
            e.update(type="folder", title=d["name"], secret=True)
        elif k == "folder":
            e.update(type="folder", title=d["name"])
            if fields.get("open", ("json", False)) == ("json", False):
                e["collapsed"] = True
            elif "collapsed" in w:
                e["collapsed"] = w["collapsed"]
            fields.pop("open", None)
            fields = {x: v for x, v in fields.items() if v != ("json", False) or FIELD_OF.get(x, x) in w.get("order", "").split(",")}      # `no` is what Desmos does anyway
        elif k == "note":
            e.update(type="text", text=self.words(d["text"]))
        elif k == "raw":
            e.update(self.inside(d["json"], f))
        elif k == "image":
            e.update(type="image", name=w.get("name") or self.label(d["name"]), image_url=self.picture(fields.pop("picture", None), d, at))
            for x in ("center", "width", "height"):
                if x not in fields:
                    raise Refused(f"{at}: image \"{d['name']}\" has no {x}")
            if "click" not in fields and "inert" not in fields:
                e["disableGraphInteractions"] = True
            if "inert" in fields:
                v = fields.pop("inert")
                if isinstance(v, str) or v[0] != "json" or v[1] not in (True, False, None):
                    raise Refused(f"{at}: inert is yes or no")
                v = v[1]
                if v or v is False and "disableGraphInteractions" in w.get("order", "").split(","):
                    e["disableGraphInteractions"] = v
        else:
            head = self.names[d["name"]] if named(d) else ""
            if d.get("params") is not None:
                head += r"\left(" + ",".join(f(p) for p in d["params"]) + r"\right)"
            e.update(type="expression", latex=(head + "=" if head else "") + show(rename_tree(d["body"], f)))
            if "slider" in d:
                s = {}
                for x, v in zip(("min", "max", "step"), d["slider"]):
                    endless = v in (("word", "infinity"), ("neg", ("word", "infinity")))
                    if x != "step" and not endless:
                        s["hard" + x.capitalize()] = True
                    if not endless:
                        s[x] = show(rename_tree(v, f))
                e["slider"] = {a: s[a] for a in ("hardMin", "hardMax", "min", "max", "step") if a in s}
            moves = {MOVES[x]: self.moving(x, fields.pop(x), f, at) for x in MOVES if x in fields}
            if moves or "slider" in w:                        # a drawing, too: Desmos keeps what a row was before y = x was typed over it
                e["slider"] = {**w.get("slider", {}), **e.get("slider", {}), **{a: b for a, b in moves.items() if b is not None}}
            if named(d) and not d.get("shown") and w.get("hidden", True) or "hidden" in w and w["hidden"]:
                e["hidden"] = True
            if "label" in fields and "showLabel" not in fields:
                e["showLabel"] = True
        if "click" in fields:
            if k in ("define", "draw") and d["body"][0] == "group" and "dragMode" not in fields and "order" not in w:
                e["dragMode"] = "NONE"                        # Desmos lets a point written as (a, b) be dragged, and then ignores its click
            e["clickableInfo"] = {"enabled": True, "latex": show(rename_tree(fields.pop("click"), f))}
        if "clickDescription" in fields and isinstance(fields["clickDescription"], str):
            e.setdefault("clickableInfo", {"enabled": True})["description"] = fields.pop("clickDescription")
        for x, into in (("clickOptions", "clickableInfo"), ("sliderOptions", "slider")):
            if x in fields:
                v = fields.pop(x)
                if isinstance(v, str) or v[0] != "json" or not isinstance(v[1], dict):
                    raise Refused(f"{at}: {x} needs what Desmos has there, like `{x}: json \"{{...}}\"`")
                v = self.inside({into: v[1]}, f)[into]
                e[into] = {a: b for a, b in {**e.get(into, {}), **v}.items() if b is not None}
        for x, v in fields.items():
            x = x if isinstance(v, str) else FIELD_OF.get(x, x)
            if isinstance(v, str):
                e[x] = self.label(v) if x == "label" else v
            elif v[0] == "json":
                e[x] = self.inside({x: v[1]}, f)[x]
            elif x in syntax.RANGES and v[0] == "list" and len(v[1]) == 2:
                e[x] = {end: show(rename_tree(y, f)) for end, y in zip(("min", "max"), v[1])}
            elif x in FORMULAS:
                e[x] = show(rename_tree(v, f))
            else:
                raise Refused(f"{at}: Desmos has no formula for '{x}' (put the value in quotes, or yes / no)")
        for x, v in w.get("also", {}).items():
            e.setdefault(x, v)
        if d.get("object") and k == "define" and not {"color", "colorLatex"} & set(e) and (not w or "color" in w["order"].split(",")):
            e["color"] = self.tint(d["name"])
        for x, v in self.memory["spelling"].get(key, {}).items():        # its old spelling, while it says the same
            a, _, b = x.partition(".")
            at_, b = (e.get(a), b) if b else (e, a)
            if at_ and isinstance(at_.get(b), str) and self.same(v, at_[b], b):
                at_[b] = v
        order = w.get("order", "").split(",")
        if set(order) == set(e):
            return {x: e[x] for x in order}
        first = ("type", "id", "folderId", "title", "color", "latex", "name", "text", "image_url")
        return {x: e[x] for x in [y for y in first if y in e] + [y for y in e if y not in first]}

    def tint(self, name):
        if not self.tints:
            own = {d["name"]: d for d in self.decls if d["kind"] == "define"}
            self.tints = {n: d["body"] for n, d in own.items()}, {n: d.get("params") for n, d in own.items()}
        return tint(name, *self.tints)

    def same(self, old, new, field):
        if field == "label":
            return re.sub(r"\$\{(\w)_\{(\w+)\}\}", r"${\1_\2}", old) == new
        return (normal(old, self.fns) if field == "latex" else show(read(old, self.fns))) == new

    def picture(self, pic, d, at):
        if not isinstance(pic, str):
            raise Refused(f"{at}: image \"{d['name']}\" has no picture: \"...\"")
        path = self.project.path(pic)
        if ":" not in pic and (os.path.exists(path) or pic.startswith("pictures/") or not self.project.set["webPictures"]):
            if not os.path.exists(path):
                raise Refused(f"{at}: no such file: {pic}")
            return data_address(pic, Path(path).read_bytes())
        return pic if ":" in pic else self.project.set["webPictures"] + pic

    def build(self, ticker, rest):
        """(the graph with kept names in its old order, [id] in the order of the source with each one's folder id)"""
        items, order, after, before = {}, [], {}, None
        self.count, self.ids = {}, {}
        for d in self.decls:
            key = self.key(d)
            e = self.item(d, key)
            d["id"] = e["id"]
            items[key] = e
            order.append((e["id"], d["home"] and d["home"]["id"]))
            if key in self.was:
                before = key
            else:
                after.setdefault(before, []).append(key)
        out = []

        def put(key, into):
            if items[key]["type"] == "folder" and key not in self.was:
                return                                        # it comes with the places of the source
            e = dict(items[key])
            if into and e["type"] != "folder":
                e["folderId"] = into
            want = self.was.get(key, {}).get("order", "").split(",")
            out.append({k: e[k] for k in want} if set(want) == set(e) else
                       {k: e[k] for k in ("type", "id", "folderId", *[x for x in e if x not in ("type", "id", "folderId")]) if k in e})

        home = {i: f for i, f in order}
        for k in after.pop(None, []):
            put(k, home[items[k]["id"]])
        for x in self.memory["items"]:
            if "raw" in x:
                if x["raw"]["id"] != CONSTRUCTION or "folder:" + CONSTRUCTION not in items:       # an empty one stands in no source
                    out.append(x["raw"])
                continue
            if x["key"] in items:
                put(x["key"], x.get("in"))
            elif "title" in x:                                # a folder the source has other folders for
                out.append({k: {**x, "type": "folder"}[k] for k in x["order"].split(",")})
            for k in after.pop(x["key"], []):
                put(k, x["id"] if "title" in x or x["key"].startswith("folder:") else x.get("in"))
        there = {e["id"] for e in out if e["type"] == "folder"}
        for e in out:
            if e.get("folderId") and e["folderId"] not in there and e["folderId"] in home:
                e.pop("folderId")                             # in a new folder
        state = {k: v for k, v in rest.items() if k != "ticker"}
        f = self.old("ticker")
        t = dict(rest.get("ticker") or {})
        if ticker:
            t = {**({} if "ticker" in rest else {"playing": True, "open": True}), **t}
            every = ticker["fields"].get("minStep", ("num", "0"))
            made = {"handlerLatex": show(rename_tree(ticker["body"], f)), "minStepLatex": show(rename_tree(every, f))}
            spelled = self.memory["spelling"].get("ticker", {})
            for k, v in spelled.items():
                if show(read(v or "0", self.fns)) == made[k]:
                    made[k] = v
            if spelled and "minStepLatex" not in spelled and made["minStepLatex"] == "0":
                made.pop("minStepLatex")                      # Desmos leaves it out, too
            t = {**made, **t}
        state["expressions"] = for_desmos({"list": out, **({"ticker": t} if t else {})})
        return state, order

    def places(self, graph):
        """{line of the source: [first, last]}: the numbers its items have in Desmos's own list, where notes and folders count too"""
        number = {e["id"]: n for n, e in enumerate(graph["expressions"]["list"], 1)}
        self.count, out = {}, {}
        for d in self.decls:
            n = number.get(self.id(self.key(d)))
            if n and d["file"] == "main.plot":
                a, b = out.get(d["line"], (n, n))
                out[d["line"]] = [min(a, n), max(b, n)]
        return out

    def type_words(self):
        """[(declaration, the word for what it is: "point", "list", "fcn" ... or None)] of every definition. "var": an action writes to it, and nothing in front of it says so"""
        types, out = self.types(), []
        kinds = Kinds({d["name"]: d["body"] for d in self.decls if d["kind"] in ("define", "action") and d["name"] in types}, {}, self.space)
        for d in self.decls:
            is_, many, params = types.get(d.get("name"), (None, False, None)) if d["kind"] in ("define", "action") and named(d) else (None, False, None)
            if is_ not in (None, "action") and params is None and kinds.unsure(d["body"]):
                is_ = None
            out.append((d, "var" if d.get("var") == "found" else None if is_ in (None, "equation") else "action" if is_ == "action" else "fcn" if params is not None else a_type(is_, many)))
        return out

    def words_by_line(self, file):
        """{line: the word for what is defined there}, for one file. A line of a part that gives different things in its uses has none"""
        found = {}
        for d, w in self.type_words():
            if w and d.get("file") == file and not d.get("made") and not (d["kind"] == "action" and d["name"] in {s["name"] for s in self.parts.sequences}):
                found.setdefault(d["line"], set()).add(w)
        return {**{n: "var" if "var" in ws else next(iter(ws)) for n, ws in found.items() if len(ws) == 1 or "var" in ws}, **{d["line"]: "part" for d in self.parts.named if d["file"] == file}}

    def untyped(self):
        """[(declaration, the word that is missing in front of it)]"""
        found = {}
        for d, w in self.type_words():
            if w and d.get("bare"):
                found.setdefault((d["file"], d["line"]), []).append((d, w))
        out = [next((x for x in ws if x[1] == "var"), ws[0]) for ws in found.values() if len({w for _, w in ws}) == 1 or "var" in {w for _, w in ws}]        # a part that is used for a number and for a list says neither
        return out + [(d, "part") for d in self.parts.named if d.get("bare")]

    def changed(self):
        """[declaration] with a type in front, though an action writes to it"""
        return list({(d["file"], d["line"]): d for d, w in self.type_words() if w == "var" and d.get("typeWord")}.values())

    def missing_types(self):
        """for check --strict: every definition says its type, in the words of today, and a loop is written in one way"""
        return [f"{f}:{n}: write a loop with =, `for k = list`, not `for k in list` (`in` asks: 3 in list)" for f, n in self.loops] + [f"{f}:{n}: " + (syntax.OLD_SIGNS.get(w) or f"write {syntax.TODAY[w]}, not {w}") for f, n, w in self.old_words] + [told(d, f"{d.get('own') or d['name']} doesn't say its type: write {w} {d.get('own') or d['name']}") for d, w in self.untyped()] + [told(d, f"an action changes {d.get('own') or d['name']}: write var {d.get('own') or d['name']}, not {d['typeWord']}") for d in self.changed()] + lost(self.decls, self.space)

    def wrong_types(self):
        """point P = 3 is a mistake: a type that is written must be right"""
        out = []
        a = lambda w: ("an " if w[0] == "a" else "a ") + w  # noqa: E731
        for d, right in self.type_words() if any(d.get("typeWord") for d in self.decls) else ():
            said = d.get("typeWord")
            if said and right not in (None, "var", said):
                out.append(told(d, f"{d.get('own') or d['name']} is called {a(said)}, but it is {'a function: write fcn' if right == 'fcn' else f'{a(right)}: write {right}'}"))
        words = {d["name"]: d for d in self.decls if d.get("typeWord") not in (None, "action") and d["kind"] == "define"}
        kinds = Kinds({d["name"]: d["body"] for d in self.decls if d["kind"] == "define"}, {d["name"]: d.get("params") for d in self.decls if d["kind"] == "define"}, self.space)
        for d in self.decls if words else ():                 # number a = 1, and an action writes a list to it
            for x in doings(d):
                for n, v, own in writes(x):
                    own = own | set(d.get("params") or ())
                    said = words[n]["typeWord"] if n in words and n not in own else None
                    if said is None or v[0] == "latex" or kinds.unsure(v) or own & set(names_in(v)):
                        continue
                    now = a_type(kinds.kind(v), kinds.many(v))
                    if now != said:
                        out.append(told(words[n], f"{words[n].get('own') or n} is called {a(said)}, but {d['file']}:{d['line']} writes {a(now)} to it: write var {words[n].get('own') or n}, which may change its type"))
        return once(out)

    def types(self):
        """{name: [what it is or gives (graphs.Kinds), is it a list, parameters or None]} of every definition"""
        own = [d for d in self.decls if d["kind"] in ("define", "action") and named(d) and isinstance(d.get("body"), tuple)]
        kinds = Kinds({d["name"]: d["body"] for d in own}, {d["name"]: d.get("params") for d in own}, self.space)
        out = {}
        for d in own:
            params = dict.fromkeys(d.get("params") or (), False)
            what = "action" if d["kind"] == "action" else kinds.of(d["name"])
            out[d["name"]] = [what, what != "action" and kinds.many(d["body"], params), d.get("params")]
        return out

    def now(self):
        """memory.json as it stands for this source: what rename.py needs"""
        known = [x for x in self.memory["items"] if "key" in x]
        self.count = {}
        keys = [self.key(d) for d in self.decls]
        return {"names": self.names, "locals": self.locals,
                "items": known + [{"key": k, "id": self.id(k)} for k in keys if k not in self.was]}


def in_source_order(state, order, builder, plain):
    """the graph with the folders and places of the source. Items the source doesn't show (blank lines, what a hook
    added) stay in front of the item they stood in front of. plain: notes and picture names with the names of the source"""
    old = state["expressions"]["list"]
    by_id = {e["id"]: e for e in old}
    placed = {i for i, _ in order}
    waiting, front = [], {}
    for e in old:
        if e["id"] in placed:
            front[e["id"]], waiting = waiting, []
        elif e["type"] != "folder" or "key" not in builder.folder_ids.get(e["id"], {}):
            waiting.append(e)
    folder_items = {}
    builder.count = {}
    texts = {}
    for d in builder.decls:
        key = builder.key(d)
        i = builder.id(key)
        if d["kind"] == "folder":
            folder_items[i] = builder.item(d, key)
        if plain and d["kind"] == "note":
            texts[i] = ("text", WORD.sub(lambda m: (m.group(1) or m.group(2)) if (m.group(1) or m.group(2)) in builder.names else m.group(), d["text"]))
        if plain and d["kind"] == "image":
            texts[i] = ("name", IN_LABEL.sub(lambda m: m.group(1) if m.group(1) in builder.names else m.group(), d["name"]))
    out = []
    here = {i for i in placed if i in folder_items}

    def put(e, folder, own=False):
        e = dict(e)
        if own and e.get("folderId") in here:
            folder = e["folderId"]
        if folder and e["type"] != "folder":
            if "folderId" in e:
                e["folderId"] = folder
            else:
                e = {k: v for a in e.items() for k, v in ((a, ("folderId", folder)) if a[0] == "id" else (a,))}
        else:
            e.pop("folderId", None)
        if e["id"] in texts and not (e["type"] == "text" and texts[e["id"]][0] == "name"):
            k, v = texts[e["id"]]
            if k in e and not (builder.project.set["formulaNotes"] and e[k].startswith(builder.project.set["formulaNotes"])):
                e[k] = v
        out.append(e)

    last = None
    for i, folder in order:
        for e in front.get(i, []):
            put(e, folder if i not in here else last if e.get("folderId") else None, own=True)
        put(by_id.get(i) or folder_items[i], folder)
        last = i if i in here else folder
    for e in waiting:
        put(e, last if e.get("folderId") else None, own=True)
    return {**state, "expressions": {**state["expressions"], "list": out}}


DEEP = 1500                                                   # so many steps inside each other, and no formula of Desmos's is longer


def too_deep(d):
    """is a formula of a declaration too long for the compiler (every + is a step deeper)?"""
    now = []
    each_formula(d, lambda x: now.append(x) or x)
    for _ in range(DEEP):
        now = [y for x in now for y in children(x)]
        if not now:
            return False
    return True


def roomy(work, *given):
    """work(*given) with room for formulas that are long: Python walks into a tree step by step, and Windows ends a program that has no stack left without a word"""
    done = []

    def run():
        try:
            done.append((work(*given), None))
        except RecursionError:
            done.append((None, SystemExit("a formula has too many brackets inside each other, or is too long: give its parts names of their own")))
        except BaseException as e:
            done.append((None, e))
    sys.setrecursionlimit(max(sys.getrecursionlimit(), 20000))
    before = threading.stack_size(200 << 20)                  # only what is used of it is taken from the memory
    try:
        thread = threading.Thread(target=run)
        thread.start()
    finally:
        threading.stack_size(before)
    thread.join()
    value, error = done[0]
    if error:
        raise error
    return value


def compile_project(project, memory=None):
    """(graph in its old order with kept names, function that gives the finished graph, more, Builder)"""
    graph, finish, *rest = roomy(compile_, project, memory)
    return (graph, lambda *given: roomy(finish, *given), *rest)


def compile_(project, memory=None):
    """(graph in its old order with kept names, function that gives the finished graph, Builder)"""
    memory = memory or project.memory()
    decls, ticker, rest, parts = load(project)
    long = [told(d, "this formula is too long: give its parts names of their own, or use sum") for d in decls + ([ticker] if ticker else []) if too_deep(d)]
    if long:
        raise SystemExit("\n".join(long))
    b = Builder(project, decls, memory, rest)
    b.parts, b.loops, b.old_words = parts, parts.loops, parts.words
    b.folder_ids = {x["id"]: x for x in memory["items"] if x.get("key", "").startswith("folder:")}
    new_names = project.set["graphNames"] == "source"
    every = decls + ([ticker] if ticker else [])
    bad = [told(d, m) for d, m in expand_all(every)]
    both = [] if bad else both_ways(every)
    bad += check(every, b, new_names)
    if not bad:
        defs = {d["name"]: d for d in every if d["kind"] == "define" and d.get("body")}

        rings = [set(r) for r in rings_of(defs)]

        def one_with(d):
            try:
                own = set().union(*(r for r in rings if d.get("name") in r)) if d["kind"] == "define" else ()
                if own:
                    d["body"] = late(d["body"], own)
                each_formula(d, lambda x: merged(x, defs) if nested(x) else x)
            except Cannot as e:
                bad.append(told(d, e))
        for d in every:
            one_with(d)
    b.slow = [] if bad else slow(every)
    b.notes = [] if bad else overwritten(every) + unseen(b.decls, b.names) + lost(b.decls, b.space) + once([told(d, m) for d, m, wrong in matrices(b.decls) if not wrong]) + geometry(b.decls, product(rest)) + called_curves(b.decls) + once(
        told(d, f"{d.get('own') or d.get('name') or 'this'} sets {n} in two `if`s after each other. If both hold at once, Desmos refuses the whole action and says nothing: `else if` makes sure that only one does")
        for d, n in both)
    b.notes += [] if bad else parts.notes()
    b.hidden = hidden_used(every)
    bad = once(bad)
    if bad:
        raise Refused("\n".join(bad) + f"\n{len(bad)} mistake" + "s" * (len(bad) > 1))
    state, order = b.build(ticker, rest)
    if wrong := b.wrong_types():
        raise Refused("\n".join(once([told(d, m) for d, m, refused in matrices(b.decls) if refused]) or wrong))       # A[1] of a matrix: its type isn't what is wrong
    state = project.hook("after", state)

    def finish(old_names=False, page=False):
        """page: with the names of the notebook's page, which are in no finished graph"""
        if old_names:
            return without_page(state)
        done = in_source_order(state, order, b, new_names)
        done = done if page else without_page(done)
        return with_new_names(done) if new_names else done

    def with_new_names(s):
        return rename(s, b.now(), project.set["formulaNotes"], project.set["extraNames"])
    return state, finish, with_new_names if new_names else (lambda s: s), b


def without_page(state):
    """a graph of a notebook without the names of the page"""
    items = state["expressions"]["list"]
    if not any(e["id"] == NOTEBOOK for e in items):
        return state
    return {**state, "expressions": {**state["expressions"], "list": [e for e in items if NOTEBOOK not in (e["id"], e.get("folderId"))]}}


def build(project, out=None, old_names=False, only_graph=False, say=print):
    """writes the graph and its other versions; returns [path]"""
    state, finish, new_names, b = compile_project(project)
    for m in b.slow + b.notes:
        say(m)
    if b.hidden:
        say(f"uses hidden functions of Desmos ({', '.join(b.hidden)}): the lines with them break if they are edited inside Desmos")
    say(f"{len(b.names)} names, {len(state['expressions']['list'])} items, "
        f"{sum(d['kind'] == 'folder' for d in b.decls)} folders: no mistakes")
    full = os.path.join(project.root, project.set["output"])
    if out:
        os.makedirs(out, exist_ok=True)
        full = os.path.join(os.path.abspath(out), os.path.basename(full))
    folder, made = os.path.dirname(full), [full]
    if project.set["builds"] and not only_graph:
        kept = full + ".kept-names"
        save(state, kept)
        runs = []
        for w in project.set["builds"]:
            path = os.path.join(folder, w["file"])
            cmd = [sys.executable if x == "python" else x.replace("{in}", kept).replace("{out}", path) for x in w["run"]]
            runs.append((path, w["run"], subprocess.Popen(cmd, cwd=project.root, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                                          text=True, encoding="utf-8")))
        for path, cmd, p in runs:
            said = p.communicate()[0]
            if p.returncode:
                raise Refused(f"{' '.join(cmd)} failed:\n{said[-2000:]}")
            if not old_names:
                save(new_names(json.loads(Path(path).read_text("utf-8"))), path)
            made.append(path)
        os.remove(kept)
    save(finish(old_names), full)
    for path in made:
        say(f"{path}: {os.path.getsize(path) // 1024} KB")
    return made


def explain(project, name):
    """the Desmos formula of a name (or of a drawing, picture ... by its title) as the built graph has it"""
    state, finish, _, b = compile_project(project)
    done = {e["id"]: e for e in finish(False, True)["expressions"]["list"]}
    if re.fullmatch(r"[A-Za-z0-9]+\.[A-Za-z0-9]+", name) and joined(*name.split(".")) in b.names:
        name = joined(*name.split("."))                       # jokers.cost
    found = [d for d in b.decls if d.get("name") == name or name in d.get("defines", ())]
    if re.fullmatch(r"\w+(\.\w+)+", name) and not found:       # sell.spot, dialog.ok.spot
        first, *more = name.split(".")
        for n in more:
            first = b.parts.holds.get(first, {}).get(n) or joined(first, n)
        found = [d for d in b.decls if d.get("name") == first]
    if not found and (name in b.parts.parts or name in b.parts.holds):
        d = b.parts.parts.get(name)
        if d:
            return f"{d['file']}:{d['line']}\n\n{syntax.write_one(d, 0)}\n\nused {b.parts.uses.get(name, 0)} times"
        return f"{name} holds " + ", ".join(f"{name}.{n}" for n in b.parts.holds[name])
    if not found:
        import difflib
        near = difflib.get_close_matches(name, list(b.names), 3, 0.6)
        raise Refused(f"nothing is called {name}" + (f" (did you mean {', '.join(near)}?)" if near else ""))
    out = []
    for d in found:
        e = done[d["id"]]
        out.append(f"{d['file']}:{d['line']}")
        out += ["", syntax.write_one(d["said"], 0), ""] if d["kind"] != "folder" else [""]
        if e["type"] == "text":                               # written into the ticker, for one
            out.append(e["text"])
        out += [f"{k + ': ' if k != 'latex' or w is not e else ''}{w[k]}" for w, k in spots(e)]
    return "\n".join(out)
