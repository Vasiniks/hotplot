"""What the compiler refuses, with the file and the line: plugin/skills/hotplot/manual/testing.md, "What mistakes mean"."""
import difflib

from .fragile import FRAGILE
from .graphs import FORMULAS, INSIDE
from .names import desmos
from .steps import endless, late
from .syntax import BUILTINS, COLORS, TYPES
from .tree import bound_in, called, children, each_formula, is_action, names_in, over, rename

ARGS = {"max": (1, None), "min": (1, None), "sin": (1, 1), "cos": (1, 1), "tan": (1, 1), "log": (1, 2), "ln": (1, 1),
        "exp": (1, 1), "floor": (1, 1), "ceil": (1, 1), "round": (1, 2), "mod": (2, 2), "sign": (1, 1), "join": (1, None),
        "sort": (1, 2), "shuffle": (1, 2), "unique": (1, 1), "random": (0, 3), "total": (1, 1), "length": (1, 1),
        "polygon": (1, None), "rgb": (3, 3), "hsv": (3, 3), "mean": (1, None), "distance": (2, 2), "nthroot": (2, 2), "derivative": (2, 2),
        **dict.fromkeys(("det", "trace", "rref", "rank", "rows", "columns", "transpose"), (1, 1)), **{n: x[:2] for n, x in FRAGILE.items()}}
FREE = set("exytr")                                           # letters that mean something to Desmos by themselves

# what may stand under a line as `word: value`: the fields Desmos's own code lists for its items (API v1.13), and the language's own words
OPTIONS = {"show", "color", "label", "click", "slider", "step", "open", "picture", "inert", "clickOptions", "clickDescription", "sliderOptions", "playing", "reversed", "loopMode", "period", "hidden", "hideFromStudents", "showInFront",
           "readonly", "disableGraphInteractions", "foreground", "draggable", "description", "showLabel", "showAngleLabel", "placeImageBehindGraph", "fill",
           "points", "lines", "extendTo3D", "lineStyle", "arrowMode", "pointStyle", "dragMode", "labelOrientation", "suppressTextOutline",
           "pointOutline", "interactiveLabel", "editableLabelMode", "residualVariable", "regressionParameters", "isLogModeRegression",
           "displayEvaluationAsFraction", "strictIntersection", "inference", "minStep", *FORMULAS, *INSIDE} - {"clickableInfo", "colorLatex"}
ON_FOLDERS = {"open", "hidden", "showInFront", "hideFromStudents", "readonly", "disableGraphInteractions"}
MEANT = {"labelon": "showLabel", "labelvisible": "showLabel", "size": "pointSize", "radius": "pointSize", "text": "label", "colour": "color",
         "visible": "show", "draw": "show", "image": "picture", "onclick": "click", "thickness": "lineWidth", "fontsize": "labelSize",
         "textsize": "labelSize", "rotation": "angle", "secret": "hideFromStudents", "infrontofeverything": "showInFront", "collapsed": "open"}


ELSEWHERE = {"len": "write list.length", "size": "write list.length for the length of a list", "append": "write join(list, value)", "push": "write join(list, value)",
             "concat": "write join(a, b)", "pow": "write a^b", "atan2": "write arctan(y, x)", "atan": "write arctan(x)", "asin": "write arcsin(x)",
             "acos": "write arccos(x)", "return": "leave it out, the last line of a function is its value", "lerp": "write a + (b - a) * t", "range": "write [1...n]", "avg": "write mean(list)", "average": "write mean(list)",
             "rand": "write random()", "randint": "write floor(random() * n) + 1", "null": "leave out the else for no value", "none": "leave out the else for no value",
             "None": "leave out the else for no value", "undefined": "leave out the else for no value", "True": "write yes", "False": "write no",
             "print": "show a value with a label: \"${name}\""}      # how other languages say it; a definition of that name comes first


def option(x, kind=None):
    """what is wrong with the name of an option, or None"""
    known = ON_FOLDERS if kind == "folder" else OPTIONS
    if x in known:
        if x == "showInFront" and kind == "image":
            return "showInFront is for folders; for one picture write `foreground: yes`"
        return None
    small = {o.lower(): o for o in known}
    near = "hidden" if kind == "folder" and x.lower() in ("show", "visible") else MEANT.get(x.lower())
    near = near if near in known else small.get((difflib.get_close_matches(x.lower(), small, 1, 0.7) or [""])[0])
    return f"there is no option '{x}'" + " for a folder" * (kind == "folder") + (f" (did you mean {near}?)" if near else "")


