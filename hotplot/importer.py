"""A graph -> the source of a project.

A new folder gets a source with the names the graph has (R_{oundMoney} -> roundMoney), one file per folder of the graph.
A folder that has a project.json and a names.txt (names.py) gets those names and folders; what they leave out is listed
and nothing is written (--draft writes it anyway, with guessed names). It replaces the source that is there.
Building the result gives the graph back exactly; that is checked at the end.
"""
import base64
import hashlib
import io
import json
import os
import re
from pathlib import Path

from . import settings, syntax
from .build import FIELD_OF, FREE, IN_LABEL, WORD, Builder, compile_project, is_complex, load as load_source, without_page
from .differ import differences
from .formula import SUMS, raw, read, show, split_define
from .graphs import CONSTRUCTION, FORMULAS, INSIDE, ONLY_THERE, SPACE, SURFACE, MOVES, PICTURE, Kinds, formula_of, functions, labels, letters, load, object_of, product, odd, spots, ticker_spots, tint, whole
from .check import endless, late, rings, sets_of
from .groups import arrange, dot, inner
from .names import desmos, guess, guess_local
from .signs import OBJECT, write_objects
from .short import expand_all, sayable, shorten_all
from .project import EMPTY, Project
from .tree import bound_in, called, children, is_action, is_constant, names_in, over, rename, transposed

SOURCE_OF = {v: k for k, v in FIELD_OF.items()}
MENTION = re.compile(r"(?<![A-Za-z0-9_\\])([A-Za-z])_(?:\{([A-Za-z0-9]+)\}|([A-Za-z0-9]+))")
ENDLESS = [("neg", ("word", "infinity")), ("word", "infinity")]
SMALL = 60                                                    # so many items fit in main.plot


def picture_file(url, label, seen):
    """a picture inside the graph becomes a file; returns its address in the source"""
    if url in seen:
        return "pictures/" + seen[url][0]
    kind = PICTURE.match(url).group(1)
    raw = base64.b64decode(url[PICTURE.match(url).end():])
    if base64.b64encode(raw).decode() != url[PICTURE.match(url).end():]:
        return None
    name, end = "", {"jpeg": "jpg", "svg+xml": "svg"}.get(kind, kind)
    try:
        from PIL import Image
        im = Image.open(io.BytesIO(raw)).convert("RGBA")
        colors = im.getcolors(1)
        if colors:
            r, g, b, a = colors[0][1]
            name = f"solid-{r:02x}{g:02x}{b:02x}" + ("" if a == 255 else f"-{a:02x}") + f"-{im.width}x{im.height}"
    except Exception:                                         # no Pillow, or a kind it can't read: the label names it
        pass
    name = name or re.sub(r"[^a-z0-9]+", "-", IN_LABEL.sub(r"\1", label).lower()).strip("-") or "picture"
    taken = {n for n, _ in seen.values()}
    base, k = name, 2
    while f"{name}.{end}" in taken:
        name, k = f"{base}-{k}", k + 1
    seen[url] = (f"{name}.{end}", raw)
    return f"pictures/{name}.{end}"


def stamp(e):
    """what names.txt knows a picture or shape by: its formulas, not ids or picture addresses, which move between builds
    (nor the numbers in names like Y_{t12}, which a tool hands out)"""
    text = json.dumps([e.get(k) for k in ("latex", *FORMULAS)] + [(e.get("clickableInfo") if isinstance(e.get("clickableInfo"), dict) else {}).get("latex")])
    return hashlib.sha1(re.sub(r"(\w_\{[a-z])\d+\}", r"\1}", text).encode()).hexdigest()[:8]


