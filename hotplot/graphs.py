"""What a Desmos graph (its JSON) is made of: which fields hold formulas, what a definition draws, the normal form."""
import copy
import json
import re
from pathlib import Path

from .formula import normal, proper, read, show, split_define
from .fragile import FRAGILE
from .signs import OBJECT
from .tree import called, children, names_in

# fields of an item that hold a formula
FORMULAS = ("center", "width", "height", "angle", "opacity", "mask", "colorLatex", "fillOpacity", "lineOpacity", "lineWidth",
            "pointOpacity", "pointSize", "movablePointSize", "labelSize", "labelAngle")
# formulas one level further down
INSIDE = {"clickableInfo": ("latex",), "slider": ("min", "max", "step", "animationPeriod"), "domain": ("min", "max"),
          "parametricDomain": ("min", "max"), "polarDomain": ("min", "max"), "parametricDomain3Du": ("min", "max"), "parametricDomain3Dv": ("min", "max"),
          "parametricDomain3Dr": ("min", "max"), "parametricDomain3Dphi": ("min", "max"), "cdf": ("min", "max"),
          "vizProps": ("binAlignment", "breadth", "axisOffset")}
IN_LABEL = re.compile(r"\$\{([A-Za-z])_(?:\{([A-Za-z0-9]+)\}|([A-Za-z0-9]+))\}|\$\{([A-Za-z])\}")
RADIUS = re.compile(r"(?:\\ |\s)*r(?:\\ |\s)*=")
PICTURE = re.compile(r"data:image/([a-z+]+);base64,")


def load(path):
    return whole(opened(path))


def opened(path):
    """a graph file: its JSON, or that JSON as a quoted string (what copying Calc.getState() out of a console gives)"""
    text = Path(path).read_text("utf-8").strip()
    if text[:1] in "'\"" and text[:1] == text[-1:]:
        try:
            text = json.loads(text)
        except ValueError:
            text = re.sub(r"\\(['\"\\])", r"\1", text[1:-1]) if "\\\\" in text else text[1:-1]
    return json.loads(text)


UNSAID = {"center": "\\left(0,0\\right)", "width": "10", "height": "10"}
ENDS = {"min": ("hardMin", "-10"), "max": ("hardMax", "10")}     # of a slider: Desmos leaves them out
# how a slider moves: the word of the source, and what Desmos calls it
MOVES = {"playing": "isPlaying", "reversed": "playDirection", "loopMode": "loopMode", "period": "animationPeriod"}


def said(e):
    """an item with what Desmos leaves out because it is as in the beginning: where a picture is and how large, the ends of a slider"""
    if e.get("type") == "image":
        return {**e, **{k: v for k, v in UNSAID.items() if k not in e}}
    s = e.get("slider") or {}
    if not isinstance(s, dict):
        return e
    more = {end: usual for end, (hard, usual) in ENDS.items() if s.get(hard) and not s.get(end)}
    return {**e, "slider": {**s, **more}} if more else e


def whole(state):
    """what Desmos leaves out, a program says; and formulas are spelled as Desmos spells them"""
    if not state.get("expressions", {}).get("list"):
        return state
    state = {**state, "expressions": {**state["expressions"], "list": [said(e) for e in state["expressions"]["list"]]}}
    places = [s for e in state["expressions"]["list"] for s in spots(e)] + ticker_spots(state)
    if any(proper(d[k]) != d[k] for d, k in places):
        state = copy.deepcopy(state)
        for d, k in [s for e in state["expressions"]["list"] for s in spots(e)] + ticker_spots(state):
            d[k] = proper(d[k])
    return state


def save(state, path):
    """one item per line, so that a diff shows what changed"""
    dump = lambda v: json.dumps(v, ensure_ascii=False, separators=(", ", ": "))
    rows = []
    for k, v in state.items():
        if k == "expressions":
            inner = [f"    {dump(a)}: " + ("[\n" + ",\n".join("      " + dump(e) for e in b) + "\n    ]" if a == "list" else dump(b))
                     for a, b in v.items()]
            rows.append('  "expressions": {\n' + ",\n".join(inner) + "\n  }")
        else:
            rows.append(f"  {dump(k)}: {dump(v)}")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("{\n" + ",\n".join(rows) + "\n}\n")


def spots(e):
    """[(where, key)]: every place of an item that holds a formula: where[key]"""
    out = [(e, k) for k in ("latex", *FORMULAS) if isinstance(e.get(k), str)]
    out += [(e[a], b) for a, bs in INSIDE.items() if isinstance(e.get(a), dict) for b in bs if isinstance(e[a].get(b), str)]
    for c in e.get("columns", []):
        out += spots(c) + [(c["values"], i) for i in range(len(c.get("values", [])))]
    return out