def formulas(d):
    """[(what, tree, is it an action)] of a declaration"""
    out = []
    if d.get("body") is not None:
        out.append(("body", d["body"], d["kind"] in ("action", "every")))
    for x in d.get("slider", []):
        out.append(("slider", x, False))
    for k, v in d.get("fields", {}).items():
        if not isinstance(v, str) and v[0] != "json" and not option(k):
            out.append((k, v, k == "click"))
    return out


def unused(n, defs, d):
    """a name like n that nothing has: n2, n3 ..."""
    taken = {*defs, *(d.get("params") or ()), *(names_in(d["body"]) if isinstance(d.get("body"), tuple) else ())}
    return next(f"{n}{k}" for k in range(2, 10000) if f"{n}{k}" not in taken)


def loops_apart(x, defs, d, mine):
    """`for n in ...` where n is a definition, too: inside the loop it means the loop's own (Desmos refuses the same name)"""
    x = over(x, lambda y: loops_apart(y, defs, d, mine))
    if x[0] != "for":
        return x
    body, binds = x[1], []
    for n, v in x[2]:
        if n in defs and n not in mine:
            new = unused(n, defs, d)
            body = rename(body, lambda y, n=n, new=new: new if y == n else y)
            n = new
        binds.append((n, v))
    return ("for", body, binds)


def without_unit(x, d):
    """`for i in ...` in a graph with complex numbers, where Desmos takes i for nothing but their unit: the loop's own gets another name"""
    x = over(x, lambda y: without_unit(y, d))
    if x[0] not in ("for", "with") or "i" not in [n for n, _ in x[2]]:
        return x
    new = unused("i", (), d)
    return (x[0], rename(x[1], lambda y: new if y == "i" else y), [(new if n == "i" else n, v) for n, v in x[2]])


def sets_of(x, actions, seen=()):
    """what one run of an action writes: ({names it always writes}, {names it writes on some path}, {names that some path
    writes twice}). Two `if`s after each other that write the same name are left alone: their conditions may exclude
    each other."""
    k = x[0]
    if k == "set":
        return {x[1]}, {x[1]}, set()
    if k in ("name", "call"):
        d = actions.get(x[1])
        return sets_of(d["body"], actions, seen + (x[1],)) if d and x[1] not in seen else (set(), set(), set())
    if k == "group":
        always, some, twice = set(), set(), set()
        for y in x[1]:
            a, s, two = sets_of(y, actions, seen)
            twice |= two | always & s | some & a
            always |= a
            some |= s
        return always, some, twice
    if k == "when":
        parts = [sets_of(v, actions, seen) for _, v in x[1]] + [sets_of(x[2], actions, seen) if x[2] else (set(), set(), set())]
        return set.intersection(*[a for a, _, _ in parts]), set().union(*[s for _, s, _ in parts]), set().union(*[two for _, _, two in parts])
    if k in ("with", "for"):
        return sets_of(x[1], actions, seen)
    return set(), set(), set()


ONE, NOUGHT = ("num", "1"), ("num", "0")
AGAINST = {"=": ("!=", "<", ">"), "!=": ("=",), "<": ("=", ">", ">="), ">": ("=", "<", "<="), "<=": (">",), ">=": ("<",)}


def facts(c):
    """what a condition says: {(left side, sign, right side)}, of an `and` all of them; of an `or` {("or", {the facts of each})}"""
    if c[0] == "and":
        return frozenset().union(*map(facts, c[1]))
    if c[0] == "or":
        return frozenset({("or", frozenset(map(facts, c[1])))})
    if c[0] == "differs":
        return same(c[1], "!=", c[2])
    if c[0] != "compare" or len(c[1]) != 3:
        return frozenset()
    a, sign, b = c[1]
    if sign == "=" and b == ONE and a[0] == "when" and a[2] in (None, NOUGHT):         # an `or` as short.py writes it
        return facts(("or", [y if v == ONE else ("and", [y, ("compare", [v, "=", ONE])]) for y, v in a[1] if v != NOUGHT]))
    if sign == "=" and b == ONE and a[0] == "when" and a[2] == ONE and all(v == NOUGHT for _, v in a[1]):              # a `not`
        return frozenset().union(*(otherwise(y) for y, _ in a[1]))
    if sign == ">" and b == NOUGHT and a[0] == "abs" and a[1][:2] == ("op", "-"):
        return same(a[1][2], "!=", a[1][3])                   # abs(a - b) > 0
    return same(a, sign, b) if sign == "=" else frozenset({(repr(a), sign, repr(b))})


