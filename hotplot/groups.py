"""enum, table, record and `when` blocks (plugin/skills/hotplot/manual/data.md): declarations that stand for several others.

`screen.shop` is the name `screenShop`: a group is only another way to write definitions whose names start alike.

apart(d)              a group of the source -> the definitions, drawings ... it stands for
resolve(decls)        dotted names, row names, held.add(...) and held.keep(...) -> plain names and `->`
arrange(items, ...)   for an import: definitions and drawings that belong together -> groups
dot(decls, lists)     for an import: plain names -> dotted ones
"""
import difflib
import re

from .tree import children, over

GROUPS = ("enum", "table", "record")
ONE, ZERO = ("num", "1"), ("num", "0")


def joined(group, part):
    return group + part[0].upper() + part[1:]


# ------------------------------------------------------------------------------------------------ source -> definitions
def apart(d, conds=()):
    """[declaration] in place of d; conds: the conditions of the `when` blocks around it, outermost first"""
    k = d["kind"]
    if k == "when":
        return [y for x in d["items"] for y in apart(x, (*conds, d["cond"]))]
    if k in GROUPS:
        return [{**x, "name": joined(d["name"], x["name"]), "group": (k, d["name"], x["name"]), "rows": d.get("rows")}
                if x["kind"] == "define" else x for x in d["items"]]
    if k == "folder":
        return [{**d, "items": [y for x in d["items"] for y in apart(x)]}]
    if "show" in (d.get("fields") or {}):                     # show: money > 3
        conds = (*conds, d["fields"]["show"])
        d = {**d, "fields": {a: v for a, v in d["fields"].items() if a != "show"}}
    if conds and k == "image":
        fields = dict(d.get("fields") or {})
        fields["center"] = under(conds, fields.get("center") or ("group", [ZERO, ZERO]))
        return [{**d, "fields": fields}]
    if conds and (k == "draw" or d.get("shown")):
        return [{**d, "body": under(conds, d["body"])}]
    return [d]


def under(conds, x):
    for c in reversed(conds):
        x = ("when", [(c, x)], None)
    return x


class Groups:
    def __init__(self, decls):
        self.parts, self.rows, self.kinds, self.at = {}, {}, {}, {}
        for d in decls:
            if d.get("group"):
                kind, name, part = d["group"]
                self.parts.setdefault(name, []).append(part)
                self.kinds[name] = kind
                self.at.setdefault(name, d)
                if d.get("rows"):
                    self.rows[name] = {r: ("num", str(n)) for n, r in enumerate(d["rows"], 1)}


def places(d):
    """[(dict, key)]: every formula of a declaration (sliders left out: they hold numbers)"""
    return [(d, "body")] * (d.get("body") is not None) + [
        (d["fields"], k) for k, v in (d.get("fields") or {}).items() if not isinstance(v, str) and v[0] != "json"]


def resolve(decls):
    """in place; returns [(declaration, message)]"""
    g, bad, names = Groups(decls), [], {}
    for d in decls:
        if d["kind"] == "define" or d["kind"] == "action" and not d.get("nameless"):
            names.setdefault(d["name"], d)
    g.names = names
    for n, d in g.at.items():
        if n in names:
            bad.append((d, f"the {g.kinds[n]} {n} has the name of a definition ({names[n]['file']}:{names[n]['line']})"))
    for d in decls:
        w = Resolve(g, lambda m, d=d: bad.append((d, m)))
        for where, k in places(d):
            where[k] = w.go(where[k], frozenset(d.get("params") or ()))
    return bad


def near(name, names):
    found = difflib.get_close_matches(name, list(names), 1, 0.6)
    return f" (did you mean {found[0]}?)" if found else ""


class Resolve:
    def __init__(self, groups, say):
        self.g, self.say = groups, say

    def name(self, group, part):
        if part not in self.g.parts[group]:
            self.say(f"the {self.g.kinds[group]} {group} has no {part}" + near(part, self.g.parts[group]))
        return joined(group, part)

    def go(self, x, own):
        k, g = x[0], self.g
        f = lambda y: self.go(y, own)  # noqa: E731
        if k == "member" and x[1][0] == "name" and x[1][1] in g.parts and x[1][1] not in own:
            return ("name", self.name(x[1][1], x[2]))
        if k == "row":
            rows = g.rows.get(x[1])
            if x[1] in own or rows is None:
                self.say(f"{x[1]} is not a table with names for its rows")
            elif x[2] not in rows:
                self.say(f'the table {x[1]} has no row "{x[2]}"' + near(x[2], rows))
            else:
                return rows[x[2]]
            return ZERO
        if k == "set" and "." in x[1]:
            group, part = x[1].split(".", 1)
            if group not in g.parts or group in own:
                self.say(f"{group} has no {part}: it is not a record" if group in g.names else f"nothing is called {group}")
                return ("group", [])
            return (k, self.name(group, part), f(x[2]))
        if k in ("add", "keep"):
            return self.resize(x, own)
        if k == "group":                                      # what add and keep write belongs to the statements around them
            out = []
            for y in x[1]:
                z = f(y)
                out += z[1] if y[0] in ("add", "keep") and z[0] == "group" else [z]
            return (k, out)
        if k in ("for", "with"):
            return (k, self.go(x[1], own | {n for n, _ in x[2]}), [(n, f(v)) for n, v in x[2]])
        return over(x, f)

    def resize(self, x, own):
        k, group = x[0], x[1]
        if self.g.kinds.get(group) != "record" or group in own:
            self.say(f"{group} is not a record")
            return ("group", [])
        parts = self.g.parts[group]
        if k == "keep":
            c = self.go(x[2], own)
            new = {p: ("at", ("name", joined(group, p)), [c]) for p in parts}
        else:
            given = [p for p, _ in x[2]]
            for p in sorted(set(given)):
                self.name(group, p)
                if given.count(p) > 1:
                    self.say(f"{group}.add gives {p} twice")
            missing = [p for p in parts if p not in given]
            if missing:
                self.say(f"{group}.add needs a value for every list: {', '.join(missing)} missing")
            new = {p: ("call", "\\join", [("name", joined(group, p)), self.go(v, own)]) for p, v in x[2]}
        sets = [("set", joined(group, p), new[p]) for p in parts if p in new]
        return sets[0] if len(sets) == 1 else ("group", sets)


