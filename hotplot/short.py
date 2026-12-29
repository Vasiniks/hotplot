"""Yes/no values: the short forms of the source <-> what Desmos has for them.

A yes/no value is 1 or 0. Desmos can only test a comparison, so (docs/design.md, "What yes/no values become"):

    as a value                                          as a condition
    a > b          {a>b:1,0}                            a>b
    a != b         {a=b:0,1}                            {a=b:0,1}=1
    not a          {a:0,1}                              a=0 for a name, function or list of yes/no values; else {a:0,1}=1
    a and b        {a: b, 0}                            {a:b,0}=1, but `if a and b then v` is {a:{b:v}}
    a or b         {a:1, b}                             {a:1,b}=1
    canBuy         canBuy                               canBuy=1
    yes, no        1, 0

expand() turns the left into the right; a formula without short forms comes out as it went in. shorten() is the way back for
an imported graph: it only writes a short form where expand() gives exactly the same formula again.
"""
from .check import sets_of
from .graphs import Kinds
from .groups import resolve, uneven
from .tree import children, names_in, over

ONE, ZERO = ("num", "1"), ("num", "0")
LOGIC = ("and", "or", "not", "differs", "in")
SAME = {"join", "sort", "shuffle", "unique", "random", "repeat", "max", "min"}           # their result is made of their values
COUNTS = ("total", "max", "min", "join", "sort", "shuffle", "unique", "floor", "ceil", "round", "count", "sign")
PLAIN = ("name", "call", "at")


class Flags:
    """which definitions are yes/no values. held: {name: [(formula, {names of its own})]}, all that a name can be;
    given: the ones declared as such; everything: held of all definitions, for what is never below 0"""

    def __init__(self, held, given=(), everything=None):
        self.given, self.names = set(given), set(held) | set(given)
        every = held if everything is None else everything
        self.counts = set(every)
        while True:
            out = {n for n in self.counts if not all(self.count(x, set(own)) for x, own in every[n])}
            if not out:
                break
            self.counts -= out
        while True:                                           # drop what can be another number, then what nothing shows to be yes/no
            out = {n for n in self.names if n not in self.given and
                   not all(self.grade(x, dict.fromkeys(own, 0)) for x, own in held[n])}
            if out:
                self.names -= out
                continue
            sure, more = set(self.given), True
            while more:
                more = {n for n in self.names - sure if any(self.shown(x, sure, own) for x, own in held[n])
                        or all(any(x == v for x, _ in held[n][1:]) for v in (ONE, ZERO))}        # switched on and off
                sure |= more
            if sure == self.names:
                return
            self.names = sure

    def grade(self, x, env):
        """0: can be any number; 1: only 0 or 1 is written there; 2: a yes/no value"""
        k = x[0]
        if k == "num":
            return int(x in (ONE, ZERO))
        if k in LOGIC or k == "compare" or x in (("word", "yes"), ("word", "no")):
            return 2
        if k == "name":
            return env[x[1]] if x[1] in env else 2 * (x[1] in self.names)
        if k == "call" and x[1][0] != "\\":
            return 2 * (x[1] in self.names)
        if k == "when":
            g = [self.grade(v, env) for _, v in x[1]] + ([self.grade(x[2], env)] if x[2] else [])
            return 2 * (0 not in g)
        if k == "match":
            g = [self.grade(v, env) for _, v in x[2]] + ([self.grade(x[3], env)] if x[3] else [])
            return 2 * (0 not in g)
        if k == "at":
            return self.grade(x[1], env)
        if k in ("for", "with"):
            return self.grade(x[1], self.inside(x, env))
        if k == "op" and x[1] == "-" and x[2] == ONE:         # 1 - seen
            return self.grade(x[3], env)
        if k == "call" and x[1] == "\\sign" and x[2] and self.count(x[2][0], set(env)):          # the sign of a count
            return 2
        if k == "list" or k == "call" and x[1][1:] in SAME and x[2] or k == "op" and x[1] == "*":
            xs = x[1] if k == "list" else [x[2], x[3]] if k == "op" else x[2] if x[1] in ("\\join", "\\max", "\\min") else x[2][:1]
            g = [self.grade(y, env) for y in xs]
            return 0 if 0 in g or not g else max(g)
        return 0

    def count(self, x, own):
        """is this never below 0? own: names that are not definitions"""
        k = x[0]
        if k in LOGIC or k in ("compare", "num", "word", "abs"):
            return True
        if k in ("name", "call") and x[1][0] != "\\":
            return x[1] in self.counts and x[1] not in own
        if k == "call":
            return x[1] == "\\length" or x[1][1:] in COUNTS and all(self.count(y, own) for y in x[2])
        if k == "member":
            return x[2] == "length" or x[2] == "total" and self.count(x[1], own)
        if k == "at":
            return self.count(x[1], own)
        if k in ("for", "with"):
            return self.count(x[1], own | {n for n, _ in x[2]})
        if k == "when":
            return all(self.count(v, own) for _, v in x[1]) and (x[2] is None or self.count(x[2], own))
        return (k == "list" or k == "op" and x[1] in "+*/") and all(self.count(y, own) for y in children(x))

    def inside(self, x, env):
        """the names of a `for` / `with` body"""
        return {**env, **{n: self.grade(v, env) for n, v in x[2]}}

    def shown(self, x, sure, own):
        """does this formula itself make it yes/no (not only a bare 0 or 1)?"""
        k = x[0]
        if k in LOGIC or k == "compare" or k == "when" or k in ("match", "word"):
            return True
        if k in ("name", "call") and x[1] in sure and x[1] not in own:
            return True
        if k in ("at", "for", "with"):
            return self.shown(x[1], sure, own)
        if k == "op" and x[1] == "-":
            return self.shown(x[3], sure, own)
        if k == "call" and x[1] == "\\sign":
            return True
        return k in ("list", "op", "call") and any(self.shown(y, sure, own) for y in children(x))