class Taker:
    """one graph being taken over"""

    def __init__(self, project, state, draft=False, known=None, plain=()):
        self.known = known or {}                              # {name in the graph: its name in a source that is already there}
        self.project, self.table, self.draft = project, project.names, draft
        self.state = project.hook("before", json.loads(json.dumps(state)))
        self.items = self.state["expressions"]["list"]
        self.plain = {*plain, *(e["id"] for e in self.items if e["type"] in ("expression", "image") and odd(e))}     # ids of what is kept as Desmos has it
        self.fns = functions(self.state)
        self.space = product(self.state) == SPACE
        self.free = FREE | ({"i"} if is_complex(self.state) else set()) | letters(self.state, [split_define(formula_of(e))[0] for e in self.items])
        self.problems, self.remarks = [], []
        self.pictures, self.count = {}, {}
        self.memory = json.loads(json.dumps(EMPTY))
        self.read_definitions()
        self.find_actions()
        self.give_names()

    def missing(self, message):
        (self.problems if self.table else self.remarks).append(message)

    # ---- what defines what
    def read_definitions(self):
        self.body, self.defined, self.trees, self.params = {}, {}, {}, {}
        for e in self.items:
            if e["type"] == "expression" and formula_of(e).strip("\\ "):
                n, params, b = split_define(e["latex"])
                if self.space and n in ONLY_THERE:             # z = x * y: a surface
                    self.body[e["id"]] = (None, None, read(e["latex"], self.fns))
                    continue
                if n in self.free and n not in self.fns:       # i=3 among complex numbers, r(t)=t beside r=2: they define nothing
                    n, params, b = None, None, e["latex"]
                if n in self.defined:
                    self.remarks.append(f"{n} is defined twice (id {self.defined[n]} and {e['id']}): the second one is kept as a shape")
                    n, params, b = None, None, e["latex"]
                t = ("latex", [b]) if n is None and split_define(e["latex"])[0] else read(b, self.fns)
                if n and t[0] == "compare":                    # a = 4y = 2: nothing Desmos understands either
                    t = raw(b)
                if e["id"] in self.plain:
                    if n:
                        self.defined[n], self.trees[n], self.params[n] = e["id"], ("list", []), params
                    continue
                self.body[e["id"]] = (n, params, t)
                if n:
                    self.defined[n], self.trees[n], self.params[n] = e["id"], t, params
            for c in e.get("columns", []):
                n = split_define(c.get("latex", "") + "=")[0]
                if n and n not in self.defined:
                    self.defined[n], self.trees[n] = e["id"], ("list", [])
        while ring := self.hopeless():                        # a = a + 1, which Desmos marks as wrong: kept as it is
            i = self.defined[ring[0]]
            b = next(split_define(e["latex"])[2] for e in self.items if e["id"] == i)
            self.trees[ring[0]] = t = ("latex", [b])
            self.body[i] = (*self.body[i][:2], t)

    def hopeless(self):
        """definitions that need each other and never come to an end"""
        reads = {n: {m for m in names_in(t) if m in self.trees} - set(self.params.get(n) or ()) for n, t in self.trees.items() if not list(sets_in(t))}
        for ring in rings({n: r & reads.keys() for n, r in reads.items()}):
            if any(self.params.get(n) is None for n in ring) or all(endless(late(self.trees[n], set(ring)), set(ring)) for n in ring):
                return ring

    def find_actions(self):
        self.actions = set()
        while True:
            more = {n for n, t in self.trees.items() if n not in self.actions and is_action(t, self.actions)}
            if not more:
                break
            self.actions |= more
        self.kinds = Kinds(self.trees, self.params, self.space)
        self.complex = is_complex(self.state)
        self.assigned = set()
        for e in self.items:
            for d, k in spots(e):
                self.assigned |= set(sets_in(self.body[e["id"]][2] if d is e and k == "latex" and e["id"] in self.body else read(d[k], self.fns)))

    # ---- names
    def give_names(self):
        table, new = self.table, {}
        self.calls = asked = self.asked()                                  # rows(matrix) and a value called rows: then that one gets another name
        rule = getattr(self.project.hooks, "names", None)
        by_rule = rule(self) if rule and table else {}
        for n in self.defined:
            if table and n in table.new:
                new[n] = table.new[n]
            elif n in by_rule:
                new[n] = by_rule[n]
            elif n in self.known:
                new[n] = self.known[n]
            else:
                if table:
                    self.problems.append(f"no name for {n}")
                name = self.object_name(n, new) if n[0] == OBJECT else n[3].lower() + n[4:-1] if n in self.actions and n.startswith("A_{") else guess(n)
                name = name if re.match(r"[A-Za-z]", name) else guess(n)
                name = name + "Value" if name in syntax.RESERVED or name in syntax.FRAGILE or name in asked or name in self.free & {"i"} else name
                base, k = name, 2
                while name in new.values() or name in self.known.values():
                    name, k = f"{base}{k}", k + 1
                new[n] = name
        graph_name = {}
        for n, s in new.items():
            if s in syntax.RESERVED:
                self.problems.append(f"{n}: '{s}' is a word of the language")
            if s in syntax.FRAGILE or s in asked:             # its calls and the hidden function's couldn't be told apart
                self.problems.append(f"{n}: '{s}' is a hidden function of Desmos, choose another name")
            if self.project.set["graphNames"] == "source":
                d = desmos(s)
                if d in graph_name:
                    self.problems.append(f"{n} and {graph_name[d]} would both become {d}")
                graph_name[d] = n
                if len(s) < 3 and n not in self.actions:
                    self.problems.append(f"{n}: '{s}' is too short to say anything")
        self.new, self.graph_name = new, graph_name
        self.memory["names"] = {s: n for n, s in new.items()}
        if table:
            self.problems += [f"names.txt names {n}, which the graph no longer defines" for n in table.new if n not in self.defined]

    def object_name(self, n, new=None):
        r"""a name for an object of a construction: its label if that can be one, else what it is and its number: circle12. new: the names that are given already"""
        e = next((e for e in self.items if e["id"] == self.defined[n]), {})
        label = e.get("label") if e.get("showLabel") and new is not None else None
        if isinstance(label, str) and re.fullmatch(r"[A-Za-z][A-Za-z]*", label) and label not in {*new.values(), *self.known.values()} | self.free | syntax.RESERVED | syntax.YIELDS | set(syntax.FRAGILE):
            return label
        return guess(n, self.what(n))

    def what(self, n):
        """"point", "circle", "rotate" ...: what an object is"""
        t = called(self.trees[n])
        if self.params.get(n) is not None:
            return t[1][1:] if t[0] == "call" and t[1][0] == "\\" else "move"
        what = object_of(t, self.trees, self.params)
        return what if isinstance(what, str) else "object"

    def asked(self):
        """the functions of Desmos this graph calls whose names a program may take for itself"""
        out = set()

        def look(x):
            if x[0] == "call" and x[1][0] == "\\" and x[1][1:] in syntax.YIELDS:
                out.add(x[1][1:])
            for y in children(x):
                look(y)
        for e in self.items:
            for d, k in spots(e):
                look(self.body[e["id"]][2] if d is e and k == "latex" and e["id"] in self.body else read(d[k], self.fns))
        for d, k in ticker_spots(self.state):
            look(read(d[k], self.fns))
        return out

    def names_of(self, key, tree, params=(), old=None):
        """a function: the source name of every name in one formula; its own (parameters, for, with) by table or letter.
        None: this formula can't be told in the source"""
        table, own = self.table, list(params)
        for word, s in bound_in(tree):
            if s in self.defined and (word == "for" or word == "sum" and s in names_in(without_sums(tree, s))):
                return None
            if (s not in self.defined or word == "sum") and s not in own and not (word == "curve" and s in FREE):
                own.append(s)
        mine = {v: k for k, v in self.memory["locals"].get(key, {}).items()}
        used = {self.new[n] for n in names_in(tree) if n in self.new} | syntax.RESERVED - {"theta"} | self.calls | self.free & {"i"} | set(mine.values())
        for s in own:
            if s in mine:
                continue
            want = table.of_local(old or key, s) if table else guess_local(s)
            if want is None:
                self.problems.append(f"no word for the letter {s[0]} ({s} in {key})")
                want = guess(s)
            name, k = want, 2
            while name in used or name in mine.values() or name in self.memory["names"]:
                name, k = f"{want}{k}", k + 1
            mine[s] = name
        free = [n for n in names_in(tree) if n not in mine and n not in self.new and n not in self.free]
        if tree[0] != "latex" and free:
            self.missing(f"{key} reads {free[0]}, which nothing defines")
            return None
        if mine:
            self.memory["locals"][key] = {v: k for k, v in mine.items()}
        return lambda n: mine.get(n) or self.new.get(n) or n

    def told(self, key, tree, params=(), old=None, drawn=False):
        """a formula with the names of the source"""
        tree = transposed(tree, self.defined, frozenset(params))
        f = self.names_of(key, tree, params, old) if self.known_words(tree) and sayable(tree, drawn) else None
        if f is None:                                         # as it stands, then
            text = show(tree)
            tree = raw(text)
            f = self.names_of(key, tree, params, old)
        if tree[0] == "latex":
            known = set(self.new) | {v for v in self.memory["locals"].get(key, {}).values()}
            return ("latex", join([(("name", f(p[1])) if p[1] in known else write_objects(p[1])) if not isinstance(p, str) else p for p in tree[1]]))
        return rename(tree, f)

    def known_words(self, x):
        x = called(x)
        return not (x[0] == "call" and x[1][0] == "\\" and x[1] not in SUMS and x[1][1:] not in syntax.BUILTINS | syntax.YIELDS | set(syntax.FRAGILE)) and all(map(self.known_words, children(x)))

    def doing(self, key, tree, params=(), old=None):
        """the same for an action; one that isn't made of statements stands as it is"""
        return self.told(key, tree if syntax.is_block(tree) and is_action(tree, self.actions) else raw(show(tree)), params, old)

    def mention(self, text):
        """names in notes: J_Owned -> $ownedJokers, J_{Owned} -> $[ownedJokers]"""
        def f(m):
            s = f"{m.group(1)}_{{{m.group(2) or m.group(3)}}}"
            return m.group() if s not in self.new else f"$[{self.new[s]}]" if m.group(2) else "$" + self.new[s]
        return MENTION.sub(f, text)

    def label(self, text):
        return labels(text, lambda n, braces: "${" + self.new[n] + "}" if n in self.new else None)

    def hide(self, where):
        """json for the source: known names in its formulas as ${name}"""
        where = json.loads(json.dumps(where))
        for d, k in spots(where):
            d[k] = "".join(BRACE.sub(r"$\\\1{", p) if isinstance(p, str) else "${" + self.new[p[1]] + "}" if p[1] in self.new else write_objects(p[1]) for p in raw(d[k])[1])
        return where

    # ---- items
    def key_for(self, kind, name):
        k = f"{kind}:{name}"
        self.count[k] = self.count.get(k, 0) + 1
        return k if self.count[k] == 1 else f"{k}:{self.count[k]}"

    def item_name(self, e, kind, fallback):
        """the name of a picture or shape"""
        s = stamp(e)
        if self.table and s in self.table.item:
            self.table.seen.add(s)
            return self.table.item[s]
        name = self.label(fallback)
        if self.table and (self.count.get(f"{kind}:{name}") or fallback in ("shape", "")):
            self.problems.append(f"no name for {kind} #{s} (id {e['id']}, {fallback or show(self.body[e['id']][2])[:70]!r})")
        return name

    def declaration(self, e):
        """(declaration, key, what memory.json notes beyond the id) or None for an item that says nothing"""
        t, i, keep = e["type"], e["id"], {}
        rest = {k: v for k, v in e.items() if k not in ("type", "id", "folderId")}
        if i == CONSTRUCTION and rest == {"title": "geometry", "secret": True}:
            if not any(x.get("folderId") == CONSTRUCTION and formula_of(x) for x in self.items):
                return None                                   # every graph of Desmos Geometry has one
            return {"kind": "folder", "name": "geometry", "built": True, "fields": {}, "items": []}, self.key_for("folder", CONSTRUCTION), {"title": "geometry"}
        if t == "folder":
            title = rest.pop("title", "")
            d = {"kind": "folder", "name": title, "fields": {}}
            if not rest.pop("collapsed", False):
                d["fields"]["open"] = ("json", True)
                if "collapsed" in e:
                    keep["collapsed"] = e["collapsed"]
            odd = [k for k in ("color", "colorLatex") if k in rest and not isinstance(rest[k], str)]
            for k in ["slider"] * ("slider" in rest) + odd:   # left there by some program: a folder has none
                keep.setdefault("also", {})[k] = rest.pop(k)
            if e.get("folderId"):                             # nor is one in another
                keep.setdefault("also", {})["folderId"] = e["folderId"]
            d["fields"].update(self.other(rest))
            d["items"] = []
            keep["title"] = title
            return d, self.key_for("folder", title), keep
        if t == "text" and set(rest) == {"text"}:
            d = {"kind": "note", "text": self.mention(e["text"])}
            try:
                if syntax.read(syntax.write([d]))[0]["text"] == d["text"] and self.unmention(d["text"]) == e["text"]:
                    return d, self.key_for("note", "#" + hashlib.sha1(d["text"].encode()).hexdigest()[:12]), keep
            except (ValueError, syntax.SourceError, IndexError):
                pass
            return None
        if t == "text" or t == "expression" and i not in self.body and i not in self.plain:
            return None
        if t not in ("image", "expression") or i in self.plain:
            named = [n for n, k in self.defined.items() if k == i]
            name = self.item_name(e, "raw", rest.get("title") or (self.new[named[0]] if named and i in self.plain else f"{t} {i}"))
            d = {"kind": "raw", "name": name, "defines": [self.new[n] for n in named], "json": self.hide({"type": t, **rest})}
            return d, self.key_for("raw", name), keep
        if t == "image":
            name = self.item_name(e, "image", rest.pop("name", ""))
            key = self.key_for("image", name)
            d = {"kind": "image", "name": name, "fields": {}}
            url = rest.pop("image_url")
            pic = picture_file(url, e.get("name", ""), self.pictures) if PICTURE.match(url) else None
            web = self.project.set["webPictures"]
            d["fields"]["picture"] = pic or (url[len(web):] if web and url.startswith(web) else url)
            inert = rest.pop("disableGraphInteractions", None)
            if inert != (None if "clickableInfo" in e else True):
                d["fields"]["inert"] = ("json", bool(inert))
            keep["name"] = e.get("name", "")
        else:
            n, params, tree = self.body[i]
            rest.pop("latex")
            hidden = rest.pop("hidden", None)
            act = is_action(tree, self.actions)
            if n is None:
                title = self.item_name(e, "action" if act else "drawing", "")
                d = {"kind": "action", "name": title or f"nameless {i}", "nameless": True, "fields": {}} if act else \
                    {"kind": "draw", "name": title or None, "fields": {}}
                key = f"id {i}"                               # until its formula is told: it may be known by that
                d["body"] = self.doing(key, tree) if act else self.told(key, tree, drawn=True)
                key = self.key_for(d["kind"], d["name"] or "#" + hashlib.sha1(repr(d["body"]).encode()).hexdigest()[:12])
                if f"id {i}" in self.memory["locals"]:
                    self.memory["locals"][key] = self.memory["locals"].pop(f"id {i}")
                if self.space and not act and d["body"][0] == "compare" and d["body"][1][0][0] == "name" and d["body"][1][0][1] in SURFACE and d["body"][1][1] == "=":
                    d["surface"] = True
                shown = True
                if act and hidden:
                    keep["hidden"] = True
            else:
                key = self.new[n]
                d = {"kind": "action" if act else "define", "name": key, "fields": {}}
                if not act:
                    d["var"] = n in self.assigned or "slider" in e and is_constant(tree)
                if params is not None:
                    self.memory["locals"].pop(key, None)
                d["body"] = (self.doing if act else self.told)(key, tree, params or (), n)
                if params is not None:
                    own = {v: k for k, v in self.memory["locals"].get(key, {}).items()}
                    d["params"] = [own.get(p, p) for p in params]
                labelled = bool(e.get("showLabel") and e.get("label")) and not act
                shown = labelled or not hidden and not act and self.kinds.draws(tree, params, self.complex)
                if e.get("folderId") == CONSTRUCTION:         # there everything is seen, and has the color of its kind
                    d["object"], shown = True, labelled or not hidden and params is None
                    if "colorLatex" not in rest and rest.get("color") == tint(n, self.trees, self.params):
                        rest.pop("color")
                if shown and hidden:
                    d["fields"]["hidden"] = ("json", True)    # only its label is seen
                if shown:
                    d["shown"] = True
                elif not hidden:
                    keep["hidden"] = False
                elif not act and params is not None and self.kinds.draws(tree, params, self.complex):
                    d["fields"]["hidden"] = ("json", True)    # said of a function that would be a curve
            if d["kind"] == "draw" and hidden:
                d["fields"]["hidden"] = ("json", True)
            if act and "slider" in rest:                      # left there by what the row was before
                keep["slider"] = rest.pop("slider")
            if "slider" in rest:
                self.slider(d, key, rest.pop("slider"), keep)
            if "color" in rest and "colorLatex" in rest or act:
                keep.setdefault("also", {})["color"] = rest.pop("color", None)
            if not shown and not e.get("showLabel") and "clickableInfo" not in e:      # nothing of it is seen
                for k in [k for k in rest if k not in FORMULAS]:
                    keep.setdefault("also", {})[k] = rest.pop(k)
            if keep.get("also", {}).get("color", 0) is None and "color" not in e:
                keep["also"].pop("color")
        click = rest.pop("clickableInfo", None)
        d["fields"].update(self.other(rest, key))
        if click:
            if isinstance(click.get("latex"), str) and click["latex"]:
                d["fields"]["click"] = self.doing(key, read(click["latex"], self.fns))
            more = {k: v for k, v in click.items() if k != "latex" and (k, v) != ("enabled", True)}
            more.update({"enabled": None} if "enabled" not in click else {})
            more.update({"latex": click.get("latex")} if "click" not in d["fields"] else {})
            if isinstance(more.get("description"), str):
                d["fields"]["clickDescription"] = more.pop("description")
            if more:
                d["fields"]["clickOptions"] = ("json", self.hide({"clickableInfo": more})["clickableInfo"])
        if d["kind"] == "action" and d["fields"]:             # an action with colours, clicks ...: they have no effect
            keep.setdefault("also", {}).update({k: v for k, v in e.items() if k in rest or k == "clickableInfo"})
            d["fields"] = {}
        if d["fields"].get("showLabel") == ("json", True) and "label" in d["fields"]:
            d["fields"].pop("showLabel")                      # what a label means
        elif "label" in d["fields"] and "showLabel" not in d["fields"]:
            keep.setdefault("also", {})["label"] = e["label"]
            d["fields"].pop("label")
        return d, key, keep

    def unmention(self, text):
        names = self.memory["names"]

        def f(m):
            n = names.get(m.group(1) or m.group(2))
            return m.group() if n is None else n if m.group(1) else n.replace("{", "").replace("}", "")
        return WORD.sub(f, text)

    def other(self, rest, key=None):
        """the fields of an item beyond the usual ones"""
        out = {}
        for k in [k for k in FORMULAS if k in rest] + [k for k in rest if k not in FORMULAS]:
            v = rest[k]
            if k in FORMULAS and isinstance(v, str) and key:
                out[SOURCE_OF.get(k, k)] = self.told(key, read(v, self.fns))
            elif k == "label":
                out[k] = self.label(v)
            elif k in syntax.RANGES and key and isinstance(v, dict) and set(v) == {"min", "max"} and all(isinstance(x, str) and x for x in v.values()):
                out[k] = ("list", [self.told(key, read(v[x], self.fns)) for x in ("min", "max")])
            elif isinstance(v, str) and k not in FORMULAS:
                word = next((w for w, c in syntax.COLORS.items() if c == v and w not in self.memory["names"]), None)
                out[k] = ("name", word) if k == "color" and word else v
            else:
                out[SOURCE_OF.get(k, k)] = ("json", self.hide({k: v})[k])
        return out

    def slider(self, d, key, s, keep):
        def end(k, endless):
            return self.told(key, read(s[k], self.fns)) if s.get("hard" + k.capitalize()) is True and s.get(k) else endless
        d["slider"] = [end("min", ("neg", ("word", "infinity"))), end("max", ("word", "infinity"))]
        if s.get("step"):
            d["slider"].append(self.told(key, read(s["step"], self.fns)))
        made = {k for k in ("min", "max") if s.get("hard" + k.capitalize()) is True and s.get(k)}
        made |= {"hard" + k.capitalize() for k in made} | ({"step"} if s.get("step") else set())
        more = {k: v for k, v in s.items() if k not in made}
        idle = [k for k in more if k in ("min", "max") or k in ("hardMin", "hardMax", "isPlaying", "step") and not more[k]]
        if idle:                                              # an end the slider doesn't keep to means nothing
            keep["slider"] = {k: more.pop(k) for k in idle}
        for word, field in MOVES.items():
            v = more.get(field)
            if field == "isPlaying" and v is True or field == "playDirection" and v == -1:
                d["fields"][word] = ("json", True)
            elif field == "loopMode" and isinstance(v, str):
                d["fields"][word] = v
            elif field == "animationPeriod" and type(v) in (int, float) and 1 <= v < 1e15:
                d["fields"][word] = ("num", str(int(v)) if v == int(v) else repr(v))
            else:
                continue
            more.pop(field)
        if d["slider"] == ENDLESS and (keep.get("slider") is not None or d["fields"].keys() & MOVES.keys() or not s):
            d.pop("slider")
        if more:
            d["fields"]["sliderOptions"] = ("json", self.hide({"slider": more})["slider"])

    # ---- the whole
    def take(self):
        """(files {name: text}, pictures {name: bytes}, memory)"""
        self.decls, self.keys = {}, {}
        for e in self.items:
            found = self.declaration(e)
            if found is None:
                self.memory["items"].append({"raw": e})
                continue
            d, key, keep = found
            if e.get("hidden") is False and e["type"] == "expression" and d["kind"] != "raw":     # says nothing, but some programs write it
                keep.setdefault("also", {})["hidden"] = False
            self.decls[e["id"]], self.keys[e["id"]] = d, key
            self.memory["items"].append({"key": key, "id": e["id"], **({"in": e["folderId"]} if e.get("folderId") else {}),
                                         "order": ",".join(e), **keep})
            if e["type"] == "folder":
                self.memory["items"][-1].update({k: v for k, v in e.items() if k not in ("type", "id")})
        if self.table:
            self.problems += [f"names.txt names #{s} {n!r}, which the graph no longer has"
                              for s, n in self.table.item.items() if s not in self.table.seen]
        t = self.state["expressions"].get("ticker")
        run = []
        if t and t.get("handlerLatex") and "ticker" not in self.plain:
            step = self.told("ticker", read(t.get("minStepLatex") or "0", self.fns))
            run = [{"kind": "every", "fields": {} if step == ("num", "0") else {"minStep": step}, "body": self.doing("ticker", read(t["handlerLatex"], self.fns))}]
        try:
            files = self.files(run)
        except ValueError as e:
            raise SystemExit(str(e))
        rest = {k: v if k != "expressions" else None for k, v in self.state.items()}       # None: the list goes here
        if t is not None:
            rest["ticker"] = {k: v for k, v in t.items() if not run or k not in ("handlerLatex", "minStepLatex")}
        told, rest = settings.take(rest)
        files[settings.FILE] = settings.write(told)
        files["graph.json"] = json.dumps(rest, indent=1, ensure_ascii=False) + "\n"
        return files, dict(self.pictures.values()), self.memory

    def files(self, run):
        real = [e for e in self.items if e["id"] in self.decls]
        if self.table:
            files = self.files_by_table(real)
        else:
            files, name, folders = {}, "01-start.plot", {}
            for e in real:
                d = self.decls[e["id"]]
                if e["type"] == "folder":
                    slug = re.sub(r"[^a-z0-9]+", "-", e["title"].lower()).strip("-") or "folder"
                    name, folders[e["id"]] = f"{len(files) + 1:02d}-{slug}.plot", d["items"]
                    files[name] = [d]
                elif e.get("folderId") in folders:            # (one that stands apart from its folder, too: memory.json has its place)
                    folders[e["folderId"]].append(d)
                else:
                    files.setdefault(name, []).append(d)
        self.shorter(files, run)
        if not self.table and len(real) <= SMALL:
            return {"main.plot": syntax.write([d for ds in files.values() for d in ds] + run)}
        out = {f: syntax.write(ds) for f, ds in files.items()}
        out["main.plot"] = syntax.write([{"kind": "include", "name": f} for f in files] + run)
        return out

    def shorter(self, files, run):
        """groups, blocks and the short forms of formulas, in place"""
        everything = list(self.decls.values()) + run
        actions = {d["name"]: d for d in everything if d["kind"] == "action"}
        taken = {d["name"] for d in everything if d["kind"] in ("define", "action")} | syntax.RESERVED
        writes = lambda x: sets_of(x, actions)[1]  # noqa: E731
        for ds in files.values():
            folders = [d for d in ds if d["kind"] == "folder"]
            for d in folders:
                d["items"][:] = arrange(d["items"], everything, taken, writes)
            if not folders:
                ds[:] = arrange(ds, everything, taken, writes)
        shorten_all(list(self.decls.values()), run[0] if run else None,
                    [d for ds in files.values() for d in inner(ds) if d["kind"] == "when"])
        dot(everything, files.values())
        known = {**self.project.hook("rows", {}), **rows_before(self.project)}
        for ds in files.values():
            for d in inner(ds):
                if d["kind"] == "table" and d["name"] in known:
                    if len(known[d["name"]]) == len(d["items"][0]["body"][1]):
                        d["rows"] = known[d["name"]]
                    else:
                        self.problems.append(f"table {d['name']} has {len(d['items'][0]['body'][1])} rows, but {len(known[d['name']])} names for them")

    def files_by_table(self, real):
        """which file and folder an item goes to: its definition's place in names.txt, or the one its old folder has"""
        table = self.table
        titles = {e["id"]: e["title"] for e in real if e["type"] == "folder"}
        real = [e for e in real if e["type"] != "folder"]
        folders = {f: [] for f in table.folders}
        place, first = {}, set()
        for e in real:
            old = titles.get(e.get("folderId"))
            n = self.body[e["id"]][0] if e["type"] == "expression" else None
            place[e["id"]] = table.where.get(n) or table.old_folder.get(old) or ("rest.plot", old or "Rest")
            folders.setdefault(place[e["id"]], [])
        for k, e in enumerate(real):                          # a note goes where the item behind it goes
            old = titles.get(e.get("folderId"))
            if e["type"] == "text":
                nxt = next((x for x in real[k + 1:] if x.get("folderId") != e.get("folderId") or x["type"] != "text"), None)
                if nxt is not None and nxt.get("folderId") == e.get("folderId"):
                    place[e["id"]] = (table.old_folder.get(old) if old not in first else None) or place[nxt["id"]]
            first.add(old)
            folders[place[e["id"]]].append(e["id"])
        order = [i for ids in folders.values() for i in ids]
        for kind in ("image", "expression"):                  # what is drawn later is drawn on top
            # plain pictures lie under all drawings; one with `foreground` stands in the order of the drawings
            a = [e["id"] for e in real if (e["type"] == "image" and bool(e.get("foreground")) == (kind == "expression") or
                                           kind == e["type"] == "expression" and
                                           (self.decls[e["id"]]["kind"] == "draw" or self.decls[e["id"]].get("shown")))]
            b = [i for i in order if i in set(a)]
            if a != b:
                x, y = next((x, y) for x, y in zip(a, b) if x != y)
                self.problems.append(f"the folders of names.txt change the draw order ({kind}: {self.keys[y]} comes before {self.keys[x]})")
        files = {}
        for (file, title), ids in folders.items():
            if ids:
                files.setdefault(file, []).append({"kind": "folder", "name": title, "items": [self.decls[i] for i in ids],
                                                   "fields": {"open": ("json", True)} if title in table.open else {}})
        return files


