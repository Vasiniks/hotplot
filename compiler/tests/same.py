"""Does the Rust compiler answer exactly as the Python one (hotplot/service.py)?

python tests/same.py                  asks both everything below, and shows where they differ
python tests/same.py made docs        only these groups
python tests/same.py --without back   without these requests
python tests/same.py tests --part 1/3  every third request: three of them side by side ask all (build first, and set HOTPLOT_PROGRAMS=target/release)
python tests/same.py --web            asks the browser build (node web/build.mjs)
python tests/same.py --big FOLDER     and a large project as well (only read; without its hooks, extraNames and builds)
python tests/same.py --record         writes tests/answers.json, which `cargo test` replays without Python: some of everything

Groups: examples (the playground's, the manual's), desmos (every function and notation of documented.txt, matrices.txt and
spellings.txt, built and taken over), docs (the blocks in the documentation and the manual), texts (quotes and labels over
several rows, today's way and the old one), tests (every program and graph that
the Python tests touch), made (all of those with random mistakes in them), graphs (the graphs they make, taken over, and with
random changes in them), notebooks (a notebook with random changes in its page, its graphs and its programs), back (such changes written back into the programs), deep (brackets in brackets), commands (the
command line: what it says, the number it ends with, and the files it leaves)."""
import contextlib
import hashlib
import io
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SKILL = ROOT / "plugin" / "skills" / "hotplot"
GROUPS = ["examples", "desmos", "docs", "texts", "tests", "made", "graphs", "back", "renames", "deep", "settings", "notebooks", "commands"]
PROGRAMS, EXE = Path(os.environ.get("HOTPLOT_PROGRAMS") or HERE.parent / "target" / "release"), ".exe" if os.name == "nt" else ""
LONG = 1500                                                    # a recorded answer that is longer is only its sha1

if os.environ.get("PYTHONHASHSEED") != "0":                    # some mistakes are told in the order of a set
    sys.exit(subprocess.run([sys.executable, *sys.argv], env={**os.environ, "PYTHONHASHSEED": "0", "PYTHONUTF8": "1", "PYTHONDONTWRITEBYTECODE": "1"}).returncode)
sys.modules["PIL"] = None                                      # the Python importer names pictures of one colour by that, the Rust one doesn't
sys.path[:0] = [str(ROOT), str(ROOT / "tests")]

from hotplot import project, service, syntax  # noqa: E402
from hotplot.__main__ import main  # noqa: E402
from hotplot.playground import EXAMPLES  # noqa: E402


def dump(x):
    return json.dumps(x, ensure_ascii=False)


def files_in(folder):
    """a project as {name: text}, as the service takes it"""
    out = {}
    for p in sorted(Path(folder).rglob("*")):
        name = p.relative_to(folder).as_posix()
        if name.endswith(".plot") or p.name in ("notebook.json", "project.json", "names.txt", "memory.json", "graph.json", "graph.settings"):
            out[name] = p.read_bytes().decode("utf-8", "replace").replace("\r\n", "\n")
        elif p.parent.name == "pictures" and p.is_file():
            out[name] = project.data_address(name, p.read_bytes())
    return out


def big_project(folder):
    """one that may use what only Python can do: compared without that"""
    files = files_in(folder)
    settings = json.loads(files.get("project.json", "{}"))
    files["project.json"] = dump({k: v for k, v in settings.items() if k not in ("hooks", "extraNames", "builds")})
    return asks_of(files)


def names_of(files):
    """some names that can be explained, and one that can't"""
    found = dict.fromkeys(re.findall(r"^ *(?:[a-z]+ )?([A-Za-z]\w*)(?:\(.*?\))? =", files.get("main.plot", ""), re.M))
    return [*list(found)[:4], "nothing"]


def asks_of(files, all_of_it=True):
    yield {"do": "compile", "files": files}
    for name, text in files.items():
        if name.endswith(".plot"):
            yield {"do": "tidy", "text": text, "types": None}
    if all_of_it and [f for f in files if f.endswith(".plot")] == ["main.plot"]:
        yield {"do": "tidy", "text": files["main.plot"], "types": True}
        yield {"do": "tidy", "text": files["main.plot"], "types": False}
    if all_of_it:
        for name in names_of(files):
            yield {"do": "explain", "files": files, "name": name}


def examples():
    pictures = {k: v for k, v in files_in(EXAMPLES).items() if k.startswith("pictures/")}
    for p in sorted(Path(EXAMPLES).glob("*.plot")):
        yield from asks_of({"main.plot": p.read_text("utf-8"), **pictures})
    for p in sorted((SKILL / "examples").iterdir()):
        yield from asks_of(files_in(p))
    yield {"do": "words"}
    yield {"do": "sing"}


