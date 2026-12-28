import copy
import unittest

from hotplot.service import call
from hotplot.back import Source, write_back

PROGRAM = '''# my game
number speed = 3          # how fast
    slider: 0 to 10

"Things"
    point ball = (speed, 2)
        show: yes
        color: red        # like in the picture
        label: "hi ${speed}"

    # the round one
    "ring": x^2 + y^2 = speed

    list sizes = [1, 2, 3]

part pair(at)
    at
    at + (1, 1)

pair((4, 4))

action faster
    speed -> speed + 1

ticker
    speed -> speed + 0.1
'''


class Back(unittest.TestCase):
    def setUp(self):
        self.graph = Source({"main.plot": PROGRAM}, "main.plot").graph

    def after(self, change, text=PROGRAM):
        now = copy.deepcopy(self.graph)
        change(now, {e["id"]: e for e in now["expressions"]["list"]})
        return write_back({"main.plot": text}, "main.plot", self.graph, now)

    def expect(self, change, *swaps):
        want = PROGRAM
        for a, b in swaps:
            self.assertEqual(want.count(a), 1, a)
            want = want.replace(a, b)
        r = self.after(change)
        self.assertEqual(r["left"], [])
        self.assertEqual(r["files"]["main.plot"], want)
        return r

    def test_value_keeps_its_comment(self):
        self.expect(lambda g, e: e["src-speed"].update(latex="s_{peed}=4.5"), ("number speed = 3  ", "number speed = 4.5  "))

    def test_point_dragged(self):
        self.expect(lambda g, e: e["src-ball"].update(latex=r"b_{all}=\left(s_{peed},-1.25\right)"), ("(speed, 2)", "(speed, -1.25)"))

    def test_colour(self):
        self.expect(lambda g, e: e["src-ball"].update(color="#2d70b3"), ("color: red        # like", "color: blue        # like"))

    def test_slider_and_what_desmos_leaves_out(self):
        self.expect(lambda g, e: e["src-speed"].update(slider={"hardMin": True, "hardMax": True, "min": "1", "step": "0.5"}),
                    ("slider: 0 to 10", "slider: 1 to 10\n    step: 0.5"))

    def test_hidden(self):
        r = self.after(lambda g, e: next(x for i, x in e.items() if "ring" in i).update(hidden=True))
        self.assertEqual(r["left"], [])
        self.assertIn('"ring": x^2 + y^2 = speed\n        show: no\n', r["files"]["main.plot"])

    def test_formula_of_a_drawing(self):
        self.expect(lambda g, e: next(x for i, x in e.items() if "ring" in i).update(latex="x^{2}+y^{2}=9"), ("y^2 = speed", "y^2 = 9"))

    def test_list_becomes_a_number(self):
        self.expect(lambda g, e: e["src-sizes"].update(latex="s_{izes}=7"), ("list sizes = [1, 2, 3]", "number sizes = 7"))

    def test_action(self):
        self.expect(lambda g, e: e["src-faster"].update(latex=r"f_{aster}=s_{peed}\to s_{peed}+2"), ("speed -> speed + 1\n", "speed -> speed + 2\n"))

    def test_ticker(self):
        self.expect(lambda g, e: g["expressions"]["ticker"].update(handlerLatex=r"s_{peed}\to s_{peed}+0.2", minStepLatex="50"),
                    ("ticker\n    speed -> speed + 0.1", "ticker\n    period: 50\n    speed -> speed + 0.2"))

    def test_new_items(self):
        def change(g, e):
            g["expressions"]["list"][1:1] = [{"type": "expression", "id": "91", "latex": "k_{ind}=5"}]
            g["expressions"]["list"] += [{"type": "expression", "id": "92", "latex": "y=\\sin\\left(x\\right)", "color": "#388c46"}]
        r = self.after(change)
        self.assertEqual(r["left"], [])
        self.assertIn("number kind = 5\n", r["files"]["main.plot"])
        self.assertIn("y = sin(x)", r["files"]["main.plot"])
        self.assertEqual(set(r["ids"]), {"91", "92"})
        self.assertEqual(r["ids"]["91"], "src-kind")

    def test_deleted(self):
        self.expect(lambda g, e: g["expressions"]["list"].remove(e["src-sizes"]), ("\n    list sizes = [1, 2, 3]\n", ""))

    def test_what_is_still_used_stays(self):
        r = self.after(lambda g, e: g["expressions"]["list"].remove(e["src-speed"]))
        self.assertEqual(r["files"]["main.plot"], PROGRAM)
        self.assertEqual([x["id"] for x in r["left"]], ["src-speed"])
        self.assertIn("speed", r["left"][0]["why"])

    def test_one_of_a_part(self):
        made = [e["id"] for e in self.graph["expressions"]["list"] if e.get("latex", "").startswith(("\\left(4", "(4"))]
        self.assertTrue(made)
        r = self.after(lambda g, e: e[made[0]].update(latex="\\left(1,1\\right)"))
        self.assertEqual(r["files"]["main.plot"], PROGRAM)
        self.assertEqual(len(r["left"]), 1)

    def test_nothing_changed(self):
        self.assertEqual(self.after(lambda g, e: None), {"files": {"main.plot": PROGRAM}, "ids": {}, "left": [], "lines": []})

    def test_into_an_empty_program(self):
        empty = Source({"main.plot": ""}, "main.plot").graph
        now = copy.deepcopy(empty)
        now["expressions"]["list"] = [{"type": "expression", "id": "1", "latex": "a=3"}, {"type": "expression", "id": "2", "latex": "y=ax"}, {"type": "folder", "id": "3", "title": "More"},
                                      {"type": "expression", "id": "4", "folderId": "3", "latex": "P=\\left(a,1\\right)"}]
        r = write_back({"main.plot": ""}, "main.plot", empty, now)
        self.assertEqual(r["left"], [])
        self.assertEqual(r["files"]["main.plot"].split("\n")[0], "number a = 3")
        self.assertIn('folder "More"\n    open: yes\n    point P = (a, 1)\n        show: yes\n', r["files"]["main.plot"])

    def test_what_desmos_leaves_out(self):
        """a picture in the middle comes without its place, one of 10 by 10 without its size"""
        graph = {"version": 11, "graph": {}, "expressions": {"list": [{"type": "image", "id": "1", "name": "cat", "image_url": "https://example.com/cat.png"}]}}
        files = call({"do": "import", "graph": graph})["files"]
        made = call({"do": "compile", "files": files})["graph"]
        self.assertEqual({k: made["expressions"]["list"][0][k] for k in ("center", "width", "height")}, {"center": "\\left(0,0\\right)", "width": "10", "height": "10"})
        now = copy.deepcopy(graph)
        now["expressions"]["list"][0]["center"] = "\\left(2,0\\right)"
        r = call({"do": "back", "files": files, "before": graph, "after": now})
        self.assertEqual(r["left"], [])
        self.assertIn("center: (2, 0)", r["files"]["main.plot"])

    def test_pictures_inside_the_graph(self):
        dot = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
        other = "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7"
        image = lambda i, name, url: {"type": "image", "id": i, "name": name, "image_url": url, "width": "2", "height": "2", "center": "\\left(0,0\\right)"}  # noqa: E731
        graph = {"version": 11, "graph": {}, "expressions": {"list": [image("1", "cat", dot)]}}
        files = call({"do": "import", "graph": graph})["files"]
        self.assertEqual([t for f, t in files.items() if f.startswith("pictures/")], [dot])
        self.assertEqual(call({"do": "compile", "files": files})["graph"]["expressions"]["list"][0]["image_url"], dot)
        now = copy.deepcopy(graph)
        now["expressions"]["list"] += [image("2", "dog", other), image("3", "cat again", dot)]
        r = call({"do": "back", "files": files, "before": graph, "after": now})
        self.assertEqual(r["left"], [])
        self.assertEqual(sorted(t for f, t in r["files"].items() if f.startswith("pictures/")), sorted([dot, other]))
        self.assertEqual([e["image_url"] for e in call({"do": "compile", "files": r["files"]})["graph"]["expressions"]["list"]], [dot, other, dot])

    def test_graphs_with_mistakes(self):
        """what is half typed in Desmos is kept as it is"""
        for formulas in (["a=3", "b=4y=a"], ["s_{peed}=4.9y=s_{peed}"], ["a=a+1"], ["a=b", "b=a"], ["b=a>3", "a=2"], ["f(x)=x=2"], ["f\\left(x\\right)=f\\left(x\\right)"], ["a="], ["a=\\frac{1}{"],
                         ["y=", "x+"], ["a==2"], ["a=2+"], ["(1,"], ["=3"], ["a\\to"], ["\\sum_{n=1}^{ }n"]):
            graph = {"version": 11, "graph": {}, "expressions": {"list": [{"type": "expression", "id": str(i), "latex": x} for i, x in enumerate(formulas, 1)]}}
            with self.subTest(formulas):
                files = call({"do": "import", "graph": graph})["files"]
                self.assertEqual([e.get("latex") for e in call({"do": "compile", "files": files})["graph"]["expressions"]["list"]], formulas)


if __name__ == "__main__":
    unittest.main()
