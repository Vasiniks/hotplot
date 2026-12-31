"""Programs for Desmos Geometry and Desmos 3D. tests/graphs: what those pages gave when their own tools were used (engine/tools/pages.mjs), taken over and built again."""
import json
import unittest
from pathlib import Path

from hotplot import service
from hotplot.graphs import CONSTRUCTION

GRAPHS = Path(__file__).resolve().parent / "graphs"
GEOMETRY = 'product: "geometry-calculator"\n'
SPACE = 'product: "graphing-3d"\nviewport: x -5 to 5, y -5 to 5, z -5 to 5\n'


def compiled(text, told, memory=None):
    return service.call({"do": "compile", "files": {"main.plot": text, "graph.settings": told, **({"memory.json": memory} if memory else {})}})


def taken(state):
    return service.call({"do": "import", "graph": state})


class Products(unittest.TestCase):
    def rows(self, text, told, memory=None):
        r = compiled(text, told, memory)
        self.assertNotIn("mistakes", r, text)
        return r["graph"]["expressions"]["list"]

    def said(self, text, told):
        r = compiled(text, told)
        return "\n".join(m["text"] for m in r.get("mistakes") or r["notes"])

    def test_recordings(self):
        for path in sorted(GRAPHS.glob("*.json")):
            with self.subTest(path.name):
                r = taken(json.loads(path.read_text("utf-8")))
                self.assertIn("built again: the same graph", r["said"])
                for name, text in r["files"].items():
                    if name.endswith(".plot"):
                        self.assertEqual(text.count("latex"), text.count("times") + text.count("surface"), text)      # what the language has no word for
                        self.assertNotIn("raw", text)

    def test_names_of_objects(self):
        text = "\n".join(t for n, t in taken(json.loads((GRAPHS / "geometry-tools.json").read_text("utf-8")))["files"].items() if n.endswith(".plot"))
        self.assertIn("construction\n    point point2 = (-8.06, 2.94)\n", text)
        self.assertIn("    shape segment1 = segment(point2, point3)\n", text)
        self.assertIn("    num angle27 = angle(point28, point29, point30)\n", text)
        self.assertNotIn("color", text)
        self.assertNotIn("show", text)

    def test_construction(self):
        folder, *rows = self.rows("construction\n    point A = (1, 2)\n    point b7 = (3, 4)\n        show: no\n    shape side = segment(A, b7)\n        color: red\nnum long = side.length\n", GEOMETRY)
        self.assertEqual(folder, {"type": "folder", "id": CONSTRUCTION, "title": "geometry", "secret": True})
        self.assertEqual([e["latex"] for e in rows], [r"\token{1}=\left(1,2\right)", r"\token{7}=\left(3,4\right)", r"\token{2}=\operatorname{segment}\left(\token{1},\token{7}\right)",
                                                      r"l_{ong}=\token{2}.\operatorname{length}"])
        self.assertEqual([e.get("color") for e in rows[:3]], ["#6042a6", "#6042a6", "#c74440"])
        self.assertEqual([e.get("hidden", False) for e in rows[:3]], [False, True, False])
        self.assertEqual([e.get("folderId") for e in rows], [CONSTRUCTION] * 3 + [None])

    def test_what_a_construction_cannot_hold(self):
        for text, told, want in (("construction\n    segment((1, 2), (3, 4))\n", GEOMETRY, "needs a name"),
                                 ("construction\n    point A = (1, 2)\nconstruction\n    point B = (1, 2)\n", GEOMETRY, "a second construction"),
                                 ("construction\n    point A = (1, 2)\n", "", 'write `product: "geometry-calculator"`'),
                                 ("shape s = segment((1, 2), (3, 4))\n    show: yes\nshape t = triangle((1, 2, 3), (1, 1, 1), (0, 0, 0))\n    show: yes\n", GEOMETRY, "triangle works only in Desmos 3D"),
                                 ("shape p = polygon((1, 2), (3, 4), (0, 0))\n    show: yes\n", SPACE, "write triangle(P, Q, R)"),
                                 ("num z = 3\n", SPACE, "z means something to Desmos 3D"),
                                 ("num a = x + z\n", SPACE, "has no value of its own")):
            with self.subTest(text):
                self.assertIn(want, self.said(text, told))

    def test_surfaces(self):
        rows = self.rows("z = x * y\n    color: red\nρ = 2 + sin(φ)\nr = 2\nnum u = 3\npoint P = (u, 1, 2)\n    show: yes\nfcn f(x, y, z) = x + y + z\nz = f(1, 2, 3)\n", SPACE)
        self.assertEqual([e["latex"] for e in rows], [r"z=x\cdot y", r"\rho=2+\sin\left(\phi\right)", "r=2", "u=3", r"P=\left(u,1,2\right)", r"f\left(x,y,z\right)=x+y+z", r"z=f\left(1,2,3\right)"])

    def test_the_paper_of_space(self):
        g = compiled("z = 1\n", SPACE + "worldRotation3D: 1, 0, 0, 0, 1, 0, 0, 0, 1\nshowPlane3D: no\n")["graph"]["graph"]
        self.assertEqual((g["product"], g["threeDMode"], g["showPlane3D"], g["worldRotation3D"]), ("graphing-3d", True, False, [1, 0, 0, 0, 1, 0, 0, 0, 1]))
        self.assertEqual(g["viewport"], {"xmin": -5, "xmax": 5, "ymin": -5, "ymax": 5, "zmin": -5, "zmax": 5})
        for told, want in (('product: "graphing-3d"\nviewport: x -5 to 5, y -5 to 5\n', "needs z"), ("viewport: x -5 to 5, y -5 to 5, z -5 to 5\n", "z -5 to 5 is only"), ("showPlane3D: no\n", "only a graph with")):
            self.assertIn(want, self.said("num a = 1\n", told))

    def back(self, text, change):
        """a program after a change of its graph in Desmos"""
        files = {"main.plot": text, "graph.settings": GEOMETRY}
        before = compiled(text, GEOMETRY)["graph"]
        after = json.loads(json.dumps(before))
        change(after["expressions"]["list"])
        r = service.call({"do": "back", "files": files, "before": before, "after": after})
        self.assertEqual(r["left"], [])
        return r["files"]["main.plot"]

    def test_written_back(self):
        text = "construction\n    point A = (1, 2)\n    point B = (3, 4)\n    shape side = segment(A, B)\n"
        new = lambda i, latex, color="#6042a6": {"type": "expression", "id": i, "folderId": CONSTRUCTION, "color": color, "latex": latex}  # noqa: E731
        both = [new("77", r"\token{4}=\left(0,0\right)"), new("78", r"\token{5}=\operatorname{circle}\left(\token{4},\token{1}\right)", "#388c46")]
        self.assertEqual(self.back(text, lambda items: items.extend(both)), text + "    point point4 = (0, 0)\n    shape circle5 = circle(point4, A)\n")
        self.assertEqual(self.back(text, lambda items: items[1].update(latex=r"\token{1}=\left(5,5\right)")), text.replace("(1, 2)", "(5, 5)"))
        self.assertEqual(self.back(text, lambda items: items.__delitem__(slice(2, 4))), "construction\n    point A = (1, 2)\n")
        self.assertEqual(self.back("num a = 1\n" + text, lambda items: items.__delitem__(slice(2, 5))).strip(), "num a = 1")
        self.assertEqual(self.back("num a = 1\n", lambda items: items.extend([{"type": "folder", "id": CONSTRUCTION, "title": "geometry", "secret": True}, new("79", r"\token{1}=\left(2,2\right)")])),
                         "num a = 1\n\nconstruction\n    point point1 = (2, 2)\n")

    def test_a_whole_construction_written_back(self):
        for name in ("geometry-tools", "geometry-moves"):     # one object of the second needs what stands further down
            state = json.loads((GRAPHS / f"{name}.json").read_text("utf-8"))
            nothing = {**state, "expressions": {"list": []}}
            r = service.call({"do": "back", "files": {"main.plot": "", "graph.settings": GEOMETRY}, "before": nothing, "after": state})
            self.assertEqual({x["why"] for x in r["left"]} - {"it is empty"}, set(), name)

    def test_a_z_of_its_own_elsewhere(self):
        self.assertEqual([e["latex"] for e in self.rows("num z = 3\nnum a = z + 1\n", "")], ["z=3", "a=z+1"])


if __name__ == "__main__":
    unittest.main()