def desmos():
    for name in ("documented.txt", "matrices.txt"):
        given, formulas = rows_of(HERE / name)
        head = "\n".join(row[0] for row in given)
        yield {"do": "import", "graph": graph_of([row[-1] for row in given] + [row[-1 if name[0] == "d" else 1] for row in formulas])}
        for row in formulas:
            if not row[1].startswith("-") or name[0] == "m":
                yield from asks_of({"main.plot": f"{head}\nresult = {row[1 if name[0] == 'd' else 0]}\n"})
    yield from spellings()


def spellings(seed=7, each=4):
    """spellings.txt and the programs of its formulas: all in one graph, each alone with another behind it, with and without complex numbers"""
    given, formulas = rows_of(HERE / "spellings.txt")
    setup, those, r = [row[0] for row in given], [row[0] for row in formulas], random.Random(seed)
    for settings in ({}, {"complex": True}):
        yield {"do": "import", "graph": graph_of(setup + [f"Z_{{q{n}}}={s}" for n, s in enumerate(those)], **settings)}
        for s in those:
            for _ in range(each):
                a, b, name = r.choice(those), r.choice(those), r.choice(["i", "n", "t", r"\theta", "c", "x", "d"])
                rows = [s, s + a, r.choice(["y", "x", "r", "f", "e"]) + rf"\left({name}\right)={s}", r.choice(["r=", "i=", "y=", "a_{1}="]) + b + r.choice(["+", "-", r"\cdot ", "", "^2", "!", ","]) + s]
                yield {"do": "import", "graph": graph_of(setup + rows, **settings)}
    head = "\n".join(row[1] for row in given)
    for row in formulas:
        if row[1] != "latex":
            for v in (row[1], f"[{row[1]} for i = [1...3]]", f"sum(theta = 1, 3, theta * ({row[1]}))"):
                yield from asks_of({"main.plot": f"{head}\nresult = {v}\ny(t) = {v}\n", **({"graph.json": dump({"graph": {"complex": True}, "expressions": None})} if len(v) % 2 else {})})


def rows_of(path):
    """(what is given, the formulas) of documented.txt or matrices.txt: [the parts between |]"""
    out, now = {}, None
    for row in path.read_text("utf-8").splitlines():
        if row.startswith("== "):
            now = row[3:]
        elif row.strip() and now:
            out.setdefault(now, []).append(row.split(" | ", 2))
    return out.pop("given"), [row for rows in out.values() for row in rows]