# ------------------------------------------------------------------------------------------------ short -> Desmos
class Expand:
    def __init__(self, flags):
        self.flags, self.problems = flags, []                 # problems: [(message, the name it is about or None)]
        self.places = []                                      # yes/no values that stand as places in a list: the name, or None

    def whole(self, x, env, drawn=False):
        """a formula; drawn: `draw y = x^2`, whose comparison is the curve or area itself"""
        if drawn and x[0] == "compare":
            return self.cond(x, env)
        if drawn and x[0] in ("for", "with"):
            return (x[0], self.whole(x[1], self.flags.inside(x, env), True), [(n, self.value(v, env)) for n, v in x[2]])
        return self.value(x, env)

    def cond(self, x, env):
        k = x[0]
        if k == "compare":
            return (k, [p if isinstance(p, str) else self.value(p, env) for p in x[1]])
        if k == "in":                                         # how many of the list are it: more than none
            return self.cond(("compare", [("call", "\\total", [("compare", [x[2], "=", x[1]])]), ">", ZERO]), env)
        if k == "latex":
            return x
        if k == "not" and x[1][0] == "in":
            c, sign, _ = self.cond(x[1], env)[1]
            return ("compare", [c, "=", ZERO])
        if k == "not" and x[1][0] in PLAIN:
            self.sure(x[1], env)
            return ("compare", [self.value(x[1], env), "=", ZERO])
        if k not in LOGIC:
            self.sure(x, env)
        return ("compare", [self.value(x, env), "=", ONE])

    def sure(self, x, env):
        if self.flags.grade(x, env) != 2:
            from .syntax import show
            s = show(x)
            self.problems.append((f"a condition compares two values: {s if len(s) < 50 else s[:47] + '...'} is not a yes/no value "
                                  "(write `... > 0` or `... == 1`)", x[1] if x[0] in ("name", "call") and x[1][0] != "\\" and x[1] not in env else None))

    def value(self, x, env):
        k = x[0]
        if k == "word":
            return {"yes": ONE, "no": ZERO}.get(x[1], x)
        if k == "compare":
            return ("when", [(self.cond(x, env), ONE)], ZERO)
        if k == "in":
            return ("when", [(self.cond(x, env), ONE)], ZERO)
        if k == "call" and x[1] == "\\clamp":
            if len(x[2]) != 3:
                self.problems.append((f"clamp takes 3 values, not {len(x[2])}: clamp(value, lowest, highest)", None))
                return ZERO
            v, low, high = (self.value(y, env) for y in x[2])
            return ("call", "\\min", [("call", "\\max", [v, low]), high])
        if k == "differs":
            return ("when", [(("compare", [self.value(x[1], env), "=", self.value(x[2], env)]), ZERO)], ONE)
        if k == "not":
            return ("when", [(self.cond(x[1], env), ZERO)], ONE)
        if k in ("and", "or"):
            for y in x[1]:
                if y[0] not in ("compare", "latex", *LOGIC):
                    self.sure(y, env)
            first, last = x[1][0], x[1][1] if len(x[1]) == 2 else (k, x[1][1:])
            v = self.value(last, env)
            if k == "and":
                return ("when", [(self.cond(first, env), v)], ZERO)
            return ("when", [(self.cond(first, env), ONE)] + (v[1] if v[0] == "when" else []), v[2] if v[0] == "when" else v)
        if k == "when":
            other = x[2] and self.value(x[2], env)
            if len(x[1]) == 1 and x[1][0][0][0] == "and" and small(other):
                v = self.value(x[1][0][1], env)
                for c in reversed(x[1][0][0][1]):
                    v = ("when", [(self.cond(c, env), v)], other)
                return v
            return (k, [(self.cond(c, env), self.value(v, env)) for c, v in x[1]], other)
        if k == "match":
            return ("when", [(("compare", [self.value(x[1], env), "=", self.value(y, env)]), self.value(v, env))
                             for ks, v in x[2] for y in ks], x[3] and self.value(x[3], env))
        if k == "at":
            return (k, self.value(x[1], env), [self.which(y, env) for y in x[2]])
        if k in ("for", "with"):
            return (k, self.value(x[1], self.flags.inside(x, env)), [(n, self.value(v, env)) for n, v in x[2]])
        return over(x, lambda y: self.value(y, env))


    def which(self, x, env):
        """what stands in list[ ]: places, or a condition that picks. [k > 2 for k = other] answers yes or no for each: it picks, too"""
        if x[0] in ("compare", *LOGIC):
            return self.cond(x, env)
        loop = x[1][0] if x[0] == "list" and len(x[1]) == 1 else x
        if loop[0] == "for" and loop[1][0] in ("compare", "in", *LOGIC):
            return ("compare", [self.value(x, env), "=", ONE])
        if self.flags.grade(x, env) == 2 and x[0] != "num":
            self.places.append(x[1] if x[0] == "name" else None)
        return self.value(x, env)


