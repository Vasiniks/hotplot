"""part and sequence (plugin/skills/hotplot/manual/data.md, happen.md): declarations that are written once and stand for others.

    part button(text, place, does)              button("Buy", (0, -3), buy)
        point spot = place                      part sell = button("Sell", (2, -3), sellCard)
            label: text                         arrow(sell.spot)
            click: does

A use is replaced by the declarations of its part, with the values given in place of the parameters. What the part defines gets
the name of the use in front: sell.spot is the name sellSpot. A use without a name gets one that nobody else may read.

put_in_place(files)    {file: declarations} in, the same without parts, uses and sequences out
"""
import re

from .signs import LETTER
from .syntax import SourceError, colored, flat, flat_group, settle
from .tree import Held, children, names_in, over

ZERO, ONE = ("num", "0"), ("num", "1")
IN_TEXT = re.compile(rf"\$\{{([{LETTER}][A-Za-z0-9]*)\}}")
IN_NOTE = re.compile(r"\$\[([A-Za-z][A-Za-z0-9]*)\]|\$([A-Za-z][A-Za-z0-9]*)")
HOLDS = ("folder", "when", "enum", "table", "record")
NAMED = ("define", "action", "use", "enum", "table", "record", "sequence")
OF_SEQUENCE = {"running": "is it on its way (yes or no)", "step": "the number of its step, 0 when it isn't running", "clock": "milliseconds since its last step",
               "stop": "the action that ends it"}


def joined(group, name):
    return group + name[0].upper() + name[1:]


def refuse(d, message):
    raise SourceError(message + (f" (used in {d['used']})" if d.get("used") else ""), d["file"], d["line"])


def spoken(x):
    """the names a tree mentions, those of its own included"""
    out = set(names_in(x))

    def look(y):
        if y[0] in ("for", "with"):
            out.update(n for n, _ in y[2])
        if y[0] in ("add", "keep", "row"):
            out.add(y[1])
        for z in () if y[0] == "text" else children(y):
            look(z)
    if x[0] != "text":
        look(x)
    return {n.split(".")[0] for n in out}