def graph_of(formulas, **settings):
    items = [{"type": "expression", "id": str(n), "latex": s} for n, s in enumerate(formulas, 1)]
    return {"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}, **settings}, "expressions": {"list": items}}


def docs():
    for p in [ROOT / "README.md", *sorted((ROOT / "docs").glob("*.md")), *sorted(SKILL.rglob("*.md"))]:
        for block in re.findall(r"^```\w*\n(.*?)^```", p.read_text("utf-8"), re.M | re.S):
            yield from asks_of({"main.plot": block})
            yield {"do": "from_desmos", "text": block}


def tests():
    """what the Python tests give to the compiler"""
    import hotplot.importer
    import hotplot.playground
    import hotplot.tidy
    seen, was = {}, {}

    def ask(q):
        seen.setdefault(json.dumps(q), q)

    def spy(module, name, note):
        real = was[module, name] = getattr(module, name)

        def instead(*args, **more):
            with contextlib.suppress(OSError, ValueError, TypeError, KeyError):
                note(*args, **more)
            return real(*args, **more)
        for m in [module, *[m for n, m in list(sys.modules.items()) if n.startswith(("hotplot", "test_"))]]:
            if getattr(m, name, None) is real:
                was[m, name] = real
                setattr(m, name, instead)

    def project_seen(self, folder):
        for q in asks_of(files_in(folder)):
            ask(q)

    def tidy_seen(text, *_):
        ask({"do": "tidy", "text": text, "types": None})

    def types_seen(text, on, *_):
        ask({"do": "tidy", "text": text, "types": on})

    suite = unittest.defaultTestLoader.discover(str(ROOT / "tests"))
    spy(project.Project, "__init__", project_seen)
    spy(hotplot.tidy, "tidy", tidy_seen)
    spy(hotplot.tidy, "tell_types", types_seen)
    spy(hotplot.playground, "from_desmos", lambda text: ask({"do": "from_desmos", "text": text}))
    spy(syntax, "read", lambda text, *_: tidy_seen(text))
    spy(service, "call", lambda q: ask(q))
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            unittest.TextTestRunner(io.StringIO()).run(suite)
    finally:
        for (m, name), real in was.items():
            setattr(m, name, real)
    yield from seen.values()


WORDS = ["=", "->", "(", ")", "[", "]", ",", ":", ".", "...", "+", "-", "*", "/", "^", "if", "then", "else", "for", "in", "with", "match", "when", "draw", "var", "x", "y", "1", "2.5",
         "a", "b", "0", '"', "#", "##", "\\", "'", "<", ">=", "==", "and", "not", "or", "folder", "table", "enum", "record", "part", "sequence", "every", "ticker", "test", "action", "wait",
         "show", "label", "color", "click", "red", "yes", "no", "to", "of", "sum", "total", "length", "polygon", "latex", "include", "layers", "point", "number", "quote", ";", "matrix", ".cdf(", "^T", "theta", "i", "y(t) = ", "fcn", "derivative(", "factorial(", "sum(k = 1, 3, ", "\\n", "\\\n", "φ", "@", "    ", "\n"]
PIECE = re.compile(r"\w+|\s+|->|\.\.\.|[<>=!]=|.", re.S)


def broken(text, r):
    """the text with one to three small things wrong"""
    for _ in range(r.choice([1, 1, 1, 2, 3])):
        rows, how = text.split("\n"), r.randrange(8)
        n = r.randrange(len(rows))
        if how == 0:
            del rows[n]
        elif how == 1:
            rows.insert(r.randrange(len(rows) + 1), rows[n])
        elif how == 2:
            rows[n] = r.choice(["    " + rows[n], rows[n][4:], rows[n][1:], " " + rows[n]])
        elif how == 3:
            m = r.randrange(len(rows))
            rows[n], rows[m] = rows[m], rows[n]
        text = "\n".join(rows)
        pieces = PIECE.findall(text)
        if how > 3 and pieces:
            n = r.randrange(len(pieces))
            if how == 4:
                del pieces[n]
            elif how == 5:
                pieces[n] = r.choice(WORDS)
            elif how == 6:
                pieces.insert(n, " " + r.choice(WORDS) + " ")
            else:
                pieces[n] = r.choice(pieces)
            text = "".join(pieces)
    return text


def made(seed=1, each=6):
    r = random.Random(seed)
    for q in [q for g in (examples, desmos, docs, tests) for q in g()]:
        if q["do"] == "compile" and "main.plot" in q["files"]:
            size = len(q["files"]["main.plot"])
            for _ in range(each if size < 3000 else 2):
                files = {**q["files"], "main.plot": broken(q["files"]["main.plot"], r)}
                yield from asks_of(files, r.random() < 0.2)
        if q["do"] == "from_desmos":
            for _ in range(each):
                yield {**q, "text": broken(q["text"], r)}


def texts(seed=1, many=1500):
    """quotes, notes and labels of random pieces, in every place where a text may stand"""
    r = random.Random(seed)
    pieces = ["one", "two words", "\n", "\n", "\n    ", "\n        ", "\n\n", "\\n", "\\\n", "\\\\", '\\"', " ", "  ", "# no comment", "## b", "a -> 1", "${a}", "click: ", "é", "\t", '"', "\\"]
    heads = ["quote ", "quote\n    ", "## ", "", "point p = (1, a)\n    label: ", "folder ", "folder \"f\"\n    quote ", "folder \"f\"\n  quote\n      ", "go =\n    a -> 2\n    ", "enum e\n    b\n    quote ",
             "table t\n    name v\n    ", "    quote ", "quote", "image ", "f(x) =\n    quote "]
    for _ in range(many):
        rows = ["var a = 1"] if r.random() < 0.5 else []
        for _ in range(r.choice([1, 1, 2, 3])):
            head, body = r.choice(heads), "".join(r.choice(pieces) for _ in range(r.randrange(6)))
            rows.append(head + (body if head == "## " else f'"{body}"') + r.choice(["", "", "", ": (1, 1)", " # why", "\n    show: yes", "\n", " \\"]))
        yield from asks_of({"main.plot": "\n".join(rows)})


LATEX = [r"\left(", r"\right)", "+", "-", "=", ",", "x", "y", "a", "2", "0.5", r"\cdot ", r"\frac{1}{2}", r"\sin", "_{b}", "^{2}", r"\left\{", r"\right\}", r"\to ", "[", "]", "...", ">", r"\le ",
         ":", r"\operatorname{for}", r"\operatorname{with}", r"\operatorname{length}", ".x", ".y", r"\sqrt{2}", r"\pi ", " ", "'", "!", r"\left|", r"\right|", "S_{hown}", r"\phi", "R", "}", "{", r"\begin{bmatrix}", r"\end{bmatrix}", "&", r"\\", ";", "^{T}", r"\log_{2}", r"\sqrt[3]{x}", r"\det", r".\operatorname{cdf}", r"\theta", "i", "t", "3", "^", "^2", r"\frac", r"\frac{d}{dx}", r"\sum_{n=1}^{3}", r"\int_{0}^{1}", "dx", r"\cos", r"\ln", "^{-1}", r"y\left(t\right)="]


def changed(graph, r):
    """a graph with some formulas, texts or fields of it changed"""
    graph = json.loads(json.dumps(graph))
    items = graph["expressions"]["list"]
    for _ in range(r.choice([1, 1, 2, 4])):
        if not items:
            break
        e, how = r.choice(items), r.randrange(12)
        if how == 0:
            items.remove(e)
        elif how == 1:
            items.insert(r.randrange(len(items) + 1), {**e, "id": str(r.randrange(10 ** 6))})
        elif how == 2:
            e["color"] = r.choice(["#c74440", "#123456"])
        elif how == 3:
            e["hidden"] = r.choice([True, False])
        elif how == 4:
            e.update(r.choice([{"label": "a ${a} ${b_{c}}", "showLabel": True}, {"label": "plain"}, {"showLabel": True}, {"secret": True}, {"readonly": True}, {"pointSize": "9"}, {"lineWidth": "a+1"},
                               {"fillOpacity": "0.5"}, {"colorLatex": "C_{olor}"}, {"slider": {"hardMin": True, "min": "0", "max": "9", "step": "1"}}, {"slider": {"isPlaying": True, "min": "1"}},
                               {"clickableInfo": {"enabled": True, "latex": r"a\to a+1"}}, {"clickableInfo": {"latex": "", "description": "hm"}}, {"text": "see a_b and R_{ound}\nnext"}, {"collapsed": True}]))
        elif how == 5 and len(items) > 1:
            items.append(items.pop(r.randrange(len(items))))
        elif how == 6:
            items.append({"type": "expression", "id": str(r.randrange(10 ** 6)), "latex": "".join(r.choice(LATEX) for _ in range(r.randrange(1, 9)))})
        elif how == 7:
            new = r.choice([{"type": "expression", "id": "empty"}, {"type": "folder", "id": "f1", "title": "New one"}, {"type": "text", "id": "t1", "text": "a note $a _b_"},
                                   {"type": "table", "id": "tab", "columns": [{"latex": "x_{1}", "values": ["1", "2"], "id": "c1"}, {"latex": "y_{1}", "values": ["a", ""], "id": "c2"}]},
                                   {"type": "regression", "id": "r1", "title": "Odd"}, {"type": "image", "id": "i1", "image_url": "https://example.com/a.png", "name": "far"}])
            if all(x["id"] != new["id"] for x in items):       # in Desmos no two have the same
                items.append(new)
        elif isinstance(e.get("latex"), str):
            pieces = re.findall(r"\\[A-Za-z]+|_\{\w+\}|.", e["latex"], re.S)
            n = r.randrange(len(pieces) + 1)
            pieces[n:n + r.randrange(2)] = [r.choice(LATEX)] if r.random() < 0.7 else []
            e["latex"] = "".join(pieces)
    return graph


def programs():
    """the programs of the other groups that make a graph, with that graph"""
    seen = set()
    for q in [q for g in (examples, desmos, docs, tests) for q in g()]:
        if q["do"] == "compile" and dump(q) not in seen:
            seen.add(dump(q))
            graph = python(q).get("graph")
            if graph:
                yield q["files"], graph


def graphs(seed=2, each=3):
    r = random.Random(seed)
    for _, graph in programs():
        yield {"do": "import", "graph": graph}
        for _ in range(each):
            yield {"do": "import", "graph": changed(graph, r)}


def back(seed=3, each=3):
    r = random.Random(seed)
    for files, graph in programs():
        for _ in range(each):
            yield {"do": "back", "files": files, "main": "main.plot", "before": graph, "after": changed(graph, r)}


def renames(seed=5, each=2):
    """a name of the graph changed everywhere in it, and sometimes something else as well"""
    from hotplot.back import with_names
    from hotplot.formula import split_define
    r = random.Random(seed)
    for files, graph in programs():
        there = sorted({n for e in graph["expressions"]["list"] if (n := split_define(e.get("latex") or "")[0])})
        for _ in range(each if there else 0):
            new = {n: r.choice(["w", "q_{1}", "n_{ewName}", "A_{b}", r"\phi_{x}", "k", *there]) for n in r.sample(there, min(len(there), r.choice([1, 1, 1, 2])))}
            after = with_names(graph, new)
            yield {"do": "back", "files": files, "main": "main.plot", "before": graph, "after": changed(after, r) if r.random() < 0.3 else after}


def deep():
    for n in (10, 100, 300, 20000):
        for a, b in (("(", ")"), ("sin(", ")"), ("[", "]"), ("-", ""), ("not ", ""), ("1 + ", ""), ("2^", ""), ("if a > 1 then 2 else ", "")):
            text = "a = 1\nb = " + a * n + "a" + b * n + "\n"
            yield {"do": "compile", "files": {"main.plot": text}}
            yield {"do": "tidy", "text": text, "types": None}
        yield {"do": "from_desmos", "text": r"\left(" * n + "a" + r"\right)" * n}


def settings(seed=6, many=1500):
    """graph.settings, right and wrong, over graph.json; and graphs with such settings taken over"""
    from hotplot.settings import KNOWN
    r = random.Random(seed)
    numbers = ["1", "-10", "0", "2.50", "1e3", "-1.5E-7", "1e999", "007", ".5", "3.", "+1", "1" * 320, "pi", "-0", "0.1", "12345678901234567890", "\u0663"]
    values = ["yes", "no", "true", "false", "Yes", "", '"NONE"', '"BOTH"', '"POSITIVE"', '"both"', '"linear"', '"logarithmic"', '"a: \\"b\\" \u00e9 \\u00e9 \\n"', '"open', "'x'", "[1]", "null", "NaN", "x"]
    graphs_of = {"viewport": [{"xmin": -1, "ymin": -2.5, "xmax": 3, "ymax": 4e-7}, {"xmin": 1, "ymin": -2, "xmax": 1, "ymax": 4}, {"xmin": 0, "xmax": 1, "ymin": 0, "ymax": 1, "zmin": 0, "zmax": 1}],
                 "__v12ViewportLatexStash": [{"xmin": "-1", "xmax": "3", "ymin": "-2.5", "ymax": "9"}, {"xmin": 5}, 3]}
    likely = {"yes or no": ["yes", "no", "true"], "a number above 0": numbers, "a whole number": numbers}
    for n in range(many):
        lines = []
        for k in r.sample(list(KNOWN), r.randrange(1, 5)):
            if k == "viewport":
                a, b, c, d = r.sample(numbers[:6], 4) if r.random() < 0.7 else r.choices(numbers, k=4)
                v = f"x {a} to {b}, y {c} to {d}"
                v = v if r.random() < 0.9 else r.choice([v.replace(",", ""), v.replace("x", "z"), v + ", z 0 to 1", v.replace(" to ", " .. "), f"  {v}  ", v.replace(" ", "  ")])
            else:
                w = KNOWN[k]
                v = r.choice(values + numbers) if r.random() < 0.15 else r.choice(likely.get(w) or ([dump(x) for x in w] if isinstance(w, tuple) else values[-13:-6]))
            lines.append(r.choice([f"{k}: {v}"] * 12 + [f"{k}:{v}", f"  {k} : {v}\t", f"{k} {v}", f"{k.lower()}: {v}", f"{k}x: {v}", f"{k}: {v}\n{k}: {v}", f"\n{k}: {v}\r"]))
        paper = {k: r.choice(v) for k, v in graphs_of.items() if r.random() < 0.5}
        files = {"main.plot": "a = 1\n" if r.random() < 0.8 else "a = \n", "graph.settings": r.choice(["\n", "\r\n"]).join(lines) + r.choice(["", "\n"])}
        if paper or r.random() < 0.2:
            files["graph.json"] = dump({"version": 11, **({"randomSeed": "old"} if r.random() < 0.5 else {}), **({"graph": {"showGrid": False, **paper}} if r.random() < 0.9 else {}), "expressions": None})
        yield {"do": "compile", "files": files}
        some = {k: r.choice([True, False, 1, 0, 2.5, -1, "BOTH", "NONE", "linear", "logarithmic", "\u00e9\n\"", None, 1.0, 10 ** 20]) for k in r.sample([k for k in KNOWN if k not in ("viewport", "randomSeed")], r.randrange(5))}
        yield {"do": "import", "graph": {"version": 11, **({"randomSeed": r.choice(["", "abc", 3])} if r.random() < 0.5 else {}), "graph": {**paper, **some}, "expressions": {"list": [{"type": "expression", "id": "1", "latex": "a=1"}]}}}


PAGE_ROWS = [r"a=3", r"b=a+1", r"f\left(x\right)=ax", r"y=x^2", r"k+1", r"w=\left[1,2,3\right]", r"P=\left(1,2\right)", r"\left(a,b\right)", r"T_{wo}=2", r"y=\left(", "", r"x=3", r"c=0"]


def notebook(r):
    """a page with some expressions and some graphs, some of whose names are also the page's"""
    state = json.loads((ROOT / "tests" / "graphs" / "notebook.json").read_text("utf-8"))
    if r.random() < 0.3:
        return state
    cells, rows = {}, []
    for i in r.sample(range(30), r.randrange(1, 7)):
        if r.random() < 0.5:
            c = {"id": str(i), "type": "expression-cell", "latex": r.choice(PAGE_ROWS), "color": "#2d70b3", **r.choice([{}, {}, {"hidden": True}, {"slider": {"min": "1"}}])}
        else:
            own = graph_of(r.choices(PAGE_ROWS + [r"y=f\left(x\right)+a", r"c=b", r"y=T_{wo}x", r"q=\operatorname{total}\left(w\right)"], k=r.randrange(5)))
            c = {"id": str(i), "type": "graph-cell", "calculatorState": changed(own, r) if r.random() < 0.3 else own}
        cells[c["id"]] = c
        rows.append({"type": "row", "content": [{"type": "column", "content": [{"type": c["type"], "attrs": {"id": c["id"]}}]}]})
        if r.random() < 0.3:
            rows.append({"type": "row", "content": [{"type": "column", "content": [{"type": "paragraph", "attrs": {"format": "p"}, "content": [{"type": "text", "text": "a \"text\" é"}]}]}]})
    return {"version": 1, "cells": cells, "doc": {"type": "doc", "content": rows}}


def notebooks(seed=8, many=500):
    """notebooks taken over; then with something changed in a file, compiled, and the graphs in them alone"""
    r = random.Random(seed)
    for n in range(many):
        page = notebook(r)
        q = {"do": "import", "graph": page}
        yield q
        files = python(q).get("files")
        if not files:
            continue
        yield {"do": "compile", "files": files}
        plots = [name for name in files if name.endswith(".plot")]
        for _ in range(3):
            name, new = r.choice(plots), dict(files)
            new[name] = r.choice([broken(files[name], r), files[name] + r.choice(["num c5 = 8\n", "num a = 9\n", "quote \"no\"\n", 'folder "f"\n    num z9 = 1\n', "ticker\n    a -> 1\n", 'include "../main.plot"\n', "num s9 = a + b\n"])])
            if "./main" not in new[name].replace("../main", ""):   # (Python finds that file on the disk; here there is none)
                yield {"do": "compile", "files": new}
        told = json.loads(files["notebook.json"])
        for c in told["cells"].values():
            if "graph" in c and r.random() < 0.2:
                c["graph"] = r.choice(["graph-1", "none", "../x", 3])
        if told["cells"] and r.random() < 0.5:
            del told["cells"][r.choice(list(told["cells"]))]
        yield {"do": "compile", "files": {**files, "notebook.json": dump(told)}}
        yield {"do": "compile", "files": {name: text for name, text in files.items() if not name.endswith(("memory.json", "project.json"))}}      # as if written by hand
        if n % 12 == 0:
            other = notebook(r)
            yield {"do": "commands", "files": {"a.json": dump(page), "b.json": dump(other), **{f"n/{name}": text for name, text in files.items()}},
                   "rows": [["check", "n"], ["check", "--strict", "n"], ["types", "n"], ["build", "n"], ["differ", "a.json", "n/notebook.txt"], ["differ", "a.json", "b.json"], ["tidy", "--types", "n"], ["import", "b.json", "n"],
                            ["build", "n", "--out", "o"], ["differ", "b.json", "o/notebook.txt"], ["import", "a.json", "n", "--draft"], ["import", "a.json", "m"], ["check", "m/graph-1"], ["explain", "b", "m/graph-1"]]}


def commands(seed=4):
    """rows of commands, one after the other in the folder of a project"""
    r = random.Random(seed)
    small = [{"main.plot": q["files"]["main.plot"], **{k: v for k, v in q["files"].items() if k in ("project.json", "names.txt") or k.startswith("pictures/")}}
             for g in (examples, docs) for q in g() if q["do"] == "compile"]
    projects = [files_in(SKILL / "examples" / "catch-the-star"), *small]
    projects += [{**f, "main.plot": broken(f["main.plot"], r)} for f in r.sample(small, min(20, len(small)))]
    for files in projects:
        names = names_of(files)
        rows = [["check"], ["check", "--strict", "."], ["types"], ["explain", names[0]], ["explain", names[-1], "."], ["build", ".", "--out", "one"], ["build", "--old-names", "--only-graph"],
                ["tidy", "main.plot"], ["tidy", "--no-types", "main.plot"], ["build", "--out", "two", "."], ["differ", "one/graph.txt", "two/graph.txt"], ["tidy", "."], ["tidy", "--types", "."],
                ["check", "--strict"], ["tidy", "--types", "main.plot"], ["import", "two/graph.txt", "new"], ["import", "two/graph.txt", "new", "--draft"], ["check", "new"], ["build", "new"],
                ["differ", "--normal", "two/graph.txt", "new/graph.txt"], ["import", "two/graph.txt", "."]]
        yield {"do": "commands", "files": files, "rows": rows}
    drawing = {"main.plot": "a = 1\n(a, 2)\n", "b/project.json": '{"oops": 1, "about": 2}', "c/project.json": '{"output": "../graphs/c.json", "root": ".."}', "c/main.plot": "a = 1\nb = c\n",
               "out/about.txt": "graphs", "d/project.json": '{"output": "out/d.json", "root": ".."}', "d/main.plot": 'var a = 1\n"dot": (a, 1)\n'}
    yield {"do": "commands", "files": drawing, "rows": [["check", "b"], ["build", "c"], ["build", "d"], ["explain", "dot", "d"], ["explain", "dott", "d"], ["differ", "out/d.json", "out/d.json"],
                                                       ["import", "out/d.json", "e/f"], ["build", "e/f/../f"], ["tidy", "d"]]}


def run_commands(q, run):
    """what is said, and the files that are there afterwards"""
    folder = Path(tempfile.gettempdir(), f"hotplot-same-{os.getpid()}")       # paths are told, so both work in the same one
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    before = os.getcwd()
    os.chdir(folder)
    try:
        project.lay_out(q["files"], ".")
        is_there = lambda name: not name.endswith((".txt", ".json")) or os.path.exists(name)  # noqa: E731
        said = [[row, *run(row)] for row in q["rows"] if all(map(is_there, row))]        # a broken program has made no graph
        files = {p.relative_to(folder).as_posix(): p.read_bytes().decode("utf-8", "backslashreplace") for p in sorted(folder.rglob("*")) if p.is_file()}
    finally:
        os.chdir(before)
        shutil.rmtree(folder, ignore_errors=True)
    return {"said": said, "files": files}


def python_command(args):
    out, err, code = io.StringIO(), io.StringIO(), 0
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            main(args)
        except SystemExit as e:
            code = e.code if isinstance(e.code, int) else int(e.code is not None)
            if isinstance(e.code, str):
                print(e.code, file=err)
    return out.getvalue(), err.getvalue(), int(code)


def rust_command(args):
    done = subprocess.run([PROGRAMS / ("hotplot" + EXE), *args], capture_output=True)
    return done.stdout.decode(), done.stderr.decode(), done.returncode


class Rust:
    def __init__(self, web=False, build=True):
        self.web = web
        if web:
            self.p = subprocess.Popen(["node", str(HERE / "requests.mjs")], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            return
        if build:
            subprocess.run(["cargo", "build", "--release", "--quiet", "--example", "requests", "--bin", "hotplot"], cwd=HERE.parent, check=True)
        self.p = subprocess.Popen([PROGRAMS / "examples" / ("requests" + EXE)], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def call(self, q):
        if q["do"] == "commands":
            return dump(run_commands(q, rust_command))
        self.p.stdin.write(json.dumps(q).encode() + b"\n")
        self.p.stdin.flush()
        return self.p.stdout.readline().decode().rstrip("\n")


def python(q):
    if q["do"] == "commands":
        return run_commands(q, python_command)
    with contextlib.redirect_stderr(io.StringIO()):
        return service.call(q)


def is_crash(answer):
    return str(answer.get("error", "")).startswith("The compiler itself failed")


def is_too_long(answer):
    """how much room there is for brackets in brackets isn't the same in both, and who notices first tells the place"""
    said = answer.get("error") or "".join(m["text"] for m in answer.get("mistakes", ()))
    return "too long: give its parts names of their own" in said


def difference(a, b, at=""):
    """where two answers differ first"""
    if isinstance(a, dict) and isinstance(b, dict):
        for k in [*a, *b]:
            if k not in a or k not in b:
                return f"{at}/{k}", a.get(k, "(nothing)"), b.get(k, "(nothing)")
            if dump(a[k]) != dump(b[k]):
                return difference(a[k], b[k], f"{at}/{k}")
        return f"{at} order", list(a), list(b)
    if isinstance(a, list) and isinstance(b, list):
        for n, (x, y) in enumerate(zip(a, b)):
            if dump(x) != dump(y):
                return difference(x, y, f"{at}/{n}")
        return f"{at} length", a[len(b):], b[len(a):]
    return at, a, b


def record(seed=5):
    """tests/answers.json: a line for each request, with its answer"""
    r, rows = random.Random(seed), []
    for group, most in (("examples", 1000), ("desmos", 400), ("docs", 1000), ("tests", 3000), ("made", 2000), ("graphs", 400), ("back", 400), ("renames", 200), ("deep", 60)):
        asks = {dump(q): q for q in globals()[group]()}
        asks = [q for text, q in asks.items() if len(text) < (100_000 if group == "examples" else 6000)]
        for q in asks if len(asks) <= most else r.sample(asks, most):
            answer = python(q)
            if not is_crash(answer):
                text = dump(answer)
                rows.append(dump([q, answer if len(text) < LONG or q["do"] == "words" else "sha1 " + hashlib.sha1(text.encode()).hexdigest()]))
    text = "[\n" + ",\n".join(rows) + "\n]\n"
    (HERE / "answers.json").write_text(text, "utf-8", newline="\n")
    print(f"{len(rows)} answers, {len(text.encode()) >> 10} KB")


def compare(groups, big=None, skip=(), web=False, show=15, part=(1, 1)):
    rust, wrong, counts, spent = Rust(web, "HOTPLOT_PROGRAMS" not in os.environ), [], {}, [0, 0]
    every = {g: globals()[g] for g in groups}
    if big:
        every["big"] = lambda: big_project(big)
    for group, asks in every.items():
        n = same = crashed = 0
        for k, q in enumerate(asks()):
            if q["do"] in skip or k % part[1] != part[0] - 1:
                continue
            a = time.perf_counter()
            p = python(q)
            b = time.perf_counter()
            if b - a > 5:
                print(f"{group}: the Python compiler took {b - a:.0f} s for {dump(q)[:300]}", file=sys.stderr, flush=True)
            text = rust.call(q)
            if n % 5000 == 4999:
                print(group, n + 1, file=sys.stderr, flush=True)
            spent[0], spent[1], n = spent[0] + b - a, spent[1] + time.perf_counter() - b, n + 1
            if not text:
                wrong.append((group, q, p, "(ended)"))
                rust = Rust(web, False)
                continue
            r = json.loads(text)
            if is_crash(p):
                crashed += 1
            elif dump(p) == text or q["do"] == "words" and p == r or group == "deep" and is_too_long(p) and (is_too_long(r) or "error" not in r):          # Rust may have more room
                same += 1
            else:
                wrong.append((group, q, p, r))
        counts[group] = n, same, crashed
    for group, q, p, r in wrong[:show]:
        print("-" * 100, "\n", group, {k: v for k, v in q.items() if k not in ("files", "text", "graph")})
        text = q.get("text") or q.get("files", {}).get("main.plot") or dump(q.get("graph"))
        print(text if len(text) < 1500 else text[:300] + " ...")
        where, x, y = difference(json.loads(dump(p)), r) if isinstance(r, dict) else ("", p, r)
        print(">>", where, "\npython:", str(x)[:600], "\nrust:  ", str(y)[:600])
    for group, (n, same, crashed) in counts.items():
        print(f"{group}: {n} requests, {same} the same, {n - same - crashed} not" + (f", {crashed} where the Python compiler itself fails" if crashed else ""))
    print(f"Python {spent[0]:.1f} s, Rust {spent[1]:.1f} s")
    return not wrong


if __name__ == "__main__":
    args = sys.argv[1:]
    if "--record" in args:
        sys.exit(record())
    big = args.pop(args.index("--big") + 1) if "--big" in args else None
    skip = args.pop(args.index("--without") + 1).split(",") if "--without" in args else ()
    part = tuple(map(int, args.pop(args.index("--part") + 1).split("/"))) if "--part" in args else (1, 1)
    sys.exit(0 if compare([a for a in args if a in GROUPS] or ([] if big else GROUPS), big, skip, "--web" in args, part=part) else 1)
