"""part, sequence, in, clamp, loops with = and functions that call themselves."""
import os
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_hotplot import Folder, compile_project, project  # noqa: E402

from hotplot import syntax  # noqa: E402
from hotplot.build import explain  # noqa: E402
from hotplot.playground import compile_text  # noqa: E402
from hotplot.tidy import tell_types, tidy  # noqa: E402

BUTTON = """part button(text, place, does, paint = blue, seen = yes)
    point spot = place
        show: seen
        label: text
        color: paint
        click: does
"""


class Made(Folder):
    def lines(self, text):
        """{name or latex: item} of the graph"""
        g = compile_project(project(self.dir, main_plot=text))[1]()
        self.ticker = g["expressions"].get("ticker")
        return [{k: v for k, v in e.items() if k != "id" and k != "folderId"} for e in g["expressions"]["list"]]

    def same(self, short, long):
        """two programs that make the same graph"""
        a, was = self.lines(short), None
        was = self.ticker
        self.assertEqual(a, self.lines(long))
        self.assertEqual(was, self.ticker)


class Parts(Made):
    def test_it_is_what_stands_in_it(self):
        self.same(BUTTON + 'var money = 1\npart sell = button("Sell ${money}", (0, 1), money -> 2)\npart buy = button("Buy", does: go, place: (1, 1), paint: "#123456", seen: no)\naction go = money -> 3\n',
                  'var money = 1\npoint sellSpot = (0, 1)\n    show: yes\n    label: "Sell ${money}"\n    color: blue\n    click: money -> 2\n'
                  'point buySpot = (1, 1)\n    label: "Buy"\n    color: "#123456"\n    click: go\naction go = money -> 3\n')

    def test_given_names(self):
        """parameters that are written to, called, used as tables and records"""
        self.same("part p(target, f, t, r)\n    action go = target -> f(2) + t.cost[1] + t.\"b\"\n    action more = r.add(id: 1, n: 2)\n    num s = f'(1)\n"
                  "var a = 1\nfcn g(x2) = x2^2\ntable shop\n    name cost\n    \"a\" 1\n    \"b\" 2\nrecord held: id, n\npart q = p(a, g, shop, held)\n",
                  "var a = 1\nfcn g(x2) = x2^2\ntable shop\n    name cost\n    \"a\" 1\n    \"b\" 2\nrecord held: id, n\n"
                  "action qGo = a -> g(2) + shop.cost[1] + shop.\"b\"\naction qMore = held.add(id: 1, n: 2)\nnum qS = g'(1)\n")

    def test_names_never_mix(self):
        """a loop, a step, a function's own name or a definition in the part that is called like something in a given value"""
        self.same("num k = 5\nnum size = 7\npart p(v)\n    list a = [k * v for k = [1...3]]\n    num b =\n        k = 2\n        k + v\n    fcn c(k) = k + v\n    num size = 1\n    num d = size + v\n"
                  "part q = p(k + size)\n",
                  "num k = 5\nnum size = 7\nlist qA = [k2 * (k + size) for k2 = [1...3]]\nnum qB =\n    k2 = 2\n    k2 + (k + size)\n"
                  "fcn qC(k2) = k2 + (k + size)\nnum qSize = 1\nnum qD = qSize + (k + size)\n")

    def test_a_value_in_front_of_brackets(self):
        """v(a + 1)^2 is v * (a + 1)^2 and (v(a + 1))^2 is the square of the product, whatever v stands for"""
        for v in ("size", "2", "size + 1"):
            for a, b in ((f"v(a + 1)^2", f"({v}) * (a + 1)^2"), (f"(v(a + 1))^2", f"(({v}) * (a + 1))^2"), (f"1 / (v(a + 1))", f"1 / (({v}) * (a + 1))")):
                self.same(f"num size = 2\nnum a = 3\npart p(v)\n    num b = {a}\npart q = p({v})\n", f"num size = 2\nnum a = 3\nnum qB = {b}\n")

    def test_brackets_stay(self):
        self.same("part p(v)\n    num a = 2 * v\n    num b = v^2\npart q = p(1 + 2)\n", "num qA = 2 * (1 + 2)\nnum qB = (1 + 2)^2\n")

    def test_parts_in_parts(self):
        text = ("part dot(at)\n    point spot = at\n        show: yes\npart pair(at, gap = 1, far = gap * 2)\n    part left = dot(at)\n    part right = dot(at + (far, 0))\n"
                "    num wide = right.spot.x - left.spot.x\npart one = pair((0, 0))\nnum w = one.wide + one.right.spot.x\n")
        self.same(text, "point oneLeftSpot = (0, 0)\n    show: yes\npoint oneRightSpot = (0, 0) + (1 * 2, 0)\n    show: yes\n"
                        "num oneWide = oneRightSpot.x - oneLeftSpot.x\nnum w = oneWide + oneRightSpot.x\n")

    def test_everything_may_stand_in_it(self):
        self.same("part p(title, on)\n    Inner\n        enum screen: a, b\n        record held: id\n        num n = screen.b\n        action more = held.add(id: n)\n"
                  "        when on == screen.a\n            point P = (1, 2)\n                show: yes\n            \"the ${n} of ${title}\": polygon((0, 0), (1, 0), (0, 1))\n"
                  "var now = 1\npart q = p(\"x\", now)\nnum z = q.screen.b\naction clear = q.held.keep(q.held.id != 2)\n",
                  "var now = 1\nInner\n    enum qScreen: a, b\n    record qHeld: id\n    num qN = qScreen.b\n    action qMore = qHeld.add(id: qN)\n"
                  "    when now == qScreen.a\n        point qP = (1, 2)\n            show: yes\n        \"the ${qN} of x\": polygon((0, 0), (1, 0), (0, 1))\n"
                  "num z = qScreen.b\naction clear = qHeld.keep(qHeld.id != 2)\n")

    def test_functions_and_actions_of_a_use(self):
        self.same("var a = 1\npart p(v)\n    fcn grow(n) = n * v\n    action go = a -> v\n    action put(n) = a -> n\npart q = p(3)\nnum b = q.grow(2)\naction all =\n    if b > 1\n        then q.go\n    else\n        q.put(4)\n",
                  "var a = 1\nfcn qGrow(n) = n * 3\naction qGo = a -> 3\naction qPut(n) = a -> n\nnum b = qGrow(2)\naction all =\n    if b > 1\n        then qGo\n    else\n        qPut(4)\n")

    def test_uses_without_a_name(self):
        made = self.lines(BUTTON + 'var a = 1\npoint button1Spot = (0, 0)\naction go = a -> 1\nbutton("A", (0, 1), go)\nbutton("B", (0, 2), go)\n')
        self.assertEqual([re.sub(r"[_{}]", "", e["latex"].split("=")[0]) for e in made], ["a", "button1Spot", "go", "button2Spot", "button3Spot"])

    def test_where_it_stands_and_in_which_order(self):
        self.same("Shop\n    when n > 1\n        dot((1, 1))\nnum n = 2\npart dot(at)\n    point spot = at\n        show: yes\n",
                  "Shop\n    when n > 1\n        point dot1Spot = (1, 1)\n            show: yes\nnum n = 2\n")

    def test_several_files(self):
        folder = project(self.dir, main_plot='include "b.plot"\npart q = p(1)\n').folder
        Path(folder, "b.plot").write_text("part p(v)\n    num a = v + foo\n", "utf-8")
        with self.assertRaises(SystemExit) as e:
            compile_project(project(self.dir))
        self.assertIn("b.plot:2: nothing is called foo (used in main.plot:2)", str(e.exception))

    def test_a_mistake_is_told_once(self):
        said = self.refused("part p()\n    num a = foo\np()\np()\npart q = p()\n")
        self.assertEqual(said.count("nothing is called foo"), 1)

    def test_names_that_part_was_before(self):
        self.same("num part = 3\nfcn f(part) = part + 1\nnum a = f(part)\n", "num part = 3\nfcn f(part) = part + 1\nnum a = f(part)\n")

    def test_actions_given(self):
        self.same("var a = 1\nvar b = 1\npart p(does)\n    action go =\n        b -> 2,\n        does\npart q = p((a -> 2))\npart r = p(if b > 1 then a -> 3 else a -> 4)\n",
                  "var a = 1\nvar b = 1\naction qGo =\n    b -> 2,\n    a -> 2\naction rGo =\n    b -> 2,\n    if b > 1\n        then a -> 3\n    else\n        a -> 4\n")

    def test_messages(self):
        for text, message in (
                (BUTTON + 'button("a", (0, 0))', "does is missing: button(text, place, does, paint = blue, seen = yes)"),
                (BUTTON + 'button("a", 1, 2, 3, 4, 5)', "too many values"), (BUTTON + 'button("a", plase: 1)', "did you mean place?"),
                (BUTTON + 'buton("a")', "there is no part called buton (did you mean button?)"),
                ('part p(t)\n    num a = t + 1\np("x")', 't is the text "x" here'), ("part p()\n    q()\npart q()\n    p()\np()", "p -> q -> p"),
                ("part p\n    num a = 1", "a part needs brackets"), ("part p()\n    ticker\n        a -> 1\np()", "the ticker can't stand in a part"),
                ("part p()\n    y = x\nwhen 1 > 0\n    p()", "can't stand in a when"), ("part p(v)\n    num a = v\npart s = p([1, 2])", "a is called a num, but it is a list"),
                ("part p(v)\n    num a = v\npart s = p(1)\nnum b = s.c", "s has no c: it has a"), ("part p(v)\n    num a = v\npart s = p(1)\nnum b = s", "s is a use of the part p, not a value"),
                ("part p(v)\n    num a = v\np(1)\nnum b = p1A", "write `part name = p(...)` there, and `name.a` here"),
                ("part p(v)\n    action a = v -> 1\np(3)", "it must be given a name, not 3"), ("part s = 3", "a part stands here with its values in brackets"),
                ("part p(v)\n    point a = (0, 0)\n        label: \"${v}\"\np(1 + 2)", "a label can only show a name")):
            with self.subTest(text=text):
                self.assertIn(message, self.refused(text))

    def test_tidy_and_types(self):
        self.assertEqual(tidy('part b( text,at=(0,0) )\n   p=at\n     label:text\nb("a")\nq=b("b",at:(1 , 2))\n'),
                         'part b(text, at = (0, 0))\n    p = at\n        label: text\n\nb("a")\nq = b("b", at: (1, 2))\n')
        bare = 'part b(text, at)\n    p = at\n        label: text\n\nb("a", (0, 0))\nq = b("b", (1, 2))\ns = q.p\n'
        said = 'part b(text, at)\n    point p = at\n        label: text\n\nb("a", (0, 0))\npart q = b("b", (1, 2))\npoint s = q.p\n'
        self.assertEqual(tell_types(bare, True), said)
        self.assertEqual(tell_types(said, False), bare)
        b = compile_project(project(self.dir, main_plot=bare))[3]
        self.assertEqual(sorted(re.search(r"write (\w+ \w+)", m)[1] for m in b.missing_types()), ["part q", "point p", "point s"])

    def test_what_is_written_reads_the_same(self):
        from hotplot.tidy import meaning
        text = BUTTON + 'button("a", (0, 1), (a -> 1, b -> 2))\npart q = button("b", place: (1, 2), does: go)\nsequence s\n    repeat: yes\n    a -> 1\n    wait 20 ms\n    b -> 2\n'
        there = syntax.read(text)
        self.assertEqual(meaning(syntax.read(syntax.write(there))), meaning(there))

    def test_explain(self):
        folder = project(self.dir, main_plot="part p(v)\n    num a = v + 1\npart q = p(2)\n")
        self.assertIn("q_{A}=2+1", explain(folder, "q.a"))
        self.assertIn("used 1 times", explain(folder, "p"))
        self.assertIn("q.a", explain(folder, "q"))


