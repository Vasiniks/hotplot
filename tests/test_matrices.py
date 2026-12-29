"""Matrices, functions behind a point with values, and the functions of Desmos whose names a program may take for itself."""
import json
import unittest
from pathlib import Path

from hotplot import service, syntax
from hotplot.formula import read, show
from hotplot.tidy import tidy

LIST = Path(__file__).resolve().parents[1] / "compiler" / "tests" / "matrices.txt"


def rows():
    """(the definitions, the formulas) of the list: [Hotplot, Desmos, value]"""
    given, formulas = LIST.read_text("utf-8").split("== given\n")[1].split("== formulas\n")
    return [r.split(" | ") for r in given.strip().split("\n")], [r.split(" | ") for r in formulas.strip().split("\n")]


def compiled(text):
    return service.call({"do": "compile", "files": {"main.plot": text}})


def graph(latex):
    return {"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -10, "xmax": 10, "ymax": 10}},
            "expressions": {"list": [{"type": "expression", "id": str(n), "latex": x} for n, x in enumerate(latex, 1)]}}


class Matrices(unittest.TestCase):
    def latex(self, text):
        r = compiled(text)
        self.assertNotIn("mistakes", r, text)
        return [e["latex"] for e in r["graph"]["expressions"]["list"]]

    def said(self, text):
        """what is wrong or odd about it"""
        r = compiled(text)
        return "\n".join(m["text"] for m in r.get("mistakes") or r["notes"])

    def test_formulas(self):
        given, formulas = rows()
        source = "\n".join([g[0] for g in given] + [f"r{n} = {f[0]}" for n, f in enumerate(formulas)])
        self.assertGreater(len(formulas), 60)
        for x, (said, want, *_) in zip(self.latex(source), given + formulas):
            self.assertEqual(x if said in [g[0] for g in given] else x.split("=", 1)[1], want, said)
        for said, want, _ in formulas:                        # it is written as it is read, and an import finds it again
            with self.subTest(said):
                self.assertEqual(syntax.write(syntax.read(f"a = {said}")), f"a = {said}\n")
                if "if" not in said:
                    self.assertEqual(tidy(f"a = {said}"), f"a = {said}\n")
                    self.assertNotEqual(read(want, {"t_{urn}", "t_{imes}"})[0], "latex")
                self.assertEqual(show(read(want, {"t_{urn}", "t_{imes}"})), want)

    def test_import(self):
        given, formulas = rows()
        latex = [g[1] for g in given] + [f"r_{{{n}}}={f[1]}" for n, f in enumerate(formulas)]
        r = service.call({"do": "import", "graph": graph(latex)})
        self.assertIn("built again: the same graph", r["said"])
        text = r["files"]["01-start.plot"]
        self.assertIn("matrix A = [1, 2; 3, 4]\n", text)
        self.assertIn(" = [1, 2; 3, 4][2; 1]\n", text)
        self.assertIn(" = [i * j for i = [1...3]; j = [1...4]]\n", text)
        self.assertNotIn("latex ", text)
        again = service.call({"do": "compile", "files": r["files"]})
        self.assertEqual([e["latex"] for e in again["graph"]["expressions"]["list"]], latex)

    def test_one_place_in_a_matrix(self):
        r = service.call({"do": "compile", "files": {"main.plot": "matrix A = [1, 2; 3, 4]\nnum a = A[1]\n"}})
        self.assertIn("one cell of it is A[row; column]", json.dumps(r))      # and not that a is no number

    def test_layout(self):
        text = "matrix a =[1,2 ;3 , 4]\nnum b= a[1;2]\nmatrix c = a[;1]\nmatrix d = [\n    1,0;\n    0,1\n]\nmatrix e = [i+j for i=[1...2];j=[1...3]]\n"
        self.assertEqual(tidy(text).replace("\n\n", "\n"), "matrix a = [1, 2; 3, 4]\nnum b = a[1; 2]\nmatrix c = a[; 1]\nmatrix d = [\n    1, 0;\n    0, 1\n]\n"
                                                           "matrix e = [i + j for i = [1...2]; j = [1...3]]\n")
        self.assertEqual(tidy("matrix e = [i + j for i in [1...2]; j in [1...3]]\n"), "matrix e = [i + j for i = [1...2]; j = [1...3]]\n")
        row = ", ".join(["12345"] * 8)
        self.assertEqual(tidy(f"matrix a = [{row}; {row}; {row}]\n"), f"matrix a = [\n    {row};\n    {row};\n    {row}]\n")
        self.assertEqual(syntax.write(syntax.read(f"matrix a = [{row}; {row}; {row}]\n")), f"matrix a =\n    [\n        {row};\n        {row};\n        {row}]\n".replace("matrix ", ""))

    def test_types(self):
        start = "matrix A = [1, 2; 3, 4]\npoint P = (1, 2)\n"
        for right, value in (("num", "A[1; 2]"), ("matrix", "A[1;]"), ("matrix", "A[[1, 2]; 1]"), ("matrix", "A[1...2; 1]"), ("matrix", "A * A"), ("matrix", "2 * A"), ("point", "A * P"),
                             ("num", "det(A)"), ("matrix", "A^T"), ("list", "rows(A)"), ("list", "[A, A]"), ("list", "[A, A][1; 2]"), ("matrix", "[A, A][1]"), ("matrix", "total([A, A])"),
                             ("matrix", "if A[1; 1] > 0 then A else A^2"), ("matrix", "[i for i = [1...2]; j = [1...2]]"), ("shape", "A * polygon(P, (0, 0), (3, 1))"), ("num", "A.det"), ("matrix", "A.transpose")):
            with self.subTest(value):
                self.assertEqual(self.said(f"{start}{right} q = {value}"), "")
                wrong = "num" if right != "num" else "matrix"
                self.assertIn(f"write {right}", self.said(f"{start}{wrong} q = {value}"))

    def test_messages(self):
        for text, want in (("a = 1; b = 2", "no ; is needed: one statement a line"), ("a = max(1; 2)", "no ; is needed"), ("a = [1...3; 2]", "every cell stands by itself"),
                           ("a = [k for k = [1...3]; 2]", "expected a name"), ("a = [k for k = [1...3]; j = [1...2], m = [1, 2]]", "a matrix has two loops"),
                           ("a = [k * j for k = [1...3], j = [1...2]; m = [1, 2]]", "a matrix has two loops"),
                           ("a = [1, 2; 3, 4]\nb = a[1; 2; 3]", "A[row; column]"), ("a = [[1, 2], [3, 4]]", "A matrix has ; between its rows: [1, 2; 3, 4]"),
                           ("a = [1, 2; 3, 4]\nb = a[1, 2]", "a is a matrix: one cell of it is a[row; column]"), ("a = [1, 2; 3, 4]\nb = inverse(a)", "write A^(-1)"),
                           ("a = [i + j for i = [1...12]; j = [1...3]]", "a matrix of 12 by 3 works"), ("a = [i + j for i = [1...33]; j = [1...3]]", "Desmos takes no more than 32"),
                           ("a = det([1, 2; 3, 4], 2)", "det() takes 1 values, not 2"), ("mat a = [1, 2; 3, 4]", "write matrix a = [1, 2; 3, 4]"), ("a = [1, 2; 3, 4]\nb = a^T\nc = T", "nothing is called T")):
            with self.subTest(text):
                self.assertIn(want, self.said(text) or service.call({"do": "tidy", "text": text}).get("error", ""))
        self.assertEqual(self.said("a = [i + j for i = [1...9]; j = [1...9]]\nb = [a, a; a, a]"), "")

    def test_names_a_program_takes_for_itself(self):
        """rank, rows, score ... are functions of Desmos, and good names: what the program calls so comes first"""
        self.assertEqual(self.latex("rank(a) = a + 1\nb = rank(2)"), [r"r_{ank}\left(a\right)=a+1", r"b=r_{ank}\left(2\right)"])
        self.assertEqual(self.latex("rows = 3\nb = rows(2 + 1)"), ["r_{ows}=3", r"b=r_{ows}\cdot\left(2+1\right)"])
        self.assertEqual(self.latex("f(score) = score(2 + 1)"), [r"f\left(s_{core}\right)=s_{core}\cdot\left(2+1\right)"])
        self.assertEqual(self.latex("part x(score)\n    num a = score(3)\nfcn double(n) = 2 * n\npart y = x(double)")[-1], r"y_{A}=d_{ouble}\left(3\right)")
        self.assertEqual(self.latex("part x(n)\n    fcn score(k) = k * n\n    num a = score(3)\npart y = x(2)\nnum b = y.score(4)")[-2:], [r"y_{A}=y_{Score}\left(3\right)", r"b=y_{Score}\left(4\right)"])
        self.assertEqual(self.latex("a = [1, 2; 3, 4]\nT = 2\nb = a^T"), [r"a=\begin{bmatrix}1&2\\3&4\end{bmatrix}", "T=2", "b=a^{T}"])
        r = service.call({"do": "import", "graph": graph([r"r_{ank}=3", r"b=\operatorname{rank}\left(\begin{bmatrix}1\end{bmatrix}\right)", "c=r_{ank}"])})
        self.assertIn("num rankValue = 3\nnum b = rank([1;])\nnum c = rankValue", r["files"]["main.plot"])
        r = service.call({"do": "import", "graph": graph([r"r_{ank}=3", "c=r_{ank}"])})
        self.assertIn("num rank = 3\nnum c = rank", r["files"]["main.plot"])

    def test_behind_a_point(self):
        self.assertEqual(self.latex("d = normaldist(0, 1)\na = d.cdf(0, 1)\nb = [1, 2].random(3)\nc = ttest([1, 2]).null(1).p"),
                         [r"d=\operatorname{normaldist}\left(0,1\right)", r"a=d.\operatorname{cdf}\left(0,1\right)", r"b=\left[1,2\right].\operatorname{random}\left(3\right)",
                          r"c=\operatorname{ttest}\left(\left[1,2\right]\right).\operatorname{null}\left(1\right).p"])
        x = r"D.\operatorname{cdf}\left(0,1\right)"
        self.assertEqual(show(read(x)), x)                     # and not D.cdf times (0, 1)
        self.assertIn("length() takes 1 values, not 2", self.said("a = [1, 2]\nb = a.length(2)"))

    def test_roots_and_logarithms(self):
        self.assertEqual(self.latex("a = nthroot(8, 3)\nb = log(8, 2)\nc = log(8)"), [r"a=\sqrt[3]{8}", r"b=\log_{2}\left(8\right)", r"c=\log\left(8\right)"])


if __name__ == "__main__":
    unittest.main()
