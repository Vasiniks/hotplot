"""The manual, which is also the skill for Claude (plugin/): every program in it works, and it stays short."""
import contextlib
import io
import json
import re
import tempfile
import unittest
from pathlib import Path

from hotplot import functions, notebook, settings
from hotplot.build import compile_project
from hotplot.project import Project
from hotplot.syntax import BUILTINS, YIELDS
from hotplot.tidy import tidy

ROOT = Path(__file__).resolve().parents[1]
SKILL = ROOT / "plugin" / "skills" / "hotplot"
PAGES = [SKILL / "SKILL.md", *sorted((SKILL / "manual").glob("*.md"))]


def read(path):
    return path.read_text("utf-8")


def programs(text):
    return [code for kind, code in re.findall(r"^```(\w*)\n(.*?)^```", text, re.M | re.S) if not kind]


def programs_for(text, page):
    """the programs of a page about another product, and the graph.settings it shows"""
    return re.findall(rf"^```text\n(product.*?)^```", text, re.M | re.S)[0], re.findall(rf"^```{page}\n(.*?)^```", text, re.M | re.S)


class Manual(unittest.TestCase):
    def right(self, folder):
        """what `check --strict` asks for, and nothing to remark"""
        with contextlib.redirect_stdout(io.StringIO()):
            _, finish, _, b = compile_project(Project(str(folder)))
            finish()
        self.assertEqual((b.missing_types(), list(map(str, b.slow + b.notes))), ([], []))

    def test_programs_in_the_pages(self):
        for page in PAGES:
            for n, code in enumerate(programs(read(page)), 1):
                with self.subTest(page=page.name, program=n), tempfile.TemporaryDirectory() as folder:
                    Path(folder, "main.plot").write_text(code, "utf-8")
                    self.right(folder)
                    self.assertEqual(tidy(code), code)

    def test_programs_for_other_products(self):
        for page in ("geometry", "space"):
            told, those = programs_for(read(SKILL / "manual" / f"{page}.md"), page)
            self.assertEqual(settings.write(settings.read(told)[0]), told)
            for code in those:
                with self.subTest(page=page), tempfile.TemporaryDirectory() as folder:
                    Path(folder, "main.plot").write_text(code, "utf-8")
                    Path(folder, "graph.settings").write_text(told, "utf-8")
                    self.right(folder)
                    self.assertEqual(tidy(code), code)

    def test_programs_for_notebooks(self):
        page, graph = (re.findall(rf"^```{kind}\n(.*?)^```", read(SKILL / "manual" / "notebook.md"), re.M | re.S)[0] for kind in ("page", "graph"))
        cell = {"id": "0", "type": "graph-cell", "graph": "graph-1"}
        doc = {"type": "doc", "content": [{"type": "row", "content": [{"type": "column", "content": [{"type": "graph-cell", "attrs": {"id": "0"}}]}]}]}
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, "graph-1").mkdir()
            Path(folder, "main.plot").write_text(page, "utf-8")
            Path(folder, "graph-1", "main.plot").write_text(graph, "utf-8")
            Path(folder, "notebook.json").write_text(json.dumps({"version": 1, "cells": {"0": cell}, "doc": doc}), "utf-8")
            made, builders = notebook.compiled(folder)
            self.assertEqual([m for _, b in builders for m in b.missing_types() + b.slow + b.notes], [])
            self.assertEqual([e["latex"] for e in made["cells"]["0"]["calculatorState"]["expressions"]["list"]], [r"y=w_{ave}\left(x\right)+a"])
            self.assertEqual(len(notebook.in_doc(made["doc"])), 3)
        self.assertEqual((tidy(page), tidy(graph)), (page, graph))

    def test_example_projects(self):
        for folder in (SKILL / "examples").iterdir():
            with self.subTest(example=folder.name):
                self.right(folder)
                for file in folder.glob("*.plot"):
                    self.assertEqual(tidy(read(file)), read(file))
                self.assertIn(f"`examples/{folder.name}`", read(SKILL / "SKILL.md"))

    def test_settings_of_the_graph(self):
        part = read(SKILL / "manual" / "projects.md").split("## Settings of the graph")[1].split("\n## ")[0]
        self.assertEqual({n for row in re.findall(r"^\| (`.*?) \|", part, re.M) for n in re.findall(r"`(\w+)`", row)}, set(settings.KNOWN))
        for text in re.findall(r"^```text\n(viewport.*?)^```", read(PAGES[0]) + part, re.M | re.S):
            self.assertEqual(settings.write(settings.read(text)[0]), text)

    def test_page_of_functions(self):
        self.assertEqual(read(SKILL / "manual" / "functions.md"), functions.page(), "python -m hotplot.functions > plugin/skills/hotplot/manual/functions.md")
        self.assertEqual([n for n in sorted(BUILTINS | YIELDS) if f"`{n}`" not in functions.page() and f"`{n}(" not in functions.page()], [])

    def test_links(self):
        named = {f"manual/{p.name}" for p in PAGES[1:]}
        self.assertEqual(set(re.findall(r"`(manual/[\w-]+\.md)`", read(PAGES[0]))), named)
        for page in PAGES:
            for link in re.findall(r"\]\(([\w./-]+)\)", read(page)):
                self.assertTrue((page.parent / link).exists(), f"{page.name}: {link}")

    def test_short(self):
        """whoever reads it, reads it all, and it stays in the head of an LLM: a new thing goes on the page of its subject"""
        for page in PAGES:
            if page.name != "functions.md":                   # that one is searched
                self.assertLess(len(read(page).split()), 1200, page.name)

    def test_plugin(self):
        head = re.match(r"---\nname: hotplot\ndescription: (.+)\n---\n", read(PAGES[0]))
        self.assertTrue(head and head[1].startswith("Use when") and len(head[1]) < 1000)
        self.assertEqual(json.loads(read(ROOT / "plugin" / ".claude-plugin" / "plugin.json"))["name"], "hotplot")
        [entry] = json.loads(read(ROOT / ".claude-plugin" / "marketplace.json"))["plugins"]
        self.assertTrue((ROOT / entry["source"] / ".claude-plugin" / "plugin.json").exists())


if __name__ == "__main__":
    unittest.main()