class Sequences(Made):
    def test_what_it_becomes(self):
        self.same("var a = 1\nsequence s\n    a -> 2\n    wait 0.5 s\n    a -> 3\naction go = s\nticker\n    a -> a + dt\n",
                  "var a = 1\naction s =\n    sStep -> 1,\n    sBegan -> sequencesTime\nvar sStep = 0\nvar sBegan = 0\nnum sClock = sequencesTime - sBegan\nnum sRunning = sStep > 0\naction sStop = sStep -> 0\n"
                  "num sWait = if sStep == 1 then 0 else if sStep == 2 then 500\nnum sDue = sStep > 0 and sClock >= sWait\n"
                  "action sNext =\n    if sStep == 1\n        a -> 2\n        sStep -> 2\n    else if sStep == 2\n        a -> 3\n        sStep -> 0\n    sBegan -> sBegan + sWait\n"
                  "action go = s\nticker\n    if sDue\n        sNext\n        sequencesLate -> dt + sequencesLate\n    else\n        a -> a + (dt + sequencesLate)\n"
                  "        if sStep > 0\n            sequencesTime -> sequencesTime + (dt + sequencesLate)\n        sequencesLate -> 0\nvar sequencesTime = 0\nvar sequencesLate = 0\n")

    def test_the_ticker_may_start_it_again(self):
        """while it runs, too: what starts it and what makes its time go on never write the same name (Desmos would refuse every tick from then on)"""
        made = self.lines("var a = 1\nsequence s\n    a -> 2\n    wait 10 ms\nticker\n    s\n")
        starts = next(e["latex"] for e in made if e["latex"].startswith("s=")).split("=", 1)[1]
        written = lambda t: set(re.findall(r"([a-z]_\{\w+\})\\to", t))  # noqa: E731
        usual = self.ticker["handlerLatex"].split("s_{Next}")[1].split(",", 2)[2]
        self.assertTrue(written(starts) and written(usual))
        self.assertFalse(written(starts) & written(usual))

    def test_in_a_part(self):
        made = self.lines("part p(v)\n    var a = v\n    sequence s\n        a -> 2\n        wait 10 ms\npart q = p(1)\npart r = p(2)\naction go =\n    q.s,\n    r.s.stop\nnum on = if q.s.running then 1 else 0\n")
        self.assertIn("g_{o}=\\left(q_{S},r_{SStop}\\right)", [e["latex"] for e in made])
        self.assertEqual(self.ticker["handlerLatex"].count("Due"), 2)

    def test_repeat(self):
        for how, after in (("yes", "1"), ("no", "0")):
            made = self.lines(f"var a = 1\nsequence s\n    repeat: {how}\n    a -> 2\n    wait 10 ms\naction go = s\n")
            self.assertIn(rf"s_{{Step}}=2:s_{{Step}}\to {after}", next(e["latex"] for e in made if e["latex"].startswith("s_{Next}")))
        # a condition sees what the last step wrote: it has a step of its own, unless that step only waits
        for last, step in (("", 3), ("    wait 5 ms\n", 3)):
            made = self.lines(f"var a = 1\nsequence s\n    repeat: a > 1\n    a -> 2\n    wait 10 ms\n    a -> 3\n{last}action go = s\n")
            self.assertIn(rf"s_{{Step}}={step}:s_{{Step}}\to \left\{{a>1:1,0\right\}}", next(e["latex"] for e in made if e["latex"].startswith("s_{Next}")))

    def test_messages(self):
        for text, message in (
                ("var a = 1\nsequence b\n    a -> 2\n    b", "b starts itself: write `repeat: yes`"), ("var a = 1\nsequence b\n    if a > 0\n        wait 3 ms", "not inside an if"),
                ("var a = 1\naction b =\n    a -> 2\n    wait 3 ms", "right under a sequence"), ("sequence b(n)\n    wait 3 ms", "takes no values"),
                ("var a = 1\nsequence b\n    a -> 2\n    a -> 3\naction c = b", "the sequence b sets a twice"), ("var a = 1\nsequence b\n    a -> 2\naction c = b.halt", "b has no halt: it has running, step, clock, stop")):
            with self.subTest(text=text):
                self.assertIn(message, self.refused(text))
        self.assertIn("nothing starts the sequence b", " ".join(compile_project(project(self.dir, main_plot="var a = 1\nsequence b\n    a -> 2\n"))[3].notes))