def same(a, sign, b):
    """a = b says as much about b as about a"""
    return frozenset({(repr(a), sign, repr(b)), (repr(b), sign, repr(a))})


def otherwise(c):
    """what holds where a condition doesn't"""
    if c[0] == "compare" and len(c[1]) == 3 and c[1][1] == "=":
        return same(c[1][0], "!=", c[1][2])
    return frozenset()                                        # (not a < b isn't a >= b: a may be undefined)


def exclude(one, other, numbers):
    """can two sets of facts never hold together? a = 1 and a = 2, a > 1 and a <= 1. numbers: {name: the number it always is}"""
    every = one | other
    plain = frozenset(f for f in every if f[0] != "or")

    def against(s, b, t, d):
        return t in AGAINST[s] if b == d else s == t == "=" and b in numbers and d in numbers and numbers[b] != numbers[d]
    return any(a == c and against(s, b, t, d) for a, s, b in plain for c, t, d in plain) or any(all(exclude(plain, ways, numbers) for ways in f[1]) for f in every - plain)


def meeting(x, actions, numbers, known=frozenset(), seen=()):
    """({name: [the facts under which it is written]}, {names that two `if`s after each other write, where nothing shows that only one of them can hold})"""
    k = x[0]
    if k == "set":
        return {x[1]: [known]}, set()
    if k in ("name", "call"):
        d = actions.get(x[1])
        return meeting(d["body"], actions, numbers, known, seen + (x[1],)) if d and x[1] not in seen else ({}, set())
    if k == "group":
        out, twice = {}, set()
        for y in x[1]:
            now, two = meeting(y, actions, numbers, known, seen)
            twice |= two | {n for n in now if any(not exclude(a, b, numbers) for a in now[n] for b in out.get(n, ()))}
            for n, ways in now.items():
                out.setdefault(n, []).extend(ways)
        return out, twice
    if k == "when":
        out, twice = {}, set()
        for c, v in x[1] + ([(None, x[2])] if x[2] else []):
            now, two = meeting(v, actions, numbers, known | facts(c) if c else known, seen)
            known |= otherwise(c) if c else known
            twice |= two
            for n, ways in now.items():
                out.setdefault(n, []).extend(ways)
        return out, twice
    if k in ("with", "for"):
        return meeting(x[1], actions, numbers, known, seen)
    return {}, set()


def both_ways(decls):
    """[(declaration, name)]: two `if`s after each other that write the same; where both hold, Desmos refuses the whole action and says nothing"""
    actions, out, told = {d["name"]: d for d in decls if d["kind"] == "action"}, [], set()
    numbers = {repr(("num", str(n))): n for n in range(100)}
    numbers |= {repr(("name", d["name"])): float(d["body"][1]) for d in decls if d["kind"] == "define" and not d.get("var") and isinstance(d.get("body"), tuple) and d["body"][0] == "num"}
    for d in decls:
        for what, x, act in formulas(d) if not d.get("sequence") else ():
            for n in sorted(meeting(x, actions, numbers)[1]) if act else ():
                if n not in told:
                    told.add(n)
                    out.append((d, n))
    return out