def without_sums(x, n):
    """a tree without what stands in the sums over n"""
    if x[0] == "call" and x[1] in SUMS and x[2][0][2][0][0] == n:
        return without_sums(x[2][0][2][0][1], n)
    return over(x, lambda y: without_sums(y, n))


def join(parts):
    out = []
    for p in parts:
        if isinstance(p, str) and out and isinstance(out[-1], str):
            out[-1] += p
        elif p:
            out.append(p)
    return out


def sets_in(x):
    out = {x[1]} if x[0] == "set" else set()
    for y in children(x):
        out |= sets_in(y)
    return out


def rows_before(project):
    """{table: names of its rows} in the source that was there: a graph can't hold them"""
    out = {}
    for f in Path(project.folder).rglob("*.plot"):
        try:
            out.update({d["name"]: d["rows"] for d in inner(syntax.read(f.read_text("utf-8"), f.name)) if d.get("rows")})
        except syntax.SourceError:                            # a source that can't be read is being replaced
            pass
    return out


def write_project(project, files, pictures, memory):
    os.makedirs(project.path("pictures"), exist_ok=True)
    for base, _, names in os.walk(project.folder):            # the source that was there
        for f in names:
            if f.endswith(".plot") or os.path.basename(base) == "pictures" and os.path.dirname(base) == project.folder:
                os.remove(os.path.join(base, f))
    for f, text in files.items():
        os.makedirs(os.path.dirname(project.path(f)), exist_ok=True)
        with open(project.path(f), "w", encoding="utf-8", newline="\n") as h:
            h.write(text)
    for f, raw in pictures.items():
        with open(project.path("pictures", f), "wb") as h:
            h.write(raw)
    if not project.known:
        with open(project.path("project.json"), "w", encoding="utf-8", newline="\n") as h:
            h.write(json.dumps({"output": "graph.txt", "graphNames": "kept"}, indent=2) + "\n")
    with open(project.path("memory.json"), "w", encoding="utf-8", newline="\n") as h:
        h.write("{\n" + ",\n".join(f"{json.dumps(k)}: " + rows(v) for k, v in memory.items()) + "\n}\n")


