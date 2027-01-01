"""Changes made to the graph itself (a slider moved, a colour picked, a formula typed in Desmos), written back into the source.

Only the declaration that changed is touched, and in it only what changed: comments and layout stay. After every change the
program is compiled again. If that doesn't give the graph that was asked for, the change is taken back and told instead."""
import json
import re
import tempfile

from .build import compile_project
from .formula import TOKEN, read, split_define
from .graphs import CONSTRUCTION, normal_state, object_of, said, whole
from .importer import Taker
from .names import desmos, guess
from .project import Project, lay_out
from .signs import NOT_FORMULA, OBJECT, read_greek, write_greek
from .short import shorten_all
from .syntax import FRAGILE, RESERVED, SYNTAX, SourceError, lines_of, write_one

HEAD = re.compile(r"^( *)((?:(?:draw|var|fcn|num|number|numbers|list|point|points|color|colors|shape|shapes) +(?=[^\s=:(]))*)(.*)$", re.S)
STEP = 4


class Source:
    """a program with the graph it makes and where in it each item stands"""

    def __init__(self, files, main):
        self.files, self.main = files, main
        with tempfile.TemporaryDirectory() as folder:
            lay_out(files, folder, main)
            _, finish, _, b = compile_project(Project(folder))
            self.graph = finish()
        self.names, self.said = {graph: own for own, graph in b.names.items()}, b
        self.items = {e["id"]: e for e in self.graph["expressions"]["list"]}
        b.count, self.at, self.titles, seen = {}, {}, {}, {}
        for d in b.decls:
            at = (main if d["file"] == "main.plot" else d["file"], d["line"])
            i = b.id(b.key(d))
            self.at[i] = at
            if d["kind"] == "draw" or d.get("nameless"):
                self.titles[i] = d["name"]           # the graph itself doesn't know it
            seen[at] = seen.get(at, 0) + 1 + bool(d.get("used"))
        self.shared = {i for i, at in self.at.items() if seen[at] > 1}

    def word(self, at):
        """the type of what is defined at a place"""
        return self.said.words_by_line("main.plot" if at[0] == self.main else at[0]).get(at[1])


def nodes(lines):
    for x in lines:
        yield x
        yield from nodes(x.under)


class Block:
    """the rows of one declaration, in pieces: its head, the lines of its formula or steps, and its options"""

    def __init__(self, text, line):
        groups = []
        rows, every = text.split("\n"), list(nodes(lines_of(text, "", groups)))
        texts = {n for a, b, *_ in groups for n in range(a + 1, b + 1)}      # rows that start in a text
        here = next((n for n, x in enumerate(every) if x.number == line), None)
        if here is None:
            raise LookupError(line)
        x, inside = every[here], len(list(nodes(every[here].under)))

        def end(n):
            """the last row that belongs to what stands before node n"""
            last = every[n].number - 1 if n < len(every) else len(rows)
            while last > 1 and last not in texts and re.match(r"\s*(#(?!#)|$)", rows[last - 1]):
                last -= 1
            return last
        self.indent, self.first, self.last, self.under = x.indent, line, end(here + 1 + inside), x.under
        self.options, self.body, n = {}, [], here + 1
        until = (x.under[0].number if x.under else self.last + 1) - 1
        self.head = rows[line - 1:until]
        for child in x.under:
            size, first = 1 + len(list(nodes(child.under))), child.number
            piece = rows[first - 1:max(end(n + size), first)]
            if child.tokens and len(child.tokens) > 1 and child.tokens[0][0] == "name" and child.tokens[1][1] == ":" and child.tokens[0][1] not in SYNTAX - {"color", "step"}:
                self.options[child.tokens[0][1]] = piece
            else:
                self.body += piece
            n += size

    def moved(self, by):
        """the same, so many columns further in"""
        far = lambda rows: [" " * by + row if row else row for row in rows]  # noqa: E731
        self.head, self.body, self.options = far(self.head), far(self.body), {k: far(v) for k, v in self.options.items()}
        return self

    def rows(self, steps):
        """steps: an action, whose options stand before what it does"""
        options = [row for piece in self.options.values() for row in piece]
        return self.head + (options + self.body if steps else self.body + options)