# ------------------------------------------------------------------------------------------------ values into a part
class Fill:
    """values: {parameter: tree, or ("text", s)}; names: {a name the part defines: what it is called for this use}"""

    def __init__(self, used, values, names, given):
        self.used, self.values, self.names, self.given = used, values, names, given       # used: where; given: every name the values mention

    def fail(self, message):
        refuse(self.d, message)

    def plain(self, n, own, what):
        """the name that stands for n, where only a name can stand"""
        if n in own:
            return own[n]
        first, _, rest = n.partition(".")
        if first in own:
            return own[first] + n[len(first):]
        if first in self.values:
            v, path = self.values[first], []
            while v[0] == "member":
                path.insert(0, v[2])
                v = v[1]
            if v[0] != "name":
                self.fail(f"{first} {what}, so it must be given a name, not {told(self.values[first])}")
            return ".".join([v[1], *path] + [rest] * bool(rest))
        return self.names.get(first, first) + n[len(first):]

    def bind(self, names, own):
        """names of a loop, a `with` or a function's own: one that a given value mentions, too, gets another name"""
        out = dict(own)
        for n in names:
            new, k = n, 2
            while new in self.given or new != n and new in self.names:
                new, k = f"{n}{k}", k + 1
            out[n] = new
        return out

    def times(self, x, own):
        """is size(a + 1), without brackets around it, a product here: does `size` stand for a value and not for a name?"""
        v = self.values.get(x[1]) if x[0] == "call" and not isinstance(x, Held) and x[1] not in own else None
        return bool(v and v[0] not in ("name", "member") and x[2])

    def tree(self, x, own):
        k = x[0]
        go = lambda y: self.tree(y, own)  # noqa: E731
        if k == "name":
            if x[1] in own:
                return (k, own[x[1]])
            if x[1] in self.values:
                v = self.values[x[1]]
                if v[0] == "text":
                    if colored(v[1]):
                        return colored(v[1])
                    self.fail(f'{x[1]} is the text "{v[1]}" here, and a text can only stand in a label, a title, a picture or an option, not in a formula')
                return v
            return (k, self.names.get(x[1], x[1]))
        if k == "op" and x[1] == "^" and self.times(x[2], own):           # size(a + 1)^2 is size * (a + 1)^2, as everywhere (build.py, products)
            xs = [go(y) for y in x[2][2]]
            return ("op", "*", go(("name", x[2][1])), ("op", "^", xs[0] if len(xs) == 1 else ("group", xs), go(x[3])))
        if k == "op" and x[1] == "/" and (self.times(x[3], own) or x[3][:2] == ("op", "^") and not isinstance(x[3], Held) and self.times(x[3][2], own)):
            n = (x[3] if x[3][0] == "call" else x[3][2])[1]
            self.fail(f"{n}(...) under a / can be read in two ways: write / ({n} * (...))")
        if k == "call" and x[1][0] != "\\":
            if self.times(x, own) or isinstance(x, Held) and self.times(tuple(x), own):      # a value in front of brackets: a product
                xs = [go(y) for y in x[2]]
                return ("op", "*", go(("name", x[1])), xs[0] if len(xs) == 1 else ("group", xs))
            return type(x)((k, self.plain(x[1], own, "is called like a function"), [go(y) for y in x[2]]))
        if k == "slope":
            return (k, self.plain(x[1], own, "is used as a function"), [go(y) for y in x[2]])
        if k == "set":
            return (k, self.plain(x[1], own, "is written with -> in this part"), go(x[2]))
        if k == "row":
            return (k, self.plain(x[1], own, "is used as a table"), x[2])
        if k == "keep":
            return (k, self.plain(x[1], own, "is used as a record"), go(x[2]))
        if k == "add":
            return (k, self.plain(x[1], own, "is used as a record"), [(n, go(v)) for n, v in x[2]])
        if k == "latex":
            return (k, [p if isinstance(p, str) else ("name", self.plain(p[1], own, "stands inside latex \"...\"")) for p in x[1]])
        if k in ("for", "with"):
            inner = self.bind([n for n, _ in x[2]], own)
            return (k, self.tree(x[1], inner), [(inner[n], go(v)) for n, v in x[2]])
        if k == "group":
            xs = [go(y) for y in x[1]]
            if any(does(y) for y in xs):                      # several actions given as one: they are part of these
                return flat_group(xs)
            return (k, xs)
        return over(x, go)

    def text(self, s):
        """${name} in a label or a title: a text goes in as it is, a name stays a name"""
        def f(m):
            n = m.group(1)
            v = self.values.get(n)
            if v is None:
                return "${" + self.names.get(n, n) + "}"
            return self.said(n, v)
        return IN_TEXT.sub(f, s)

    def said(self, n, v):
        if v[0] == "text":
            return v[1]
        if v[0] == "num" or v[0] == "neg" and v[1][0] == "num":
            return flat(v)
        if v[0] == "name":
            return "${" + v[1] + "}"
        if v[0] == "member":
            path = flat(v).split(".")
            if all(re.fullmatch(r"\w+", p) for p in path) and path[-1] not in ("x", "y", "length", "total"):
                name = path[0]
                for p in path[1:]:
                    name = joined(name, p)
                return "${" + name + "}"
        self.fail(f"a label can only show a name, and {n} is {told(v)} here: name it in the part (num shown = {n}) and write ${{shown}}")

    def note(self, s):
        def f(m):
            n = m.group(1) or m.group(2)
            v = self.values.get(n)
            new = self.names.get(n, n) if v is None else v[1] if v[0] in ("text", "name") else flat(v)
            return new if v and v[0] == "text" else m.group().replace(n, new)
        return IN_NOTE.sub(f, s)

    def field(self, name, v):
        if isinstance(v, str):
            return self.text(v)
        if v[0] == "json":
            return ("json", self.json(v[1]))
        if v[0] == "name" and v[1] in self.values:            # label: text   show: visible
            given = self.values[v[1]]
            if given[0] == "text":
                return given[1]
            if name in ("label", "picture"):
                return self.said(v[1], given)
            if given in (("word", "yes"), ("word", "no")):
                return ("json", given[1] == "yes")
        return self.tree(v, {})

    def json(self, v):
        if isinstance(v, dict):
            return {a: self.json(b) for a, b in v.items()}
        if isinstance(v, list):
            return [self.json(b) for b in v]
        return IN_TEXT.sub(lambda m: "${" + self.plain(m.group(1), {}, "stands inside json \"...\"") + "}", v) if isinstance(v, str) else v

    def declaration(self, d):
        """a declaration of the part as it stands for this use"""
        self.d = {**d, "used": self.used}
        out, own = dict(d), {}
        if d.get("params") is not None:
            own = self.bind(d["params"], {})
            out["params"] = [own[p] for p in d["params"]]
        k = d["kind"]
        if k == "note":
            out["text"] = self.note(d["text"])
        elif d.get("name") and k in ("draw", "image", "folder") or d.get("nameless"):
            out["name"] = self.text(d["name"])
        elif d.get("name"):
            out["name"] = self.names[d["name"]]
        if isinstance(d.get("body"), tuple):
            out["body"] = self.tree(d["body"], own)
        if "slider" in d:
            out["slider"] = [self.tree(x, {}) for x in d["slider"]]
        if "cond" in d:
            out["cond"] = self.tree(d["cond"], {})
        if "args" in d:
            out["args"] = [(n, self.given_on(x)) for n, x in d["args"]]
        if "steps" in d:
            out["steps"] = [(w and self.tree(w, {}), b and self.tree(b, {})) for w, b in d["steps"]]
        if d.get("repeat"):
            out["repeat"] = self.tree(d["repeat"], {})
        if "fields" in d:
            out["fields"] = {n: self.field(n, v) for n, v in d["fields"].items()}
        if "items" in d:
            if k in ("enum", "table", "record"):
                out["items"] = [y if y["kind"] == "note" else {**y, "body": self.tree(y["body"], {})} for y in d["items"]]
            else:
                out["items"] = [self.declaration(y) for y in d["items"]]
        if out.pop("later", False):
            settle(out, lambda message: refuse({**d, "used": self.used}, message))
        return out

    def given_on(self, x):
        """a value handed on to another part"""
        if x[0] == "text":
            return ("text", self.text(x[1]))
        if x[0] == "name" and x[1] in self.values:
            return self.values[x[1]]
        return self.tree(x, {})