class Actions(Made):
    def test_a_comma_before_an_if(self):
        plain = "var a = 1\nvar b = 1\naction go =\n    b -> 2COMMA\n    if b > 1\n        then a -> 3\n    else\n        a -> 4\n"
        self.same(plain.replace("COMMA", ","), plain.replace("COMMA", ""))
        plain = "var a = 1\nvar b = 1\naction go =\n    b -> 2COMMA\n    match b\n        1: a -> 3\n        else: a -> 4\n"
        self.same(plain.replace("COMMA", ","), plain.replace("COMMA", ""))


class Show(Made):
    def test_a_condition(self):
        self.same('var a = 1\npoint P = (1, 2)\n    show: a > 1 and a < 5\n    label: "x"\nimage "i"\n    picture: "https://a.b/c.png"\n    center: P\n    width: 1\n    height: 1\n    show: a == 1\n"t": polygon((0, 0), (1, 0), (0, 1))\n    show: a == 2\n',
                  'var a = 1\nwhen a > 1 and a < 5\n    point P = (1, 2)\n        show: yes\n        label: "x"\nwhen a == 1\n    image "i"\n        picture: "https://a.b/c.png"\n        center: P\n        width: 1\n        height: 1\nwhen a == 2\n    "t": polygon((0, 0), (1, 0), (0, 1))\n')
        self.same("var open1 = no\nenum screen: a, b\npart p(s)\n    point q = (1, 2)\n        show: s\np(open1)\np(yes)\np(no)\nwhen open1\n    point z = (1, 1)\n        show: screen.a == 1\n",
                  "var open1 = no\nenum screen: a, b\nwhen open1\n    point p1Q = (1, 2)\n        show: yes\npoint p2Q = (1, 2)\n    show: yes\npoint p3Q = (1, 2)\n    show: no\nwhen open1\n    when screen.a == 1\n        point z = (1, 1)\n            show: yes\n")

    def test_messages(self):
        for text, message in (("var a = 1\ny = x\n    show: a > 0", "shown by yes or no"), ("point a = (1, 2)\n    show: 3", "yes, no or a condition"), ("var a = 1\npoint p = (1, 2)\n    show: a", "")):
            with self.subTest(text):
                self.assertIn(message, self.refused(text))