def odd(e):
    """has it something no graph of Desmos has: a slider that is a number, a formula that is a list?"""
    return any(not isinstance(e[k], dict) and (e[k] is not None or k == "slider") for k in INSIDE if k in e) or bool(e.get("latex")) and not isinstance(e["latex"], str)


def ticker_spots(state):
    t = state["expressions"].get("ticker") or {}
    return [(t, k) for k in ("handlerLatex", "minStepLatex") if isinstance(t.get(k), str)]


def functions(state, prefix=None):
    """the names defined with parameters (prefix: how notes that keep a definition start)"""
    out, curves = set(), 0
    for e in state["expressions"]["list"]:
        name, params, _ = split_define(formula_of(e, prefix))
        if params is not None:
            out.add(name)
        curves += name == "r" or RADIUS.match(formula_of(e, prefix)) is not None
    return out - {"r"} if curves > 1 else out                 # r(t)=... beside r=...: two curves, and r(2) is a mistake in Desmos


def formula_of(e, prefix=None):
    if prefix and e["type"] == "text" and e.get("text", "").startswith(prefix):
        return e["text"][len(prefix):]
    return e.get("latex", "") if e["type"] == "expression" and isinstance(e.get("latex"), str) else ""


def normal_state(state, prefix=None):
    """the same graph with every formula in its normal form; nothing else changes"""
    state = copy.deepcopy(state)
    fns = functions(state, prefix)
    for e in state["expressions"]["list"]:
        for d, k in spots(e):
            d[k] = normal(d[k], fns) if k == "latex" and d is e else show(read(d[k], fns))
        if isinstance(e.get("label"), str):
            e["label"] = labels(e["label"], lambda n, braces: "${" + n.replace("{", "").replace("}", "") + "}")
        if prefix and formula_of(e, prefix) and e["type"] == "text":
            e["text"] = prefix + normal(formula_of(e, prefix), fns)
    for d, k in ticker_spots(state):
        d[k] = show(read(d[k], fns))
    return state


def labels(text, f):
    """a label with every ${R_ound} or ${R_{ound}} replaced by f(name, had braces)"""
    def g(m):
        if m.group(4):
            return f(m.group(4), False) or m.group()
        return f(f"{m.group(1)}_{{{m.group(2) or m.group(3)}}}", m.group(2) is not None) or m.group()
    return IN_LABEL.sub(g, text)


# a construction of Desmos Geometry: the folder its objects are in, what each function makes, and the color Desmos gives that
CONSTRUCTION = "**dcg_geo_folder**"
GEOMETRY, SPACE = "geometry-calculator", "graphing-3d"        # what Desmos calls the products a graph belongs to
TURNS = ("translate", "rotate", "dilate", "reflect")          # give what they are given, elsewhere
MAKES = {"midpoint": "point", "glider": "point", "intersection": "point", "strictintersection": "point", "center": "point", "start": "point", "end": "point",
         **{f: f for f in ("segment", "line", "ray", "vector", "polygon", "circle", "arc", "angle")}, "parallel": "line", "perpendicular": "line",
         "anglebisector": "ray", "directedangle": "angle", "coterminal": "angle", "supplement": "angle"}
TINTS = {"point": "#6042a6", "circle": "#388c46", "arc": "#388c46", "angle": "#000000", "move": "#aaaaaa"}      # everything else: LINES
LINES = "#2d70b3"


SURFACE = ("z", "ρ", "r")                                     # z = x * y is a surface in space, as y = x^2 is a curve everywhere
ONLY_THERE = {"z", "ρ", "φ"}                                  # letters that mean something in space, and can't be defined there
OF_SURFACES = {"u", "v"}                                      # (u, v, u * v) is a surface, too, unless they are defined


def letters(rest, defined=()):
    """the letters that mean something by themselves in this product, beside those of every graph"""
    return ONLY_THERE | OF_SURFACES - set(defined) if product(rest) == SPACE else set()


def product(state):
    """GEOMETRY, SPACE, or None: the graphing calculator"""
    p = ((state or {}).get("graph") or {}).get("product")
    return p if p in (GEOMETRY, SPACE) else None


def object_of(x, trees, params, seen=()):
    """what a formula of a construction makes: "point", "segment", "circle" ...; a number: what it is given at this place; None: not known"""
    x = called(x)
    k, given = x[0], params.get(seen[-1]) if seen else None
    if k == "group":
        return "point" if len(x[1]) == 2 else None
    if k == "name" and given and x[1] in given:
        return given.index(x[1])
    if k == "name" and x[1] in trees and x[1] not in seen:
        return object_of(trees[x[1]], {**trees, x[1]: x}, {**params, x[1]: None}, (*seen, x[1])) if params.get(x[1]) is None else None
    if k == "call" and x[1][0] == "\\":
        f = x[1][1:]
        return object_of(x[2][0], trees, params, seen) if f in TURNS and x[2] else MAKES.get(f)
    if k == "call" and x[1] in trees and x[1] not in seen:
        made = object_of(trees[x[1]], trees, params, (*seen, x[1]))
        return made if not isinstance(made, int) else object_of(x[2][made], trees, params, seen) if made < len(x[2]) else None
    return MAKES.get(x[2]) if k == "member" else None


