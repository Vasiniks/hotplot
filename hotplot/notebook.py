"""A notebook of desmos.com/notebook: a page with text, expressions and graphs.

    notebook.json   the page: "doc" (its rows, columns and texts) and "cells" (for each graph the folder its program is in)
    main.plot ...   the expressions of the page: one project, as for a graph
    graph-1/ ...    a graph of the page: a project of its own. `include "../main.plot"` gives it the names of the page

What Desmos calls things: "cells" {id: {"id", "type": "expression-cell", "latex", "color" ...} or {"id", "type": "graph-cell", "calculatorState"}}, and in
"doc" a row > column > {"type": "expression-cell" or "graph-cell", "attrs": {"id"}}. A graph may define a name of the page once more: then its own holds there.
"""
import json
import os
import re
import shutil
import tempfile
from pathlib import Path

from .build import Refused, compile_project
from .differ import differences as in_graph
from .formula import split_define
from .graphs import whole
from .importer import take_over
from .project import NOTEBOOK, Project

FILE = "notebook.json"
PAGE = 'include "../main.plot"\n'
OWN = "expression-cell", "graph-cell"
SOURCE = "project.json", "names.txt", "memory.json", "graph.json", "graph.settings", FILE


def is_notebook(folder):
    return os.path.exists(os.path.join(folder, FILE))


def is_page(state):
    return isinstance(state, dict) and isinstance(state.get("cells"), dict) and isinstance(state.get("doc"), dict)


def in_doc(node):
    """the ids of the cells, as they stand on the page"""
    if node.get("type") in OWN:
        return [node["attrs"]["id"]] if isinstance(node.get("attrs", {}).get("id"), str) else []
    return [i for x in node.get("content", ()) for i in in_doc(x)]


def by_place(page):
    ids = in_doc(page["doc"])
    return sorted(page["cells"], key=lambda i: ids.index(i) if i in ids else len(ids))


def read(folder):
    path = os.path.join(folder, FILE)
    try:
        page = json.loads(Path(path).read_text("utf-8"))
    except ValueError as e:
        raise Refused(f"{path}: {e}")
    if not is_page(page):
        raise Refused(f'{path}: a notebook has a "doc" and "cells"')
    return page


def graphs(folder):
    """[(id, name of its folder)] of the graphs, as they stand on the page"""
    page, out = read(folder), []
    for i in by_place(page):
        name = page["cells"][i].get("graph")
        if name is None:
            continue
        if not isinstance(name, str):
            raise Refused(f'{os.path.join(folder, FILE)}: cell {i}: "graph" is the name of a folder')
        if not re.fullmatch(r"[A-Za-z0-9_-]+", name) or not os.path.exists(os.path.join(folder, name, "main.plot")):
            raise Refused(f"{os.path.join(folder, FILE)}: cell {i}: no program in a folder {name}")
        if name in [n for _, n in out]:
            raise Refused(f"{os.path.join(folder, FILE)}: cell {i}: another cell has the folder {name}, too")
        out.append((i, name))
    return out


def folders(folder):
    """the folders of a notebook that are projects: [(name, folder)]; of a project itself: that one"""
    return [("", folder)] + ([(name, os.path.join(folder, name)) for _, name in graphs(folder)] if is_notebook(folder) else [])


def placed(name, said):
    """a message about a graph names its folder, too"""
    if not name:
        return said
    return re.sub(r"^(\S+\.(?:plot|settings):\d+:)(?=\s)", lambda m: m[1][3:] if m[1].startswith("../") else f"{name}/{m[1]}", said, flags=re.M)


def compiled(folder):
    """the finished notebook, and [(name, Builder)]"""
    page, builders, states, names = read(folder), [], {}, {}
    for name, place in folders(folder):
        project = Project(place)
        memory = project.memory()
        if name:
            project.set["graphNames"] = builders[0][1].project.set["graphNames"]
            memory["names"] = {**names, **memory["names"]}
        try:
            _, finish, _, b = compile_project(project, memory)
            states[name] = finish()
        except SystemExit as e:
            raise Refused(placed(name, str(e)))
        for d in b.decls:
            if name and d["home"] and d["home"]["name"] == NOTEBOOK and b.names[d["name"]] != names[d["name"]]:
                raise Refused(f"{name}/memory.json: Desmos's name of {d['name']} is {b.names[d['name']]}, and {names[d['name']]} on the page")
        if not name:
            names = {n: g for n, g in b.names.items()}
            rows = states[""]["expressions"]
            if strange := [e["type"] for e in rows["list"] if e["type"] != "expression"] + ["ticker"] * ("ticker" in rows):
                raise Refused(f"main.plot: the page of a notebook holds expressions, and no {strange[0]}: that belongs into one of its graphs")
        builders.append((name, b))
    cells = {i: {("calculatorState" if k == "graph" else k): (states[v] if k == "graph" else v) for k, v in c.items()} for i, c in page["cells"].items()}
    new, rows = {}, states[""]["expressions"]["list"]
    taken = [int(i) for i in (*cells, *(e["id"] for e in rows)) if number(i)]
    for e in rows:
        i = e["id"]
        if i in cells:                                        # a new line of the program can have the number of a graph
            i = str(max(taken) + 1)
            taken.append(int(i))
        new[i] = {**e, "id": i, "type": "expression-cell"}
    cells.update(new)
    doc = without(page["doc"], cells)
    there = in_doc(doc)
    fresh = [{"type": "row", "content": [{"type": "column", "content": [{"type": "expression-cell", "attrs": {"id": i}}]}]} for i in new if i not in there]
    if fresh:
        doc = {**doc, "content": [*doc.get("content", ()), *fresh]}
    order = sorted((i for i in cells if number(i)), key=int) + [i for i in cells if not number(i)]                  # as JavaScript keeps them
    return {k: {i: cells[i] for i in order} if k == "cells" else doc if k == "doc" else v for k, v in page.items()}, builders