def small(x):
    """an `else` that may be written twice: none, a number, a name"""
    return x is None or x[0] in ("num", "name", "word") or x[0] == "neg" and small(x[1])


# ------------------------------------------------------------------------------------------------ Desmos -> short
class Shorten(Expand):
    """the same walk the other way. `flag`: this place holds a yes/no value, so 1 and 0 are written yes and no"""

    def whole(self, x, env, drawn=False, flag=False):
        if drawn and x[0] == "compare":
            return self.cond(x, env)
        if drawn and x[0] in ("for", "with"):
            return (x[0], self.whole(x[1], self.flags.inside(x, env), True), [(n, self.value(v, env)) for n, v in x[2]])
        return self.value(x, env, flag)

    def cond(self, x, env):
        if x[0] == "latex":
            return x
        p = x[1]
        if len(p) == 3 and p[1] == "=" and p[2] in (ONE, ZERO) and self.flags.grade(p[0], env) == 2:
            v = self.value(p[0], env)
            if p[2] == ONE and v[0] in ("and", "or", "not", "differs") or p[2] == ONE and p[0][0] in PLAIN:
                return v
            if p[0][0] in PLAIN:
                return ("not", v)
        return ("compare", [q if isinstance(q, str) else self.value(q, env) for q in p])

    def value(self, x, env, flag=False):
        k = x[0]
        if flag and x in (ONE, ZERO):
            return ("word", "yes" if x == ONE else "no")
        if k == "when":
            return self.when(x, env, flag)
        if k == "at":
            return (k, self.value(x[1], env), [self.pick(y, env) if y[0] == "compare" else self.value(y, env) for y in x[2]])
        if k in ("for", "with"):
            return (k, self.value(x[1], self.flags.inside(x, env), flag), [(n, self.value(v, env)) for n, v in x[2]])
        if k == "set":
            return (k, x[1], self.value(x[2], env, x[1] in self.flags.given and x[1] not in env))
        return over(x, lambda y: self.value(y, env, flag and k == "list"))

    def pick(self, x, env):
        """a condition in brackets: `prices[soldOut]` would be the prices at the places soldOut, so `== 1` stays there"""
        y = self.cond(x, env)
        return y if y[0] in ("compare", *LOGIC) else ("compare", [y, "=", ONE])

    def when(self, x, env, flag):
        if not x[1]:
            return ("when", [], x[2] and self.value(x[2], env, flag))   # {5}
        cases, other = x[1], x[2]
        (c, v), one = cases[0], len(cases) == 1
        if one and (v, other) == (ONE, ZERO) and c[0] == "compare":
            y = self.cond(c, env)
            if y[0] == "compare":                             # `if canBuy then 1 else 0` is not the same formula as `canBuy`
                return y
        if one and (v, other) == (ZERO, ONE):
            if c[0] == "compare" and len(c[1]) == 3 and c[1][1] == "=":
                a, b = self.value(c[1][0], env), self.value(c[1][2], env)
                y = self.cond(c, env)
                return ("not", y) if y[0] != "compare" else ("differs", a, b)
            return ("not", self.cond(c, env))
        if one and other == ZERO and v[0] != "num" and self.flags.grade(v, env) == 2:
            return chain("and", self.cond(c, env), self.value(v, env))
        if v == ONE and other is not None:
            rest = ("when", cases[1:], other) if len(cases) > 1 else other
            if rest[0] != "num" and self.flags.grade(rest, env) == 2:
                y = self.value(rest, env)
                if y[0] != "when":
                    return chain("or", self.cond(c, env), y)
        if one and v[0] == "when" and len(v[1]) == 1 and v[2] == other and small(other):
            y = self.when(v, env, flag)
            if y[0] == "when" and len(y[1]) == 1:
                return ("when", [(chain("and", self.cond(c, env), y[1][0][0]), y[1][0][1])], y[2])
        out = [(self.cond(c, env), self.value(v, env, flag)) for c, v in cases]
        if one and small(other) and out[0][0][0] == "and":    # that would be read as an `if` in an `if`
            out = [(("compare", [out[0][0], "=", ONE]), out[0][1])]
        return ("when", out, other and self.value(other, env, flag))


