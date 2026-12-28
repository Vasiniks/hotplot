"""Everything Desmos documents, one by one: does the language know it, does the engine give what Desmos gives, does the manual tell it?

python tests/documented.py              a line for each function or notation of documented.txt where something is missing or differs, and the counts
python tests/documented.py --write      writes that into docs/documented.md
python tests/documented.py --matrices   the formulas of matrices.txt: compiled from Hotplot, and the values Desmos gives for that
python tests/documented.py --spellings  the formulas of spellings.txt: is the code an import makes of each worth the same in Desmos?
python tests/documented.py --offline    without Desmos and the engine

Wants the compiler (cargo build --release --example requests), Node and a Chromium for the real Desmos (engine/tools/desmos.mjs), and hotplot-engine."""
import json
import math
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT))

from hotplot.formula import same_bones  # noqa: E402

EXE = ".exe" if os.name == "nt" else ""
GRAPH = {"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}}}
ASK = """import { start, probe } from %s;
const { rows, setup, settings } = JSON.parse(await new Promise(r => { let s = ''; process.stdin.on('data', x => s += x).on('end', () => r(s)); }));
const d = await start();
if (settings) await d.page.evaluate(s => Calc.updateSettings(s), settings);
console.log(JSON.stringify(await probe(d, rows, setup)));
await d.close();"""


class Compiler:
    def __init__(self):
        folder = Path(os.environ.get("HOTPLOT_PROGRAMS") or HERE.parent / "target" / "release")
        self.p = subprocess.Popen([folder / "examples" / ("requests" + EXE)], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def __call__(self, **q):
        self.p.stdin.write(json.dumps(q).encode() + b"\n")
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())


def read(name):
    """(what is given, {section: rows}): the rows as their parts between |"""
    out, now = {}, None
    for row in (HERE / name).read_text("utf-8").splitlines():
        if row.startswith("== "):
            now = row[3:]
        elif row.strip() and now:
            out.setdefault(now, []).append(row.split(" | ", 2))
    return out.pop("given"), out


def desmos(rows, setup, settings=None):
    """the values in the real Desmos: [{"type", "value"} or {"error"} ...]"""
    script = ASK % json.dumps((ROOT / "engine" / "tools" / "desmos.mjs").as_uri())
    done = subprocess.run(["node", "--input-type=module", "-e", script], input=json.dumps({"rows": rows, "setup": setup, "settings": settings}).encode(), stdout=subprocess.PIPE, check=True)
    return json.loads(done.stdout)


def engine(rows, setup, settings=None):
    """the same of hotplot-engine"""
    items = [*setup, *(f"Z_{{q{n}}}={s}" for n, s in enumerate(rows))]
    with tempfile.TemporaryDirectory() as folder:
        graph, out = Path(folder, "graph.json"), Path(folder, "out.json")
        graph.write_text(json.dumps({**GRAPH, "graph": {**GRAPH["graph"], **(settings or {})}, "expressions": {"list": [{"type": "expression", "id": str(n), "latex": s} for n, s in enumerate(items)]}}), "utf-8")
        subprocess.run(["hotplot-engine", "values", graph, "--partly", "--json", out], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        said = json.loads(out.read_text("utf-8"))
    found = [said.get(f"Z_{{q{n}}}") or {} for n in range(len(rows))]
    return [a if a.get("value", a.get("error")) is not None else {"none": True} for a in found]


def numbers(v):
    """a value as numbers in lists: a point is {"x", "y"} here and [x, y] there"""
    if isinstance(v, dict):
        return {k: numbers(w) for k, w in v.items()}
    if isinstance(v, list):
        return [numbers(w) for w in v]
    return {"nan": math.nan, "inf": math.inf, "-inf": -math.inf}.get(v, v) if isinstance(v, str) else v


def close(a, b, far=1e-9):
    a, b = numbers(a), numbers(b)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(close(x, y, far) for x, y in zip(a, b))
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(close(a[k], b[k], far) for k in a)
    if isinstance(a, (int, float)) and isinstance(b, (int, float)):
        return math.isnan(a) and math.isnan(b) or a == b or abs(a - b) <= far * max(1, abs(a), abs(b))
    return a == b


def short(answer):
    if "error" in answer:
        return "error: " + answer["error"]
    text = json.dumps(answer["value"]) if "value" in answer else "no value"
    return text if len(text) < 60 else text[:57] + "..."


def agree(theirs, ours):
    """value and value, or an error in both"""
    return "error" in ours if "error" in theirs else close(theirs["value"], ours["value"]) if "value" in theirs and "value" in ours else "value" not in theirs and "value" not in ours


def of_result(answer):
    """the formula behind the program's `result`"""
    for e in answer.get("graph", {}).get("expressions", {}).get("list", ()):
        if e.get("latex", "").startswith("r_{esult}="):
            return e["latex"][len("r_{esult}="):]
    return None


class Row:
    def __init__(self, section, name, said, latex):
        self.section, self.name, self.latex, self.wrong = section, name, latex, []
        self.instead = said[1:].strip() if said.startswith("-") else None
        self.said = None if said.startswith("-") else said

    def is_function(self):
        return bool(self.said and self.name.isalnum() and re.search(rf"\b{re.escape(self.name)}\(|\.{re.escape(self.name)}\b", self.said) and len(self.name) > 1)


def look(compiler, offline):
    given, sections = read("documented.txt")
    rows = [Row(section, *r) for section, those in sections.items() for r in those]
    head, setup = "".join(g[0] + "\n" for g in given), [g[1] for g in given]
    cards, page = compiler(do="words")["cards"], (ROOT / "plugin/skills/hotplot/manual/functions.md").read_text("utf-8")
    manual = "\n".join(p.read_text("utf-8") for p in (ROOT / "plugin/skills/hotplot").rglob("*.md"))
    for r in rows:
        if r.said:
            answer = compiler(do="compile", files={"main.plot": f"{head}result = {r.said}\n"})
            got = of_result(answer)
            if got is None:
                r.wrong.append(("language", answer["mistakes"][0]["text"] if answer.get("mistakes") else str(answer.get("error"))))
            elif not same_bones(got, r.latex):
                r.wrong.append(("language", f"becomes {got}"))
            notes = [m["text"] for m in answer.get("notes", ())]
            if notes and "geometry" not in r.section:
                r.wrong.append(("check", notes[0]))
            elif not notes and "geometry" in r.section:
                r.wrong.append(("check", "says nothing, though the graphing calculator refuses it"))
        else:
            r.wrong.append(("language", None))
        graph = {**GRAPH, "expressions": {"list": [{"type": "expression", "id": str(n), "latex": s} for n, s in enumerate([*setup, f"r_{{esult}}={r.latex}"], 1)]}}
        taken = compiler(do="import", graph=graph)
        source = taken.get("files", {}).get("main.plot", "")
        if "latex \"" in source.partition("result")[2]:
            r.wrong.append(("import", "stays latex \"...\""))
        again = of_result(compiler(do="compile", files=taken.get("files", {})))
        if again != r.latex:
            r.wrong.append(("import", f"built again it is {again}"))
        if r.is_function():
            if f"`{r.name}`" not in page and f"`{r.name}(" not in page and f"`{r.name}`" not in manual:
                r.wrong.append(("manual", "not in it"))
            if r.name not in cards and r.said:
                r.wrong.append(("hover", "no card"))
    counts = {"rows": len(rows), "unknown": sum(not r.said for r in rows)}
    if not offline:
        plain = [r for r in rows if r.section != "mode: complex"]
        for some, settings in ((plain, None), ([r for r in rows if r not in plain], {"complex": True})):
            theirs, ours = desmos([r.latex for r in some], setup, settings), engine([r.latex for r in some], setup, settings)
            for r, a, b in zip(some, theirs, ours):
                r.theirs = a
                if "random" in r.latex or "shuffle" in r.latex or r.name in ("->", "stats", "histogram", "dotplot", "boxplot"):
                    counts["not compared"] = counts.get("not compared", 0) + 1
                elif not agree(a, b):
                    r.wrong.append(("engine", f"Desmos {short(a)}, engine {short(b)}"))
                elif "error" in a and "geometry" not in r.section:
                    r.wrong.append(("Desmos", short(a)))
    return rows, counts


def told(rows, counts, offline):
    where = lambda kind: [r for r in rows if any(k == kind for k, _ in r.wrong)]  # noqa: E731
    names = {r.name for r in rows}
    out = [f"{len(rows)} formulas with {len(names)} functions and notations: {len(rows) - len(where('language'))} have a form in the language that becomes the same formula, {len(where('language'))} have not.",
           f"Imported and built again {len(rows) - sum(any(k == 'import' and 'built' in w for k, w in r.wrong) for r in rows)} are the same; {sum(any(k == 'import' and 'stays' in w for k, w in r.wrong) for r in rows)} stay `latex \"...\"`.",
           f"Without a place in the manual: {len(where('manual'))}. Without a hover card: {len(where('hover'))}. With an odd remark of `check`: {len(where('check'))}."]
    if not offline:
        geometry = sum("geometry" in r.section for r in rows)
        out.append(f"Values: Desmos and the engine agree on {len(rows) - len(where('engine')) - counts.get('not compared', 0)} (of these {geometry} are refused by both, for they belong to the geometry tool), "
                   f"differ on {len(where('engine'))}; {counts.get('not compared', 0)} weren't compared: random ones, an action, and the four that only draw or stand alone.")
    return out


def written(rows, counts):
    """docs/documented.md"""
    cell = lambda s: "`" + s.replace("|", "\\|") + "`"  # noqa: E731
    out = ["# What Desmos documents, and what of it is here", "",
           "Made by `python compiler/tests/documented.py --write` from the list in `compiler/tests/documented.txt`: the calculator's own function menu (recorded from API v1.13), the API's documentation,",
           "and what search results quote of the help pages (help.desmos.com itself refuses programs). Only what is missing or differs stands here.", "",
           *[f"- {s}" for s in told(rows, counts, False)], "", "## No form in the language", "", "An import keeps these as `latex \"...\"`, so nothing is lost.", "", "| In Desmos | Write |", "|---|---|"]
    out += [f"| {cell(r.latex)} | {cell(r.instead)} |" for r in rows if not r.said]
    other = [(r, k, w) for r in rows for k, w in r.wrong if k not in ("language", "import") or k == "language" and w or k == "import" and "built" in w]
    out += ["", "## What differs", "", "| Formula | Where | What |", "|---|---|---|"] + [f"| {cell(r.latex)} | {k} | {w} |" for r, k, w in other] if other else []
    return "\n".join(out) + "\n"


def value_of(v):
    """how matrices.txt writes a value"""
    if isinstance(v, dict):
        return {"point": [v["x"], v["y"]]} if "x" in v else v
    return [value_of(w) for w in v] if isinstance(v, list) else v


def matrices(compiler):
    """each formula of matrices.txt compiled from Hotplot; its value in Desmos and in the engine beside the one worked out by hand"""
    given, sections = read("matrices.txt")
    rows = [r for those in sections.values() for r in those]
    source = "".join(g[0] + "\n" for g in given) + "".join(f"result{n} = {r[0]}\n" for n, r in enumerate(rows))
    answer = compiler(do="compile", files={"main.plot": source})
    if "graph" not in answer:
        sys.exit(json.dumps(answer)[:2000])
    formulas = [e["latex"] for e in answer["graph"]["expressions"]["list"]]
    setup, those = formulas[:len(given)], [s.split("=", 1)[1] for s in formulas[len(given):]]
    wrong = 0
    for who, values in (("Desmos", desmos(those, setup)), ("engine", engine(those, setup))):
        right = 0
        for r, latex, v in zip(rows, those, values):
            want = json.loads(r[2])
            got = v.get("value")
            if "value" in v and any(close(want, x) for x in (got, value_of(got), pointed(got, want))):
                right += 1
            else:
                print(f"{who}: {r[0]}  ({latex})\n    wanted {r[2]}\n    got    {json.dumps(v)[:300]}")
        print(f"{who}: {right} of {len(rows)} matrix formulas have the value worked out by hand")
        wrong += len(rows) - right
    return wrong


def spellings(compiler):
    """each formula of spellings.txt beside what the code of it is built into: both asked in Desmos"""
    given, sections = read("spellings.txt")
    rows = [r for those in sections.values() for r in those]
    told = [(latex, code) for latex, code in rows if code != "latex"]
    answer = compiler(do="compile", files={"main.plot": "".join(g[1] + "\n" for g in given) + "".join(f"result{n} = {code}\n" for n, (_, code) in enumerate(told))})
    if "graph" not in answer:
        sys.exit(json.dumps(answer)[:2000])
    built = [e["latex"].split("=", 1)[1] for e in answer["graph"]["expressions"]["list"][len(given):]]
    setup, left = [g[0] for g in given], [latex for latex, code in rows if code == "latex"]
    wrong = 0
    for (latex, code), new, a, b in zip(told, built, desmos([latex for latex, _ in told], setup), desmos(built, setup)):
        if not agree(a, b):
            wrong += 1
            print(f"{latex}: {short(a)}, but {code} ({new}): {short(b)}")
    print(f"Desmos: {len(told) - wrong} of {len(told)} spellings are worth what their code is")
    those = [latex for latex, a in zip(left, desmos(left, setup)) if "value" in a]
    print(f"{len(left)} stay latex; Desmos refuses all of them but {len(those)}: {'   '.join(those)}")
    return wrong


def pointed(got, want):
    """Desmos's points are [x, y]"""
    if isinstance(want, dict) and isinstance(got, list):
        return {"point": got}
    return [pointed(g, w) for g, w in zip(got, want)] if isinstance(want, list) and isinstance(got, list) and len(got) == len(want) else got


if __name__ == "__main__":
    compiler, offline = Compiler(), "--offline" in sys.argv
    if "--matrices" in sys.argv:
        sys.exit(1 if matrices(compiler) else 0)
    if "--spellings" in sys.argv:
        sys.exit(1 if spellings(compiler) else 0)
    rows, counts = look(compiler, offline)
    for r in rows:
        for kind, what in r.wrong:
            print(f"{r.name:16} {kind:9} {what or 'write ' + r.instead}   {r.latex}")
    print("\n".join(told(rows, counts, offline)))
    if "--write" in sys.argv:
        (ROOT / "docs" / "documented.md").write_text(written(rows, counts), "utf-8")