def check(decls, builder=None, new_names=True):
    """decls: every declaration, tables already taken apart; builder: compile.Builder, which knows the graph names an
    earlier graph gave. Returns [message]."""
    bad, defs = [], {}
    kept = builder.names if builder and not new_names else {}
    space = builder and builder.space
    unit = builder and builder.complex                        # i is no name, but the unit of the complex numbers

    def say(d, message, what=None):
        bad.append(f"{d['file']}:{d.get('lines', {}).get(what, d['line'])}: {message}" + (f" (used in {d['used']})" if d.get("used") else ""))

    graph = {}
    for d in decls:
        k = d["kind"]
        if k != "raw" and (k not in ("define", "action") or d.get("nameless")):
            continue
        for n in d["defines"] if k == "raw" else [d["name"]]:
            if n == "i" and unit and k != "raw":
                say(d, "i is the imaginary unit here, this graph calculates with complex numbers (complex: yes in graph.settings): choose another name")
            if n in ("z", "ρ", "φ") and space and k != "raw":
                say(d, f"{n} means something to Desmos 3D by itself: choose another name (a surface is `z = ...`, without a type in front)")
            if n in ("x", "y", "e") and k != "raw":
                say(d, f"{n} means something to Desmos by itself ({'2.718...' if n == 'e' else 'curves use it'}): choose another name")
            if n in defs:
                say(d, f"{n} is defined twice (also {defs[n]['file']}:{defs[n]['line']})")
                continue
            defs[n] = d
            g = kept.get(n) or desmos(n)
            if g in graph:
                say(d, f"{n} and {graph[g]} would get the same graph name {g}")
            graph[g] = n
    if builder:
        builder.count = {}
    actions = {n: d for n, d in defs.items() if d["kind"] == "action"}
    fns = {n: len(d["params"]) for n, d in defs.items() if d.get("params") is not None}

    reads, told = {}, set()
    for d in decls:
        own = d.get("params") or []
        if len(set(own)) != len(own):
            say(d, "two parameters have the same name")
        key = builder.key(d) if builder and d["kind"] != "every" else None         # once: it counts items of the same title
        mine = builder.memory["locals"].get(key, {}) if kept and key else {}
        for p in own:
            if p in mine:
                continue
            if p in defs or p == "i" and unit:                # inside the function the name means the parameter
                n = unused(p, defs, d)
                d["params"] = [n if x == p else x for x in d["params"]]
                d["body"] = rename(d["body"], lambda x, p=p, n=n: n if x == p else x)
        own = d.get("params") or []
        each_formula(d, lambda x: loops_apart(x, defs, d, mine))
        if unit and "i" not in mine:
            each_formula(d, lambda x: without_unit(x, d))
        for x, v in d.get("fields", {}).items():
            setting = not isinstance(v, str) and v[0] == "json" and not isinstance(v[1], bool)       # json "{...}", as Desmos has it
            old = builder and x in builder.was.get(key, {}).get("order", "").split(",")      # the imported graph had it
            if option(x, d["kind"]) and not setting and not old:
                say(d, option(x, d["kind"]), x)
        for what, x, act in formulas(d):
            if what == "color" and x[0] == "name" and x[1] not in defs:
                say(d, f"there is no colour {x[1]}: {', '.join(COLORS)}, or rgb(255, 120, 0)", what)
                continue
            bound = bound_in(x)
            known = set(own) | {n for _, n in bound} | (builder.free - FREE if builder else set())
            walk(x, act, d, known, defs, fns, actions, lambda m, d=d, what=what: say(d, m, what))
            if defs.get(d.get("name")) is d and what == "body":    # not a drawing whose title is the name of a definition
                reads[d["name"]] = {n for n in names_in(x) if n in defs and n not in known} - set(
                    y for y in writes(x))
            if act:
                twice = sets_of(x, actions)[2]
                for n in sorted(twice):
                    if d["kind"] == "every" and (n, "") in told:      # the ticker plays the sequence that was named already
                        continue
                    if d.get("sequence"):
                        told.add((n, ""))
                    say(d, f"{what if what == 'click' else d.get('sequence') or d.get('own') or d.get('name', 'the ticker')} sets {n} twice in one go; Desmos would "
                           "refuse the whole action and say nothing", what)

    for ring in rings(reads):
        d = defs[ring[0]]
        if all(defs[n]["kind"] == "define" and defs[n].get("params") is not None for n in ring):      # functions may call themselves and each other
            if all(endless(late(defs[n]["body"], set(ring)), set(ring)) for n in ring):
                say(d, f"{' and '.join(ring)} {'calls itself' if len(ring) == 1 else 'call each other'} every time and never come{'s' * (len(ring) == 1)} to an end: "
                       "start with a case that doesn't, like `if n == 0 then 1`")
            continue
        say(d, "these need each other: " + " -> ".join(ring + ring[:1]))
    return bad