def tint(name, trees, params):
    """the color Desmos gives a new object of a construction"""
    return TINTS["move"] if params.get(name) is not None else TINTS.get(object_of(trees[name], trees, params), LINES)


class Kinds:
    """what the definitions are: "number", "point", "shape", "color", "action", "equation" (or lists of them)"""
    FIRST = {"join", "sort", "shuffle", "unique", "random", "mean", "total", "repeat", "max", "min", "median"}
    MADE = {"polygon": "shape", "segment": "shape", "line": "shape", "ray": "shape", "vector": "shape", "circle": "shape",
            "arc": "shape", "triangle": "shape", "rgb": "color", "hsv": "color", "okhsv": "color", "oklab": "color",
            "oklch": "color", "lab": "color", "midpoint": "point", "histogram": "shape", "dotplot": "shape",
            "boxplot": "shape", "rotate": "shape", "dilate": "shape", "translate": "shape", "reflect": "shape",
            "parallel": "shape", "perpendicular": "shape", "anglebisector": "shape", "glider": "point", "intersection": "point", "center": "point",
            "start": "point", "end": "point", "vertices": "point", "segments": "shape",
            "transpose": "matrix", "rref": "matrix", "rows": "matrix", "columns": "matrix", "sphere": "shape"}

    PARTS = {"center", "start", "end", "vertices", "segments"}      # of an object: ball.center

    def __init__(self, trees, params, space=False):
        self.trees, self.params, self.known, self.space = trees, params, {}, space
        self.asked, self.lists, self.cut = {}, {}, 0

    def of(self, name):
        if name not in self.known:
            self.known[name] = "number"                      # a name that needs itself
            if name in self.trees:
                self.known[name] = self.kind(self.trees[name], set(self.params.get(name) or ()))
        return self.known[name]

    def kind(self, x, own=frozenset()):
        x = called(x)
        k = x[0]
        if k == "set":
            return "action"
        if k == "name":
            return "number" if x[1] in own else self.of(x[1])
        if k == "call":
            f = x[1]
            if f[0] != "\\":
                return self.of(f)
            if f[1:] in self.MADE:
                return self.MADE[f[1:]]
            return self.kind(x[2][0], own) if f[1:] in self.FIRST and x[2] else "number"
        if k == "op":
            both = [s for s in (self.kind(x[2], own), self.kind(x[3], own)) if s != "number"]
            return next((s for s in both if s != "matrix"), "matrix") if both else "number"        # a matrix times a point is a point
        if k in ("matrix", "grid"):
            return "matrix"
        if k == "at" and x[2][0:1] and x[2][0][0] == "cell" and all(len(ys) == 1 and not self.several(ys[0], own) for ys in x[2][0][1:]):
            return "number"
        if k == "member" and (self.MADE.get(x[2]) == "matrix" or x[2] in self.PARTS):
            return self.MADE[x[2]]
        if k in ("neg", "at"):
            return self.kind(x[1], own)
        if k == "list":
            return self.kind(x[1][0], own) if x[1] else "number"
        if k == "range":
            return "number"
        if k == "group":
            return "action" if any(self.kind(y, own) == "action" for y in x[1]) else "point" if len(x[1]) == 2 or self.space and len(x[1]) == 3 else "number"
        if k == "when":
            vs = [v for _, v in x[1]] + ([x[2]] if x[2] else [])
            return next((s for s in (self.kind(v, own) for v in vs) if s != "number"), "number")
        if k in ("for", "with"):
            return self.kind(x[1], own)
        if k == "compare" or k == "latex" and any(n[1] in ("x", "y") for n in children(x)):
            return "equation"
        return "number"

    def several(self, x, own):
        """A[x; 1] takes several rows when x is a list"""
        return x[0] == "range" or self.many(x, own)

    LISTS = {"join", "sort", "shuffle", "unique", "repeat"}
    ONE = {"total", "length", "count", "mean", "median", "max", "min", "stdev", "stdevp", "var", "varp", "mad", "cov", "covp", "corr", "spearman", "polygon",
           "discretedist", "ztest", "ttest", "zproptest", "chisqtest", "chisqgof", "tscore"}
    MATRICES = {"rows", "columns"}                            # give a list of matrices
    PIECES = {"vertices", "segments", "angles", "directedangles"}      # of a polygon

    def listed(self, name, seen):
        """is this definition a list, by itself?"""
        if name in seen:
            self.cut += 1
            return False
        if name not in self.lists:
            cut = self.cut
            is_ = self.many(self.trees[name], dict.fromkeys(self.params.get(name) or (), False), (*seen, name))
            if self.cut > cut and seen:                       # known only for this way here
                return is_
            self.lists[name] = is_
        return self.lists[name]

    def many(self, x, own=(), seen=()):
        """is this a list? What a parameter is isn't known: it counts as one value"""
        x = called(x)
        k, go = x[0], lambda y: self.many(y, own, seen)
        if k in ("list", "for", "range"):
            return True
        if k in ("name", "call", "slope") and x[1][0] != "\\":
            if k == "name" and x[1] in own:
                return own[x[1]] if isinstance(own, dict) else False
            params = self.params.get(x[1])
            if k == "call" and x[1] in self.trees and x[1] not in seen and params and len(params) == len(x[2]):      # with what it is given here
                given = tuple(go(y) for y in x[2])
                if (x[1], given) not in self.asked:
                    self.asked[x[1], given] = self.many(self.trees[x[1]], dict(zip(params, given)), (*seen, x[1]))
                return self.asked[x[1], given]
            if x[1] in self.trees and self.listed(x[1], seen):
                return True
            return k != "name" and any(go(y) for y in x[2])
        if k == "call":
            f = x[1][1:]
            if f in ("sum", "prod", "int"):                   # one sum, unless what is added is a list
                return go(x[2][0][1])
            if f in ("max", "min") and len(x[2]) > 1:         # max(1, list) compares each with 1
                return any(go(y) for y in x[2])
            if f in ("quantile", "quartile"):                 # quantile(list, [0.1, 0.9]): one for each share
                return any(go(y) for y in x[2][1:])
            if len(x[2]) == 1 and f in ("gcd", "lcm"):
                return False
            if f == "random":                                 # random(list) picks one, random(3) and random(list, 1) make a list
                return len(x[2]) > 1 or len(x[2]) == 1 and not go(x[2][0])
            return f in self.LISTS | self.MATRICES | self.PIECES or f not in self.ONE and any(go(y) for y in x[2])
        if k == "with":
            return self.many(x[1], {**(own if isinstance(own, dict) else dict.fromkeys(own, False)), **{n: go(v) for n, v in x[2]}}, seen)
        if k == "at":
            return any(go(y) for y in x[2]) if not x[2] or x[2][0][0] != "cell" else go(x[1])
        if k == "grid":
            return False
        if k == "member":
            return x[2] in self.MATRICES | self.PIECES or x[2] not in self.ONE | {"random"} and go(x[1])
        if k == "when":
            return any(go(c) or go(v) for c, v in x[1]) or bool(x[2]) and go(x[2])
        return any(go(y) for y in children(x))

    def unsure(self, x):
        """does this need something whose type isn't known: a hidden function, or a formula left as latex?"""
        if x[0] == "latex" or x[0] == "call" and x[1][0] == "\\" and x[1][1:] in FRAGILE:
            return True
        n = x[1] if x[0] in ("name", "call", "slope") else None
        if n in self.trees:
            if n not in self.asked:
                self.asked[n] = False                         # a name that needs itself
                self.asked[n] = self.unsure(self.trees[n])
            if self.asked[n]:
                return True
        return any(self.unsure(y) for y in children(x))

    PLOTS = {"\\normaldist", "\\tdist", "\\chisqdist", "\\uniformdist", "\\binomialdist", "\\poissondist", "\\geodist"}

    def draws(self, x, params, complex_=False):
        """does Desmos draw this when it isn't hidden? Of functions those that make a number out of one number, whatever that is called"""
        kind = self.kind(x, set(params or ()))
        if params is None and object_of(x, self.trees, self.params) == "angle":
            return True
        if self.space:                                        # functions of x, y or both are surfaces there; formulas behind a name are not
            return kind == "number" and set(params) in ({"x"}, {"y"}, {"x", "y"}) if params is not None else kind in ("point", "shape", "equation")
        if params is not None:
            return len(params) == 1 and kind == "number" and (params == ["x"] or not complex_) and not self.opens(x, params[0])
        free = {"x", "y", "t", "\\theta", *(["i"] if complex_ else [])} - set(self.trees)
        return kind in ("point", "shape", "equation") or x[0] == "call" and x[1] in self.PLOTS or any(n in free for n in names_in(x))

    def opens(self, x, own):
        """is something of `own` read, an element or .x? Then it is a list or a point"""
        return x[0] in ("at", "member") and x[1] == ("name", own) or any(self.opens(y, own) for y in children(x))