def rows(v):
    """json with one entry per line"""
    dump = lambda x: json.dumps(x, ensure_ascii=False)      
    if isinstance(v, list):
        return "[\n" + ",\n".join(dump(x) for x in v) + "\n]"
    return "{\n" + ",\n".join(dump(k) + ": " + dump(x) for k, x in v.items()) + "\n}"


def learn_spelling(taker, project):
    """compile what was written and note every formula that came out in another spelling. Anything else that differs is a
    mistake of this program and stops it."""
    def ticker(s):
        return s["expressions"].get("ticker") or {}

    decls, run, rest, _ = load_source(project)
    expand_all(decls + ([run] if run else []))
    memory = taker.memory
    b = Builder(project, decls, memory, rest)
    made = {e["id"]: e for e in b.build(run, rest)[0]["expressions"]["list"]}
    want = {e["id"]: e for e in taker.items}
    key_of = {x["id"]: x["key"] for x in memory["items"] if "key" in x}
    for i, w in want.items():
        m = made.get(i)
        if m is None or i not in key_of:
            continue
        spelled = {}
        for (d, k), (a, _) in zip(spots(w), spots(m)):
            if d[k] != a.get(k) if isinstance(a, dict) else d[k] != a[k]:
                where = next((x for x in INSIDE if w.get(x) is d), None)
                spelled[f"{where}.{k}" if where else k] = d[k]
        if isinstance(w.get("label"), str) and w["label"] != m.get("label"):
            spelled["label"] = w["label"]
        if spelled:
            memory["spelling"][key_of[i]] = spelled
    t = {k: v for k, v in ticker(taker.state).items() if k in ("handlerLatex", "minStepLatex")}
    if t and run:
        memory["spelling"]["ticker"] = t
    return memory


