import copy
import json
import re
import unittest

from hotplot.service import call
from hotplot.back import Source, write_back

PROGRAM = '''# my game
num speed = 3          # how fast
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
        self.expect(lambda g, e: e["src-speed"].update(latex="s_{peed}=4.5"), ("num speed = 3  ", "num speed = 4.5  "))

    def test_renamed_everywhere(self):
        def change(g, e):
            g["expressions"] = json.loads(json.dumps(g["expressions"]).replace("s_{peed}", "v").replace("${s_peed}", "${v}"))
        r = self.after(change)
        self.assertEqual(r["left"], [])
        self.assertEqual(r["files"]["main.plot"], re.sub(r"\bspeed\b", "v", PROGRAM))
        self.assertEqual(r["ids"], {"src-speed": "src-v"})

    def test_renamed_and_changed(self):
        def change(g, e):
            g["expressions"] = json.loads(json.dumps(g["expressions"]).replace("s_{peed}", "v_{elocity}").replace("${s_peed}", "${v_elocity}"))
            next(x for x in g["expressions"]["list"] if x["id"] == "src-speed")["latex"] = "v_{elocity}=7"
        r = self.after(change)
        self.assertEqual(r["left"], [])
        self.assertEqual(r["files"]["main.plot"], re.sub(r"\bspeed\b", "velocity", PROGRAM).replace("velocity = 3", "velocity = 7"))

    def test_names_with_a_capital(self):
        def change(g, e):
            g["expressions"] = json.loads(json.dumps(g["expressions"]).replace("s_{peed}", "S_{peed}").replace("${s_peed}", "${S_peed}"))
            g["expressions"]["list"].append({"type": "expression", "id": "9", "latex": "R_{ed}=2S_{peed}"})
        r = self.after(change)
        self.assertEqual(r["left"], [])
        self.assertIn("num Speed = 3 ", r["files"]["main.plot"])
        self.assertIn("num Red = 2 * Speed", r["files"]["main.plot"])
        self.assertEqual(r["ids"], {"src-speed": "src-Speed", "9": "src-Red"})

    def test_what_a_slider_left_behind(self):
        """typing y=x over a = 3 leaves the slider's settings in the row"""
        full = {"hardMin": True, "min": "0", "max": "9", "step": "1"}
        for latex in ("y=x", "x+1", r"\left(1,2\right)", r"f\left(x\right)=x", "a=3", "a=b)(", r"a\to 3"):
            for slider in ({"min": "1"}, {"isPlaying": True, "min": "1"}, {"hardMin": True, "min": "0"}, {"playDirection": -1, "max": "9"}, full):
                with self.subTest(latex=latex, slider=slider):
                    graph = {"version": 11, "graph": {}, "expressions": {"list": [{"type": "expression", "id": "1", "latex": latex, "slider": slider}]}}
                    made = call({"do": "import", "graph": graph})
                    self.assertIn("files", made)
                    again = call({"do": "compile", "files": made["files"]})["graph"]["expressions"]["list"]
                    self.assertEqual(again[0]["slider"], slider)

    def test_hidden_stays_when_it_no_longer_can_be_read(self):
        text = "fcn f(x) = x^3\n"
        before = Source({"main.plot": text}, "main.plot").graph
        after = json.loads(json.dumps(before))
        after["expressions"]["list"][0]["latex"] = r"f\left(x\right)==x^{3}"
        r = write_back({"main.plot": text}, "main.plot", before, after)
        self.assertEqual(r["left"], [])
        self.assertIn("show: no", r["files"]["main.plot"])

    def test_renamed_in_one_line_only(self):
        r = self.after(lambda g, e: e["src-speed"].update(latex="v=3"))
        self.assertEqual(r["files"]["main.plot"], PROGRAM)
        self.assertEqual([x["id"] for x in r["left"]], ["src-speed"])

    def test_point_dragged(self):
        self.expect(lambda g, e: e["src-ball"].update(latex=r"b_{all}=\left(s_{peed},-1.25\right)"), ("(speed, 2)", "(speed, -1.25)"))

    def test_colour(self):
        self.expect(lambda g, e: e["src-ball"].update(color="#2d70b3"), ("color: red        # like", "color: blue        # like"))

    def test_slider_and_what_desmos_leaves_out(self):
        self.expect(lambda g, e: e["src-speed"].update(slider={"hardMin": True, "hardMax": True, "min": "1", "step": "0.5"}),
                    ("slider: 0 to 10", "slider: 1 to 10\n    step: 0.5"))

    def test_slider_that_runs_downwards(self):
        self.expect(lambda g, e: e["src-speed"].update(slider={"hardMin": True, "hardMax": True, "max": "0", "playDirection": -1}),
                    ("slider: 0 to 10", "slider: -10 to 0\n    reversed: yes"))

    def test_hidden(self):
        r = self.after(lambda g, e: next(x for i, x in e.items() if "ring" in i).update(hidden=True))
        self.assertEqual(r["left"], [])
        self.assertIn('"ring": x^2 + y^2 = speed\n        show: no\n', r["files"]["main.plot"])

    def test_what_is_hidden_keeps_its_color(self):
        text = "fcn f(x) = x^2\n    show: yes\n    color: red\n"
        self.graph = Source({"main.plot": text}, "main.plot").graph
        r = self.after(lambda g, e: e["src-f"].update(hidden=True), text)
        self.assertEqual(r["files"]["main.plot"], text.replace("yes", "no"))

    def test_ticker_without_a_step(self):
        for step in ({}, {"minStepLatex": ""}, {"minStepLatex": "0"}, {"minStepLatex": "20"}):
            graph = {"version": 11, "graph": {}, "expressions": {"list": [{"type": "expression", "id": "1", "latex": "a=1"}], "ticker": {"handlerLatex": "a\\to a+1", **step}}}
            self.assertNotIn("error", call({"do": "import", "graph": graph}), step)

    def test_formula_of_a_drawing(self):
        self.expect(lambda g, e: next(x for i, x in e.items() if "ring" in i).update(latex="x^{2}+y^{2}=9"), ("y^2 = speed", "y^2 = 9"))

    def test_list_becomes_a_number(self):
        self.expect(lambda g, e: e["src-sizes"].update(latex="s_{izes}=7"), ("list sizes = [1, 2, 3]", "num sizes = 7"))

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
        self.assertIn("num kind = 5\n", r["files"]["main.plot"])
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
        self.assertEqual(r["files"]["main.plot"].split("\n")[0], "num a = 3")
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
                         ["y=", "x+"], ["O\\left(\\right)=1"], ["f\\left(a,\\right)=1"], ["n_{2}=1", "f\\left(n_{2}x\\right)=1"], ["b=1", "a_{bc}=\\left[1,x\\le b\\right]"],
                         ["b=1", "\\left[k\\operatorname{for}k=\\left[1,2<b\\right]\\right]"], ["y=\\left[1,2<q_{zz}\\right]"], ["a=1", "b=\\left\\{a\\to2:1,0\\right\\}"], ["a==2"], ["a=2+"], ["(1,"], ["=3"], ["a\\to"], ["\\sum_{n=1}^{ }n"]):
            graph = {"version": 11, "graph": {}, "expressions": {"list": [{"type": "expression", "id": str(i), "latex": x} for i, x in enumerate(formulas, 1)]}}
            with self.subTest(formulas):
                files = call({"do": "import", "graph": graph})["files"]
                self.assertEqual([e.get("latex") for e in call({"do": "compile", "files": files})["graph"]["expressions"]["list"]], formulas)

    def changed(self, text, latex, field="latex"):
        """the program after its last item got another formula in Desmos, and what couldn't be written"""
        graph = call({"do": "compile", "files": {"main.plot": text}})["graph"]
        now = copy.deepcopy(graph)
        now["expressions"]["list"][-1][field] = latex
        r = call({"do": "back", "files": {"main.plot": text}, "before": graph, "after": now})
        return r["files"]["main.plot"], [x["why"] for x in r["left"]]

    def test_a_shape_gets_a_name(self):
        self.assertEqual(self.changed("# a point\n(1, 1)   # here\n    color: red\n", "P=\\left(2,1\\right)"),
                         ("# a point\npoint P = (2, 1)   # here\n    color: red\n    show: yes\n", []))
        self.assertEqual(self.changed("(1, 1)\n", "a=2"), ("num a = 2\n", []))
        self.assertEqual(self.changed("y = x\n", "f\\left(x\\right)=x^{2}"), ("fcn f(x) = x^2\n    show: yes\n", []))
        self.assertEqual(self.changed("histogram([1, 2])\n", "a\\to2")[1], [])

    def test_a_note(self):
        self.assertEqual(self.changed("a = 1\n\n## hi\n", "hello", "text"), ('a = 1\n\nquote "hello"\n', []))

    def test_formulas_without_words(self):
        self.assertEqual(self.changed("var a = [1, 2]\n", "a=\\left[1,2\\le3\\right]"), ('var a = latex "\\\\left[1,2\\\\le 3\\\\right]"\n', []))
        steps = "var a = 1\nvar b = 1\naction go\n    b -> 2\n    a -> 3\n"
        self.assertEqual(self.changed(steps, "g_{o}=\\left(b\\to2,a\\to3\\right).x"), (steps, ["the code can't say this"]))

    def test_mistakes_have_a_message(self):
        """none of these may end in a crash of the compiler"""
        picture = 'image "p"\n    picture: "https://a.b/c.png"\n    center: (0, 0)\n    width: 1\n    height: 1\n    inert: "null"\n'
        for text, message in (("(1, 1)\n    show: \"\"\n", "show is yes, no or a condition"), ("(1, 1)\n    show: \"text\"\n", "show is yes, no or a condition"),
                              ("var a = 1\naction go\n    a.b.c -> 1\n", "a has no b.c: it is not a record"), ("var a = 1\naction go\n    a.b -> 1\n", "a has no b: it is not a record"),
                              ("(1, 1)\n    clickOptions: 3\n", "clickOptions needs"), (picture, "inert is yes or no")):
            with self.subTest(text):
                self.assertIn(message, call({"do": "compile", "files": {"main.plot": text}})["mistakes"][0]["text"])
        for text in ('a = 1\n    color: ""\n', '(1, 1)\n    label: ""\n'):
            self.assertIn("graph", call({"do": "compile", "files": {"main.plot": text}}))
        self.assertEqual(call({"do": "tidy", "text": "draw q\n"}), {"text": "q\n"})
        steps = "p =\n    a = 2\n    match a\n        1: (0, 0)\n        else: (a, 1)\n"
        self.assertIn("p = (if a == 1 then (0, 0) else (a, 1)) with a = 2", call({"do": "explain", "files": {"main.plot": steps}, "name": "p"})["text"])
        long = {"type": "expression", "id": "1", "latex": "a=" + "+".join(["1"] * 1200)}
        self.assertIn("files", call({"do": "import", "graph": {"version": 11, "graph": {}, "expressions": {"list": [long]}}}))
        deep = 20000
        self.assertIn("too many brackets", call({"do": "tidy", "text": "a = " + "(" * deep + "1" + ")" * deep})["error"])
        self.assertIn("too many brackets", call({"do": "from_desmos", "text": "a=" + "\\left(" * deep + "1" + "\\right)" * deep})["error"])

    def test_items_apart_from_their_folder(self):
        item, folder = {"type": "expression", "id": "1", "latex": "a=1", "folderId": "9"}, {"type": "folder", "id": "9", "title": "f"}
        for items in ([item], [item, folder]):
            self.taken(items, ["num a = 1"])

    def taken(self, items, says=(), ticker=None):
        """the import takes these items as they are, and the source has these lines"""
        graph = {"version": 11, "graph": {}, "expressions": {"list": items, **({"ticker": ticker} if ticker else {})}}
        r = call({"do": "import", "graph": graph})
        self.assertIn("built again: the same graph", r.get("said", r))
        text = "\n".join(t for f, t in r["files"].items() if f.endswith(".plot"))
        for line in says:
            self.assertIn(line, text)
        new = {"version": 11, "graph": {}, "expressions": {**graph["expressions"], "list": [*items, {"type": "expression", "id": "new", "latex": "y=x+5"}]}}
        back = call({"do": "back", "files": r["files"], "main": "main.plot", "before": graph, "after": new})
        self.assertIn("y = x + 5", "".join(back["files"].values()))
        return r

    def test_a_row_that_cannot_be_told(self):
        """it alone stays as Desmos has it, and what reads it still finds its name"""
        def row(i, latex, **more):
            return {"type": "expression", "id": str(i), "latex": latex, **more}
        good = [row(1, "a=2"), row(3, "c=a+b")]
        for latex in ("b=\\operatorname{binompdf}\\left(1\\sin1\\right)", "b=\\operatorname{transformPolygon}\\left(1^21\\right)"):
            self.taken([good[0], row(2, latex), good[1]], ["num a = 2", 'raw "b"(b) = json', "c = a + b"])
        self.taken([good[0], row(2, "\\left(\\left\\{a=b:1,0\\right\\}\\operatorname{with}a=1\\right)\\operatorname{for}b=\\left[2,3,1\\right]")], ["num a = 2"])
        self.taken([good[0], row(2, "b=${a}"), row(4, "d=$\\{a}+$\\\\{a}")], ["num a = 2"])      # ${a} is no name here
        self.taken([good[0], row(2, "b=1", hidden=False), row(4, "d=1", slider=None), row(5, "f=1", slider=3), row(6, "g=1", clickableInfo="x")], ["num a = 2", "num b = 1"])

    def test_bare_brackets(self):
        """how graphs are written by hand; Desmos reads both"""
        rows = ["a_1=3", "f(x)=x^2+a_1", "(a_1,2)", "L=[1,2,3]", "L[2]*f(3)", r"P=\{a_1>1:(1,2)\}"]
        self.taken([{"type": "expression", "id": str(i), "latex": x} for i, x in enumerate(rows)],
                   ["var a1 = 3", "fcn f(x) = x^2 + a1", "(a1, 2)", "L[2] * f(3)", "point P = if a1 > 1 then (1, 2)", "    a1 -> a1 + 1"], {"handlerLatex": r"a_1\to (a_1+1)"})
        self.taken([{"type": "expression", "id": "1", "latex": r"a=\left(1,2)"}], [r'latex "\\left(1,2)"'])      # Desmos can't read that

    def test_braces_without_a_condition(self):
        self.taken([{"type": "expression", "id": "1", "latex": r"a=\left\{5\right\}"}, {"type": "expression", "id": "2", "latex": r"\left\{a\right\}"}])

    def test_a_row_without_a_condition_is_changed(self):
        graph = lambda second: {"version": 11, "graph": {}, "expressions": {"list": [{"type": "expression", "id": "1", "latex": r"a=\left\{5\right\}"}, {"type": "expression", "id": "2", "latex": second}]}}  # noqa: E731
        before, after = graph(r"\left\{a\right\}"), graph(r"\left\\right|{a\right\}")
        files = call({"do": "import", "graph": before})["files"]
        self.assertEqual(call({"do": "back", "files": files, "main": "main.plot", "before": before, "after": after})["left"], [])

    def test_a_folder_with_a_broken_color(self):
        self.taken([{"type": "folder", "id": "1", "title": "f", "colorLatex": True}, {"type": "folder", "id": "2", "title": "g", "color": 3}])

    def test_a_ticker_that_cannot_be_told(self):
        self.taken([{"type": "expression", "id": "1", "latex": "a_{b}=2"}], ["num ab = 2"], {"handlerLatex": "a\\to a+11.2.3", "minStepLatex": "${a}", "open": True})


if __name__ == "__main__":
    unittest.main()