def with_note(old, new):
    """the new rows with the comment that stood behind the old one"""
    note = re.search(r"\s+#(?!#)[^\"]*$", old[0]) if len(old) == 1 else None
    return [new[0] + note.group(), *new[1:]] if note else new


def filled(state):
    """the graph with what Desmos leaves out"""
    state = json.loads(json.dumps(state))
    ticker = state["expressions"].get("ticker") or {}
    if ticker.get("handlerLatex") and not ticker.get("minStepLatex"):
        ticker["minStepLatex"] = "0"
    state["expressions"]["list"] = [e if e.get("type") == "image" else said(e) for e in state["expressions"]["list"]]
    return state


def same(a, b):
    empty = (None, False, "", {}, [])
    if isinstance(a, dict) and isinstance(b, dict):
        return all(same(a.get(k), b.get(k)) for k in {**a, **b})
    return a == b or a in empty and b in empty


def exact_names(state, names):
    """{name in the graph: name in the source}, also for what is new there: a whole graph taken over may get nicer names, a line written
    back has to make just the name it has"""
    out, taken = dict(names), set(names.values())
    defined = {n: (params, b) for n, params, b in (split_define(e.get("latex") or "") for e in state["expressions"]["list"]) if n}
    objects = {n: read(b) for n, (_, b) in defined.items() if n[0] == OBJECT}
    for e in state["expressions"]["list"]:
        n = split_define(e.get("latex") or "")[0]
        own = n and n.replace("_{", "").replace("}", "")
        if n in objects:                                      # a new object: point12
            what = object_of(objects[n], objects, {k: defined[k][0] for k in objects})
            own = guess(n, "move" if defined[n][0] is not None else what if isinstance(what, str) else "object")
        if n and n not in out and (n in objects or desmos(own) == n) and own not in taken and own not in RESERVED and own not in FRAGILE:
            out[n] = own
            taken.add(own)
    return out


