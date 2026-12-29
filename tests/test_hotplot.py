"""python -m unittest discover -s tests        (from the hotplot folder)

HOTPLOT_GRAPHS="a.json;b.json" also takes those graphs through import and build (HOTPLOT_PROJECT: with the names of that
project).
"""
import contextlib
import glob
import io
import itertools
import json
import os
import random
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
from hotplot import syntax  # noqa: E402
from hotplot.build import Refused, build, compile_project, explain, load as load_source  # noqa: E402
from hotplot.differ import differences  # noqa: E402
from hotplot.formula import FormulaError, normal, parse, read, show  # noqa: E402
from hotplot.graphs import load, normal_state, save  # noqa: E402
from hotplot.importer import take_over  # noqa: E402
from hotplot.groups import inner  # noqa: E402
from hotplot.project import Project  # noqa: E402
from hotplot.short import Expand, Flags, Shorten, matching  # noqa: E402

L, R = r"\left(", r"\right)"


def quiet(f, *args):
    with contextlib.redirect_stdout(io.StringIO()) as out:
        f(*args)
    return out.getvalue()


def project(folder, **files):
    for name, text in files.items():
        with open(os.path.join(folder, name.replace("_", ".")), "w", encoding="utf-8") as f:
            f.write(text)
    return Project(folder)


class Folder(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir)

    def graph(self, items, ticker=None):
        x = {"list": items, **({"ticker": ticker} if ticker else {})}
        return {"version": 11, "graph": {"viewport": {"xmin": -1, "xmax": 1, "ymin": -1, "ymax": 1}}, "expressions": x}

    def refused(self, text):
        with self.assertRaises(SystemExit) as e:
            compile_project(project(self.dir, main_plot=text))
        return str(e.exception)

    def built(self, text):
        return compile_project(project(self.dir, main_plot=text))[1]()["expressions"]["list"]


class Formulas(unittest.TestCase):
    def test_normal_form(self):
        for a, b in ((r"2a_{1}", r"2a_{1}"), (r"2\cdot a_{1}", r"2a_{1}"), (r"a_{1}b_{2}", r"a_{1}\cdot b_{2}"), (r"a_1+1", r"a_{1}+1"),
                     (rf"{L}{L}a{R}{R}", "a"), (rf"{L}a+b{R}c", rf"{L}a+b{R}\cdot c"), (r"a-\left(b-c\right)", r"a-\left(b-c\right)"),
                     (rf"{L}a-b{R}-c", "a-b-c"), (r"\left\{a=1,0\right\}", r"\left\{a=1:1,0\right\}"), (r"\cos a", rf"\cos{L}a{R}"),
                     (rf"{L}a\to 1,{L}b\to 2,c\to 3{R}{R}", rf"{L}a\to 1,b\to 2,c\to 3{R}"), (r"\sqrt{a+1}", r"\sqrt{a+1}")):
            self.assertEqual(show(read(a)), b)
            self.assertEqual(show(read(b)), b)

    def test_meaning_stays(self):
        self.assertNotEqual(parse(r"a^{b}c"), parse(rf"a^{{b\cdot c}}"))
        self.assertEqual(show(parse(r"\frac{a}{b}^{2}")), rf"{L}\frac{{a}}{{b}}{R}^{{2}}")

    def test_what_it_has_no_words_for_stays(self):
        for s in (r"y_{1}\sim mx_{1}+b", r"f''\left(3\right)", r"\int_{0}^{1}x+1dx", r"\sin b\cos b", r"\sin^{3}x", r"b^{2}^{3}", r"2 3"):
            self.assertEqual(show(read(s)), s)
            self.assertEqual(read(s)[0], "latex")

    def test_errors(self):
        for s in ("a+", r"\left(a", "1,", r"\left\{a:1\right\}\right)"):
            self.assertRaises((FormulaError, IndexError), parse, s)

    def test_curves_are_not_definitions(self):
        self.assertEqual(normal(r"y=2\cdot x", ()), "y=2x")


class Fuzz(unittest.TestCase):
    NAMES = ["a", "b_{one}", "c_{12}", "longName".replace("l", "l_{", 1) + "}"]

    def value(self, r, depth):
        if depth <= 0 or r.random() < 0.15:
            return ("num", r.choice(["0", "1", "2.5", ".5", "10"])) if r.random() < 0.4 else ("name", r.choice(self.NAMES))
        go = lambda: self.value(r, depth - 1)  # noqa: E731
        k = r.randrange(14)
        if k < 4:
            return ("op", r.choice("+-*/^"), go(), go())
        if k == 4:
            return ("neg", go())
        if k == 5:
            return ("abs", go())
        if k == 6:
            return ("list", [go() for _ in range(r.randrange(4))])
        if k == 7:
            return ("at", go(), [r.choice([go(), ("range", go(), r.choice([None, go()]))])])
        if k == 8:
            return ("member", go(), r.choice(["x", "y", "length", "total"]))
        if k == 9:
            return ("call", r.choice([r"\max", r"\floor", r"\join", "f_{un}"]), [go() for _ in range(r.randrange(1, 4))])
        if k == 10:
            cases = [(self.condition(r, depth - 1), go()) for _ in range(r.randrange(1, 3))]
            return ("when", cases, r.choice([None, go()]))
        if k == 11:
            return ("list", [("for", go(), [(n, go()) for n in r.sample(["i", "j_{1}"], r.randrange(1, 3))])])
        if k == 12:
            return ("call", "f_{un}", [("with", go(), [("w", go())])])
        return ("list", [("group", [self.value(r, 0), self.value(r, 0)])])

    def condition(self, r, depth):
        out = [self.value(r, depth)]
        for _ in range(r.randrange(1, 3)):
            out += [r.choice(["=", "<", ">", "<=", ">="]), self.value(r, depth)]
        return ("compare", out)

    def action(self, r, depth):
        k = r.randrange(5) if depth > 0 else r.randrange(2)
        if k == 0:
            return ("name", "a_{ct}")
        if k == 1:
            return ("set", r.choice(self.NAMES), self.value(r, 2))
        if k == 2:
            cases = [(self.condition(r, 1), self.action(r, depth - 1)) for _ in range(r.randrange(1, 3))]
            return ("when", cases, r.choice([None, self.action(r, depth - 1)]))
        if k == 3:
            binds = [(n, self.value(r, 1)) for n in r.sample(["u", "v_{1}", "w"], r.randrange(1, 3))]
            return ("with", self.action(r, depth - 1), binds)
        return syntax.flat_group([self.action(r, depth - 1) for _ in range(r.randrange(2, 4))])

    @staticmethod
    def plain(x):
        """the tree with source names"""
        from hotplot.tree import rename
        return rename(x, lambda n: n.replace("_{", "").replace("}", "") + ("q" if len(n) == 1 else ""))

    def test_values(self):
        r = random.Random(1)
        for n in range(4000):
            x = self.value(r, r.randrange(1, 6))
            with self.subTest(n=n, latex=show(x)):
                self.assertEqual(parse(show(x), {"f_{un}"}), x)
                d = {"kind": "define", "name": "abc", "body": self.plain(x)}
                self.assertEqual(syntax.read(syntax.write([d]))[0]["body"], d["body"], syntax.write([d]))

    def test_actions(self):
        r = random.Random(2)
        for n in range(4000):
            x = self.action(r, r.randrange(1, 5))
            with self.subTest(n=n, latex=show(x)):
                self.assertEqual(parse(show(x), {"f_{un}"}), x)
                d = {"kind": "action", "name": "abc", "body": self.plain(x), "fields": {}}
                self.assertEqual(syntax.read(syntax.write([d]))[0]["body"], d["body"], syntax.write([d]))
                shape = {"kind": "image", "name": "p", "fields": {"center": ("num", "1"), "click": self.plain(x)}}
                text = syntax.write([{"kind": "folder", "name": "f", "items": [shape], "fields": {}}])
                self.assertEqual(syntax.read(text)[0]["items"][0]["fields"], shape["fields"], text)


def number(x, at):
    """the value of a formula of numbers (at: {name: number}); None is undefined"""
    k = x[0]
    if k == "num":
        return float(x[1])
    if k == "name":
        return at[x[1]]
    if k == "op":
        a, b = number(x[2], at), number(x[3], at)
        return None if None in (a, b) else {"+": a + b, "-": a - b, "*": a * b}[x[1]]
    if k == "compare":
        a, b = number(x[1][0], at), number(x[1][2], at)
        return None not in (a, b) and {"=": a == b, "<": a < b, ">": a > b, "<=": a <= b, ">=": a >= b}[x[1][1]]
    if k == "when":
        for c, v in x[1]:
            if number(c, at):
                return number(v, at)
        return None if x[2] is None else number(x[2], at)
    raise ValueError(k)