def matching(x, act=False):
    """`match` where it can stand (the whole value of a definition, a property or a `->`; a statement) and says it better:
    three or more cases that compare the same thing"""
    k = x[0]
    if k == "when":
        same = [c[1] for c, _ in x[1] if c[0] == "compare" and len(c[1]) == 3 and c[1][1] == "="]
        keys = [p[2] for p in same]
        if len(same) == len(x[1]) >= 3 and all(p[0] == same[0][0] for p in same) and all(small(y) for y in keys) and \
                not any(y in keys[:n] for n, y in enumerate(keys)):
            cases = []
            for y, (_, v) in zip(keys, x[1]):
                if cases and cases[-1][1] == v:
                    cases[-1][0].append(y)
                else:
                    cases.append(([y], v))
            return ("match", same[0][0], [(ks, matching(v, act)) for ks, v in cases], x[2] and matching(x[2], act))
        return (k, [(c, matching(v, True)) for c, v in x[1]], x[2] and matching(x[2], True)) if act else x
    if act and k == "set":
        return (k, x[1], matching(x[2]))
    if act and k == "group":
        return (k, [matching(y, True) for y in x[1]])
    if act and k == "with":
        return (k, matching(x[1], True), x[2])
    return x


def chain(k, a, b):
    """a and (b and c) is the same formula as a and b and c"""
    return (k, [a] + (b[1] if b[0] == k else [b]))