class Back:
    def __init__(self, files, main, before, after):
        self.source = Source(files, main)
        self.before, self.after = filled(before), filled(after)
        self.was = {e["id"]: e for e in self.before["expressions"]["list"]}
        self.now = {e["id"]: e for e in self.after["expressions"]["list"]}
        self.normal = {e["id"]: e for e in normal_state(self.after)["expressions"]["list"]}
        self.ids, self.left, self.lines = {}, [], []
        with tempfile.TemporaryDirectory() as folder:
            self.takers = [Taker(Project(folder), s, True, exact_names(s, self.source.names)) for s in (self.before, self.after)]
        known = {url: (f.removeprefix("pictures/"), b"") for f, url in files.items() if f.startswith("pictures/")}
        for t in self.takers:
            t.pictures = known                                # a new picture gets a name that is still free
        self.told = [self.declarations(t) for t in self.takers]

    @staticmethod
    def declarations(taker):
        """{id: declaration} of a graph"""
        out = {}
        for e in taker.items:
            found = taker.declaration(e)
            if found:
                out[e["id"]] = found[0]
        ticker, run = taker.state["expressions"].get("ticker") or {}, None
        if ticker.get("handlerLatex"):
            step = taker.told("ticker", read(ticker.get("minStepLatex", "0"), taker.fns))
            run = {"kind": "every", "fields": {} if step == ("num", "0") else {"minStep": step}, "body": taker.doing("ticker", read(ticker["handlerLatex"], taker.fns))}
            out["ticker"] = run
        shorten_all([d for d in out.values() if d is not run], run)
        return out

    def work(self):
        for i, e in self.now.items():
            if i == CONSTRUCTION:                             # it stands in the code when there is something in it
                continue
            if i not in self.was:
                self.attempt(i, self.add)
            elif {k: v for k, v in e.items() if k != "folderId"} != {k: v for k, v in self.was[i].items() if k != "folderId"}:
                self.attempt(i, self.change)
            elif e.get("folderId") != self.was[i].get("folderId"):
                self.left.append({"id": i, "why": "it moved to another folder; the code keeps its own order"})
        late = self.objects_left()
        while late:                                           # an object can come when what it needs stands there: that may be further down
            self.left = [x for x in self.left if x["id"] not in late]
            for i in late:
                self.attempt(i, self.add)
            late, tried = self.objects_left(), len(late)
            if len(late) == tried:
                break
        gone, before = [i for i in self.was if i not in self.now and i != CONSTRUCTION], len(self.left)
        while gone:                                           # a point can go when what needs it has gone
            for i in gone:
                self.attempt(i, self.remove)
            still = [x["id"] for x in self.left[before:]]
            if not still or len(still) == len(gone):
                break
            gone = still
            del self.left[before:]
        run = [s["expressions"].get("ticker") or {} for s in (self.before, self.after)]
        if any(run[0].get(k) != run[1].get(k) for k in ("handlerLatex", "minStepLatex")):
            self.attempt("ticker", self.ticker)
        return {"files": self.source.files, "ids": self.ids, "left": self.left, "lines": self.lines}

    def objects_left(self):
        return [x["id"] for x in self.left if x["id"] not in self.was and self.now[x["id"]].get("folderId") == CONSTRUCTION]

    def pictures(self, text):
        """the files of the pictures a text speaks of"""
        return {f"pictures/{n}": url for url, (n, _) in self.takers[1].pictures.items() if f'"pictures/{n}"' in text}

    def attempt(self, i, work):
        """one change, in the ways it could be written; the first that gives the right graph stays"""
        why = "the code can't say this"
        try:
            for file, text, line in work(i):
                try:
                    new = Source({**self.source.files, **self.pictures(text), file: text}, self.source.main)
                except SystemExit as e:
                    why = re.sub(r"^main\.plot:", "line ", str(e).split("\n")[0])
                    continue
                if (wrong := self.wrong(i, new, (file, line))) is None:
                    self.source = new
                    self.lines.append([file, line])
                    return
                why = wrong
        except LookupError as e:
            why = str(e.args[0]) if e.args and isinstance(e.args[0], str) else why
        except SourceError as e:
            why = e.message
        except ValueError:                                    # no words for it (syntax.show)
            pass
        self.left.append({"id": i, "why": why})

    def wrong(self, i, new, at):
        """None when the program makes what the graph shows and everything else is as before"""
        old = self.source
        if i == "ticker":
            made = normal_state(new.graph)["expressions"].get("ticker") or {}
            want = normal_state(self.after)["expressions"].get("ticker") or {}
            return None if all(same(made.get(k), want.get(k)) for k in ("handlerLatex", "minStepLatex")) and new.items == old.items else "the code can't say this ticker"
        mine = next((k for k, a in new.at.items() if a == at and k not in new.shared), None) if i in self.now else None
        rest = lambda items, but: {k: v for k, v in items.items() if k not in (but, CONSTRUCTION)}  # noqa: E731
        if rest(new.items, mine) != rest(old.items, i):
            return "it would change other parts of the graph"
        if i not in self.now:
            return None
        if mine not in new.items:
            return "the code can't say this"
        made = next(e for e in normal_state(new.graph)["expressions"]["list"] if e["id"] == mine)
        want, was = self.normal[i], self.was.get(i)
        fields = [k for k in {**want, **(was or {})} if k not in ("id", "folderId") and (was is None or self.now[i].get(k) != was.get(k))]
        if was is None:
            fields = [k for k in fields if k in ("type", "latex", "title", "text", "hidden", "slider")]
        lost = [k for k in fields if not same(filled_item(made).get(k), want.get(k)) and not self.unseen(i, k)]
        if lost:
            return f"the code can't say its {', '.join(lost)}"
        if mine != i:
            self.ids[i] = mine
        return None

    def unseen(self, i, field):
        """how something looks that isn't drawn"""
        d = self.told[1].get(i)
        if d is None or d["kind"] not in ("define", "action") or d.get("shown") or field == "hidden" and self.now[i].get("hidden"):
            return False
        return field not in ("latex", "slider", "clickableInfo", "label", "showLabel")

    def place(self, i):
        if i not in self.source.at:
            raise LookupError("no line of the code makes it")
        file, line = self.source.at[i]
        if i in self.source.shared:
            raise LookupError(f"line {line} makes it together with other things")
        return file, line

    def change(self, i):
        file, line = self.place(i)
        if i not in self.told[0] or i not in self.told[1]:
            raise LookupError("the code can't say this")
        def titled(d):
            """with its title, which the graph doesn't know; what has got a name of its own needs none"""
            title = self.source.titles.get(i, d.get("name"))
            return {**d, "name": title} if d["kind"] == "draw" or d.get("nameless") and title else d
        yield from self.patched(file, line, *(titled(t[i]) for t in self.told))

    def ticker(self, _):
        old, new = (t.get("ticker") for t in self.told)
        if old is None:
            text = self.source.files[self.source.main].rstrip("\n")
            yield self.source.main, text + "\n\n" + write_one(new, 0) + "\n", text.count("\n") + 3
            return
        for file, text in self.source.files.items():
            for x in lines_of(text, file) if file.endswith(".plot") else ():
                if x.tokens and x.tokens[0][1] in ("ticker", "every"):
                    if new is None:
                        yield self.cut(file, x.number)
                    else:
                        yield from self.patched(file, x.number, old, new)
                    return
        raise LookupError("the code has no ticker")

    def patched(self, file, line, old, new):
        text = self.source.files[file]
        block = Block(text, line)
        a, b = (Block(write_one({**d, "items": []} if d["kind"] == "folder" else d, 0), 1).moved(block.indent) for d in (old, new))
        if new["kind"] == "folder":                           # what is in it stays where it is
            own = [x for x in block.under if len(x.tokens) > 1 and x.tokens[1][1] == ":"]
            block = Block("\n".join(text.split("\n")[:(own[-1].number if own else line)]), line)
        for k in {**a.options, **b.options}:
            if a.options.get(k) != b.options.get(k) or old["kind"] != new["kind"] and k not in block.options:      # what went without saying doesn't for another kind
                if k in b.options:
                    block.options[k] = with_note(block.options.get(k, []), b.options[k])
                elif not (old.get("shown") and new["kind"] == "define" and not new.get("shown")):     # hidden: its color waits
                    block.options.pop(k, None)
        if (a.head, a.body) == (b.head, b.body):
            yield self.put(file, block, block.head, new)
            return
        pad, said, _ = HEAD.match(block.head[0]).groups()
        plain = HEAD.match(b.head[0]).group(3)
        block.body = b.body
        above = block.head
        first = lambda word: with_note(above, [pad + word + plain, *b.head[1:]])  # noqa: E731
        named = old["kind"] == "draw" and new["kind"] == "define"       # it has got a name: a type in front, too
        if not named:
            yield self.put(file, block, first(said), new)
        if said or named:                                     # a number has become a list: another word in front
            _, bare, _ = attempt = self.put(file, block, first(""), new)
            try:
                word = Source({**self.source.files, file: bare}, self.source.main).word((file, line))
            except SystemExit:
                word = None
            if word:
                yield self.put(file, block, first(word + " "), new)
            if named or not word:
                yield attempt

    def put(self, file, block, head, d):
        block.head = head
        rows = self.source.files[file].split("\n")
        rows[block.first - 1:block.last] = block.rows(d["kind"] in ("action", "every"))
        return file, "\n".join(rows), block.first

    def cut(self, file, line):
        text = self.source.files[file]
        block, rows = Block(text, line), text.split("\n")
        after = block.last
        if after < len(rows) and not rows[after].strip() and (block.first < 2 or not rows[block.first - 2].strip()):
            after += 1
        del rows[block.first - 1:after]
        return file, "\n".join(rows), block.first

    def remove(self, i):
        file, line = self.place(i)
        heading = self.source.at.get(CONSTRUCTION)
        if heading and heading[0] == file and self.was[i].get("folderId") == CONSTRUCTION and [x.number for x in Block(self.source.files[file], heading[1]).under] == [line]:
            line = heading[1]                                 # the last one in it
        yield self.cut(file, line)

    def add(self, i):
        e = self.now[i]
        if e["type"] == "expression" and not e.get("latex", "").strip("\\ "):
            raise LookupError("it is empty")
        d = self.told[1].get(i)
        if d is None:
            raise LookupError("the code can't say this")
        home = e.get("folderId")
        home = self.ids.get(home, home)
        above = None
        for k in self.now:                                    # the nearest item above it that stands in the code by itself
            if k == i:
                break
            own = self.ids.get(k, k)
            if own in self.source.at and own not in self.source.shared and (self.now[k].get("folderId") == e.get("folderId") or k == e.get("folderId") or not home and self.now[k]["type"] == "folder"):
                above = own
        if above:
            file, line = self.source.at[above]
            text = self.source.files[file]
            block = Block(text, line)
            at, indent = block.last, block.indent
            if above == home:
                own = [x for x in block.under if len(x.tokens) > 1 and x.tokens[1][1] == ":"]
                at, indent = own[-1].number if own else line, block.indent + STEP
        else:
            file, indent = self.source.main, 0
            text = self.source.files[file]
            at = len(text.rstrip("\n").split("\n")) if text.strip() else 0
        rows = text.split("\n")
        if home == CONSTRUCTION and home not in self.source.at:      # its first object
            rows, indent = [*rows[:at], *[""] * (at > 0), "construction"], STEP
            at = len(rows)
        new = write_one({**d, "items": []} if d["kind"] == "folder" else d, indent).split("\n")
        tall = len(new) > 1 or d["kind"] in ("folder", "note") or at > 0 and re.match(r" *#|\s{5,}", rows[at - 1]) is not None
        gap = [""] if at and rows[at - 1].strip() and tall and above != home else []
        line = at + len(gap) + 1
        tail = [""] if at < len(rows) and rows[at].strip() and tall else []

        def with_(head):
            return file, "\n".join(rows[:at] + gap + [head, *new[1:]] + tail + (rows[at:] or [""])), line
        pad, _, plain = HEAD.match(new[0]).groups()
        try:
            word = Source({**self.source.files, file: with_(pad + plain)[1]}, self.source.main).word((file, line))
        except SystemExit:
            word = None
        if word and word != "action":
            yield with_(f"{pad}{word} {plain}")
        yield with_(new[0])