class YesNo(Folder):
    FLAGS = Flags({n: [(("compare", [("name", "m"), ">", ("num", "1")]), set())] for n in ("on", "off")})

    def tree(self, r, depth):
        """(a yes/no value of the source, a function that says what it must be)"""
        k = r.randrange(7) if depth else r.randrange(3)
        n = lambda: r.choice([("name", "m"), ("name", "k"), ("num", "1"), ("num", "0")])  # noqa: E731
        if k == 0:
            name = r.choice(["on", "off"])
            return ("name", name), lambda at: at[name] == 1
        if k in (1, 2):
            a, b, sign = n(), n(), r.choice(["=", "<", ">", "<=", ">=", "!="])
            x = ("differs", a, b) if sign == "!=" else ("compare", [a, sign, b])
            return x, lambda at: not number(("compare", [a, "=", b]), at) if sign == "!=" else number(("compare", [a, sign, b]), at)
        if k == 3:
            x, f = self.tree(r, depth - 1)
            return ("not", x), lambda at: not f(at)
        parts = [self.tree(r, depth - 1) for _ in range(r.randrange(2, 4))]
        word, every = (("and", all) if k < 6 else ("or", any))
        return (word, [x for x, _ in parts]), lambda at: every([f(at) for _, f in parts])

    def test_they_mean_what_they_say(self):
        r, e = random.Random(3), Expand(self.FLAGS)
        for n in range(3000):
            x, f = self.tree(r, r.randrange(4))
            v, w = ("num", "7"), r.choice([None, ("num", "3"), ("op", "+", ("name", "m"), ("num", "5"))])
            made, chosen = e.whole(x, {}), e.whole(("when", [(x, v)], w), {})
            for m, k, on, off in itertools.product((0, 1, None), (0, 1), (0, 1), (0, 1)):
                at = {"m": m, "k": k, "on": on, "off": off}
                self.assertEqual(number(made, at), float(f(at)), (n, x, at))
                self.assertEqual(number(chosen, at), 7 if f(at) else None if w is None else number(w, at), (n, x, at))
            self.assertEqual(e.whole(made, {}), made)         # nothing short in it any more
            for y in (x, ("when", [(x, v)], w)):
                d = {"kind": "define", "name": "abc", "body": y, "var": False}
                again = syntax.read(syntax.write([d]))[0]["body"]
                self.assertEqual(e.whole(again, {}), e.whole(y, {}), syntax.write([d]))
        self.assertEqual(e.problems, [])

    def test_the_way_back(self):
        """what an import writes gives the same formula; and it does write the short forms"""
        r, there, back, short = random.Random(4), Shorten(self.FLAGS), Expand(self.FLAGS), 0
        fuzz = Fuzz()
        for n in range(6000):
            x = back.whole(self.tree(r, r.randrange(4))[0], {}) if n % 2 else fuzz.plain(fuzz.value(r, 4))
            y = there.whole(x, {})
            self.assertEqual(back.whole(y, {}), x)
            d = {"kind": "define", "name": "abc", "body": y}
            self.assertEqual(back.whole(syntax.read(syntax.write([d]))[0]["body"], {}), x, syntax.write([d]))
            short += y != x
        self.assertGreater(short, 2000)

    def test_formulas(self):
        text = ("var money = 4\nvar open = no\nprice = 3\ncanBuy = money >= price and not open\n"
                "a = if canBuy then 5\nb = if canBuy and money > 9 then 5 else 0\nc = if money != 3 or open then 5\nd = [1, 2, 3][[1, 2, 3] != money]")
        got = [e["latex"].split("=", 1)[1] for e in self.built(text)][3:]
        c, w, e = r"\left\{", r"\right\}", r"m_{oney}"
        self.assertEqual(got, [
            rf"{c}{e}\ge p_{{rice}}:{c}o_{{pen}}=1:0,1{w},0{w}", rf"{c}c_{{anBuy}}=1:5{w}", rf"{c}c_{{anBuy}}=1:{c}{e}>9:5,0{w},0{w}",
            rf"{c}{c}{c}{e}=3:0,1{w}=1:1,o_{{pen}}{w}=1:5{w}", rf"\left[1,2,3\right]\left[{c}\left[1,2,3\right]={e}:0,1{w}=1\right]"])

    def test_which_names_are(self):
        text = "var seen = no\nvar page = 0\naction go\n    seen -> page == 1\n    page -> 1\nf(n) = n > 2 or seen\nboth = f(1) * seen\n"
        for name, ok in (("seen", True), ("page", False), ("f(1)", True), ("both", True), ("both + 1", False), ("[seen, both][1]", True), ("1 - seen", True),
                         ("sign(total([1, 2] == page))", True), ("sign([1, 2].length * seen)", True), ("sign(page - 1)", False), ("max(page, 2)", False), ("max(seen, both)", True)):
            with self.subTest(name=name):
                more = f"x1 = if {name} then 2"
                self.built(text + more) if ok else self.assertIn("is not a yes/no value", self.refused(text + more))


class Match(Folder):
    def test_formulas(self):
        text = """var state = 1
pay = match state
    1: 5
    2, 3:
        6 + 1
    4: match state + 1
        5: 1
        6: 2
    else: 0
spot = (0, 0)
    show: yes
    labelOrientation: "right"
    labelSize: match state
        1: 3
        2: 4
        3: 5
every tick
    match state
        1: state -> 2
        2, 3:
            if pay > 4
                state -> match pay
                    5: 3
                    6: 4
                    else: 5
        else:
            state -> 1
"""
        same = """var state = 1
pay = if state == 1 then 5 else if state == 2 then 6 + 1 else if state == 3 then 6 + 1 else if state == 4 then (if state + 1 == 5 then 1 else if state + 1 == 6 then 2) else 0
spot = (0, 0)
    show: yes
    labelOrientation: "right"
    labelSize: if state == 1 then 3 else if state == 2 then 4 else if state == 3 then 5
every tick
    if state == 1
        state -> 2
    else if state == 2
        if pay > 4
            state -> if pay == 5 then 3 else if pay == 6 then 4 else 5
    else if state == 3
        if pay > 4
            state -> if pay == 5 then 3 else if pay == 6 then 4 else 5
    else
        state -> 1
"""
        self.assertEqual(self.built(text), self.built(same))
        decls = syntax.read(text)
        self.assertEqual(syntax.write(syntax.read(syntax.write(decls))), syntax.write(decls))

    def test_the_way_back(self):
        """chains of == in every place where a match can stand: written, read and expanded they are the same formula"""
        r, fuzz, back = random.Random(5), Fuzz(), Expand(Flags({}))

        def chain(depth, end):
            of = r.choice([("name", "m"), fuzz.plain(fuzz.value(r, 2))])
            keys = r.sample([("num", str(n)) for n in range(9)] + [("name", "k")], r.randrange(3, 7))
            values = [chain(depth - 1, end) if depth and r.random() < .3 else end() for _ in range(3)]
            return ("when", [(("compare", [of, "=", y]), r.choice(values)) for y in keys], r.choice([None, end()]))

        matches = 0
        for n in range(1500):
            act = n % 2
            x = chain(2, (lambda: ("set", r.choice(["a", "b"]), chain(0, lambda: fuzz.plain(fuzz.value(r, 2))) if r.random() < .3 else
                                   fuzz.plain(fuzz.value(r, 2)))) if act else lambda: fuzz.plain(fuzz.value(r, 3)))
            y = matching(x, bool(act))
            matches += y[0] == "match"
            d = {"kind": "action", "name": "abc", "body": y} if act else {"kind": "define", "name": "abc", "body": y}
            text = syntax.write([d])
            self.assertEqual(back.whole(syntax.read(text)[0]["body"], {}), x, text)
        self.assertGreater(matches, 1000)


GROUPED = """enum screen: start, shop = 5, pack
var shown = 1

table joker
    name       cost  copies
    "Joker"    2     yes
    "Egg"      -4    no
    "Mr. Mime"  (2 + 3)  yes

record held
    id = [1, 2]

    ## What was paid.
    price = [2, 5]
    lift = [0, 0]

action sell(place)
    held.keep(spots(held.id) != place)
    shown -> screen.shop

action buy(joker)
    if shown == screen.shop
        held.add(id: joker, price: 3, lift: 0)
    else
        held.price -> held.price + 1

spots(list) = [1...list.length]
costs = joker.cost[held.id]
egg = if joker.copies[2] or held.id.length > 2 then joker."Egg" else joker."Mr. Mime"

when shown == screen.shop and not joker.copies[1]
    image "Sign"
        picture: "https://example.com/a.png"
        center: (1, 2)
        width: 1
        height: 1

    tall = 2
    spot = (1, tall)
        show: yes

    when egg > 1
        "bar": polygon((0, 0), (1, 0), (0, 1))
"""
PLAIN = """screenStart = 1
screenShop = 5
screenPack = 6
var shown = 1
jokerCost = [2, -4, 2 + 3]
jokerCopies = [yes, no, yes]
var heldId = [1, 2]

## What was paid.
var heldPrice = [2, 5]
var heldLift = [0, 0]

action sell(place)
    heldId -> heldId[spots(heldId) != place]
    heldPrice -> heldPrice[spots(heldId) != place]
    heldLift -> heldLift[spots(heldId) != place]
    shown -> screenShop

action buy(joker)
    if shown == screenShop
        heldId -> join(heldId, joker)
        heldPrice -> join(heldPrice, 3)
        heldLift -> join(heldLift, 0)
    else
        heldPrice -> heldPrice + 1

spots(list) = [1...list.length]
costs = jokerCost[heldId]
egg = if jokerCopies[2] or heldId.length > 2 then 2 else 3

image "Sign"
    picture: "https://example.com/a.png"
    center: if shown == screenShop and not jokerCopies[1] then (1, 2)
    width: 1
    height: 1

tall = 2
spot = if shown == screenShop and not jokerCopies[1] then (1, tall)
    show: yes
"bar": if shown == screenShop and not jokerCopies[1] then (if egg > 1 then polygon((0, 0), (1, 0), (0, 1)))
"""