def held(decls, literal):
    """{name: [(formula, own names)]}: what every definition is and what the actions write to it. A `var` that starts as a
    bare 0 or 1 is a number (only when literal is set, for an import, it may be a yes/no value that nobody declared)"""
    out = {d["name"]: [(d["body"], set(d.get("params") or ()))] for d in decls if d["kind"] == "define" and "slider" not in d and
           (literal or not d.get("var") or not bits(d["body"]))}
    for d in decls:
        for x in [d.get("body")] * (d["kind"] in ("action", "every")) + [d.get("fields", {}).get("click")]:
            if x:
                own = frozenset(d.get("params") or ())
                for n, v, more in writes(x):
                    if n in out:
                        out[n].append((v, own | more))
                for n in unread(x):
                    out.pop(n, None)
    return out


def unread(x):
    """the names in actions kept as Desmos wrote them"""
    return set(names_in(x)) if x[0] == "latex" else set().union(*map(unread, children(x)))


def bits(x):
    return x in (ONE, ZERO) or x[0] == "list" and bool(x[1]) and all(map(bits, x[1]))


def flags_of(decls):
    """Flags of the declarations of a source"""
    given = {d["name"] for d in decls if d["kind"] == "define" and d.get("var") and says_yes_no(d["body"])}
    return Flags({n: v for n, v in held(decls, False).items() if n not in given}, given, held(decls, True))


def says_yes_no(x):
    """`var open = no`, `var seen = [no, no]`: the start value makes a variable yes/no"""
    return x in (("word", "yes"), ("word", "no")) or x[0] == "list" and bool(x[1]) and all(map(says_yes_no, x[1]))


def writes(x, env=frozenset()):
    """[(name, value, {names of its own around it})] of an action"""
    out = [(x[1], x[2], env)] if x[0] == "set" else []
    env = env | {n for n, _ in x[2]} if x[0] in ("for", "with") else env
    for y in children(x):
        out += writes(y, env)
    return out


# ------------------------------------------------------------------------------------------------ all of a source
def places(d):
    """[(dict or list, key, is it what a `draw` draws)]: where a declaration holds formulas"""
    out = [(d, "body", d["kind"] == "draw")] if d.get("body") is not None else []
    out += [(d["slider"], i, False) for i in range(len(d.get("slider", ())))]
    return out + [(d["fields"], k, False) for k, v in d.get("fields", {}).items() if not isinstance(v, str) and v[0] != "json"]


def searched(x, kinds, own):
    """[message]: `a in b` where a isn't one number or b isn't a list. own: names that are no definitions: is it a list? None: not known"""
    k, out = x[0], []
    if k in ("for", "with"):
        inner = {**own, **{n: k == "with" and kinds.many(v, own) for n, v in x[2]}}
        return searched(x[1], kinds, inner) + [m for _, v in x[2] for m in searched(v, kinds, own)]
    if k == "in":
        from .syntax import show
        a, b = show(x[1], 3), show(x[2], 3)
        sure = lambda y: not any(n in own and own[n] is None for n in names_in(y))  # noqa: E731
        if x[1][0] in ("compare", "and", "or", "not", "in", "differs"):
            out.append(f"{a} is yes or no: `in` looks for a number")
        elif sure(x[1]) and kinds.many(x[1], own):
            out.append(f"{a} is a list, and `in` asks about one value: [k in {b} for k = {a}] asks about each")
        elif sure(x[1]) and kinds.kind(x[1], set(own)) not in ("number", "action"):
            out.append(f"{a} is a {kinds.kind(x[1], set(own))}: `in` can only look for a number")
        if sure(x[2]) and not kinds.many(x[2], own):
            out.append(f"after `in` stands a list, and {b} is not one")
    return out + [m for y in children(x) for m in searched(y, kinds, own)]