SHAPES = {"polygon", "segment", "line", "ray", "vector", "circle", "arc", "angle", "triangle", "midpoint", "center", "translate",
          "rotate", "dilate", "reflect", "glider", "intersection"}
KEEP = {"join", "sort", "shuffle", "unique", "random", "repeat", "mean", "total"}        # of points they give points


class Shapes:
    """which values are points or shapes (or lists of them), as far as the source shows it"""

    def __init__(self, decls):
        self.defs = {d["name"]: d for d in decls if d["kind"] == "define" and d.get("body")}
        self.known = {}

    def is_shape(self, x, env):
        """env: {name of its own: is it a shape}"""
        k = x[0]
        f = lambda y: self.is_shape(y, env)  # noqa: E731
        if k == "group":
            return True
        if k == "name" and x[1] in env:
            return env[x[1]]
        if k in ("name", "call") and x[1][0] != "\\":
            d = self.defs.get(x[1])
            if d is None:
                return False
            own = dict(zip(d.get("params") or (), map(f, x[2] if k == "call" else ())))
            key = (x[1], *own.values())
            if key not in self.known:
                self.known[key] = False                       # while it is looked at: a definition that needs itself
                self.known[key] = self.is_shape(d["body"], own)
            return self.known[key]
        if k == "call":
            return x[1][1:] in SHAPES or x[1][1:] in KEEP and any(map(f, x[2]))
        if k == "op":
            a, b = f(x[2]), f(x[3])
            return a != b if x[1] == "*" else a or b          # a point times a point is a number
        if k in ("neg", "at"):
            return f(x[1])
        if k == "list":
            return any(map(f, x[1]))
        if k == "when":
            return any(f(v) for _, v in x[1]) or bool(x[2]) and f(x[2])
        if k in ("for", "with"):
            return self.is_shape(x[1], {**env, **{n: f(v) if v[0] != "range" else False for n, v in x[2]}})
        return False


def overwritten(decls):
    """[message]: a formula that an action writes over, unless `var` says that is meant"""
    can_change = {d["name"] for d in decls if d["kind"] == "define" and d.get("var")}
    out = []
    for d in decls:
        if d.get("var") == "found":
            reads = [n for n in names_in(d["body"]) if n in can_change and n != d["name"]]
            if reads:
                out.append(f"{d['file']}:{d['line']}: {d['name']} follows {reads[0]} only until an action writes to it. If that is meant, "
                           f"write `var {d['name']} = ...`")
    return out


def slow(decls):
    """[message]: what works but costs time on every update"""
    s, out = Shapes(decls), []
    for d in decls:
        x = d.get("body")
        if d["kind"] not in ("define", "draw") or d.get("object") or d.get("params") is not None or not x or x[0] != "call" or x[1][0] == "\\" or \
                x[1] not in s.defs or not s.is_shape(x, {}):
            continue
        out.append(f"{d['file']}:{d['line']}: slow: {d.get('name') or 'this drawing'} is nothing but a call of {x[1]}, which gives a point or a "
                   "shape: desmos.com then goes through every item after each update. Write `... + (0, 0)`, or `if 1 > 0 then ...` for a shape")
    return out


def writes(x):
    out = {x[1]} if x[0] == "set" else set()
    for y in children(x):
        out |= writes(y)
    return out - {n for n in names_in(x) if n in out and reads_too(x, n)}


def reads_too(x, n):
    if x[0] in ("name", "call", "slope") and x[1] == n:
        return True
    return any(reads_too(y, n) for y in children(x))