class Clicks(Made):
    def test_a_point_that_is_clicked_is_not_dragged(self):
        text = "var a = 0\npoint P = (1, a)\n    show: yes\n    click: a -> 1\n(3, a)\n    click: a -> 1\npoint Q = (1, 2)\n    show: yes\npoint R = P + (1, 1)\n    show: yes\n    click: a -> 2\n"
        self.assertEqual([e.get("dragMode") for e in self.lines(text)], [None, "NONE", "NONE", None, None])
        b = compile_project(project(self.dir, main_plot='var a = 0\npoint P = (1, a)\n    show: yes\n    dragMode: "XY"\n    click: a -> 1\n'))[3]
        self.assertIn("Desmos ignores the click", " ".join(b.notes))


class Colors(Made):
    def test_words_and_digits_in_formulas(self):
        self.same('var a = 1\ncolor k = red\nlist m = [blue, "#ff8800", "#fff"]\npoint p = (1, 2)\n    show: yes\n    color: if a > 1 then red else m[1]\n',
                  'var a = 1\ncolor k = rgb(199, 68, 64)\nlist m = [rgb(45, 112, 179), rgb(255, 136, 0), rgb(255, 255, 255)]\npoint p = (1, 2)\n    show: yes\n    color: if a > 1 then rgb(199, 68, 64) else m[1]\n')
        self.same("num red = 3\nnum b = red + 1\nfcn f(blue) = blue + 1\nlist c = [green for green = [1, 2]]\n", "num red = 3\nnum b = 3 + 1\nfcn f(blue) = blue + 1\nlist c = [green for green = [1, 2]]\n".replace("3 + 1", "red + 1"))
        self.same('part p(c)\n    color k = if 1 > 0 then c else black\npart q = p("#ff8800")\npart r = p(red)\n', "color qK = if 1 > 0 then rgb(255, 136, 0) else rgb(0, 0, 0)\ncolor rK = if 1 > 0 then rgb(199, 68, 64) else rgb(0, 0, 0)\n")
        self.assertIn("Desmos has no texts as values", self.refused('a = "hello" + 1'))