def expand_all(decls):
    """every short form of a source into its formula, in place (d["said"]: what stood there); returns [(declaration, message)]"""
    bad = resolve(decls)
    flags = flags_of(decls)
    kinds = Kinds({d["name"]: d["body"] for d in decls if d["kind"] in ("define", "action") and d.get("body")},
                  {d["name"]: d.get("params") for d in decls if d["kind"] in ("define", "action") and d.get("body")})
    defined = {d["name"] for d in decls if d["kind"] in ("define", "action") and d.get("name")}
    for d in decls:
        e = Expand(flags)
        env = dict.fromkeys(d.get("params") or (), 0)
        d["said"] = {**d, "fields": dict(d.get("fields") or {})}
        if "slider" in d:
            d["slider"] = list(d["slider"])
        if d.get("fields"):
            d["fields"] = dict(d["fields"])
        for where, k, drawn in places(d):
            x = where[k]
            bad += [(d, m) for m in searched(x, kinds, dict.fromkeys(d.get("params") or ()))]
            where[k] = e.whole(x, env, drawn)
            for n, v, own in writes(x):
                if n in flags.given and n not in own and not flags.grade(v, {**env, **dict.fromkeys(own, 0)}):
                    bad.append((d, f"{n} is a yes/no value (it starts as yes or no), but a number is written to it"))
        bad += [(d, m) for m, n in e.problems if n is None or n in defined]
        d["yesPlaces"] = e.places
    records = {}
    for d in decls:
        if d.get("group", " ")[0] == "record":
            records.setdefault(d["group"][1], []).append(d["name"])
    actions = {d["name"]: d for d in decls if d["kind"] == "action"}
    return bad + uneven(decls, records, lambda x: sets_of(x, actions)[1])


def sayable(x, drawn):
    """does a formula of Desmos mean the same in Hotplot? Not [1, 2 < 3], where Desmos sees a mistake and Hotplot a yes/no value"""
    none = Flags({})
    back = Expand(none)
    try:
        return back.whole(x, {}, drawn) == x or back.whole(Shorten(none).whole(x, {}, drawn), {}, drawn) == x
    except ValueError:                                        # {a -> 2: 1}, an action where a value belongs
        return False


def shorten_all(decls, ticker, blocks=()):
    """for an import: the short forms, wherever they give exactly the same formula back; returns how many formulas have none"""
    everything = decls + ([ticker] if ticker else [])
    flags = Flags(held(everything, True))
    flags.given = {d["name"] for d in decls if d["kind"] == "define" and d.get("var") and d["name"] in flags.names}
    there, back, kept = Shorten(flags), Expand(flags), 0
    for d in everything:
        env = dict.fromkeys(d.get("params") or (), 0)
        for where, k, drawn in places(d):
            x = where[k]
            y = there.whole(x, env, drawn, k == "body" and d["kind"] == "define" and d["name"] in flags.names)
            if d["kind"] != "draw" or k != "body":
                y = matching(y, k == "click" or k == "body" and d["kind"] in ("action", "every"))
            if back.whole(y, env, drawn) == x:
                where[k] = y
            elif back.whole(x, env, drawn) == x:
                kept += 1
            else:
                raise ValueError(f"no words for {x!r}"[:300])
    for d in blocks:                                          # the conditions of `when` blocks
        d["cond"] = there.cond(d["cond"], {})
    return kept
