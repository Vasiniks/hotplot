"""The playground: write Hotplot on the left, the graph runs on the right (in Desmos; the engine has its own window).

hotplot play [folder] [--port N]    your programs are kept in the folder ("my-plots" where you start it, unless given)
"""
import json
import os
import re
import shutil
import tempfile
import threading
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from .. import engine
from ..check import OPTIONS
from ..fragile import FRAGILE
from ..functions import about
from ..signs import GREEK, LETTER, SIGNS
from ..syntax import BUILTINS, COLORS, OWN, WORDS, SourceError
from ..tidy import tell_types, tidy
from . import manual

HERE = Path(__file__).parent
EXAMPLES = HERE / "examples"
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9 _-]{0,59}")
ONE_AT_A_TIME = threading.Lock()

LOGO = HERE.parents[1] / "extension" / "icons" / "logo.svg"


def compile_text(text):
    """{"graph", "count", "warnings"} or {"mistakes": [{"line", "text"}]}"""
    from ..build import compile_project
    from ..project import Project
    with ONE_AT_A_TIME, tempfile.TemporaryDirectory() as folder:
        Path(folder, "main.plot").write_text(text, "utf-8")
        shutil.copytree(EXAMPLES / "pictures", Path(folder, "pictures"))
        try:
            _, finish, _, b = compile_project(Project(folder))
            graph = finish()
        except SystemExit as e:                               # the compiler's own words, with file and line
            lines = [x for x in dict.fromkeys(str(e).split("\n")) if not re.fullmatch(r"\d+ mistakes?", x)]
            found = [re.match(r"main\.plot:(\d+): (.*)", x) for x in lines]
            return {"mistakes": [{"line": int(m[1]), "text": m[2]} if m else {"line": None, "text": x.replace(folder, "").replace("main.plot", "the program")}
                                 for m, x in zip(found, lines)]}
        except Exception as e:
            traceback.print_exc()
            return {"mistakes": [{"line": None, "text": f"The compiler itself failed ({type(e).__name__}: {e}). That is a bug in Hotplot, not in your program."}]}
        return {"graph": graph, "places": b.places(graph), "types": b.types(), "said": b.words_by_line("main.plot"), "parts": b.parts.cards("main.plot"), "count": len(graph["expressions"]["list"]),
                "hidden": b.hidden, "notes": [re.sub(r"^main\.plot:", "line ", str(m)) for m in b.notes], "warnings": [re.sub(r"^main\.plot:", "line ", str(m)) for m in b.slow if len(graph["expressions"]["list"]) > 300]}


def from_desmos(text):
    """formulas copied out of Desmos, one a line, as Hotplot: {"text", "left": how many had to stay latex}"""
    from .. import formula, syntax
    from ..tree import is_action, rename
    plain = lambda n: re.sub(r"_\{?(\w+)\}?", r"\1", n)
    rows = [re.sub(r"(?<=[A-Za-z])_([A-Za-z0-9])", r"_{\1}", x.strip()) for x in text.strip().splitlines()]
    parts = [formula.split_define(x) for x in rows]
    functions, actions = {n for n, params, _ in parts if params is not None}, set()

    def tree(body):
        try:
            p = formula.Parser(body, functions)
            p.sums = True
            return p.whole()
        except (formula.FormulaError, IndexError):
            return formula.raw(body)
    trees = [tree(body) for _, _, body in parts]
    while more := {n for (n, _, _), t in zip(parts, trees) if n and n not in actions and is_action(t, actions)}:
        actions |= more
    out = []
    for row, (name, params, _), t in zip(rows, parts, trees):
        kind = "draw" if name is None else "action" if name in actions else "define"
        d = {"kind": kind, "name": name and plain(name), "body": rename(t, plain), "fields": {}, "params": params and [plain(p) for p in params]}
        s = syntax.write_one(d, 0) if row else ""
        try:
            s = tidy(s + "\n").rstrip("\n")
        except SourceError:
            pass
        out.append(s)
    return {"text": "\n".join(out), "left": sum(t[0] == "latex" for t, r in zip(trees, rows) if r)}