def filled_item(e):
    return filled({"expressions": {"list": [e]}})["expressions"]["list"][0]


def with_names(x, new, key=None):
    """a graph, or a part of one, with other names in its formulas. new: {name: name}, as Desmos writes them"""
    if isinstance(x, dict):
        return {k: with_names(v, new, k) for k, v in x.items()}
    if isinstance(x, list):
        return [with_names(v, new, key) for v in x]
    if key == "label" and isinstance(x, str):
        for a, b in new.items():                              # ${s_ize} there
            for plain in (str, lambda n: n.replace("{", "").replace("}", "")):
                x = x.replace("${" + plain(write_greek(a)) + "}", "${" + plain(write_greek(b)) + "}")
        return x
    if not isinstance(x, str) or key in NOT_FORMULA:
        return x
    out, at, x = "", 0, read_greek(x)
    while at < len(x):
        m = TOKEN.match(x, at)
        v = m.group() if m else x[at]
        out += new.get(v if "_{" in v or "_" not in v else v[0] + "_{" + v[2:] + "}", v) if m and m.lastgroup in ("name", "letter") else v
        at += len(v)
    return write_greek(out)


def names_of(x, key=None):
    """the names in the formulas of a graph"""
    found = set()
    if isinstance(x, (dict, list)):
        for k, v in x.items() if isinstance(x, dict) else ((key, v) for v in x):
            found |= names_of(v, k)
    elif isinstance(x, str) and key not in NOT_FORMULA:
        with_names(x, Seen(found), key)
    return found