def does(x):
    """does a tree show by itself that it is an action?"""
    k = x[0]
    return k in ("set", "add", "keep") or k == "group" and any(map(does, x[1])) or k == "when" and any(does(v) for _, v in x[1]) or \
        k in ("for", "with") and does(x[1])


def told(v):
    if v[0] == "text":
        return f'the text "{v[1]}"'
    if does(v):
        return "an action"
    s = flat(v)
    return s if len(s) < 40 else s[:37] + "..."


# ------------------------------------------------------------------------------------------------ uses
class Parts:
    def __init__(self, everything):
        self.parts, self.count, self.uses, self.private = {}, {}, {}, {}      # private: {a name of a use without a name: (the use, the part's own name)}
        self.holds, self.named, self.every_use, self.sequences = {}, [], [], []                       # {sell: {spot: sellSpot}}; [the uses with a name, as they are written]
        self.taken = set()
        for d in walk(everything):
            if d["kind"] == "part":
                if d["name"] in self.parts:
                    b = self.parts[d["name"]]
                    refuse(d, f"the part {d['name']} is written twice (also {b['file']}:{b['line']})")
                self.parts[d["name"]] = d
            if d.get("name") and d["kind"] in NAMED:
                self.taken.add(d["name"])
        for d in walk(everything):
            if d.get("name") in self.parts and d["kind"] in NAMED:
                b = self.parts[d["name"]]
                refuse(d, f"{d['name']} is the name of a part ({b['file']}:{b['line']}): choose another one")

    def as_use(self, d):
        """button(1, 2) and ok = button(1, 2) could be calls of a function: with a part of that name they are uses"""
        if d["kind"] == "use":
            if d["of"] not in self.parts:
                import difflib
                near = difflib.get_close_matches(d["of"], list(self.parts), 1, 0.6)
                refuse(d, f"there is no part called {d['of']}" + (f" (did you mean {near[0]}?)" if near else f": write `part {d['of']}(...)` with its lines under it"))
            return d
        x = d.get("body")
        if d["kind"] not in ("draw", "define", "action") or not isinstance(x, tuple) or x[0] != "call" or x[1] not in self.parts:
            return d
        if d["kind"] == "draw" and d.get("name") is not None:
            refuse(d, f"{x[1]} is a part, not something to show: write `{x[1]}(...)`, or `part {'name'} = {x[1]}(...)`")
        if d.get("params") is not None or d.get("var"):
            refuse(d, f"{x[1]} is a part, not a value: write `part {d['name']} = {x[1]}(...)`")
        if d.get("fields") or "slider" in d or d.get("shown"):
            refuse(d, f"nothing can stand under a use of a part: give {x[1]} a parameter for it")
        return {**{k: v for k, v in d.items() if k not in ("body", "fields")}, "kind": "use", "of": x[1], "name": d.get("name"), "args": [(None, y) for y in x[2]]}

    def values(self, d, part):
        """{parameter: value} of a use"""
        names = [n for n, _ in part["params"]]
        like = f"{d['of']}({', '.join(n if v is None else f'{n} = {told(v)}' for n, v in part['params'])})"
        out, by_name = {}, False
        for k, (n, v) in enumerate(d["args"]):
            if n is None:
                if by_name:
                    refuse(d, f"after a value with a name, every value needs its name: {like}")
                if k >= len(names):
                    refuse(d, f"too many values: {like}")
                n = names[k]
            else:
                by_name = True
                if n not in names:
                    import difflib
                    near = difflib.get_close_matches(n, names, 1, 0.5)
                    refuse(d, f"the part {d['of']} has no {n}" + (f" (did you mean {near[0]}?)" if near else f": {like}"))
            if n in out:
                refuse(d, f"{n} is given twice")
            out[n] = v
        missing = [n for n, v in part["params"] if v is None and n not in out]
        if missing:
            refuse(d, f"{' and '.join(missing)} {'is' if len(missing) == 1 else 'are'} missing: {like}")
        for n, v in part["params"]:                           # what isn't given; it may use the ones before it
            if n not in out:
                f = Fill(f"{d['file']}:{d['line']}", dict(out), {}, set())
                f.d = part
                out[n] = f.given_on(v)
        return out

    def names_of(self, items):
        """the names a part defines"""
        out = []
        for y in items:
            if y["kind"] in NAMED and y.get("name") and not y.get("nameless"):
                out.append((y["name"], y))
            if y["kind"] in ("folder", "when"):
                out += self.names_of(y["items"])
        return out

    def expand(self, items, inside=(), held=None):
        """a list of declarations without uses; inside: the parts this stands in; held: "when" or "folder" around it"""
        out = []
        for d in items:
            if d["kind"] == "part":
                if inside:
                    refuse(d, "a part can't be written inside a part: write it beside it, and use it here")
                if held == "when":
                    refuse(d, "a part can't be written inside a when: write it outside, and use it here")
                continue
            d = self.as_use(d)
            if d["kind"] == "use":
                out += self.use(d, inside, held)
            elif d["kind"] in ("folder", "when"):
                out.append({**d, "items": self.expand(d["items"], inside, d["kind"])})
            else:
                out.append(d)
        return out

    def use(self, d, inside, held):
        part = self.parts[d["of"]]
        if d.get("typeWord") not in (None, "part"):
            refuse(d, f"{d['name']} is a part, not a {d['typeWord']}: write `part {d['name']} = {d['of']}(...)`")
        if d["of"] in inside:
            refuse(d, "a part can't use itself: " + " -> ".join([*inside[inside.index(d["of"]):], d["of"]]))
        self.uses[d["of"]] = self.uses.get(d["of"], 0) + 1
        values = self.values(d, part)
        own = self.names_of(part["items"])
        params = [n for n, _ in part["params"]]
        seen = {}
        for n, y in own:
            if n in params:
                refuse(y, f"{n} is a parameter of the part {part['name']}, so the part can't define it, too")
            if n in seen:
                refuse(y, f"{n} is defined twice in the part {part['name']} (also {seen[n]['file']}:{seen[n]['line']})")
            seen[n] = y
        call = d["name"]
        if call is None:
            k = self.count.get(d["of"], 0)
            while True:
                k += 1
                call = f"{d['of']}{k}"
                if call not in self.taken and not any(joined(call, n) in self.taken for n in seen):
                    break
            self.count[d["of"]] = k
        names = {n: joined(call, n) for n in seen}
        if d["name"] is None:
            self.private.update({new: (d, n) for n, new in names.items()})
        else:
            if call in self.holds:
                refuse(d, f"{call} is defined twice")
            self.holds[call] = names
            self.every_use.append(d)
            if not d.get("used"):
                self.named.append(d)
        given = set().union(set(), *(spoken(v) for v in values.values()))
        used = f"{d['file']}:{d['line']}"
        out = []
        for y in part["items"]:
            if y["kind"] in ("folder", "when") and held:
                if y["kind"] == "folder":
                    refuse(d, f"the part {d['of']} holds a folder, and folders can't stand in {'a when' if held == 'when' else 'folders'}: use it outside of one")
            z = Fill(used, values, names, given).declaration(y)
            if held == "when" and z["kind"] == "draw" and z["body"][0] == "compare":
                refuse(d, f"the part {d['of']} draws an equation or inequality, which can't stand in a when")
            out.append(self.marked(z, used, names))
        return self.expand(out, (*inside, d["of"]), held)

    def marked(self, z, used, names):
        """for messages: where it is used, and what the part itself calls it"""
        z["used"] = f"{z['used']}, {used}" if z.get("used") else used
        if z["kind"] in NAMED and z.get("name") and not z.get("nameless"):
            z["own"] = next((k for k, v in names.items() if v == z["name"]), z["name"])
        if z["kind"] in ("folder", "when"):
            z["items"] = [self.marked(y, used, names) for y in z["items"]]
        return z


    def cards(self, file):
        """for the editor: {name: {"kind": "part" | "use" | "sequence", "text", "line"}}"""
        out = {n: {"kind": "part", "line": d["line"], "text": f"part {n}(" + ", ".join(m if v is None else f"{m} = {told(v)}" for m, v in d["params"]) + ")",
                   "used": self.uses.get(n, 0), "holds": [m for m, _ in self.names_of(d["items"])]} for n, d in self.parts.items() if d["file"] == file}
        out.update({d["name"]: {"kind": "use", "line": d["line"], "text": f"part {d['name']} = {d['of']}(...)", "of": d["of"], "holds": list(self.holds[d["name"]])}
                    for d in self.named if d["file"] == file})
        out.update({d["name"]: {"kind": "sequence", "line": d["line"], "text": f"sequence {d['name']}", "holds": list(OF_SEQUENCE), "about": {n: s[0].upper() + s[1:] + "." for n, s in OF_SEQUENCE.items()}} for d in self.sequences if d["file"] == file})
        return out

    def notes(self):
        """what is written and never used: it wasn't checked, or never runs"""
        out = [f"{d['file']}:{d['line']}: the part {n} is never used, so what is in it wasn't checked" for n, d in self.parts.items() if not self.uses.get(n)]
        return out + [f"{d['file']}:{d['line']}: nothing starts the sequence {d.get('own') or d['name']}: write {d.get('own') or d['name']} in an action or a click"
                      for d in self.sequences if d["name"] not in self.mentioned]