def walk(x, act, d, known, defs, fns, actions, say):
    k = x[0]
    if k == "latex":                                          # Desmos's own writing: only its ${names} are known here
        for y in children(x):
            if y[1] not in known and y[1] not in defs:
                unknown(y[1], defs, say)
        return None
    if act:                                                   # a statement
        if k == "set":
            t = defs.get(x[1])
            if t is None:
                unknown(x[1], defs, say)
            elif not t.get("var"):
                what = "an action" if t["kind"] == "action" else "a function" if t.get("params") is not None else "a fixed number of an enum"
                say(f"{x[1]} can't be written: it is {what}")
            return walk(x[2], False, d, known, defs, fns, actions, say)
        if k in ("name", "call"):
            if x[1] in (d.get("params") or ()) and k == "name":
                return None                                   # an action handed over: scored(whatThen)
            if x[1] in known and k == "name":
                return say(f"{x[1]} is a value, not an action")
            if x[1] not in defs:
                return unknown(x[1], defs, say)
            if x[1] not in actions:
                return say(f"{x[1]} is a value, not an action")
            count(x, fns, say)
            for y in children(x):
                walk(y, y[0] == "name" and y[1] in actions, d, known, defs, fns, actions, say)
            return None
        if k == "group":
            for y in x[1]:
                walk(y, True, d, known, defs, fns, actions, say)
            return None
        if k == "when":
            for c, v in x[1]:
                walk(c, False, d, known, defs, fns, actions, say)
                walk(v, True, d, known, defs, fns, actions, say)
            return walk(x[2], True, d, known, defs, fns, actions, say) if x[2] else None
        if k in ("with", "for"):
            walk(x[1], True, d, known, defs, fns, actions, say)
            for _, v in x[2]:
                walk(v, False, d, known, defs, fns, actions, say)
            return None
        return say("a value stands where an action is needed")
    if k == "set":
        say("an action (->) stands inside a value")
    x = called(x)
    k = x[0]
    if k in ("name", "call", "slope"):
        n = x[1]
        if k == "call" and n[0] == "\\":
            lo, hi = ARGS.get(n[1:], (0, None))
            if len(x[2]) < lo or hi is not None and len(x[2]) > hi:
                say(f"{n[1:]}() takes {lo if lo == hi else f'{lo} to {hi}' if hi else f'{lo} or more'} values, not {len(x[2])}")
            elif n == "\\derivative" and x[2][1][0] != "name" and x[2][1] != ("word", "theta"):
                say("derivative(x^2, x) wants a name behind the comma: what the slope is along")
        elif n in known:
            if k == "call":
                say(f"{n} is not a function (write {n} * (...) for a product)")
        elif n not in defs:
            if n not in FREE:
                unknown(n, defs, say)
        elif n in actions:
            say(f"the action {n} stands inside a value")
        elif k == "call":
            count(x, fns, say)
        elif n in fns and k == "name":
            say(f"{n} is a function: write {n}(...)")
    for y in children(x):
        walk(y, False, d, known, defs, fns, actions, say)
    return None


def count(x, fns, say):
    want, got = fns.get(x[1]), len(x[2]) if x[0] == "call" else None
    if want is None and got is not None:
        say(f"{x[1]} is not a function (write {x[1]} * (...) for a product)")
    elif want is not None and want != got:
        say(f"{x[1]} takes {want} value{'s' * (want != 1)}, not {got or 0}")


def unknown(n, defs, say):
    if n in ("true", "false"):
        return say(f"write {'yes' if n == 'true' else 'no'} instead of {n}")
    if n in TYPES and n not in defs:                          # points spots, with options under it
        return say(f"`{n} NAME` needs its value behind it: {n} NAME = ... (options like `color:` stand under that one line, not under a second one)")
    if n in ELSEWHERE:
        return say(f"nothing is called {n}: {ELSEWHERE[n]}")
    f = next((f for f in sorted(BUILTINS, key=len, reverse=True) if len(f) > 1 and n.startswith(f) and (n[len(f):] in defs or n[len(f):] in ("x", "y"))), None)
    if f:                                                     # tanhx
        return say(f"nothing is called {n} (write {f}({n[len(f):]}))")
    near = difflib.get_close_matches(n, list(defs), 1, 0.75)
    say(f"nothing is called {n}" + (f" (did you mean {near[0]}?)" if near else ""))


def rings(reads):
    """definitions that need each other"""
    state, out = {}, []

    def visit(n, path):
        state[n] = 1
        for m in sorted(reads.get(n, ())):
            if state.get(m) == 1:
                out.append(path[path.index(m):] if m in path else [m])
            elif m not in state:
                visit(m, path + [m])
        state[n] = 2

    import sys
    sys.setrecursionlimit(20000)
    for n in reads:
        if n not in state:
            visit(n, [n])
    return out