class Loops(Made):
    def test_both_are_read_and_one_is_written(self):
        old, new = "a = [k in b for k in b, j in [1, 2]]\nb = [1]  # for k in b\n", "a = [k in b for k = b, j = [1, 2]]\nb = [1]  # for k in b\n"
        self.same(old, new)
        self.assertEqual(tidy(old), new)
        b = compile_project(project(self.dir, main_plot=tell_types(new, True).replace("k = b", "k in b").replace("j = [", "j in [")))[3]
        self.assertEqual([m.split(": ")[1][:27] for m in b.missing_types()][:1], ["write a loop with =, `for k"])

    def test_in_asks(self):
        for a, b in (("if 3 in o then 1 else 0", "if total(o == 3) > 0 then 1 else 0"), ("if 3 not in o then 1 else 0", "if total(o == 3) == 0 then 1 else 0"),
                     ("[k in o for k = o]", "[if total(o == k) > 0 then 1 else 0 for k = o]"), ("clamp(a, 0, 3)", "min(max(a, 0), 3)"), ("1 + (a in o)", "1 + (if total(o == a) > 0 then 1 else 0)")):
            with self.subTest(a):
                self.same(f"list o = [1, 3]\nnum a = 2\nv = {a}\n", f"list o = [1, 3]\nnum a = 2\nv = {b}\n")
        self.same("fcn clamp(k) = k + 1\nnum a = clamp(2)\n", "fcn clamp(k) = k + 1\nnum a = clamp(2)\n")

    def test_messages(self):
        for text, message in (("o = [1]\na = o in o", "o is a list, and `in` asks about one value: [k in o for k = o]"), ("a = 1 in 2", "after `in` stands a list, and 2 is not one"),
                              ("a = (1, 2) in [(1, 2)]", "(1, 2) is a point"), ("a = clamp(1, 2)", "clamp takes 3 values, not 2"), ("a = len([1])", "write list.length"), ("a = lerp(1, 2, 3)", "a + (b - a) * t")):
            with self.subTest(text):
                self.assertIn(message, self.refused(text))