def walk(items):
    for d in items:
        yield d
        if d["kind"] in ("folder", "when"):
            yield from walk(d["items"])


# ------------------------------------------------------------------------------------------------ sequences
def member(d, n, what, **more):
    """a definition of the sequence d: d.running"""
    base = {k: d[k] for k in ("line", "file", "used") if k in d}
    return {**base, "kind": "define", "name": joined(d["name"], n), "fields": {}, "made": True, "body": what, **more}


def played(d):
    """the definitions of a sequence: payCards starts it; its Step, Began, Due and Next do the rest (see with_ticker)"""
    me, steps = d["name"], list(d["steps"])
    if steps[-1][1] and d.get("repeat") not in (None, ("word", "no"), ("word", "yes")):
        steps.append((None, None))                            # the condition is asked in a run of its own: it has to see what the last step wrote
    step, clock, began, time = (("name", n) for n in (joined(me, "step"), joined(me, "clock"), joined(me, "began"), TIME))
    for _, b in steps:
        for y in doings(b) if b else ():
            if y in ((me,), (joined(me, "stop"),)) or y == (f"{me}.stop",):
                refuse(d, f"{me} {'starts' if y == (me,) else 'stops'} itself: write `repeat: yes` or `repeat: some condition` under it instead")
    base = {k: d[k] for k in ("line", "file", "used", "own") if k in d}
    compare = lambda a, sign, b: ("compare", [a, sign, b])  # noqa: E731
    nth = lambda n: compare(step, "=", ("num", str(n)))  # noqa: E731
    out = [{**base, "kind": "action", "name": me, "fields": {}, "body": ("group", [("set", step[1], ONE), ("set", began[1], time)])},
           member(d, "step", ZERO, var=True), member(d, "began", ZERO, var=True), member(d, "clock", ("op", "-", time, began)),
           member(d, "running", compare(step, ">", ZERO)),
           member(d, "stop", ("set", step[1], ZERO), kind="action")]
    waits = [w or ZERO for w, _ in steps]
    wait = ("when", [(nth(n), w) for n, w in enumerate(waits, 1)], None)
    if len(waits) == 1:
        wait = waits[0]
    out.append(member(d, "wait", wait))
    out.append(member(d, "due", ("and", [compare(step, ">", ZERO), compare(clock, ">=", ("name", joined(me, "wait")))])))
    cases = []
    for n, (_, b) in enumerate(steps, 1):
        after = ("num", str(n + 1))
        if n == len(steps):
            r = d.get("repeat")
            after = ZERO if r in (None, ("word", "no")) else ONE if r == ("word", "yes") else ("when", [(r, ONE)], ZERO)
        cases.append((nth(n), flat_group([*([b] if b else []), ("set", step[1], after)])))
    next_ = cases[0][1] if len(cases) == 1 else ("when", cases, None)
    out.append(member(d, "next", flat_group([next_, ("set", began[1], ("op", "+", began, ("name", joined(me, "wait"))))]), kind="action", sequence=f"the sequence {d.get('own') or me}"))
    return out


