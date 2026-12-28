"""Names for parts that read each other. Desmos refuses a `with` inside another `with` (tried: API v1.13, in values and in actions), so

    half = k / 2                        becomes one `with` whose values don't need each other:
    more = half + 1
    half * more                         half * more with half = k / 2, more = k / 2 + 1
"""
from .tree import children, names_in, over


class Cannot(Exception):
    pass


def draws(x, defs, seen=()):
    """does a tree draw random numbers, itself or through a definition it reads?"""
    if x[0] == "call" and x[1] in ("\\random", "\\shuffle"):
        return True
    if x[0] == "call" and x[1] in defs and defs[x[1]].get("params") is not None and x[1] not in seen:      # a value is drawn once, a function each time
        if draws(defs[x[1]]["body"], defs, (*seen, x[1])):
            return True
    return any(draws(y, defs, seen) for y in children(x))


def free(x):
    """the names a tree reads that it doesn't bind itself"""
    if x[0] in ("for", "with"):
        return set().union(*(free(v) for _, v in x[2])) | free(x[1]) - {n for n, _ in x[2]}
    if x[0] == "name":
        return {x[1]}
    if x[0] == "latex":
        return set(names_in(x))
    out = {x[1]} if x[0] == "call" else set()
    return out.union(*map(free, children(x)))


def put_in(x, values):
    """x with values[n] in place of every name n"""
    if not values:
        return x
    if x[0] == "name":
        return values.get(x[1], x)
    if x[0] == "latex" and free(x) & set(values):
        raise Cannot(f"{sorted(free(x) & set(values))[0]} can't be read inside latex \"...\" here: make it a definition of its own")
    if x[0] in ("for", "with"):
        own = {n for n, _ in x[2]}
        inner = {n: v for n, v in values.items() if n not in own and n in free(x[1])}
        caught = own & set().union(set(), *map(free, inner.values()))
        if caught:
            raise Cannot(f"the name {sorted(caught)[0]} stands for two things here: give one of them another name")
        return (x[0], put_in(x[1], inner), [(n, put_in(v, values)) for n, v in x[2]])
    return over(x, lambda y: put_in(y, values))


def reads(x, n):
    """in how many places a tree reads a name"""
    if x[0] == "name":
        return x[1] == n
    if x[0] in ("for", "with"):
        return sum(reads(v, n) for _, v in x[2]) + (0 if n in [m for m, _ in x[2]] else reads(x[1], n))
    return sum(reads(y, n) for y in children(x))


def nested(x, inside=False):
    return x[0] == "with" and inside or any(nested(y, inside or x[0] == "with") for y in children(x))


# ---- functions that call themselves
def calls(x, names):
    """does a tree call one of these functions?"""
    return x[0] == "call" and x[1] in names or any(calls(y, names) for y in children(x))


def endless(x, names):
    """is one of these functions called on every way through a formula, so that it never comes to an end?"""
    k = x[0]
    if k == "when":                                           # without an else there is a way out: no value
        return endless(x[1][0][0], names) or x[2] is not None and all(endless(v, names) for v in [v for _, v in x[1]] + [x[2]])
    if k == "match":
        return endless(x[1], names) or x[3] is not None and all(endless(v, names) for v in [v for _, v in x[2]] + [x[3]])
    if k in ("and", "or"):
        return endless(x[1][0], names)
    if k == "for":                                            # a loop over an empty list runs nothing
        return any(endless(v, names) for _, v in x[2])
    return k == "call" and x[1] in names or any(endless(y, names) for y in children(x))


def late(x, names):
    """steps that call the function itself, moved from above an `if` into the branches that use them: Desmos works out a `with` before
    it looks at what stands in it, and would never stop"""
    around, body = [], x                                      # the names given, the first ones first
    while body[0] == "with":
        around.append(body[2])
        body = body[1]
    if body[0] == "match" and around:
        body = ("when", [(("compare", [body[1], "=", y]), v) for ks, v in body[2] for y in ks], body[3])
    if not around or body[0] != "when" or not any(calls(v, names) for run in around for _, v in run):
        return over(x, lambda y: late(y, names))

    def with_names(v):
        for run in reversed(around):
            used = [(n, y) for n, y in run if n in free(v)]
            v = ("with", v, used) if used else v
        return late(v, names)

    def condition(c):
        for run in reversed(around):
            c = put_in(c, dict(run))
        return c
    return ("when", [(condition(c), with_names(v)) for c, v in body[1]], body[2] and with_names(body[2]))


def merged(x, defs, inside=False):
    """x with no `with` inside another one"""
    if x[0] != "with":
        return over(x, lambda y: merged(y, defs, inside))
    body, binds = x[1], [(n, merged(v, defs, True)) for n, v in x[2]]
    while body[0] == "with":                                  # steps: the names of the first ones go into the later ones
        later = [(n, merged(v, defs, True)) for n, v in body[2]]
        body = body[1]
        new = {n for n, _ in later}
        for n, v in binds:
            places = sum(reads(w, n) for _, w in later) + (n not in new and reads(body, n) > 0)
            if places > 1 and draws(v, defs):
                raise Cannot(f"{n} draws a random number and is read by other steps, which would draw again: make {n} a definition of its own")
        now = dict(binds)
        binds = [(n, v) for n, v in binds if n not in new] + [(n, put_in(v, now)) for n, v in later]
    body = merged(body, defs, True)
    if inside:
        for n, v in binds:
            if reads(body, n) > 1 and draws(v, defs):
                raise Cannot(f"{n} draws a random number and is read twice: make {n} a definition of its own")
        return put_in(body, dict(binds))
    used = free(body)
    return ("with", body, [(n, v) for n, v in binds if n in used]) if used & {n for n, _ in binds} else body