def resized(x):
    """the lists that an action makes longer or shorter by itself: `ids -> ids[ids > 3]`, `ids -> join(ids, 5)`"""
    out = set()
    if x[0] == "set":
        v, me = x[2], ("name", x[1])
        if v[0] == "at" and v[1] == me and len(v[2]) == 1 and v[2][0][0] in ("compare", "and", "or", "not", "differs") or \
                v[0] == "call" and v[1] == "\\join" and me in v[2]:
            out.add(x[1])
    for y in children(x):
        out |= resized(y)
    return out


def doings(d):
    """the actions of a declaration: its own body and its click"""
    return [x for x in ([d.get("body")] if d["kind"] in ("action", "every") else []) + [(d.get("fields") or {}).get("click")] if x]


def uneven(decls, records, writes):
    """[(declaration, message)]: an action that changes the length of some lists of a record and never writes another one.
    records: {name: [definition]}; writes(x): the names an action writes, with the actions it runs"""
    bad = []
    for d in decls:
        for x in doings(d):
            now = resized(x)
            for name, lists in records.items() if now else ():
                changed = [n for n in lists if n in now]
                left = [n for n in lists if n not in writes(x)] if changed else []
                if left:
                    bad.append((d, f"{changed[0]} changes its length here, but {', '.join(left)} of the same record {name} "
                                   f"{'does' if len(left) == 1 else 'do'} not (use {name}.add or {name}.keep)"))
    return bad


# ------------------------------------------------------------------------------------------------ definitions -> source
def start_of(d):
    """the words of a name without the last one: handTypeBaseChips -> [hand, Type, Base]"""
    w = re.findall(r"^[a-z0-9]+|[A-Z][a-z0-9]*", d["name"])
    return w[:-1] if "".join(w) == d["name"] else []


def alike(a, b):
    n = 0
    while n < min(len(a), len(b)) and a[n] == b[n]:
        n += 1
    return a[:n]


def size(d):
    return len(d["body"][1]) if d["body"][0] == "list" else None


def bare(d):
    return d["kind"] == "define" and not d.get("fields") and "slider" not in d and not d.get("shown") and d.get("params") is None


def runs(items, fits, notes):
    """[(first, last, group name)]: stretches of definitions whose names start alike and that fit(before or None, next)"""
    out, now = [], None
    for n, d in enumerate(items):
        if d["kind"] == "note" and notes:
            continue
        w = start_of(d) if bare(d) and fits(None, d) else []
        if now and w and alike(now[2], w) and fits(items[now[1]], d):
            now = (now[0], n, alike(now[2], w))
            continue
        out.append(now)
        now = (n, n, w) if w else None
    return [(a, b, "".join(p)) for a, b, p in filter(None, out + [now]) if b > a]


def arrange(items, everything, taken, writes):
    """the declarations of one folder with groups in it. taken: names no group may have (added to)"""
    where = {}
    for n, d in enumerate(everything):
        for x in doings(d):
            for name in resized(x):
                where.setdefault(name, set()).add(n)

    def value(d):
        return int(d["body"][1]) if d["body"][0] == "num" and d["body"][1].isdigit() and not d.get("var") else None

    def enum(a, d):
        return value(d) is not None and (a is None or value(d) == value(a) + 1)

    def table(a, d):
        return not d.get("var") and (size(d) or 0) > 2 and (a is None or size(a) == size(d)) and \
            all(y[0] == "num" or y[0] == "neg" and y[1][0] == "num" for y in d["body"][1])

    def record(a, d):                                         # the same actions change their length
        return bool(d.get("var")) and size(d) is not None and d["name"] in where and (a is None or where[a["name"]] == where[d["name"]])

    found = [("enum", *r) for r in runs(items, enum, True) if r[1] - r[0] > 1 and value(items[r[0]]) < 2]
    found += [("table", *r) for r in runs(items, table, False)] + [("record", *r) for r in runs(items, record, True)]
    groups = {}
    for kind, a, b, name in sorted(found, key=lambda r: (r[1] - r[2], r[1])):
        inside = items[a:b + 1]
        lists = [d["name"] for d in inside if d["kind"] == "define"]
        if name in taken or not all(re.match("[A-Z]", n[len(name):]) for n in lists) or \
                kind == "record" and uneven(everything, {name: lists}, writes):
            continue
        taken.add(name)
        groups[a] = (b, {"kind": kind, "name": name, "items": inside})
    out, n = [], 0
    while n < len(items):
        b, d = groups.get(n, (n, items[n]))
        out.append(d)
        n = b + 1
    return blocks(out)