def handler(folder, port, under="", base=BaseHTTPRequestHandler, graphs=None):
    """the playground at the address `under` (such as "/hotplot"); base answers everything else, so another site can hold it. graphs: {name: file},
    finished graphs its pages may open in the engine"""
    mine = Path(folder).resolve()

    def files():
        ours = {p.stem for p in EXAMPLES.glob("*.plot")}
        own = {p.stem for p in mine.glob("*.plot")}
        return {"examples": sorted(ours), "mine": sorted(own - ours), "changed": sorted(own & ours)}

    class Handler(base):
        def answer(self, body, kind="application/json", code=200):
            data = body if isinstance(body, bytes) else json.dumps(body).encode()
            self.send_response(code)
            self.send_header("Content-Type", kind + "; charset=utf-8")
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if not self.path.startswith(under + "/"):
                return super().do_GET()
            path = self.path[len(under):].split("?")[0]
            if path == "/":
                words = json.dumps({"desmos": sorted({*BUILTINS, *OWN}), "hidden": sorted(FRAGILE), "about": {n: a["text"] for n, a in about().items() if a["kind"] == "hidden"}, "cards": about(), "options": sorted(OPTIONS | {"lower", "upper", "of", "period", "repeat"}), "values": sorted(WORDS | set(COLORS)), "letters": LETTER,
                                    "signs": {**{w: w for w in BUILTINS}, **SIGNS, **GREEK, "infty": "∞"}}, ensure_ascii=False)        # for the colours
                return self.answer((HERE / "page.html").read_text("utf-8").replace('"WORDS"', words).encode(), "text/html")
            if path == "/tools.js":
                return self.answer((HERE / "tools.js").read_bytes(), "text/javascript")
            if path == "/logo.svg" and LOGO.exists():
                return self.answer(LOGO.read_bytes(), "image/svg+xml")
            if re.fullmatch(r"/manual(/[\w-]+)?", path):
                text = manual.page(path[8:] or "start", under)
                return self.answer(text.encode(), "text/html") if text else self.answer({"error": "not found"}, code=404)
            if path == "/files":
                return self.answer(files())
            return self.answer({"error": "not found"}, code=404)

        def do_POST(self):
            path = self.path[len(under):] if self.path.startswith(under + "/") else ""
            # only from this page: another site's page could otherwise write files here
            if self.headers.get("Origin") not in (f"http://localhost:{port}", f"http://127.0.0.1:{port}"):
                return self.answer({"error": "only from the playground's own page"}, code=403)
            size = int(self.headers.get("Content-Length") or 0)
            if size > 5_000_000:
                return self.answer({"error": "too long"}, code=413)
            d = json.loads(self.rfile.read(size))
            if path == "/compile":
                return self.answer(compile_text(str(d["text"])))
            if path == "/engine":
                r = {"graph": (graphs or {}).get(d["graph"])} if "graph" in d else compile_text(str(d["text"]))
                if not r.get("graph"):
                    return self.answer({"error": r["mistakes"][0]["text"] if "mistakes" in r else "no such graph"})
                with ONE_AT_A_TIME:
                    return self.answer({"error": engine.show(r["graph"])})
            if path == "/from-desmos":
                return self.answer(from_desmos(str(d["text"])))
            if path == "/tidy":
                try:
                    return self.answer({"text": tidy(str(d["text"])) if d.get("types") is None else tell_types(str(d["text"]), bool(d["types"]))})
                except SourceError as e:
                    return self.answer({"error": e.message, "line": e.line})
            name = str(d.get("name", ""))
            if not NAME.fullmatch(name):
                return self.answer({"error": "A name is letters, digits, spaces, - and _"}, code=400)
            own, example = mine / f"{name}.plot", EXAMPLES / f"{name}.plot"
            if path == "/read":
                f = example if d.get("original") or not own.exists() else own
                return self.answer({"text": f.read_text("utf-8") if f.exists() else "", "example": example.exists()})
            if path == "/save":
                mine.mkdir(parents=True, exist_ok=True)
                own.write_text(str(d["text"]), "utf-8", newline="\n")
                return self.answer({"saved": str(own)})
            return self.answer({"error": "not found"}, code=404)

        def log_message(self, *args):
            pass

    return Handler


def serve(folder="my-plots", port=8143):
    print(f"http://localhost:{port}   your programs: {Path(folder).resolve()}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", port), handler(folder, port)).serve_forever()