class Recursion(Made):
    def test_steps_go_into_the_branches(self):
        made = self.lines("fcn F(a, b) = (a^2, b)\nfcn f(x,y,n) = \n    X = f(x,y,n-1).x\n    Y = f(x,y,n-1).y\n    \n    if n == 1\n        then (x,y)\n    else \n       F(X,Y)\n")
        self.assertEqual(made[1]["latex"], r"f\left(x,y,n\right)=\left\{n=1:\left(x,y\right),\left(F\left(X,Y\right)\operatorname{with}X=f\left(x,y,n-1\right).x,Y=f\left(x,y,n-1\right).y\right)\right\}")

    def test_each_other(self):
        self.lines("fcn even(n) = if n == 0 then 1 else odd(n - 1)\nfcn odd(n) = if n == 0 then 0 else even(n - 1)\nfcn sum2(n) = match n\n    0: 0\n    else: n + sum2(n - 1)\n")

    def test_without_an_end(self):
        self.assertIn("f calls itself every time", self.refused("fcn f(n) = n * f(n - 1)\n"))
        self.assertIn("call each other every time", self.refused("fcn f(n) = g(n)\nfcn g(n) = f(n)\n"))
        self.assertIn("these need each other", self.refused("a = b + 1\nb = a\n"))

    def test_other_functions_stay(self):
        self.same("fcn f(n) =\n    a = n + 1\n    if n > 1 then a else 2 * a\n", "fcn f(n) = (if n > 1 then a else 2 * a) with a = n + 1\n")