def number(i):
    return re.fullmatch(r"0|[1-9][0-9]{0,8}", i) is not None


def without(node, cells):
    """a part of the page without the cells that are gone, and without the columns and rows that held nothing else"""
    if "content" not in node:
        return node
    kept = []
    for x in node["content"]:
        if x.get("type") in OWN and x.get("attrs", {}).get("id") not in cells:
            continue
        new = without(x, cells)
        if new.get("content") or not x.get("content"):
            kept.append(new)
    return {**node, "content": kept}


def save(page):
    """one cell per line, so that a diff shows what changed"""
    dump = lambda v: json.dumps(v, ensure_ascii=False, separators=(", ", ": "))  # noqa: E731
    rows = []
    for k, v in page.items():
        if k == "cells" and v:
            rows.append('  "cells": {\n' + ",\n".join(f"    {dump(i)}: {dump(c)}" for i, c in v.items()) + "\n  }")
        else:
            rows.append(f"  {dump(k)}: {dump(v)}")
    return "{\n" + ",\n".join(rows) + "\n}\n"


def notes(builders):
    return list(dict.fromkeys(placed(name, str(m)) for name, b in builders for m in b.slow + b.notes))


def told(page, builders):
    many = len(builders) - 1
    return f"{many} graph{'s' * (many != 1)} and {sum(c.get('type') == 'expression-cell' for c in page['cells'].values())} expressions on the page: no mistakes"


def build(folder, out=None, say=print):
    page, builders = compiled(folder)
    project = builders[0][1].project
    for m in notes(builders):
        say(m)
    say(told(page, builders))
    full = os.path.join(project.root, project.set["output"])
    if out:
        full = os.path.join(os.path.abspath(out), os.path.basename(full))
    os.makedirs(os.path.dirname(full), exist_ok=True)
    text = save(page).encode("utf-8")
    Path(full).write_bytes(text)
    say(f"{full}: {len(text) // 1024} KB")
    return [full]


def sources(folder):
    """the files of a notebook or project that an import may write: {name: Path}"""
    out = {}
    for _, place in folders(folder) if os.path.isdir(folder) else ():
        found = [p for p in Path(place).rglob("*.plot")] + [Path(place, n) for n in SOURCE] + list(Path(place, "pictures").glob("*"))
        out |= {p.relative_to(folder).as_posix(): p for p in found if p.is_file()}
    return out


def take_page(page, folder, draft=False):
    """the import command for a notebook"""
    with tempfile.TemporaryDirectory() as there:              # an import that fails leaves everything as it was
        before = sources(folder)
        for name, path in before.items():
            Path(there, name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, Path(there, name))
        wrong = taken(page, there, draft)
        after = sources(there)
        for name in before.keys() - after.keys():
            before[name].unlink()
        for name, path in after.items():
            Path(folder, name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, Path(folder, name))
    if wrong:
        raise SystemExit(wrong)


def taken(page, folder, draft):
    """0, or 2 if something differs"""
    cells, order = page["cells"], by_place(page)
    names = dict(graphs(folder)) if is_notebook(folder) else {}
    kept, wrong = {}, 0
    for i in order:
        c = cells[i]
        if c.get("type") == "graph-cell" and isinstance(c.get("calculatorState"), dict):
            if i not in names:
                names[i] = next(n for n in (f"graph-{k}" for k in range(1, len(cells) + len(names) + 2)) if n not in names.values())
            kept[i] = {("graph" if k == "calculatorState" else k): (names[i] if k == "calculatorState" else v) for k, v in c.items()}
        elif c.get("type") != "expression-cell":
            kept[i] = c
    rows = [{**cells[i], "type": "expression"} for i in order if cells[i].get("type") == "expression-cell"]
    first = not os.path.exists(os.path.join(folder, "project.json"))
    texts = {name: rows_there(os.path.join(folder, name)) for i, name in names.items() if i in kept}
    for i in names.keys() - kept.keys():
        shutil.rmtree(os.path.join(folder, names[i]))         # this graph is gone from the page
    print("the page")
    wrong |= project_of({"version": 11, "graph": {}, "expressions": {"list": rows}}, folder, draft)
    if first:
        path = Path(folder, "project.json")
        path.write_text(path.read_text("utf-8").replace('"graph.txt"', '"notebook.txt"'), "utf-8", newline="\n")
    Path(folder, FILE).write_text(json.dumps({k: kept if k == "cells" else v for k, v in page.items()}, ensure_ascii=False, indent=2) + "\n", "utf-8", newline="\n")
    for i in kept:
        if "graph" in kept[i] and "calculatorState" in cells[i]:
            print(names[i])
            for name, text in texts[names[i]].items():
                path = Path(folder, names[i], name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, "utf-8", newline="\n")
            wrong |= graph_of(cells[i]["calculatorState"], rows, os.path.join(folder, names[i]), draft)
    different = differences(compiled(folder)[0], page)
    print("the whole notebook built again: " + (f"{len(different)} DIFFERENCES" if different else "the same"))
    if different:
        print("\n".join(different[:20]))
    return 2 if different else wrong


