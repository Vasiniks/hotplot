"""What an editor asks the compiler: call({"do": ..., ...}) -> an answer, both plain JSON (the Chrome extension, extension/).

compile       files, main   {"graph", "ids", "places", "said", "types", "parts", "hidden", "notes", "warnings", "count"} or {"mistakes"}
                            places: {file: {line: [first, last] item number}}, ids: {item id: [file, line, made together with others]}
back          files, main, before, after    back.write_back: changes made in the graph, as changes of the program
import        graph         {"files": {name: text}}, a program that makes this graph (or notebook)
tidy          text, types (true, false or null: leave them)     {"text"} or {"error", "line"}
from_desmos   text          {"text", "left"}
explain       files, main, name     {"text"}
words         {}            everything the language knows by itself, for colours, completing and explaining
A notebook (notebook.py; one of its files is notebook.json) compiles to {"notebook", "count", "notes"} or {"mistakes"}.
files is {name: text}; the text of pictures/cat.png is its address, data:image/png;base64,...
A mistake is {"file", "line", "text"}; file and line may be null."""
import contextlib
import io
import json
import os
import re
import tempfile
import traceback
from pathlib import Path

from . import notebook, syntax
from .back import write_back
from .build import compile_project, explain, roomy
from .check import OPTIONS
from .fragile import FRAGILE
from .functions import about
from .importer import take_over
from .project import Project, data_address, lay_out
from .signs import GREEK, LETTER, SIGNS
from .tidy import tell_types, tidy, types_into


@contextlib.contextmanager
def folder_of(files, main="main.plot"):
    with tempfile.TemporaryDirectory() as folder:
        lay_out(files, folder, main)
        yield folder


def mistakes(said, folder, main):
    out = []
    for x in dict.fromkeys(said.split("\n")):
        if re.fullmatch(r"\d+ mistakes?", x) or not x:
            continue
        m = re.match(r"([^:\n]+\.plot|(?:[\w-]+/)?graph\.settings):(\d+): (.*)", x)
        out.append({"file": main if m[1] == "main.plot" else m[1], "line": int(m[2]), "text": m[3]} if m else
                   {"file": None, "line": None, "text": x.replace(folder + os.sep, "/").replace(folder, "").replace("main.plot", "the program")})
    return out


def compiled(files, main="main.plot"):
    own = lambda f: main if f == "main.plot" else f  # noqa: E731
    with folder_of(files, main) as folder:
        if notebook.is_notebook(folder):
            try:
                page, builders = notebook.compiled(folder)
            except SystemExit as e:
                return {"mistakes": mistakes(str(e), folder, main)}
            return {"count": len(page["cells"]), "notebook": page, "notes": [mistakes(m, folder, main)[0] for m in notebook.notes(builders)]}
        try:
            _, finish, _, b = compile_project(Project(folder))
            graph = finish()
        except SystemExit as e:
            return {"mistakes": mistakes(str(e), folder, main)}
        number = {e["id"]: n for n, e in enumerate(graph["expressions"]["list"], 1)}
        b.count, places, ids, many = {}, {}, {}, {}
        for d in b.decls:
            i, at = b.id(b.key(d)), (own(d["file"]), d["line"])
            many[at] = many.get(at, 0) + 1 + bool(d.get("used"))
            if i in number:
                ids[i] = at
                a, z = places.setdefault(at[0], {}).get(at[1], (number[i], number[i]))
                places[at[0]][at[1]] = [min(a, number[i]), max(z, number[i])]
        plain = lambda notes: [mistakes(str(m), folder, main)[0] for m in dict.fromkeys(map(str, notes))]  # noqa: E731
        names = {d["file"] for d in b.decls} | {"main.plot"}
        return {"graph": graph, "count": len(number), "places": places, "ids": {i: [*at, many[at] > 1] for i, at in ids.items()}, "types": b.types(),
                "parts": {own(f): b.parts.cards(f) for f in sorted(names)},
                "hidden": b.hidden, "notes": plain(b.notes), "warnings": plain(b.slow) if len(number) > 300 else []}


def taken_over(graph):
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder, "graph.txt")
        file.write_text(json.dumps(graph), "utf-8")
        with contextlib.redirect_stdout(io.StringIO()) as said:
            if notebook.is_page(graph):
                notebook.take_page(graph, str(Path(folder, "project")), True)
            else:
                take_over(str(file), str(Path(folder, "project")), True)
                try:
                    types_into(str(Path(folder, "project")))
                except (SystemExit, syntax.SourceError):      # it works without them, too
                    pass
        out = {}
        for p in sorted(Path(folder, "project").rglob("*")):
            if p.is_file():
                name = p.relative_to(Path(folder, "project")).as_posix()
                out[name] = data_address(name, p.read_bytes()) if "pictures" in name.split("/")[:-1] else p.read_text("utf-8")
        return {"files": out, "said": said.getvalue()}


def words():
    cards = about()
    return {"functions": sorted({*syntax.BUILTINS, *syntax.YIELDS, *syntax.OWN}), "yields": sorted(syntax.YIELDS), "hidden": sorted(FRAGILE), "cards": cards, "options": sorted(OPTIONS | {"lower", "upper", "of", "period", "repeat"}),
            "values": sorted(syntax.WORDS), "colors": syntax.COLORS, "letters": LETTER, "keywords": sorted(syntax.SYNTAX), "types": sorted(syntax.TYPES),
            "signs": {**{w: w for w in syntax.BUILTINS}, **SIGNS, **GREEK, "infty": "∞"}}


def call(q):
    from .playground import from_desmos
    do, main = q["do"], q.get("main", "main.plot")
    try:
        if do == "compile":
            return compiled(q["files"], main)
        if do == "back":
            return roomy(write_back, q["files"], main, q["before"], q["after"])
        if do == "import":
            return roomy(taken_over, q["graph"])
        if do == "tidy":
            return {"text": roomy(tidy, q["text"]) if q.get("types") is None else roomy(tell_types, q["text"], bool(q["types"]))}
        if do == "from_desmos":
            return roomy(from_desmos, q["text"])
        if do == "explain":
            with folder_of(q["files"], main) as folder:
                return {"text": explain(Project(folder), q["name"])}
        if do == "words":
            return words()
        return {"error": f"unknown request: {do}"}
    except syntax.SourceError as e:
        return {"error": e.message, "line": e.line}
    except SystemExit as e:
        return {"error": str(e)}
    except Exception as e:
        traceback.print_exc()
        return {"error": f"The compiler itself failed ({type(e).__name__}: {e}). That is a bug in Hotplot, not in your program."}