class Types(Made):
    def test_a_type_stays_or_it_is_var(self):
        self.lines("var a = 1\naction go = a -> [1, 2]\nlist b = [1]\nnum c = 2\naction set2(v) = c -> v\naction more =\n    b -> [],\n    c -> b[1] + total(b)\nlist d = []\naction e2 = d -> [(1, 2)]\n")
        self.assertIn("main.plot:1: a is called a num, but main.plot:2 writes a list to it: write var a", self.refused("num a = 1\naction go = a -> [1, 2]\n"))
        self.assertIn("a is called a num, but main.plot:2 writes a point to it", self.refused("num a = 1\npoint P = (1, 2)\n    show: yes\n    click: a -> (1, 2)\n"))

    def test_strict_wants_var_for_what_an_action_changes(self):
        import tempfile

        from hotplot.build import compile_project
        from hotplot.project import Project
        from hotplot.tidy import types_into
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder, "main.plot")
            path.write_text("num wall = 1\nnumbers l = [1, 2]\nscore = 0\nvar clock = 0\nnum fixed = 3\npart p(v)\n    num a = v\n    point b = (a, 0)\n        click: a -> 3, wall -> 2, l -> [3], score -> 1, clock -> 1\np(1)\np(2)\n", "utf-8")
            said = "\n".join(compile_project(Project(folder))[3].missing_types())
            for line in ("main.plot:1: an action changes wall: write var wall, not num", "main.plot:2: an action changes l: write var l, not list", "main.plot:3: score doesn't say its type: write var score", "main.plot:7: an action changes a: write var a, not num"):
                self.assertIn(line, said)
            self.assertNotIn("clock", said)
            self.assertNotIn("fixed", said)
            types_into(folder)
            now = path.read_text("utf-8")
            for line in ("var wall = 1\n", "var l = [1, 2]\n", "var score = 0\n", "    var a = v\n", "num fixed = 3\n"):
                self.assertIn(line, now)
            self.assertEqual(compile_project(Project(folder))[3].missing_types(), [])

    def test_words_of_other_languages(self):
        for text, message in (("int a = 1", "write num a"), ("let a = 1", "var a"), ("def f(x2) = 1", "write fcn f(a, b)"), ("f(k) =\n    return k + 1", "leave it out, the last line"), ("bool a = 1", "write var a = no")):
            with self.subTest(text):
                self.assertIn(message, self.refused(text))


class Editor(unittest.TestCase):
    def test_what_the_page_is_told(self):
        r = compile_text(BUTTON + 'var a = 1\npart q = button("a", (0, 0), s)\nsequence s\n    a -> 2\n')
        self.assertEqual((r["parts"]["button"]["used"], r["parts"]["q"]["holds"], r["parts"]["s"]["kind"]), (1, ["spot"], "sequence"))
        self.assertEqual({n: w for n, w in r["said"].items() if n in (2, 8, 9)}, {2: "point", 8: "part"})


if __name__ == "__main__":
    unittest.main()