def rows_there(folder):
    """the programs of a graph, which an import of the page's own project takes away"""
    return {p.relative_to(folder).as_posix(): p.read_text("utf-8") for p in Path(folder).rglob("*.plot")}


def project_of(state, folder, draft):
    """0, or 2 if something differs"""
    from .syntax import SourceError
    from .tidy import types_into
    os.makedirs(folder, exist_ok=True)
    try:
        take_over(state, folder, draft)
    except SystemExit as e:
        if e.code != 2:
            raise
        return 2
    try:
        types_into(folder)
    except (SystemExit, SourceError):                         # it works without them, too
        pass
    return 0


def graph_of(state, rows, folder, draft):
    """a graph of a page. It is taken over with the page's names before it, and those become an include"""
    state = whole(state)
    own = {split_define(e.get("latex", ""))[0] for e in state.get("expressions", {}).get("list", ())}
    names = [{**e, "id": f"notebook-{e['id']}", "folderId": NOTEBOOK} for e in rows if split_define(e.get("latex", ""))[0] not in own | {None}]
    if not names:
        return project_of(state, folder, draft)
    around = [{"type": "folder", "id": NOTEBOOK, "title": NOTEBOOK}, *names, *state["expressions"]["list"]]
    if project_of({**state, "expressions": {**state["expressions"], "list": around}}, folder, draft):
        return 2
    before = rows_there(folder)
    for name, text in with_include(before).items():
        Path(folder, name).write_text(text, "utf-8", newline="\n") if text is not None else Path(folder, name).unlink()
    try:
        same = not in_graph(compile_project(Project(folder))[1](True), state)
    except SystemExit:
        same = False
    if not same:                                              # the page calls something else here
        for name, text in before.items():
            Path(folder, name).write_text(text, "utf-8", newline="\n")
        print("note: this graph keeps a copy of the page's names")
    return 0


def with_include(texts):
    """{file: its new text, or None: it goes}: the folder with the page's names becomes an include"""
    for name in sorted(texts):
        lines = texts[name].split("\n")
        if f'folder "{NOTEBOOK}"' not in lines:
            continue
        a = z = lines.index(f'folder "{NOTEBOOK}"')
        z += 1
        while z < len(lines) and (not lines[z] or lines[z].startswith(" ")):
            z += 1
        rest = "\n".join(lines[:a] + lines[z:])
        if name == "main.plot":
            return {name: PAGE + "\n" * (not rest.startswith("include ") and rest != "") + rest}
        if not rest.strip() and f'include "{name}"\n' in texts["main.plot"]:                  # it has a file of its own
            return {name: None, "main.plot": texts["main.plot"].replace(f'include "{name}"\n', PAGE, 1)}
    return {}


def settled(cell):
    """a cell as `whole` spells a graph"""
    if isinstance(cell.get("calculatorState"), dict):
        return {**cell, "calculatorState": whole(cell["calculatorState"])}
    if cell.get("type") != "expression-cell":
        return cell
    return {**whole({"expressions": {"list": [{**cell, "type": "expression"}]}})["expressions"]["list"][0], "type": cell["type"]}


def differences(a, b):
    """what differs between two notebooks: [text]"""
    out = [f"{k}: {str(a.get(k))[:200]} | {str(b.get(k))[:200]}" for k in {**a, **b} if k != "cells" and a.get(k) != b.get(k)]
    for i in {**a["cells"], **b["cells"]}:
        x, y = a["cells"].get(i), b["cells"].get(i)
        if x is None or y is None:
            out.append(f"cell {i}: only in the {'second' if x is None else 'first'}")
            continue
        x, y = settled(x), settled(y)
        both = all(isinstance(c.get("calculatorState"), dict) and "expressions" in c["calculatorState"] for c in (x, y))
        out += [f"cell {i} {k}: {str(x.get(k))[:120]} | {str(y.get(k))[:120]}" for k in {**x, **y} if x.get(k) != y.get(k) and not (both and k == "calculatorState")]
        if both:
            out += [f"cell {i}: {m}" for m in in_graph(x["calculatorState"], y["calculatorState"])]
    return out
