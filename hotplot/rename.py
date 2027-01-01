"""The last step of a build for a project whose graph gets the names of its source (project.json: "graphNames").

Only names change: every other character of every formula stays. A name nobody knows stops it.
"""
import json
import re

from .formula import TOKEN, split_define
from .graphs import ONLY_THERE, SPACE, formula_of, labels, product, spots, ticker_spots
from .names import Locals, desmos
from .signs import OBJECT


def replace_names(latex, f):
    out, at = [], 0
    while at < len(latex):
        m = TOKEN.match(latex, at)
        v = m.group() if m else latex[at]                     # signs only a kept formula has (! ~ & ...)
        out.append(f(v) if m and m.lastgroup in ("name", "letter") else v)
        at += len(v)
    return "".join(out)


def rename(state, memory, prefix=None, extra=()):
    """state with new names. memory: names {new: old}, locals {key: {new: old}}, items [{key, id}]. prefix: how notes
    start that keep a definition; extra: [[pattern, name]] for names that tools made up"""
    state = json.loads(json.dumps(state))
    glob = {old: old if old[0] == OBJECT else desmos(new) for new, old in memory["names"].items()}
    key_of = {x["id"]: x["key"] for x in memory["items"]}
    own_of = {i: {old: new for new, old in memory["locals"].get(k, {}).items()} for i, k in key_of.items()}
    own_of["ticker"] = {old: new for new, old in memory["locals"].get("ticker", {}).items()}
    any_of = {}
    for m in own_of.values():
        for old, new in m.items():
            any_of.setdefault(old, new)

    def made_up(old):
        return next((re.sub(p + "$", r, old) for p, r in extra if re.fullmatch(p, old)), None)

    items = state["expressions"]["list"]
    defined = {split_define(formula_of(e, prefix))[0]: e["id"] for e in items} | {
        split_define(c.get("latex", "") + "=")[0]: e["id"] for e in items for c in e.get("columns", [])}
    for n in {None} | (ONLY_THERE if product(state) == SPACE else set()):      # z = x * y defines nothing there
        defined.pop(n, None)
    for n in defined:
        if n not in glob and made_up(n):
            glob[n] = desmos(made_up(n))
    unknown = [n for n in defined if n not in glob]
    if unknown:
        raise SystemExit(f"rename: no new name for {', '.join(sorted(unknown)[:20])}")
    taken = set(glob.values())
    if len(taken) != len(glob):
        raise SystemExit("rename: two names became one")

    local = Locals(taken)

    def own(old, name):
        """each local of the built graph (they are told apart there already) keeps one number"""
        return local((old, name), name)

    def pass_over(item, formulas):
        mine = own_of.get(item, {})                           # what this definition calls its own names in the source

        def f(v):
            old = v if len(v) == 1 or "{" in v else v[0] + "_{" + v[2:] + "}"
            if old in glob and old not in mine:
                return glob[old]
            name = mine.get(old) or any_of.get(old) or made_up(old)      # any_of: folded in from another definition
            if name is None:
                if len(old) == 1:                             # a letter of Desmos
                    return v
                raise SystemExit(f"rename: item {item} uses {old}, which nothing defines")
            return own(old, name)
        return [replace_names(x, f) for x in formulas]

    for e in items:
        at = spots(e)
        note = e["type"] == "text" and formula_of(e, prefix)
        texts = [note] if note else [d[k] for d, k in at]
        for (d, k), new in zip([(e, "text")] if note else at, pass_over(e["id"], texts)):
            d[k] = (prefix if note else "") + new
        if "label" in e:
            e["label"] = labels(e["label"], lambda n, braces: "${" + (
                glob.get(n, n) if braces else glob.get(n, n).replace("{", "").replace("}", "")) + "}")
    at = ticker_spots(state)
    for (d, k), new in zip(at, pass_over("ticker", [d[k] for d, k in at])):
        d[k] = new
    return state
