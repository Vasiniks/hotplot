"""Walking and changing formula trees."""


class Held(tuple):
    """a call, or a power of one, that stood in brackets: (size(a + 1))^2, 4 / (size(a)^2). When `size` is a value, that is another product than size(a + 1)^2 (build.py, products)"""


def names_in(x, out=None):
    """every name read, called or set in a tree (local ones too), in order"""
    out = [] if out is None else out
    if x[0] in ("name", "set", "slope") or x[0] == "call" and x[1][0] != "\\":
        out.append(x[1])
    for y in children(x):
        names_in(y, out)
    return out


def children(x):
    k = x[0]
    if k in ("num", "name", "word", "json", "row", "text"):
        return []
    if k == "latex":
        return [p for p in x[1] if not isinstance(p, str)]
    if k in ("call", "slope"):
        return x[2]
    if k == "op":
        return [x[2], x[3]]
    if k == "dot":
        return [x[1], *x[3]]
    if k == "matrix":
        return [y for row in x[1] for y in row]
    if k == "cell":
        return x[1] + x[2]
    if k in ("neg", "abs", "member", "grid"):
        return [x[1]]
    if k in ("list", "group", "and", "or"):
        return x[1]
    if k == "not":
        return [x[1]]
    if k == "match":
        return [x[1]] + [y for ks, v in x[2] for y in (*ks, v)] + ([x[3]] if x[3] else [])
    if k in ("differs", "in"):
        return [x[1], x[2]]
    if k == "range":
        return [x[1]] + ([x[2]] if x[2] else [])
    if k == "at":
        return [x[1]] + x[2]
    if k == "when":
        return [y for c in x[1] for y in c] + ([x[2]] if x[2] else [])
    if k == "compare":
        return x[1][::2]
    if k in ("set", "keep"):
        return [x[2]]
    if k == "add":
        return [v for _, v in x[2]]
    return [x[1]] + [v for _, v in x[2]]                     # for, with


def bound_in(x, out=None):
    """the names `for` / `with`, a sum or a curve bind in a tree: [(word, name)]"""
    out = [] if out is None else out
    if x[0] in ("for", "with"):
        out += [(x[0], n) for n, _ in x[2]]
    out += [("curve", n) for n in curve_of(x)]
    if x[0] == "call" and x[1] in ("\\sum", "\\prod", "\\int"):      # may have the name of a definition
        x = x[2][0]
        out += [("sum", x[2][0][0])]
        x = ("group", [x[1], x[2][0][1]])
    for y in children(x):
        bound_in(y, out)
    return out


def curve_of(x):
    """the parameters of a curve y(t) = 2 * t, else []. Desmos draws it, but defines nothing called y by it"""
    if x[0] == "compare" and len(x[1]) == 3 and x[1][1] == "=" and x[1][0][0] == "call" and x[1][0][1] in ("x", "y") and all(y[0] == "name" for y in x[1][0][2]):
        return [y[1] for y in x[1][0][2]]
    return []


def own_theta(x, own, name="θ"):
    """\\theta alone is Desmos's angle, a word; where a loop, a sum or a function calls its own value so, it is a name"""
    if name not in own:
        return x
    return ("name", name) if x == ("word", "theta") else over(x, lambda y: own_theta(y, own, name))


def thetas(x):
    """the same in the source, for every loop and curve in a tree"""
    x = over(x, thetas) if x[0] != "latex" else x
    if x[0] in ("for", "with"):
        return (x[0], own_theta(x[1], [n for n, _ in x[2]], "theta"), x[2])
    if x[0] == "compare" and len(x[1]) == 3 and ("word", "theta") in children(x[1][0]):      # y(theta) = ...
        y = ("compare", [own_theta(x[1][0], ["theta"], "theta"), *x[1][1:]])
        x = y if curve_of(y) else x
    return ("compare", [x[1][0], "=", own_theta(x[1][2], curve_of(x), "theta")]) if curve_of(x) else x