BRACE = re.compile(r"\$(\\*)\{")                         # ${ in a formula of Desmos: written $\{, as ${name} is a name
PLACE = re.compile(r"^(\S+\.plot):(\d+):", re.M)


def not_told(taker, project, error):
    """the ids of the rows that are why the source of this graph can't be read or built"""
    ids, items = set(), {e["id"]: e for e in taker.items if e["type"] in ("expression", "image") and e["id"] not in taker.plain}
    fresh = Taker(taker.project, taker.state, taker.draft, plain=taker.plain)
    for i, e in items.items():
        try:
            found = fresh.declaration(e)
            if found:
                syntax.read(syntax.write([found[0]]))
        except (ValueError, LookupError, TypeError, syntax.SourceError):
            ids.add(i)
    if ids:
        return ids
    try:
        decls, run, rest, _ = load_source(project)
        expand_all(decls + ([run] if run else []))
    except (SystemExit, OSError, ValueError, syntax.SourceError):
        return ids
    if run:
        at_run = (run["file"], run["line"])
    b, by_key = Builder(project, decls, taker.memory, rest), {x["key"]: x["id"] for x in taker.memory["items"] if "key" in x}
    at = [(d["file"], d["line"], by_key.get(b.key(d))) for d in decls]
    for file, line in PLACE.findall(str(error)):
        if run and at_run[0] == file and at_run[1] <= int(line):
            ids.add("ticker")
            continue
        there = [i for f, n, i in at if f == file and n <= int(line)]
        ids |= {i for i in there[-1:] if i in items}
    return ids