def doings(b):
    """the names an action runs, itself (not what those run)"""
    out = []
    if b[0] in ("name", "call"):
        out.append((b[1],))
    if b[0] == "member":
        out.append((flat(b),))
    for y in [v for _, v in b[1]] + [b[2]] * bool(b[2]) if b[0] == "when" else b[1] if b[0] == "group" else [b[1]] if b[0] in ("with", "for") else ():
        out += doings(y)
    return out


LATE = "sequencesLate"                                        # the time of the runs the sequences took for themselves
TIME = "sequencesTime"                                        # goes on while a sequence runs. Only the ticker writes it: what the ticker does may start a sequence again


def with_ticker(items, sequences):
    """the ticker that plays them. A step that is due has a run of the ticker for itself, so it can never write what something else
    writes at that moment; the time of that run is added to the next one"""
    old = next((d for d in walk(items) if d["kind"] == "every"), None)
    late, dt = ("name", LATE), ("word", "dt")
    both = ("op", "+", dt, late)

    def longer(x):
        return both if x == dt else over(x, longer)
    going = [("compare", [("name", joined(s["name"], "step")), ">", ZERO]) for s in sequences]
    goes_on = ("when", [(going[0] if len(going) == 1 else ("or", going), ("set", TIME, ("op", "+", ("name", TIME), both)))], None)
    usual = flat_group([*([longer(old["body"])] if old else []), goes_on, ("set", LATE, ZERO)])
    due = [(("name", joined(s["name"], "due")), ("group", [("name", joined(s["name"], "next")), ("set", LATE, both)])) for s in sequences]
    body = ("when", due, usual)
    if old:
        old["body"] = body
    else:
        items.append({"kind": "every", "fields": {}, "body": body, "line": sequences[0]["line"], "file": sequences[0]["file"], "made": True})
    for n in (TIME, LATE):
        items.append({"kind": "define", "name": n, "var": True, "fields": {}, "body": ZERO, "line": sequences[0]["line"], "file": sequences[0]["file"], "made": True})