def shown(d):
    """where a drawing says whether it is there: (dict, key), else None"""
    if d["kind"] == "image":
        return (d["fields"], "center") if "center" in d["fields"] else None
    return (d, "body") if d["kind"] == "draw" or d.get("shown") else None


def first_condition(d):
    """the condition a drawing hangs on"""
    p = shown(d)
    x = p[0][p[1]] if p else ("num",)
    return x[1][0][0] if x[0] == "when" and len(x[1]) == 1 and x[2] is None and x[1][0][0][0] == "compare" else None


def blocks(items):
    """three or more drawings after each other with the same condition -> a `when` block (and again inside it)"""
    out, n = [], 0
    while n < len(items):
        c = first_condition(items[n])
        last, many = n, 1
        for m in range(n + 1, len(items) if c else 0):
            if first_condition(items[m]) == c:
                last, many = m, many + 1
            elif shown(items[m]) or items[m]["kind"] not in ("note", "define"):
                break
        if many < 3:
            out.append(items[n])
            n += 1
            continue
        for d in items[n:last + 1]:
            if shown(d):
                where, k = shown(d)
                where[k] = where[k][1][0][1]
        out.append({"kind": "when", "cond": c, "items": blocks(items[n:last + 1])})
        n = last + 1
    return out


def inner(items):
    """every group and block in a list of declarations"""
    for d in items:
        if d["kind"] in (*GROUPS, "when", "folder"):
            yield d
            yield from inner(d["items"])


class Dot:
    """plain names -> dotted ones; -> held.add and held.keep, where they are the same"""

    def __init__(self, groups):
        self.part, self.lists = {}, {}
        for g in groups:
            names = [d["name"] for d in g["items"] if d["kind"] == "define"]
            for n in names:
                p = n[len(g["name"]):]
                self.part[n] = (g["name"], p[0].lower() + p[1:])
            if g["kind"] == "record":
                self.lists[g["name"]] = names

    def go(self, x, own):
        k = x[0]
        f = lambda y: self.go(y, own)  # noqa: E731
        if k == "name" and x[1] in self.part and x[1] not in own and self.part[x[1]][0] not in own:
            group, part = self.part[x[1]]
            return ("member", ("name", group), part)
        if k == "group":
            return self.statements(x[1], own)
        if k == "set":
            group, part = self.part.get(x[1], (None, None))
            return (k, f"{group}.{part}" if group and group not in own else x[1], f(x[2]))
        if k in ("for", "with"):
            return (k, self.go(x[1], own | {n for n, _ in x[2]}), [(n, f(v)) for n, v in x[2]])
        return over(x, f)

    def statements(self, xs, own):
        out, n = [], 0
        while n < len(xs):
            group = self.part.get(xs[n][1], (None,))[0] if xs[n][0] == "set" else None
            lists = self.lists.get(group, []) if group not in own else []
            sets = xs[n:n + len(lists)]
            whole = bool(lists) and [y[1] if y[0] == "set" else None for y in sets] == lists
            if whole and all(y[2][0] == "at" and y[2][1] == ("name", y[1]) and len(y[2][2]) == 1 and y[2][2] == sets[0][2][2] for y in sets):
                out.append(("keep", group, self.go(sets[0][2][2][0], own)))
            elif whole and all(y[2][:2] == ("call", "\\join") and len(y[2][2]) == 2 and y[2][2][0] == ("name", y[1]) for y in sets):
                out.append(("add", group, [(self.part[y[1]][1], self.go(y[2][2][1], own)) for y in sets]))
            else:
                out.append(self.go(xs[n], own))
                n += 1
                continue
            n += len(lists)
        return out[0] if len(out) == 1 and len(xs) > 1 else ("group", out)


def dot(everything, lists):
    """in place: the declarations and the conditions of the blocks; lists: the lists of declarations they stand in"""
    all_of = [d for ds in lists for d in inner(ds)]
    w = Dot([d for d in all_of if d["kind"] in GROUPS])
    for d in everything:
        for where, k in places(d):
            where[k] = w.go(where[k], frozenset(d.get("params") or ()))
    for d in all_of:
        if d["kind"] == "when":
            d["cond"] = w.go(d["cond"], frozenset())
        elif d["kind"] in GROUPS:                             # a copy with the short name: the definition itself keeps its own
            d["items"] = [{**y, "name": w.part[y["name"]][1]} if y["kind"] == "define" else y for y in d["items"]]