def take_over(graph, folder, draft=False):
    """the import command"""
    project = Project(folder)
    if not project.known:
        project.set["graphNames"] = "kept"
    state = whole(graph) if isinstance(graph, dict) else load(graph)
    plain, first = set(), None
    while True:                                               # a row that can't be told in the source is kept as Desmos has it
        taker = Taker(project, state, draft, plain=frozenset(plain))
        error, ids = None, set()
        try:
            files, pictures, memory = taker.take()
            problems = list(dict.fromkeys(taker.problems))
            if problems and not draft:
                break
            write_project(project, files, pictures, memory)
            memory = learn_spelling(taker, project)
            write_project(project, files, pictures, memory)
            different = differences(compile_project(project, memory)[1](True), without_page(state))
            rows_there = {e["id"] for e in taker.items if e["type"] in ("expression", "image")}
            ids = {d.split(" ")[1].rstrip(":") for d in different if d.startswith("item ")} & rows_there | {"ticker" for d in different if d.startswith("ticker:")}
        except (SystemExit, ValueError, LookupError, TypeError, syntax.SourceError) as e:
            error = e
            ids = not_told(taker, project, e) - plain or {"ticker", *(e["id"] for e in taker.items if e["type"] in ("expression", "image"))}
        first = first or error
        if not ids - plain:
            if error:
                raise first
            break
        plain |= ids
    for r in dict.fromkeys(taker.remarks):
        print("note:", r)
    if problems:
        print("\n".join(problems))
        print(f"{len(problems)} problems" + ("" if draft else ": nothing written"))
        if not draft:
            raise SystemExit(1)
    if taker.plain:
        print(f"note: kept as Desmos has them, since the language can't say them: {len(taker.plain)} rows")
    print(f"{len(files) - 1} source files, {len(pictures)} pictures, {len(memory['names'])} names, {len(memory['items'])} items; "
          + ("built again: the same graph" if not different else f"built again: {len(different)} DIFFERENCES"))
    if different:
        print("\n".join(different[:20]))
        raise SystemExit(2)