class Dots:
    """sell.spot -> sellSpot, for the uses of parts and for sequences (enum, table and record: groups.py)"""

    def __init__(self, holds, kinds):
        self.holds, self.kinds = holds, kinds                 # kinds: {sell: "the part button" or None for a sequence}

    def name(self, group, n):
        if n not in self.holds[group]:
            import difflib
            has = [x for x in self.holds[group]]
            near = difflib.get_close_matches(n, has, 1, 0.6)
            refuse(self.d, f"{group} has no {n}" + (f" (did you mean {near[0]}?)" if near else f": it has {', '.join(has[:8]) or 'nothing with a name'}"))
        return self.holds[group][n]

    def path(self, s, own):
        """sell.spot, dialog.ok.spot, held.price: as far as it leads into a part"""
        first, *rest = s.split(".")
        while rest and first in self.holds and first not in own:
            first = self.name(first, rest.pop(0))
        return ".".join([first, *rest])

    def go(self, x, own):
        k = x[0]
        f = lambda y: self.go(y, own)  # noqa: E731
        if k == "member":
            inner = f(x[1])
            return ("name", self.name(inner[1], x[2])) if inner[0] == "name" and inner[1] in self.holds and inner[1] not in own else (k, inner, x[2])
        if k == "dot":
            inner = f(x[1])
            if inner[0] == "name" and inner[1] in self.holds and inner[1] not in own:       # sell.score(3), a function of the part
                return ("call", self.name(inner[1], x[2]), [f(y) for y in x[3]])
            return (k, inner, x[2], [f(y) for y in x[3]])
        if k in ("call", "set", "add", "keep", "slope") and isinstance(x[1], str) and "." in x[1]:
            n = self.path(x[1], own)
            if k == "call" and "." in n:
                refuse(self.d, f"nothing is called {x[1]}")
            x = (k, n, *x[2:])
        if k in ("for", "with"):
            return (k, self.go(x[1], own | {n for n, _ in x[2]}), [(n, f(v)) for n, v in x[2]])
        if k == "latex":
            return x
        return over(x, f)

    def bare(self, x, own):
        """sell alone is no value"""
        k = x[0]
        if k in ("name", "call", "set") and self.kinds.get(x[1]) and x[1] not in own:
            has = list(self.holds[x[1]])
            refuse(self.d, f"{x[1]} is a use of {self.kinds[x[1]]}, not a value" + (f": write what of it, like {x[1]}.{has[0]}" if has else ""))
        for y in children(x):
            self.bare(y, own | {n for n, _ in x[2]} if k in ("for", "with") else own)

    def all(self, items):
        for d in items:
            self.d, own = d, frozenset(d.get("params") or ())

            def f(x):
                x = self.go(x, own)
                self.bare(x, own)
                return x
            each_formula(d, f)
            if d["kind"] in ("folder", "when"):
                self.all(d["items"])