class Groups(Folder):
    def test_they_are_the_definitions_they_stand_for(self):
        self.assertEqual(self.built(GROUPED), self.built(PLAIN))
        again = syntax.write(syntax.read(GROUPED))
        self.assertEqual(syntax.write(syntax.read(again)), again)
        self.assertEqual(self.built(again), self.built(PLAIN))

    def test_an_import_finds_them(self):
        """groups with random names and numbers -> graph -> source: the same groups again (take_over itself refuses an
        import that doesn't build back to the same graph)"""
        r = random.Random(6)
        for n in range(60):
            columns = r.sample(["cost", "rank", "oddsBig", "kind", "faceValue"], r.randrange(2, 5))
            lists = r.sample(["id", "price", "lift", "soldFor"], r.randrange(2, 5))
            cases = r.sample(["start", "shop", "pack", "roundEnd", "won"], r.randrange(3, 6))
            row = lambda: "    " + " ".join(str(r.randrange(-9, 99)) for _ in columns) + "\n"  # noqa: E731
            text = "\n".join([
                "enum screen: " + ", ".join([cases[0] + " = 0" * r.randrange(2)] + cases[1:]), "var shown = 3",
                "table joker\n    " + " ".join(columns) + "\n" + "".join(row() for _ in range(r.randrange(3, 7))),
                "record held: " + ", ".join(lists), "action sell(place)\n    held.keep(held." + lists[0] + " != place)",
                "action buy\n    held.add(" + ", ".join(f"{x}: {r.randrange(9)}" for x in lists) + ")",
                f"abc = if shown == screen.{cases[-1]} then joker.{columns[0]}[held.{lists[-1]}]",
                f"when shown == screen.{cases[0]}\n" + "".join(f"    p{x} = ({x}, 1)\n        show: yes\n" for x in range(r.randrange(3, 6)))])
            with self.subTest(text=text):
                self.built(text)
                build(Project(self.dir), say=lambda *_: None)
                out = os.path.join(self.dir, "again")
                with contextlib.redirect_stdout(io.StringIO()):
                    take_over(os.path.join(self.dir, "graph.txt"), out)
                source = "".join(Path(f).read_text("utf-8") for f in glob.glob(out + "/**/*.plot", recursive=True))
                self.assertEqual(sorted(d["kind"] for d in inner(syntax.read(source))), ["enum", "record", "table", "when"], source)
                self.assertIn(".keep(", source)
                self.assertIn(".add(", source)
                shutil.rmtree(out)


class GraphSettings(Folder):
    """graph.settings: what is seen, the grid, the random seed, one on a line"""

    def of(self, text, rest=None):
        for name, said in (("graph.settings", text), ("main.plot", "a = 1\n"), ("graph.json", json.dumps(rest) if rest else None)):
            if said is not None:
                Path(self.dir, name).write_text(said, "utf-8")
        return load_source(Project(self.dir))[2]

    def test_they_reach_the_graph(self):
        rest = self.of('viewport: x -3.5 to 2, y 0 to 1e2\n\nshowGrid: no\nrandomSeed: "abc"\nxAxisLabel: "a: b"\n')
        self.assertEqual(rest["graph"], {"viewport": {"xmin": -3.5, "ymin": 0, "xmax": 2, "ymax": 100.0}, "showGrid": False, "xAxisLabel": "a: b"})
        self.assertEqual(rest["randomSeed"], "abc")

    def test_they_count_more_than_graph_json(self):
        kept = {"xmin": "-1", "xmax": "1", "ymin": "0", "ymax": "7"}
        rest = self.of("viewport: x -1 to 1, y 0 to 2\n", {"version": 11, "graph": {"showGrid": False, "viewport": {}, "__v12ViewportLatexStash": kept}, "expressions": None})
        self.assertEqual(rest["graph"]["showGrid"], False)
        self.assertEqual(rest["graph"]["__v12ViewportLatexStash"], {**kept, "ymax": "2"})

    def test_mistakes_have_a_line(self):
        for text, message in (("showGrid: 3", "1: showGrid wants yes or no"), ("\nshowgrid: no", "2: there is no setting showgrid; did you mean showGrid?"), ("showGrid", "1: a setting is written like"),
                              ("viewport: x 1 to -1, y 0 to 1", "1: viewport wants what is seen"), ("complex: yes\ncomplex: no", "2: complex stands here twice"), ('xAxisArrowMode: "UP"', '1: xAxisArrowMode wants "NONE" or')):
            with self.subTest(text=text), self.assertRaises(Refused) as e:
                self.of(text)
            self.assertIn("graph.settings:" + message, str(e.exception))

    def test_there_and_back(self):
        graph = {"version": 11, "randomSeed": "s", "graph": {"viewport": {"xmin": -1, "ymin": -2, "xmax": 1.5, "ymax": 2}, "squareAxes": False, "somethingNew": 3}, "expressions": {"list": [{"type": "expression", "id": "1", "latex": "a=1"}]}}
        Path(self.dir, "g.json").write_text(json.dumps(graph), "utf-8")
        out = os.path.join(self.dir, "out")
        with contextlib.redirect_stdout(io.StringIO()):
            take_over(os.path.join(self.dir, "g.json"), out)
            build(Project(out), say=lambda *_: None)
        self.assertEqual(Path(out, "graph.settings").read_text("utf-8"), 'viewport: x -1 to 1.5, y -2 to 2\nsquareAxes: no\nrandomSeed: "s"\n')
        self.assertEqual(json.loads(Path(out, "graph.json").read_text("utf-8")), {"version": 11, "graph": {"somethingNew": 3}, "expressions": None})
        made = json.loads(Path(out, "graph.txt").read_text("utf-8"))
        self.assertEqual({k: made[k] for k in ("randomSeed", "graph")}, {k: graph[k] for k in ("randomSeed", "graph")})


class Sliders(Folder):
    """a slider and the other settings of an item say in words what Desmos keeps, and come back the same"""

    def there_and_back(self, *items):
        """the source of these items; building it again gives the same graph"""
        graph = self.graph([{"type": "expression", "id": str(k), "color": "#c74440", **e} for k, e in enumerate(items, 1)])
        with open(os.path.join(self.dir, "graph.json"), "w", encoding="utf-8") as f:
            json.dump(graph, f)
        out = os.path.join(self.dir, "out")
        shutil.rmtree(out, ignore_errors=True)
        with contextlib.redirect_stdout(io.StringIO()):
            take_over(os.path.join(self.dir, "graph.json"), out)
        text = Path(out, "main.plot").read_text("utf-8")
        self.assertNotIn("json", text)
        return text.strip()

    def slider(self, s):
        return self.there_and_back({"latex": "g=-6.17", "hidden": True, "slider": s}).replace("var g = -6.17", "").replace("\n    ", "|").strip("|")

    def test_missing_end_is_ten(self):
        self.assertEqual(self.slider({"hardMin": True, "hardMax": True, "max": "0", "playDirection": -1}), "slider: -10 to 0|reversed: yes")
        self.assertEqual(self.slider({"hardMin": True, "hardMax": True}), "slider: -10 to 10")
        self.assertEqual(self.slider({"hardMin": True}), "slider: -10 to infinity")

    def test_how_it_moves(self):
        self.assertEqual(self.slider({"isPlaying": True, "loopMode": "LOOP_FORWARD", "animationPeriod": 8000}), 'playing: yes|loopMode: "LOOP_FORWARD"|period: 8000')
        self.assertEqual(self.slider({"step": "0.5"}), "step: 0.5")
        self.assertEqual(self.slider({"animationPeriod": 2500.5}), "period: 2500.5")

    def test_an_end_without_effect_is_not_told(self):
        self.assertEqual(self.slider({"min": "1", "isPlaying": False}), "")
        self.assertEqual(self.slider({"min": "1", "hardMax": True, "max": "5"}), "slider: -infinity to 5")

    def test_ranges_and_descriptions(self):
        text = self.there_and_back({"latex": r"\left(\cos\left(t\right),\sin\left(t\right)\right)", "parametricDomain": {"min": "0", "max": r"2\pi"}},
                                   {"latex": "a=1", "hidden": True},
                                   {"latex": r"\left(1,2\right)", "dragMode": "NONE", "clickableInfo": {"enabled": True, "latex": r"a\to 2", "description": "two"}})
        self.assertIn("parametricDomain: 0 to 2 * pi", text)
        self.assertIn('clickDescription: "two"', text)

    def test_mistakes(self):
        for option, message in (("playing: 3", "playing is yes or no"), ('loopMode: "ROUND"', "loopMode is one of"), ("period: yes", "period is a number")):
            with self.subTest(option=option), self.assertRaises(Refused) as e:
                compile_project(project(self.dir, main_plot=f"var a = 1\n    {option}\n"))
            self.assertIn(message, str(e.exception))


class Slow(Folder):
    def test_a_shape_that_is_only_a_call(self):
        """a point or shape that is nothing but a call of an own function; numbers and anything more than a call are fine"""
        head = ("var m = 1\nat(n) = (n, 1)\nbox(p) = polygon(p, p + (1, 0), p + (0, 1))\ntwice(n) = 2 * n\nmoved(p) = p\n"
                "far(n) = if n > 1 then at(n)\nlen(p) = p.x\n")
        for line, slowly in (("p1 = at(m)", 1), ("p1 = at([1...3])", 1), ("p1 = far(m)", 1), ("p1 = moved((m, 1))", 1),
                             ("p1 = at(m)\n    show: yes", 1), ('"box": box((0, m))', 1), ("p1 = twice(m)", 0), ("p1 = moved(m)", 0),
                             ("p1 = len((m, 1))", 0), ("p1 = at(m) + (0, 0)", 0), ("p1 = if 1 > 0 then box((0, m))", 0), ("p1 = (m, 1)", 0),
                             ("p1(n) = at(n)", 0)):
            with self.subTest(line=line):
                found = compile_project(project(self.dir, main_plot=head + line))[3].slow
                self.assertEqual(len(found), slowly, found)
                self.assertTrue(all(x.startswith("main.plot:8: slow:") for x in found), found)