class Seen(dict):
    def __init__(self, found):
        super().__init__()
        self.found = found

    def get(self, name, other=None):
        self.found.add(name)
        return other


def renamed(files, main, before, after):
    """Names that were changed everywhere in the graph are changed in the program at once: one line after the other can't be right.
    (files, before, after, {id: new id}, [[file, line]]), with the graphs as if the program had always had the new names"""
    was = {e["id"]: e for e in before["expressions"]["list"]}
    pairs = {}
    for e in after["expressions"]["list"]:
        a, b = (split_define(x.get("latex") or "")[0] for x in (was.get(e["id"], {}), e))
        if a and b and a != b:
            pairs[a] = None if a in pairs else (b, e)
    there, now = (names_of(g["expressions"]) for g in (before, after)) if pairs else (set(), set())
    pairs = {a: x for a, x in pairs.items() if x and a not in now and x[0] not in there}
    if not pairs or len({b for b, _ in pairs.values()}) < len(pairs):
        return files, before, after, {}, []
    old = Source(files, main)
    with tempfile.TemporaryDirectory() as folder:
        taker = Taker(Project(folder), after, True, exact_names(after, old.names))
        own = {}
        for a, (_, e) in pairs.items():
            found = taker.declaration(e)
            if found and found[0].get("name") and a in old.names:
                own[old.names[a]] = found[0]["name"]
    word = re.compile(r'"(?:[^"\\\n]|\\.)*"|#.*|(?<![\w.])[^\W\d_]\w*')
    inside = re.compile(r"\$\{(\w+)\}|\$\[(\w+)\]")

    def put(m):
        v = m.group()
        if v[0] == "#":
            return v
        return own.get(v, v) if v[0] != '"' else inside.sub(lambda m: m.group().replace(m[1] or m[2], own.get(m[1] or m[2], m[1] or m[2])), v)
    texts = {f: word.sub(put, t) if f.endswith(".plot") else t for f, t in files.items()}
    try:
        new = Source(texts, main)
    except SystemExit:
        return files, before, after, {}, []
    ids = dict(zip(old.at, new.at))
    latex = {a: b for a, (b, _) in pairs.items()}

    def moved(g, latex):
        g = with_names(g, latex)
        g["expressions"]["list"] = [{**e, "id": ids.get(e["id"], e["id"]), **({"folderId": ids.get(e["folderId"], e["folderId"])} if "folderId" in e else {})} for e in g["expressions"]["list"]]
        return g
    if len(old.at) != len(new.at) or normal_state(moved(old.graph, latex)) != normal_state(new.graph):
        return files, before, after, {}, []
    lines = [list(old.at[e["id"]]) for _, e in pairs.values() if e["id"] in old.at]
    return texts, moved(before, latex), moved(after, latex), {a: b for a, b in ids.items() if a != b}, lines


def write_back(files, main, before, after):
    """files: {name: text}; before and after: the graph as Desmos had it when the program was loaded, and as it is now.
    {"files", "ids": {id in the graph: the id the program gives it now}, "left": [{"id", "why"}], "lines": [[file, line]]}"""
    files, before, after, ids, lines = renamed(dict(files), main, whole(before), whole(after))
    out = Back(files, main, before, after).work()
    if ids:
        back = {b: a for a, b in ids.items()}
        out["ids"] = {**ids, **{back.get(a, a): b for a, b in out["ids"].items()}}
        out["left"] = [{**x, "id": back.get(x["id"], x["id"])} for x in out["left"]]
        out["lines"] = lines + [x for x in out["lines"] if x not in lines]
    return out