def over(x, f):
    """the tree with f(y) in place of each child y"""
    k = x[0]
    if k in ("num", "name", "word", "json", "latex", "row", "text"):
        return x
    if k in ("call", "slope", "at"):
        return type(x)((k, f(x[1]) if k == "at" else x[1], [f(y) for y in x[2]]))
    if k == "op":
        return type(x)((k, x[1], f(x[2]), f(x[3])))
    if k == "dot":
        return (k, f(x[1]), x[2], [f(y) for y in x[3]])
    if k == "matrix":
        return (k, [[f(y) for y in row] for row in x[1]])
    if k == "cell":
        return (k, [f(y) for y in x[1]], [f(y) for y in x[2]])
    if k in ("neg", "abs", "not", "grid"):
        return (k, f(x[1]))
    if k == "member":
        return (k, f(x[1]), x[2])
    if k in ("list", "group", "and", "or"):
        return (k, [f(y) for y in x[1]])
    if k in ("range", "differs", "in"):
        return (k, f(x[1]), x[2] and f(x[2]))
    if k == "when":
        return (k, [(f(c), f(v)) for c, v in x[1]], x[2] and f(x[2]))
    if k == "match":
        return (k, f(x[1]), [([f(y) for y in ks], f(v)) for ks, v in x[2]], x[3] and f(x[3]))
    if k == "compare":
        return (k, [p if isinstance(p, str) else f(p) for p in x[1]])
    if k in ("set", "keep"):
        return (k, x[1], f(x[2]))
    if k == "add":
        return (k, x[1], [(n, f(v)) for n, v in x[2]])
    return (k, f(x[1]), [(n, f(v)) for n, v in x[2]])         # for, with


def each_formula(d, f):
    """f over every formula of a declaration, in place (json and texts stay)"""
    if isinstance(d.get("body"), tuple):
        d["body"] = f(d["body"])
    if "slider" in d:
        d["slider"] = [f(x) for x in d["slider"]]
    for k, v in d.get("fields", {}).items():
        if isinstance(v, tuple) and v[0] != "json":
            d["fields"][k] = f(v)
    for y in d.get("items", []) if d["kind"] in ("enum", "record", "table", "when") else []:
        each_formula(y, f)
    if isinstance(d.get("cond"), tuple):
        d["cond"] = f(d["cond"])


def rename(x, f):
    """the tree with every name n replaced by f(n)"""
    k = x[0]
    r = lambda y: rename(y, f)  # noqa: E731
    if k == "name":
        return (k, f(x[1]))
    if k == "latex":
        return (k, [p if isinstance(p, str) else r(p) for p in x[1]])
    if k == "call":
        return type(x)((k, x[1] if x[1][0] == "\\" else f(x[1]), [r(y) for y in x[2]]))
    if k in ("slope", "set"):
        return (k, f(x[1]), r(x[2]) if k == "set" else [r(y) for y in x[2]])
    if k in ("for", "with"):
        return (k, r(x[1]), [(f(n), r(v)) for n, v in x[2]])
    return over(x, r)


def called(x):
    """distribution.cdf(1) as the call it is: cdf(distribution, 1)"""
    return ("call", "\\" + x[2], [x[1], *x[3]]) if x[0] == "dot" else x


def transposed(x, names, own=frozenset()):
    """A^T is A turned over, as in Desmos, where nothing is called T: that T is a word then. names, own: what is defined, and bound around x"""
    k = x[0]
    if "T" in names or "T" in own:
        return x
    if k in ("for", "with"):
        return (k, transposed(x[1], names, own | {n for n, _ in x[2]}), [(n, transposed(v, names, own)) for n, v in x[2]])
    x = over(x, lambda y: transposed(y, names, own))
    return type(x)((*x[:3], ("word", "T"))) if k == "op" and x[1] == "^" and x[3] == ("name", "T") else x


def is_action(x, actions):
    """does a tree do something (set names, run actions) rather than have a value?"""
    k = x[0]
    if k == "set":
        return True
    if k == "latex":
        return any(isinstance(p, str) and "\\to" in p for p in x[1])
    if k in ("name", "call"):
        return x[1] in actions
    if k == "group":
        return any(is_action(y, actions) for y in x[1])
    if k == "when":
        return any(is_action(v, actions) for _, v in x[1]) or bool(x[2]) and is_action(x[2], actions)
    return k in ("for", "with") and is_action(x[1], actions)


def is_constant(x):
    """only numbers: no names, nothing random"""
    if x[0] in ("name", "slope", "word", "for", "with", "latex") or x[0] == "call" and x[1] in ("\\random", "\\shuffle"):
        return x[0] == "word" and x[1] in ("pi", "infinity")
    return all(is_constant(y) for y in children(x))