class Mistakes(Folder):
    def test_what_desmos_cannot_work_out(self):
        """a formula with x in it is a curve: check --strict says so, for the rest it is a note. r may be a value"""
        text = "num r = 8\nnum a = x + r\nfcn g(x) = x + 1\ny = x + 2\nr = 2 * theta\nlist c = [x^2 for x = [1...3]]\npoint p2 = (cos(t), sin(t))\n"
        b = compile_project(project(self.dir, main_plot=text))[3]
        self.assertEqual([m.split(":")[1] for m in b.missing_types()], ["2"])
        self.assertTrue(set(b.missing_types()) <= set(map(str, b.notes)))

    def test_two_ifs_that_write_the_same(self):
        for first, second, many in (("a > 1", "a > 2", 1), ("a == 1", "a == 2", 0), ("a > 1", "a <= 1", 0), ("a > 1 and c == 1", "c == 2", 0), ("a > 1", "c == 1", 1), ("a == 1", "not (a == 1)", 0),
                                    ("a == one", "a == two", 0), ("a == one", "a == 2", 0), ("a == one", "a == 1", 1), ("a == c", "a != c", 0), ("a == c", "abs(c - a) > 0", 0), ("a == 1 or a == 2 and c == 1", "a == 3", 0),
                                    ("a == 1 or a == 2 and c == 1", "a == 2 and c == 2", 0), ("a == 1 or a == 2 and c == 1", "a == 2", 1), ("a == 1 or c == 3", "a == 2", 1)):
            with self.subTest(first=first, second=second):
                b = compile_project(project(self.dir, main_plot=f"one = 1\ntwo = 2\nvar a = 1\nvar b = 1\nvar c = 1\naction go =\n    if {first}\n        b -> 2\n    if {second}\n        b -> 3\n"))[3]
                self.assertEqual(" ".join(map(str, b.notes)).count("sets b in two `if`s"), many)

    def test_whose_else(self):
        """an else in the column of an inner `if` belongs to that one, as long as the outer one has its own"""
        start = "var a = 1\nvar b = 1\nvar c = 1\naction go =\n    if a == 1\n        then b -> 2,\n        if c == 3\n            then a -> 5\n        else c -> 6\n"
        made = self.built(start + "    else if c == 4\n        then a -> 8\n    else c -> 9\n")[3]["latex"]
        self.assertIn(r"\left\{c=3:a\to 5,c\to 6\right\}", made)
        self.assertIn(r",c=4:a\to 8,c\to 9\right\}", made)
        for end in ("", "        else c -> 9\n"):
            with self.subTest(end=end), self.assertRaisesRegex(SystemExit, "either if"):
                self.built(start + end)

    def test_yes_no_in_a_list(self):
        """a condition for each picks, as list[list > 1] does; a yes/no name there is said to be a place"""
        text = "list alive = [1, 0, 1]\nlist b = %s\n"
        want = self.built(text % "[4, 5, 6][[alive[k] == 1 for k = [1...3]] == 1]")
        self.assertIn("=1\\right]", self.built(text % "[4, 5, 6][alive[k] == 1 for k = [1...3]]")[1]["latex"])
        self.assertEqual(self.built(text % "[4, 5, 6][[alive[k] == 1 for k = [1...3]]]"), want)
        b = compile_project(project(self.dir, main_plot="list bought = [k > 1 for k = [1...3]]\nlist b = [4, 5, 6][bought]\nlist c = [4, 5, 6][bought == 1]\n"))[3]
        self.assertEqual([m.split(":")[1] for m in b.missing_types()], ["2"])

    def test_long_formulas(self):
        self.assertEqual(self.built("a = " + "+".join(["1"] * 1200))[0]["latex"], "a=" + "+".join(["1"] * 1200))
        self.assertEqual(self.built("a = " + "(" * 300 + "1" + ")" * 300)[0]["latex"], "a=1")
        with self.assertRaisesRegex(SystemExit, "too many brackets"):
            self.built("a = " + "(" * 20000 + "1" + ")" * 20000)

    def test_messages(self):
        for text, line, words in (
            ("a = 1\nb = aa + 1", 2, "nothing is called aa"),
            ("moneyLeft = 1\nb = moneyleft", 2, "did you mean moneyLeft"),
            ("f(a, b) = a + b\nc = f(1)", 2, "f takes 2 values, not 1"),
            ("abc = 1\nabc = 2", 2, "abc is defined twice"),
            ("abc(k) = k\naction go\n    abc -> 2", 2, "can't be written: it is a function"),
            ("abc = 1 && 2", 1, "write `and`"), ("a_b_c = 2", 1, "a name has no _"), ("money_left = 2", 1, "write moneyLeft"), ("U_All = 1\nUAll = 2", 2, "defined twice"), ("abc = 2;", 1, "no ; is needed"), ("abc = 2 ** 3", 1, "write ^"), ("b = 1\nabc = 1 / 2b", 2, "write 1 / (2 * x)"), ("b = 1\nabc = b^2b", 2, "two ways"),
            ("b = 1\nabc = if b == 1 then 2 elif b == 2 then 3", 2, "write `else if`"), ("b = 1\naction go\n    b += 1", 3, "write `b -> b + ...`"),
            ("p = (0, 0)\n    label: 'hi'", 2, "double quotes"), ("b = 1\naction go\n    b = b + 1", 3, "write `b -> ...`"),
            ('folder "a"\n    hidefromstudents: yes\n    b = 1', 2, "did you mean hideFromStudents?"),
            ('folder "a"\n    color: red\n    b = 1', 2, "no option 'color' for a folder"),
            ("var abc(k) = k", 1, "write fcn, or neither"),
            ("fcn abc = 1", 1, "write what it is"),
            ("e = 1", 1, "e means something to Desmos by itself"),
            ("abc = 1 + \\", 1, "nothing follows"),
            ("abc = 1 + \\\n\nb = 2", 2, "must go on here"),
            ('p = (0, 0)\n    label: "one', 2, "no closing"),
            ("abc(k) =\n    half = k / 2\n    more = half + 1", 3, "must be the value itself"),
            ("abc(k) =\n    one = random()\n    two = one + k\n    one + two", 1, "one draws a random number"),
            ("abc(k) =\n    half = kk / 2\n    half + 1", 1, "nothing is called kk"),
            ("var abc = 1\naction go\n    abc -> 2\n    abc -> 3", 2, "sets abc twice"),
            ("var abc = 1\naction one\n    abc -> 1\naction go\n    one\n    abc -> 3", 4, "sets abc twice"),
            ("var abc = 1\naction one\n    abc -> 1\nevery tick\n    abc -> 2\n    if abc > 5\n        one", 4, "the ticker sets abc twice"),
            ("abc = bcd\nbcd = abc + 1", 1, "these need each other"),
            ("abc = max()", 1, "max() takes 1 or more"),
            ("abc = 1\n(abc, 1)\n    colour: 2", 3, "there is no option 'colour' (did you mean color?)"),
            ("p = (0, 0)\n    labelon: false", 2, "did you mean showLabel?"),
            ("p = (0, 0)\n    labelsize: yes", 2, "did you mean labelSize?"),
            ("p = (0, 0)\n    showLabel: false", 2, "write no instead of false"),
            ("p = (0, 0)\n    color: gold", 2, "there is no colour gold"),
            ("abc = 1\n(abc, 1)  (color: red)", 2, "write options on lines of their own underneath"),
            ("abc = hypot(3)", 1, "hypot() takes 2 values, not 1"),
            ("abc = 1\naction go\n    abc", 2, "abc is a value, not an action"),
            ("abc = (1", 1, "( is never closed"), ("f(x) = tanhx", 1, "write tanh(x)"), ("sum = 3", 1, "'sum' is a word of the language"), ("abc = 2\nb = 2random(max(abc) - 1\nc = 3\nd = (1, 2)", 2, "random( is never closed: there is a ) missing"),
            ("abc = if 1 then 2", 1, "a condition compares"),
            ("list abc = [(1, 2), (3, 4)]\npoints abc\n    color: red", 2, "needs its value behind it"),
            ("var abc = 1\naction go =\n    if abc == 1\n        then if abc > 0\n            then abc -> 2\n        else\n            abc -> 3", 6, "could belong to either if"),
            ("var abc = 1\naction go =\n    if abc == 1\n        then if abc > 0 then abc -> 2\n        else abc -> 3", 5, "could belong to either if"),
            ("var abc = 1\naction go =\n    if abc == 1 then if abc > 0 then abc -> 2\n    else abc -> 3", 3, "could belong to either if"),
            ("abc = [1, 2]\nbcd = sum(abc)", 2, "write total(list)"),
            ("num y = 3", 1, "y means something to Desmos"), ("point x = (1, 2)", 1, "x means something to Desmos"),
            ("abc = 1\nnum bcd = " + "+".join(["1"] * 3000), 2, "this formula is too long"),
            ("abc = if 1 == 1 then if 2 == 2 then 3 else 4", 1, "needs brackets"),
            ("abc = 1 = 2", 1, "use == to compare"),
            ("var abc = 1\naction go\n    if abc == 1\n    abc -> 2", 3, "needs something indented"),
            ("folder \"a\"\n    b = 1\n  c = 2", 3, "indented differently"),
            ("folder \"a\"\n    folder \"b\"\n        c = 1", 2, "a folder inside a folder"),
            ("every tick\n    go\nevery tick\n    go", 3, "a second `ticker`"),
            ("abc = 1\nabc2 = 2 / abc(1)", 2, "abc is not a function"),
            ("var m = 1\nabc = match m\n    1: 2\n    1: 3", 4, "1 stands twice in this match"),
            ("var m = 1\nabc = match m", 2, "a match needs its cases under it"),
            ("var m = 1\nabc = match m\n    else: 2\n    1: 3", 4, "nothing comes after the else"),
            ("var m = 1\nabc = match m\n    1: 2\n    2: mony", 2, "nothing is called mony"),
            ("enum screen: start, shop\nabc = screen.shoop", 2, "the enum screen has no shoop (did you mean shop?)"),
            ("enum screen: start, start", 1, "start stands twice in this enum"),
            ("enum screen: start = 1.5", 1, "stands for a whole number"),
            ("screen = 3\nenum screen: start, shop", 2, "has the name of a definition (main.plot:1)"),
            ("screenShop = 3\nenum screen: start, shop", 2, "screenShop is defined twice"),
            ("table joker\n    cost odds\n    1 2\n    3", 4, "this row has 1 cells, but the table has 2 columns"),
            ("table joker\n    name cost\n    \"Egg\" 2\n    \"Egg\" 2", 3, "two rows are called"),
            ("table joker\n    cost name\n    2 \"Egg\"", 3, "a text names the row"),
            ("table joker\n    name cost\n    \"Egg\" 2\nabc = joker.\"Eg\"", 4, 'no row "Eg" (did you mean Egg?)'),
            ("record held: id, price\naction buy\n    held.add(id: 3)", 2, "needs a value for every list: price missing"),
            ("record held: id, price\naction buy\n    held.add(id: 3, prize: 2, price: 1)", 2, "has no prize (did you mean price?)"),
            ("record held: id, price\naction sell\n    held.id -> held.id[held.id > 3]", 2, "heldPrice of the same record held does not"),
            ("table held\n    cost\n    2\naction sell\n    held.keep(1)", 4, "held is not a record"),
            ("enum held: one, two\naction sell\n    held.one -> 2", 2, "a fixed number of an enum"),
            ("var a1 = 1\nwhen a1 > 0\n    y = x", 3, "a drawn equation or inequality can't stand in a when"),
            ("var a1 = 1\nwhen a1\n    p = (1, 2)\n        show: yes", 3, "a1 is not a yes/no value"),
            ("money = 4\nabc = if money then 2", 2, "money is not a yes/no value"),
            ("abc = if mony then 2", 1, "nothing is called mony"),
            ("var on = no\naction go\n    on -> 2", 2, "on is a yes/no value"),
            ("abc = 1 and 2 > 1", 1, "1 is not a yes/no value"),
            ("table = 1", 1, "'table' is a word of the language"), ("var a = 1\naction draw = a -> 2", 2, "'draw' is a word of the language"), ("num image = 2", 1, "'image' is a word of the language"),
            ("folder = 2", 1, "'folder' is a word of the language"), ("q = [k for k = [1...5] if k > 2]", 1, "a loop has no `if`: pick from the list, list[list > 2]"),
        ):
            with self.subTest(text=text):
                said = self.refused(text)
                self.assertIn(words, said)
                self.assertIn(f"main.plot:{line}:", said)

    def test_different_paths_may_write_the_same(self):
        self.built("var abc = 1\naction go\n    if abc == 1\n        abc -> 2\n    else\n        abc -> 3")


