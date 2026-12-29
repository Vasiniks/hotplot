"""What an import makes of formulas that are written otherwise than Hotplot writes them (compiler/tests/spellings.txt), of the curves
y(t) = ..., of theta as a name and of graphs with complex numbers."""
import json
import re
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

from hotplot import service, syntax  # noqa: E402
from hotplot.formula import proper, read, show  # noqa: E402
from hotplot.tidy import tidy  # noqa: E402

L, R = r"\left(", r"\right)"


def rows():
    """(what is given, the formulas) of spellings.txt: [(LaTeX, code)]"""
    text = (ROOT / "compiler" / "tests" / "spellings.txt").read_text("utf-8")
    given, formulas = text.split("== given\n")[1].split("\n== formulas\n")
    return [[tuple(r.rsplit(" | ", 1)) for r in part.strip("\n").split("\n")] for part in (given, formulas)]


def graph(latex, **settings):
    return {"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}, **settings},
            "expressions": {"list": [{"type": "expression", "id": str(n), "latex": s} for n, s in enumerate(latex)]}}


class Spellings(unittest.TestCase):
    def taken(self, latex, **settings):
        """the program an import makes of a graph; what is built from it is the graph again"""
        r = service.call({"do": "import", "graph": graph(latex, **settings)})
        self.assertIn("built again: the same graph", r["said"])
        again = service.call({"do": "compile", "files": r["files"]})
        self.assertEqual([e["latex"] for e in again["graph"]["expressions"]["list"]], [proper(t) for t in latex])
        return "".join(v for f, v in r["files"].items() if f.endswith(".plot"))

    def built(self, text, **settings):
        """(the formulas, what check says)"""
        files = {"main.plot": text, **({"graph.json": json.dumps({**graph([], **settings), "expressions": None})} if settings else {})}
        r = service.call({"do": "compile", "files": files})
        return [e["latex"] for e in r["graph"]["expressions"]["list"]] if "graph" in r else [], json.dumps(r)

    def test_table(self):
        given, formulas = rows()
        text = self.taken([g[0] for g in given] + [f"Z_{{q{n}}}={f[0]}" for n, f in enumerate(formulas)])
        found = {int(n): s for n, s in re.findall(r"^ *(?:[a-z]+ )?zq(\d+) =\s*(.*)$", text, re.M)}
        for n, (latex, code) in enumerate(formulas):
            with self.subTest(latex):
                self.assertEqual("latex" if found[n].startswith("latex ") else found[n], code)
        for latex, code in given:
            self.assertIn(code + "\n", text)

    def test_normal_form_is_read_as_itself(self):
        for latex, _ in rows()[1]:
            s = show(read(latex, {"g"}))
            self.assertEqual(show(read(s, {"g"})), s)

    def test_all_that_follows_belongs_to_a_bare_function(self):
        for a, b in ((r"\cos bc", rf"\cos{L}b\cdot c{R}"), (r"\cos b\cdot c+d", rf"\cos{L}b\cdot c{R}+d"), (rf"\cos{L}b{R}c", rf"\cos{L}b{R}\cdot c")):
            self.assertEqual(show(read(a)), b)
        for s in (r"\sin b\cos b", rf"\cos b{L}c{R}", r"\cos-b", r"\sin\sqrt{b}"):      # mistakes in Desmos: they stay
            self.assertEqual(read(s)[0], "latex")

    def test_curves_of_their_own_value(self):
        latex = [rf"y{L}x{R}=x^{{2}}+1", rf"x{L}t{R}=t^{{2}}", rf"y{L}q{R}=2q", rf"y{L}q{R}=q\cdot a", "a=3", rf"b=y{L}3{R}", rf"y{L}x{R}>2", rf"y{L}x+1{R}=3",
                 rf"x{L}a{R}=a+1", rf"y{L}\theta{R}=\sin{L}\theta{R}"]
        text = self.taken(latex)
        for s in ("y(x) = x^2 + 1", "x(t) = t^2", "y(q) = 2 * q", "y(q) = q * a", "b = y * 3", "y * x > 2", "y * (x + 1) = 3", "x(a) = a + 1", "y(theta) = sin(theta)"):
            self.assertIn(s + "\n", text)
        self.assertNotIn("latex", text)

    def test_a_curve_is_no_function(self):
        self.assertIn("is y times what stands in the brackets", self.built("y(t) = 2 * t\nnum k = 3\nlabel = y(k)\n")[1])
        self.assertNotIn("times what stands", self.built("y(t) = 2 * t\nnum k = 3\nlabel = y * k\n")[1])
        self.assertIn("leave out fcn", self.built("fcn y(t) = 2 * t\n")[1])
        for s in ("y(t) = 2 * t\n", "y(theta) = theta with a = 2\n", "x(t) = (if t > 0 then t else 0)\n"):
            self.assertEqual(syntax.write(syntax.read(s)), s)
            self.assertEqual(tidy(s), s)
        self.assertEqual(self.built("num turn = 3\ny(turn) = 2 * turn\n")[0], ["t_{urn}=3", rf"y{L}t_{{urn}}{R}=2t_{{urn}}"])

    def test_r_is_a_function(self):
        self.assertIn("r(t) = t + 1\n", self.taken([rf"r{L}t{R}=t+1", rf"a=r{L}2{R}"]))
        self.assertIn("a = r(2)\n", self.taken([rf"r{L}\theta{R}=2+\sin\theta", rf"a=r{L}2{R}"]))
        text = self.taken([rf"r{L}t{R}=t+1", "r=2"])               # but not beside another r
        self.assertIn("latex ", text)

    def test_theta_as_a_name(self):
        text = self.taken([rf"f{L}\theta{R}=\theta^{{2}}", rf"a=\left[\cos{L}\theta{R}\operatorname{{for}}\theta=\left[1,2\right]\right]", r"r=\theta", rf"g{L}a_{{1}},\theta{R}=\theta a_{{1}}"])
        for s in ("fcn f(theta) = theta^2\n", "[cos(theta) for theta = [1, 2]]\n", "r = theta\n", "fcn g(a1, theta) = theta * a1\n"):
            self.assertIn(s, text)
        self.assertEqual(self.built("fcn f(theta) = theta^2\nr = theta\nnum a = sum(theta = 1, 3, theta)\n")[0], [rf"f{L}\theta{R}=\theta^{{2}}", r"r=\theta ", r"a=\sum_{\theta=1}^{3}\theta"])

    def test_complex_numbers(self):
        latex = ["z=2+i", rf"f{L}z{R}=z^{{2}}+3i", rf"f{L}i{R}", "2i", r"i_{1}=2", "i_{1}i"]
        text = self.taken(latex, complex=True)
        self.assertNotIn("latex", text)
        self.assertIn("z = 2 + i\n", text)
        self.assertIn("latex ", self.taken(["i=3", "2i"], complex=True))         # defines nothing there
        self.assertIn("i = 3\n", self.taken(["i=3", "a=2i"]))                     # a name like any other elsewhere
        self.assertIn("nothing is called i", self.built("num a = 2 * i\n")[1])
        self.assertEqual(self.built("num a = 2 * i\n", complex=True)[0], ["a=2i"])
        self.assertIn("imaginary unit", self.built("num i = 2\n", complex=True)[1])
        built = self.built("num k = 2\nlist a = [i * k for i = [1...3]]\nfcn f(i) = i^2\nnum b = i^2 with i = 3\n", complex=True)[0]
        self.assertEqual([len(re.findall(r"i_\{2\d*\}", s)) for s in built], [0, 2, 2, 2])      # another letter than the unit

    def test_derivative(self):
        self.assertEqual(self.built("num a = 3\nnum b = derivative(a^2, a)\n")[0][1], rf"b=\frac{{d}}{{da}}{L}a^{{2}}{R}")
        self.assertIn("wants a name behind the comma", self.built("num a = 3\nnum b = derivative(a^2, 3)\n")[1])
        self.assertEqual(self.built("fcn derivative(a, b) = a * b\nnum b = derivative(4, 3)\n")[0][1], rf"b=d_{{erivative}}{L}4,3{R}")


if __name__ == "__main__":
    unittest.main()
