"""Every example of the playground compiles without a mistake or a warning, and mistakes come with their line."""
import unittest
from hotplot.playground import EXAMPLES, compile_text
from hotplot.tidy import tidy


class FromDesmos(unittest.TestCase):
    def test_pasted_formulas(self):
        from hotplot.playground import from_desmos
        r = from_desmos(r'''S_{cale}=2
P=\left(1,3\right)
S_{tep}=P\to P+S_{cale}\left(1,0\right)
\phi\left(x\right)=\tanh\left(x\right)
g\left(l\right)=\sum_{k=1}^{l}k^{2}a_{b}+1
a_b=1
y=\frac{x^{2}}{3}''')
        self.assertEqual(r["left"], 0)
        self.assertIn("φ(x) = tanh(x)", r["text"])
        self.assertIn("sum(k = 1, l, k^2 * ab) + 1", r["text"])
        c = compile_text(r["text"])
        self.assertNotIn("mistakes", c)
        self.assertEqual(c["count"], 7)

    def test_what_it_cannot_read_stays(self):
        from hotplot.playground import from_desmos
        self.assertEqual(from_desmos(r"a=\int_{0}^{1}k\,dk")["left"], 1)


class Playground(unittest.TestCase):
    def test_places(self):
        """the number of a line in Desmos's own list, where notes and folders count"""
        r = compile_text('## note\n\na = 1\nfolder "x"\n    b = 2\n    enum screen: start, shop\n\ny = x\n')
        self.assertEqual(r["places"], {1: [1, 1], 3: [2, 2], 4: [3, 3], 5: [4, 4], 6: [5, 6], 8: [7, 7]})

    def test_examples(self):
        files = sorted(EXAMPLES.glob("*.plot"))
        self.assertGreaterEqual(len(files), 4)
        for f in files:
            r = compile_text(f.read_text("utf-8"))
            self.assertEqual(tidy(f.read_text("utf-8")), f.read_text("utf-8"), f.name)
            self.assertEqual((r.get("mistakes"), r.get("warnings")), (None, []), f.name)

    def test_mistakes(self):
        self.assertEqual([m["line"] for m in compile_text("a = 1\naction go\n    b -> 2\ndraw p = (c, 1)\n")["mistakes"]], [2, 4])
        self.assertEqual(compile_text("")["count"], 0)


if __name__ == "__main__":
    unittest.main()