class Language(Folder):
    def test_options(self):
        one = self.built('p = (1, 2)\n    show: yes\n    color: red\n    label: "start"\n')
        self.assertEqual(one[0]["color"], "#c74440")
        self.assertTrue(one[0]["showLabel"])

    def test_hidden_functions(self):
        from hotplot.fragile import FRAGILE
        for n, (least, _, _) in FRAGILE.items():
            text = f"abc = {n}({', '.join('1' * least)})\n"
            e = self.built(text)[0]
            self.assertEqual(e["latex"], rf"a_{{bc}}=\operatorname{{{n}}}{L}{','.join('1' * least)}{R}")
        own = self.built("hypot(a, b) = a + b\nabc = hypot(3, 4)\n(hypot(1, 2), rtxsqpone(2))\n    pointSize: hypot(5, 6)")
        self.assertEqual(own[1]["latex"], rf"a_{{bc}}=h_{{ypot}}{L}3,4{R}")
        self.assertEqual(own[2]["latex"], rf"{L}h_{{ypot}}{L}1,2{R},\operatorname{{rtxsqpone}}{L}2{R}{R}")
        self.assertEqual(own[2]["pointSize"], rf"h_{{ypot}}{L}5,6{R}")

    def test_var_and_fcn_only_help_the_reader(self):
        short = "abc = 1\ntwice(k) = 2 * k\np = (abc, twice(abc))\n    show: yes\naction go\n    abc -> 2\n    p -> (1, 1)"
        long = short.replace("abc = 1", "var abc = 1").replace("twice(k) =", "fcn twice(k) =").replace("p = (", "var p = (")
        self.assertEqual(self.built(short), self.built(long))

    def test_names_stay_as_they_are(self):
        out = self.built("a = 1\nb = a\nAbc = 2\nabc = 3\naction go\n    a -> a + 1\naction c\n    go\nf(k) = k\ng(k, abcd) = k * abcd")
        self.assertEqual([e["latex"].split("=")[0] for e in out],
                         ["a", "b", "A_{bc}", "a_{bc}", "g_{o}", "c", rf"f{L}k{R}", rf"g{L}k_{{2}},a_{{bcd}}{R}"])

    def test_steps(self):
        one = self.built("f(k) =\n    half = k / 2\n    more = half + 1\n    half * more")
        two = self.built("f(k) = half * more with half = k / 2, more = k / 2 + 1")
        self.assertEqual(one, two)
        again = self.built("f(k) =\n    k2 = k + 1\n    k2 = k2 * 2\n    [k2 + n for n in [1...k2]]")
        self.assertEqual(again, self.built("f(k) = [k2 + n for n in [1...k2]] with k2 = (k + 1) * 2"))
        a = self.built("p =\n    a = 2\n    match a\n        1: (0, 0)\n        else: (a, 1)\n    color: red\n    label: \"hi\"")[0]
        self.assertEqual((a["color"], a["label"]), ("#c74440", "hi"))

    def test_a_line_goes_on(self):
        self.assertEqual(self.built("abc = 1 \\\n  + 2\nb = max(3, \\  # why\n4) \\\n* 5"), self.built("abc = 1 + 2\nb = max(3, 4) * 5"))
        text = 'p = (0, 0)\n    label: "one \\\n        two\\nthree"\n    color: red'
        self.assertEqual(self.built(text)[0]["label"], "one two\nthree")

    def test_products_without_a_sign(self):
        from hotplot.tidy import tidy
        short = "a = 2\nb = 2(random(), random()) - (1, 1)\nc = 2a\nd = -3a^2 + 2sin(a) / 3\nf = (a + 1)(a - 1)\ng = 2(a)(a)\nh = 4 * 2pi\nk = [2a for a2 in [1...3a]]\nm = if 2a > 3 then 2a else 3(a)\n"
        long = "a = 2\nb = 2 * (random(), random()) - (1, 1)\nc = 2 * a\nd = -3 * a^2 + 2 * sin(a) / 3\nf = (a + 1) * (a - 1)\ng = 2 * a * a\nh = 4 * 2 * pi\nk = [2 * a for a2 = [1...3 * a]]\n\nm =\n    if 2 * a > 3\n        then 2 * a\n    else\n        3 * a\n"
        self.assertEqual(self.built(short), self.built(long))
        self.assertEqual(tidy(short), long)

    def test_one_underscore(self):
        a = self.built('U_All = 1\nb = UAll + U_All\nf(n_1) = n_1\np = (U_All, 0)\n    label: "${U_All} ${UAll}"')
        self.assertEqual([e["latex"] for e in a[:3]], ["U_{All}=1", "b=U_{All}+U_{All}", rf"f{L}n_{{1}}{R}=n_{{1}}"])
        self.assertEqual(a[3]["label"], "${U_All} ${U_All}")

    def test_actions_without_the_word(self):
        head = "T = 1\nvar P = 0\nR = P -> 0\nU = T -> 2\n"
        whole = "action go\n    if abs(T - P) < 0.1\n        R\n    else\n        U\n        P -> P + 1"
        want = self.built(head + whole)
        for text in ("go = if abs(T - P) < 0.1 then R else U, P -> P + 1",
                     "go = \n        if abs(T-P) < 0.1\n            then R\n        else\n            U, P -> P + 1",
                     "go = \n        if abs(T-P) < 0.1\n            then R\n        else\n            U, \n            P -> P + 1",
                     "go = \n    if abs(T-P) < 0.1\n        then R\n        else\n            U,\n            P -> P + 1",
                     "go = \n    if abs(T-P) < 0.1\n        then R\n        else U\n            P -> P + 1",
                     "go =\n    if abs(T-P) < 0.1\n        R\n    else\n        U\n        P -> P + 1",
                     "go =\n    if abs(T-P) < 0.1 then R\n    else\n        U\n        P -> P + 1",
                     "go =\n    if abs(T-P) < 0.1 then R\n    else U, P -> P + 1",
                     "action go\n    if abs(T-P) < 0.1 then R\n    else U\n        P -> P + 1"):
            self.assertEqual(self.built(head + text), want, text)
        two = self.built(head + "action go\n    R\n    T -> 3")
        for text in ("go = R, T -> 3", "go =\n    R,\n    T -> 3", "go =\n    R\n    T -> 3", "go = R\n    T -> 3", "action go\n    R, T -> 3"):
            self.assertEqual(self.built(head + text), two, text)
        same = self.built(head + "action go\n    R\naction both\n    go\n    U")
        self.assertEqual(self.built(head + "go = R\nboth = go, U"), same)
        self.assertEqual(self.built(head + "both =\n    go\n    U\ngo = R")[-1:], same[-2:-1])
        self.assertEqual(self.built("p = (0, 0)\n    click: a -> 1, b -> 2\na = 0\nb = 0"),
                         self.built("p = (0, 0)\n    click:\n        a -> 1\n        b -> 2\na = 0\nb = 0"))
        self.assertEqual(len(self.built("p =\n    (0, 0)\n    click: a -> 1\na = 0")), 2)

    def test_folder_options(self):
        a, _, b, _ = self.built('folder "a"\n    open: no\n    showInFront: no\n    hideFromStudents: no\n    b = 1\n'
                                'folder "c"\n    open: yes\n    showInFront: yes\n    hideFromStudents: yes\n    d = 1')
        self.assertEqual({k: v for k, v in a.items() if k != "id"}, {"type": "folder", "title": "a", "collapsed": True})
        self.assertEqual({k: v for k, v in b.items() if k != "id"}, {"type": "folder", "title": "c", "inFrontOfEverything": True, "secret": True})

    def test_tidy(self):
        from hotplot.tidy import tidy
        mess = ('# top\nvar j = if mod(b,2) == 1 \n    then 2\n    else \n        if mod (b,3) == 1 \n        then 8 \n    else 4\n\n\n'
                'b=-3+ 4*( -2 )^2 # why\nfolder "a"\n  # in it\n  k = [1 .. 3]\n  p=(1,k [2])\n    color:red\n\nlong = max(1,\n   2)\ntable t\n    a   b\n    1   2\n')
        self.assertEqual(tidy(mess), '# top\nvar j =\n    if mod(b, 2) == 1\n        then 2\n    else if mod(b, 3) == 1\n        then 8\n    else\n        4\n\n'
                         'b = -3 + 4 * (-2)^2  # why\n\nfolder "a"\n    # in it\n    k = [1...3]\n\n    p = (1, k[2])\n        color: red\n\nlong = max(1,\n   2)\n\ntable t\n    a   b\n    1   2\n')
        self.assertEqual(tidy(tidy(mess)), tidy(mess))

    def test_tidy_leaves_notes_and_names(self):
        from hotplot.tidy import tidy
        for text in ('folder "a"\n    b = 1\n\n    quote\n        "one\n        two"\n', "enum phase\n    draw\n    play\n", "a = [1...5]\n"):
            self.assertEqual(tidy(text), text)
        self.assertEqual(tidy("a = [1..5]\n"), "a = [1...5]\n")

    def test_draw_becomes_show(self):
        from hotplot.tidy import tidy
        old = 'draw var p = (1, 2)\n    color: red\ndraw q = (3, 4)  # why\n\n# next\ndraw y = x\ndraw "bar": (1, 1)\ndraw t1 = (0, 0)\n    hidden: yes\n    label: "hi"\n'
        new = 'var p = (1, 2)\n    show: yes\n    color: red\n\nq = (3, 4)  # why\n    show: yes\n\n# next\ny = x\n"bar": (1, 1)\n\nt1 = (0, 0)\n    label: "hi"\n'
        self.assertEqual(tidy(old), new)
        self.assertEqual(self.built(old), self.built(new))
        p, label, off = self.built('p = (1, 2)\n    show: yes\nq = (1, 2)\n    label: "hi"\n(3, 4)\n    show: no')
        self.assertEqual([p.get("hidden"), label.get("hidden"), label.get("showLabel"), off.get("hidden")], [None, True, True, True])

    def test_sum(self):
        from hotplot.tidy import tidy
        block = "{0} = {1}\n    lower: k = 1\n    upper: 10\n    of: k^2\n"
        for word, sign in (("sum", r"\sum_{k=1}^{10}"), ("product", r"\prod_{k=1}^{10}"), ("integral", r"\int_{1}^{10}")):
            a = self.built(block.format("abc", word))
            self.assertEqual(a[0]["latex"], "abc"[0] + "_{bc}=" + sign + r"\left(k^{2}\right)" + "dk" * (word == "integral"))
            self.assertEqual(a, self.built(f"abc = {word}(k = 1, 10, k^2)"))
            self.assertEqual(tidy(block.format("abc", word)), block.format("abc", word))
        self.assertEqual(self.built("f(m) =\n    sum\n        lower: k = 1\n        upper: m\n        of: k\n            for m2 = [1...3]"),
                         self.built("f(m) = sum(k = 1, m, k for m2 in [1..3])"))
        self.assertEqual(self.built("f(m) =\n    s = sum\n        lower: k = 1\n        upper: m\n        of: k\n    s / 2"),
                         self.built("f(m) = s / 2 with s = sum(k = 1, m, k)"))
        self.assertIn("needs a line `upper: 10`", self.refused("abc = sum\n    lower: k = 1"))

    def test_a_label_takes_names(self):
        text = "num coins = 4\n\npoint p = (1, 2)\n    show: yes\n    label: \"%s\"\n"
        def notes(label):
            return [n for n in compile_project(project(self.dir, main_plot=text % label))[3].notes if "in a label" in str(n)]
        for fine in ("${coins}", "${c_oins} ${m} ${m_up}", "no name", "$5"):
            self.assertEqual(notes(fine), [], fine)
        for bad in ("p.x", "coins + 1", "nope"):
            self.assertEqual(notes("${%s}" % bad), ["main.plot:3: ${%s} in a label takes the name of a number: this is shown as it is written" % bad])

    def test_a_screen_reader_says_the_click_description(self):
        text = "var coins = 4\n\npoint p = (1, 2)\n    show: yes\n    click: coins -> 1\n    %s: \"buys\"\n"
        said = lambda word: [n for n in compile_project(project(self.dir, main_plot=text % word))[3].notes if "screen reader" in str(n)]
        self.assertEqual(len(said("description")), 1)
        self.assertEqual(said("clickDescription"), [])

    def test_a_text_by_itself_is_a_note(self):
        from hotplot.tidy import tidy
        text = '"this is a quote"\nfolder "a"\n    "one\\ntwo"\n    b = 1\n    "three \\\n        four"\n"bar": (1, 1)\n'
        a = self.built(text)
        self.assertEqual([e.get("text") for e in a if e["type"] == "text"], ["this is a quote", "one\ntwo", "three four"])
        self.assertEqual([e.get("folderId") is not None for e in a if e["type"] == "text"], [False, True, True])
        self.assertEqual(len(a), 6)
        now = 'quote "this is a quote"\n\nfolder "a"\n    quote\n        "one\n        two"\n    b = 1\n    quote "three four"\n\n"bar": (1, 1)\n'
        self.assertEqual(tidy(text), now)
        self.assertEqual(self.built(now), a)
        self.assertEqual(self.built('"hi"'), self.built("## hi"))
        self.assertEqual(self.built('"hi"'), self.built('quote "hi"'))
        self.assertIn("nothing can stand indented under a note", self.refused('## hi\n    a = 1'))
        self.assertIn("nothing can stand indented under a quote", self.refused('quote "hi"\n    a = 1'))

    def test_a_text_over_several_lines(self):
        from hotplot.syntax import read, write
        from hotplot.tidy import tidy
        texts = lambda s: [e["text"] for e in self.built(s) if e["type"] == "text"]  # noqa: E731
        self.assertEqual(texts('quote\n    "START\n    end"\nquote "one\n    two\n      further\n\n    # no comment, a -> b"\n'), ["START\nend", "one\ntwo\n  further\n\n# no comment, a -> b"])
        p = 'p = (1, 0)\n    label: "first\n        second"\n    color: red\n'
        self.assertEqual(self.built(p)[0]["label"], "first\nsecond")
        self.assertEqual(tidy(p), p)
        self.assertEqual(tidy('p = (1, 0)\n    label: "first\\nsecond"\n    color: red\n'), p)
        self.assertEqual(tidy('p = (1, 0)\n    label: "first\\n\\\n   second"\n    color: red\n'), p)
        self.assertEqual(tidy("a = 1 + \\\n  2\n"), "a = 1 + 2\n")
        self.assertEqual(tidy('folder "f"\n  quote\n      "x\n      a -> b\n\n\n        y"\n  a = 1\n'), 'folder "f"\n    quote\n        "x\n        a -> b\n\n\n          y"\n    a = 1\n')
        for s in ("a", "a\nb", "a\n  b\n\n\nc\n", "\n", 'a\\nb "q" \\', "a \n b ", "  x\n   \n#z", "${a}\n->"):
            for told, got in (([{"kind": "note", "text": s}], lambda d: d), ([{"kind": "folder", "name": "f", "fields": {}, "items": [{"kind": "note", "text": s}]}], lambda d: d["items"][0])):
                self.assertEqual(got(read(write(told))[0])["text"], s)
        for text, line in (('p = (1, 0)\n    label: "no end\n    color: red\n', 2), ('quote "no end\na = 1\n', 1), ('a = 1\nquote\n    "no end\nb = 2\n', 3)):
            self.assertIn(f'main.plot:{line}: this text has no closing "', self.refused(text))
        self.assertIn("write the text in quotes", self.refused("quote\n    hello\n"))
        self.assertIn("a quote can't stand inside an action", self.refused('a = 1\ngo =\n    quote "x"\n    a -> 2\n'))
        self.built("quote = 3\nb = quote")                    # still a name, too

    def test_strict_wants_a_quote(self):
        from hotplot.tidy import types_into
        old = '## why\\n\n## so\nnum a = 1\n"alone"\npoint p = (a, \\\n    1)\n    show: yes\n    label: "x\\ny"\n# seen by nobody\n'
        b = compile_project(project(self.dir, main_plot=old))[3]
        self.assertEqual([m.split(": ", 1)[0] for m in b.missing_types()], [f"main.plot:{n}" for n in (1, 2, 4, 5, 8, 9)])
        folder = b.project.folder
        types_into(folder)
        left = compile_project(b.project.__class__(folder))[3].missing_types()
        self.assertEqual([m.split(": ")[1] for m in left], ["nobody sees a comment in Desmos"])

    def test_folder_without_the_word(self):
        from hotplot.tidy import tidy
        same = lambda a, b: self.assertEqual(self.built(a), self.built(b))
        body = "    b = 1\n    c = if b == 1\n            then 3\n        else 5\n"
        same("a\n" + body, 'folder "a"\n' + body)
        same("Two words\n    open: no\n    b = 1", 'folder "Two words"\n    open: no\n    b = 1')
        same('"Weights & Neurons"\n    b = 1', 'folder "Weights & Neurons"\n    b = 1')
        same('a\n    "only a note"', 'folder "a"\n    "only a note"')
        same("total\n    a = 1", 'folder "total"\n    a = 1')
        self.assertEqual(tidy("a\n    b=1\n"), "a\n    b = 1\n")
        a = self.built("p = (1, 2)\np\n    color: red")          # only options under it: it is shown, as before
        self.assertEqual([e["type"] for e in a], ["expression", "expression"])

    def test_ticker(self):
        from hotplot.playground import compile_text
        from hotplot.tidy import tidy
        t = lambda under: compile_text(f"a = 0\nm = 5\n{under}")["graph"]["expressions"]["ticker"]
        for text, step in (("period: 20", "20"), ("period: 20 ms", "20"), ("period: 0.5 s", "500"), ("period: 2 * m", "2m"), ("minStep: 20", "20")):
            self.assertEqual(t(f"ticker\n    {text}\n    a -> a + dt")["minStepLatex"], step)
        self.assertEqual(t("ticker\n    a -> 1"), t("every tick\n    a -> 1"))
        self.assertEqual(tidy("every tick\n    minStep: 0.5\n    a -> 1\n"), "ticker\n    period: 0.5\n    a -> 1\n")
        self.assertEqual([e["latex"] for e in self.built("ticker = 3")], ["t_{icker}=3"])

    def test_choices_are_written_out(self):
        from hotplot.tidy import tidy
        out = "a =\n    if b == 1\n        then 3\n    else if b == 2\n        then 4\n    else\n        5\n"
        for text in ("a = if b==1 then 3 else if b==2 then 4 else 5\n", "a = if b == 1 then 3\n    else if b == 2 then 4\n    else 5\n", out):
            self.assertEqual(tidy(text), out)
        steps = "f(x) =\n    h = x + 1\n    if h > 1\n        then 3\n    else\n        h\n"
        self.assertEqual(tidy("f(x) =\n    h = x + 1\n    if h > 1 then 3 else h\n"), steps)
        self.assertEqual(self.built(steps), self.built("f(x) = if h > 1 then 3 else h with h = x + 1"))
        for text in ("a = 3 * (if b == 1 then 2 else 4)\n", "p = (1, 1)\n    color: if b == 1 then red else blue\n",
                     "action go\n    if b == 1\n        b -> 2\n        c -> 1\n    else\n        b -> 3\n"):
            self.assertEqual(tidy(text), text)

    def test_types_in_front(self):
        from hotplot.tidy import tell_types, tidy
        bare = "T = (1, 2)\nw = [1, 2]\nsize = 3\nvar b = size / 2\nf(x) = 2 * x\npile = []\ngo = b -> 1\nc = rgb(1, 2, 3)\nm = max(1, w)\nis1 = w == 1\n"
        said = "point T = (1, 2)\nlist w = [1, 2]\nnum size = 3\nvar b = size / 2\nfcn f(x) = 2 * x\nlist pile = []\naction go = b -> 1\ncolor c = rgb(1, 2, 3)\n" \
               "list m = max(1, w)\nlist is1 = w == 1\n"
        self.assertEqual(tell_types(bare, True), said)
        self.assertEqual(tell_types(said, False), bare)
        self.assertEqual(tidy(said), said)
        self.assertEqual(self.built(bare), self.built(said))
        for text, says in (("point a = 3", "write num"), ("num a = [1, 2]", "write list"), ("action a = 3", "write num"), ("num f(q) = q", "write fcn")):
            with self.assertRaises(SystemExit) as e:
                self.built(text)
            self.assertIn(says, str(e.exception))
        self.built("number = 3\npoint = (number, 1)")          # they are still names, too

    def test_strict(self):
        bare = "a = 1\nT = (1, 2)\nf(x) = 2 * x\ngo = a -> 2\nvar b = 3\nnum c = 4\naction stop\n    a -> 1\nenum mode\n    on\n    off\ny = x\n"
        b = compile_project(project(self.dir, main_plot=bare))[3]
        self.assertEqual([m.split("write ")[1] for m in b.missing_types()], ["var a", "point T", "fcn f", "action go"])
        from hotplot.tidy import tell_types
        self.assertEqual(compile_project(project(self.dir, main_plot=tell_types(bare, True)))[3].missing_types(), [])

    def test_types_as_they_were_called(self):
        """number, numbers, points ... are read, tidy writes num and list, and check --strict asks for them"""
        from pathlib import Path
        from hotplot.tidy import tidy, types_into
        old = 'number a = 1\nnumbers b = [1, 2]\n\nfolder "f"\n    points p = [(1, 2)]\n        show: yes\n\n    colors c = [red]\n    shapes s = [polygon((0, 0), (1, 0), (1, 1))]\n\nnumber(q) = q\npoints2 = number(3)\n'
        new = old.replace("number a", "num a").replace("numbers b", "list b").replace("points p", "list p").replace("colors c", "list c").replace("shapes s", "list s")
        self.assertEqual(tidy(old), new)
        self.assertEqual(self.built(old), self.built(new))
        b = compile_project(project(self.dir, main_plot=old))[3]
        self.assertEqual([m.split(": ", 1)[1] for m in b.missing_types()][:5], ["write num, not number", "write list, not numbers", "write list, not points", "write list, not colors", "write list, not shapes"])
        folder = project(self.dir, main_plot='include "b.plot"\n').folder
        Path(folder, "b.plot").write_text(old, "utf-8")
        types_into(folder)
        self.assertEqual(Path(folder, "b.plot").read_text("utf-8"), new.replace("number(q)", "fcn number(q)").replace("points2", "num points2"))

    def test_types_into_a_project(self):
        from pathlib import Path
        from hotplot.tidy import types_into
        folder = project(self.dir, main_plot='include "b.plot"\nT = (1, k)  # why\nvar open1 = no\n').folder
        Path(folder, "b.plot").write_text("folder \"b\"\n    k = 3\n    g(x) = x\n", "utf-8")
        types_into(folder)
        self.assertEqual(Path(folder, "main.plot").read_text("utf-8"), 'include "b.plot"\npoint T = (1, k)  # why\nvar open1 = no\n')
        self.assertEqual(Path(folder, "b.plot").read_text("utf-8"), "folder \"b\"\n    num k = 3\n    fcn g(x) = x\n")

    def test_tidy_gives_air(self):
        from hotplot.tidy import tidy
        self.assertEqual(tidy("a = 1\nb = 2\np = (1, 2)\n    color: red\n\n\n\nc = 3\n\"why\"\ngo = a -> 1, b -> 2\n"),
                         "a = 1\nb = 2\n\np = (1, 2)\n    color: red\n\nc = 3\n\nquote \"why\"\ngo =\n    a -> 1,\n    b -> 2\n")
        long = "q = [" + ", ".join(["123456"] * 40) + "]\n"
        self.assertTrue(all(len(r) <= 100 for r in tidy(long).split("\n")))
        self.assertEqual(tidy(tidy(long)), tidy(long))
        rows = "abc = max(1,\n    -2 + 3)\nbcd = 1\n    - 2\n"
        self.assertEqual(tidy(rows).replace("\n\n", "\n"), rows)

    def test_one_value_or_a_list(self):
        from hotplot.functions import about
        start = "list a = [1, 2]\nlist b = [3, 4]\nlist z = [(1, 2), (3, 4)]\n"
        both = lambda word, value: start + f"{word} q = {value}"  # noqa: E731
        plots = ("polygon", "rgb", "hsv", "okhsv", "oklab", "oklch", "stats", "tone", "histogram", "dotplot", "boxplot")
        cases = [("matrix" if ";" in c["value"] and not c["value"].startswith("[[") else "list" if c["value"].startswith("[") else "point" if c["value"].startswith("(") else "num", c["example"])
                 for n, c in about().items() if c.get("example") and n not in plots]
        cases += [("num", v) for v in ("random(a)", "a.random", "gcd(a)", "quantile(a, 0.5)", "corr(a, b)", "random()", "length(z)")]
        cases += [("list", v) for v in ("random(a, 1)", "random(3)", "quantile(a, [0.1, 0.9])", "gcd(a, 2)", "max(a, 2)")] + [("point", "random(z)"), ("list", "random(z, 2)")]
        for word, value in cases:
            with self.subTest(value=value):
                self.built(both(word, value))
                wrong = {"num": "list", "list": "num", "point": "list", "matrix": "list"}[word]
                self.assertIn(f"write {word}", self.refused(both(wrong, value)))

    def test_functions_of_the_geometry_tool(self):
        from hotplot.build import compile_project
        notes = compile_project(project(self.dir, main_plot='shape c = circle((0, 0), 2)\n"s": rotate(polygon((0, 0), (1, 0), (0, 1)), (0, 0), 1)\nnum d = abs(distance((0, 0), (1, 1)))\n'))[3].notes
        self.assertEqual(notes, ["main.plot:1: circle works only in Desmos's geometry tool, the graphing calculator refuses it: write (x - 1)^2 + (y - 2)^2 = 9",
                                 "main.plot:2: rotate works only in Desmos's geometry tool, the graphing calculator refuses it"])

    def test_every_function_is_explained(self):
        from hotplot.functions import about
        from hotplot.syntax import BUILTINS, YIELDS
        cards = about()
        self.assertEqual(sorted((BUILTINS | YIELDS) - set(cards)), [])
        for name, card in cards.items():
            if card.get("example"):
                with self.subTest(name=name):
                    self.built(card["example"] if name in ("stats", "tone", "histogram", "dotplot", "boxplot") else "a = " + card["example"])

    def test_names_used_again(self):
        """a parameter or loop may be called like a definition: inside it means its own"""
        self.assertEqual([e["latex"] for e in self.built("n(k) = k\nn2 = n(1)\nf(n) = 2 * n\ng = [n for n in [1...3]]")],
                         [r"n\left(k\right)=k", r"n_{2}=n\left(1\right)", r"f\left(n_{3}\right)=2n_{3}", r"g=\left[n_{32}\operatorname{for}n_{32}=\left[1...3\right]\right]"])
        a = self.built("f(m) =\n    back = sum\n        lower: k = 1\n        upper: m\n        of: k * a\n    for a = [1...3]\n    2 * back")
        self.assertEqual(a, self.built("f(m) = 2 * back with back = sum(k = 1, m, k * a for a in [1...3])"))
        self.assertIn(r"\left(k\cdot a\right)\operatorname{for}a=", a[0]["latex"])

    def test_names_of_a_condition(self):
        want = r"k_{ept}=\left(\left\{a=b:1,0\right\}\operatorname{with}a=1\right)\operatorname{for}b=\left[2,3,1\right]"
        for text in ("kept = if a = b with a = 1 for b = [2, 3, 1] then 1 else 0", "kept = if a == b with a = 1 for b in [2, 3, 1] \n        then 1\n    else 0",
                     "kept =\n    if a = b with a = 1 for b = [2, 3, 1] \n            then 1\n        else 0"):
            self.assertEqual(self.built(text)[0]["latex"], want)
        self.assertEqual(self.built("if a = b with a = 1 for b = [2, 3, 1] \n        then 1\n    else 0")[0]["latex"], want.split("=", 1)[1])
        self.assertEqual(self.built("O(q) =\n    q[i] * j\n    for\n        i = [1...3],\n        j = [1...2]"), self.built("O(q) = q[i] * j for i in [1..3], j in [1..2]"))

    def test_greek(self):
        from hotplot.tidy import tidy
        a = self.built('Scale = 2\n\\phi(n) = n / 2\nb = Scale  \\phi(3) + φmax \\cdot \\pi\nφ_max = 4\nq = (φmax, 0)\n    label: "${φmax} is φ"')
        self.assertEqual([e["latex"] for e in a[1:4]], [r"\phi\left(n\right)=\frac{n}{2}", r"b=S_{cale}\cdot \phi\left(3\right)+\phi_{max}\cdot\pi ", r"\phi_{max}=4"])
        self.assertEqual(a[4]["label"], r"${\phi_max} is φ")
        self.assertEqual(tidy("a = 1\nb = a \\sin(a) + \\pi\n"), "a = 1\nb = a * sin(a) + pi\n")
        self.assertEqual(self.built("k = 3\nb = k(k + 1)^2"), self.built("k = 3\nb = k * (k + 1)^2"))
        self.assertEqual(self.built("k = 3\nb = (k(k + 1))^2"), self.built("k = 3\nb = (k * (k + 1))^2"))
        self.assertEqual(self.built("k = 3\nb = 1 / (k(k + 1))"), self.built("k = 3\nb = 1 / (k * (k + 1))"))
        self.assertEqual(self.built("b = 2^3^2"), self.built("b = 2^(3^2)"))
        self.assertEqual(self.built("b = 2^-1^2"), self.built("b = 2^(-(1^2))"))
        self.assertNotEqual(self.built("b = 2^3^2"), self.built("b = (2^3)^2"))
        for wait, ms in (("m ms", "m"), ("m", "m"), ("0.5 s", "500"), ("20 ms", "20")):
            made = compile_project(project(self.dir, main_plot=f"var m = 20\nticker\n    period: {wait}\n    m -> m + 1\n"))[1]()
            self.assertEqual(made["expressions"]["ticker"]["minStepLatex"], ms)

    def test_what_is_shown(self):
        a, b, c = self.built("f(x) = x^2\ng(x) = x^2\n    show: yes\ny = x^2")
        self.assertTrue(a["hidden"])
        self.assertNotIn("hidden", b)
        self.assertEqual(c["latex"], "y=x^{2}")

    def test_locals_get_names_of_their_own(self):
        a, b, _ = self.built("one(slot) = slot + 1\ntwo(slot) = slot + 2\nslot3 = 1")
        self.assertEqual(a["latex"], rf"o_{{ne}}{L}s_{{lot}}{R}=s_{{lot}}+1")
        self.assertEqual(b["latex"], rf"t_{{wo}}{L}s_{{lot2}}{R}=s_{{lot2}}+2")

    def test_names_in_an_action(self):
        e = self.built("var abc = 1\naction go\n    half = abc / 2\n    rest = half + 1\n    abc -> rest")[1]
        self.assertEqual(e["latex"], r"g_{o}=a_{bc}\to r_{est}\operatorname{with}r_{est}=\frac{a_{bc}}{2}+1")

    def test_only_curves_show_by_themselves(self):
        out = self.built("circleArea(r) = pi * r^2\nprice = 5\ny = x^2\n    color: blue\ntarget = (3, 4)\n    show: yes\nplace = (1, 2)\naction buy\n    price -> 6")
        self.assertEqual([e.get("latex") for e in out if "hidden" not in e and e["type"] == "expression" and "to" not in e["latex"]],
                         ["y=x^{2}", rf"t_{{arget}}={L}3,4{R}"])

    def test_pictures(self):
        text = 'image "a"\n    picture: "%s"\n    center: (0, 0)\n    width: 1\n    height: 1'
        self.assertIn("no such file", self.refused(text % "art/none.png"))
        Path(self.dir, "a.png").write_bytes(b"123")
        self.assertEqual(self.built(text % "a.png")[0]["image_url"], "data:image/png;base64,MTIz")
        self.assertEqual(self.built(text % "https://example.org/a.png")[0]["image_url"], "https://example.org/a.png")

    def test_explain(self):
        p = project(self.dir, main_plot="price = 5\ncheap = if price < 3 then 1 else 0")
        self.assertIn(r"c_{heap}=\left\{p_{rice}<3:1,0\right\}", explain(p, "cheap"))
        with self.assertRaises(SystemExit) as e:
            explain(p, "chep")
        self.assertIn("cheap", str(e.exception))