def each_formula(d, f):
    """as in tree.py, but only the declaration itself"""
    if isinstance(d.get("body"), tuple):
        d["body"] = f(d["body"])
    if "slider" in d:
        d["slider"] = [f(x) for x in d["slider"]]
    if d.get("fields"):
        d["fields"] = {k: f(v) if isinstance(v, tuple) and v[0] != "json" else v for k, v in d["fields"].items()}
    if isinstance(d.get("cond"), tuple):
        d["cond"] = f(d["cond"])
    if d["kind"] in ("enum", "table", "record"):
        for y in d["items"]:
            each_formula(y, f)


def put_in_place(items):
    """(the declarations of a whole source without parts, uses and sequences, Parts)"""
    parts = Parts(items)
    cannot = {"every": "the ticker can't stand in a part: write an action in it, and run that in the ticker",
              "include": "include can't stand in a part", "raw": "raw can't stand in a part"}
    for d in list(walk(items)):
        for y in walk(d["items"]) if d["kind"] == "part" else ():
            if y["kind"] in cannot:
                refuse(y, cannot[y["kind"]])
    outside = list(walk(items))
    items = parts.expand(items)
    private = parts.private
    if private:
        for d in outside:
            for x in trees_of(d):
                for n in names_in(x):
                    if n in private:
                        use, own = private[n]
                        refuse(d, f"{n} belongs to a use of the part {use['of']} without a name: write `part name = {use['of']}(...)` there, and `name.{own}` here")
    sequences = []

    def play(ds):
        out = []
        for d in ds:
            if d["kind"] == "sequence":
                sequences.append(d)
                out += played(d)
            else:
                out.append({**d, "items": play(d["items"])} if d["kind"] in ("folder", "when") else d)
        return out
    items = play(items)
    kinds = {}
    if sequences:
        parts.sequences, parts.mentioned = sequences, {n for d in walk(items) for x in trees_of(d) for n in names_in(x)}
        with_ticker(items, sequences)
        for s in sequences:
            parts.holds[s["name"]] = {n: joined(s["name"], n) for n in OF_SEQUENCE}
    of = {d["name"]: d for d in parts.every_use}
    for n, d in of.items():
        kinds[n] = f"the part {d['of']}"
    twice = {d["name"]: d for d in walk(items) if d.get("name") and d["kind"] in ("define", "action", "enum", "table", "record") and not d.get("nameless")}
    for n, d in of.items():
        if n in twice:
            refuse(d, f"{n} is defined twice (also {twice[n]['file']}:{twice[n]['line']})")
    if parts.holds:
        Dots(parts.holds, kinds).all(items)
    return items, parts


def trees_of(d):
    out = [d["body"]] if isinstance(d.get("body"), tuple) and d["body"][0] != "text" else []
    out += [v for v in (d.get("fields") or {}).values() if isinstance(v, tuple) and v[0] != "json"]
    out += [v for _, v in d.get("args", ()) if v[0] != "text"] + [y for s in d.get("steps", ()) if isinstance(s, tuple) for y in s if y]
    return out + ([d["cond"]] if isinstance(d.get("cond"), tuple) else [])