class RoundTrip(Folder):
    def prove(self, graph, names=None):
        """import -> build gives the graph back; and the source alone, without the old spellings, says the same"""
        path, folder = os.path.join(self.dir, "in.json"), os.path.join(self.dir, "p")
        if names:                                             # the same place, so that its relative paths hold
            folder = tempfile.mkdtemp(dir=os.path.dirname(os.path.abspath(names)))
            self.addCleanup(shutil.rmtree, folder)
            for f in ("project.json", "names.txt", Project(names).set["hooks"]):
                if f and os.path.exists(os.path.join(names, f)):
                    shutil.copy(os.path.join(names, f), folder)
        save(graph, path)
        quiet(take_over, path, folder)                        # stops by itself when anything differs
        p = Project(folder)
        self.assertEqual(differences(compile_project(p)[1](True), graph), [])
        if not names:
            self.assertEqual(differences(compile_project(p)[1](), graph), [])
        memory = {**p.memory(), "spelling": {}}
        prefix = p.set["formulaNotes"]
        plain = compile_project(p, memory)[1](True)
        self.assertEqual(differences(normal_state(plain, prefix), normal_state(graph, prefix)), [])
        return folder

    def test_example(self):
        out = os.path.join(self.dir, "out")
        quiet(build, Project(os.path.join(HERE, "plugin", "skills", "hotplot", "examples", "catch-the-star")), out)
        self.prove(load(os.path.join(out, "graph.txt")))

    def test_odd_items(self):
        e = lambda i, **k: {"type": "expression", "id": str(i), "color": "#123456", **k}  # noqa: E731
        items = [
            e(1, latex=r"y=x^{2}\left\{x>0\right\}"), e(2), e(3, latex=r"\alpha=3"), e(4, latex=r"\sum_{n=1}^{N}n"), e(5, latex="N=4", slider={"min": "1", "hardMin": True, "isPlaying": True}),
            {"type": "folder", "id": "6", "title": "", "collapsed": False},
            e(7, folderId="6", latex=r"B_{ad}=N_{one}+1", hidden=True), e(8, folderId="6", latex="N=5"),
            {"type": "table", "id": "9", "folderId": "6", "columns": [
                {"id": "10", "color": "#000000", "latex": "x_{1}", "values": ["1", "N", ""]}, {"id": "11", "color": "#000000", "latex": "y_{1}", "values": ["2", "3", ""]}]},
            {"type": "folder", "id": "12", "title": "Same", "collapsed": True}, {"type": "folder", "id": "13", "title": "Same", "hidden": True},
            {"type": "text", "id": "14", "folderId": "13", "text": "a note, N_{one} and $5\n\n  two  spaces \\"},
            {"type": "text", "id": "15", "text": "secret", "secret": True}, {"type": "text", "id": "16", "text": ""},
            e(17, latex=r"y_{1}\sim mx_{1}+b", residualVariable="e_{1}"), e(18, latex=r"P=\left(N,2\right)", showLabel=True, label="${N} and ${x_1}", labelSize="2", hidden=True),
            e(19, latex=r"f\left(x\right)=x", parametricDomain={"min": "0", "max": "N"}), e(20, latex=r"N\to N+1"),
            e(21, latex=r"\left(1,1\right)", clickableInfo={"enabled": False, "description": "x", "latex": r"N\to 1"}),
            {"type": "image", "id": "22", "image_url": "https://example.org/a.png", "name": "a.png", "center": r"\left(0,0\right)", "width": "N", "height": "1", "draggable": True},
        ]
        g = self.graph(items, {"handlerLatex": r"N\to N+1", "minStepLatex": "50", "playing": False})
        folder = self.prove(g)
        text = "".join(Path(os.path.join(folder, f)).read_text("utf-8") for f in os.listdir(folder) if f.endswith(".plot"))
        for s in ("y = x^2 * ", "period: 50", "raw ", 'label: "${N} and ${x1}"'):
            self.assertIn(s, text)

    def test_changed_source(self):
        """an edit changes what it says and nothing else; new things stand behind what they follow"""
        e = lambda i, latex: {"type": "expression", "id": str(i), "color": "#123456", "latex": latex, "hidden": True}  # noqa: E731
        folder = self.prove(self.graph([e(1, r"A_{bc}=2\cdot 3"), e(2, r"B_{cd}=A_{bc}\cdot 2 ")]))
        path = os.path.join(folder, "main.plot")
        text = Path(path).read_text("utf-8").replace("abc = 2 * 3", "abc = 2 * 4\nnew = abc")
        Path(path).write_text(text, "utf-8")
        out = compile_project(Project(folder))[1]()["expressions"]["list"]
        self.assertEqual([x["latex"] for x in out], [r"A_{bc}=2\cdot 4", "n_{ew}=A_{bc}", r"B_{cd}=A_{bc}\cdot 2 "])

    def test_given_graphs(self):
        for path in filter(None, os.environ.get("HOTPLOT_GRAPHS", "").split(";")):
            with self.subTest(path=path):
                self.prove(load(path), os.environ.get("HOTPLOT_PROJECT"))


if __name__ == "__main__":
    unittest.main()
