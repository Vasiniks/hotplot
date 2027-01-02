"""graph.settings: the graph's own settings, one on each line under the name Desmos has for it. They count more than what graph.json says.

    viewport: x -10 to 10, y -7.5 to 7.5
    showGrid: no
    xAxisLabel: "seconds"
    randomSeed: "4fb60753e26dda14ebb332e2fbf33115"

A graph of Desmos Geometry says `product: "geometry-calculator"`, one of Desmos 3D `product: "graphing-3d"`; without it, it belongs to the graphing calculator.
"""
import json
import re

FILE = "graph.settings"
SWITCH, STEP, WHOLE, TEXT = "yes or no", "a number above 0", "a whole number", 'a text in quotes: "abc"'
ARROWS, SCALES = ("NONE", "POSITIVE", "BOTH"), ("linear", "logarithmic")
VIEW = "what is seen: x -10 to 10, y -10 to 10"
TURN, AXIS = "nine numbers between commas", "three numbers between commas"
GEOMETRY, SPACE = "geometry-calculator", "graphing-3d"
KNOWN = {"viewport": VIEW, "showGrid": SWITCH, "showXAxis": SWITCH, "showYAxis": SWITCH, "xAxisNumbers": SWITCH, "yAxisNumbers": SWITCH, "polarNumbers": SWITCH,
         "xAxisStep": STEP, "yAxisStep": STEP, "xAxisMinorSubdivisions": WHOLE, "yAxisMinorSubdivisions": WHOLE, "xAxisArrowMode": ARROWS, "yAxisArrowMode": ARROWS,
         "xAxisLabel": TEXT, "yAxisLabel": TEXT, "xAxisScale": SCALES, "yAxisScale": SCALES, "polarMode": SWITCH, "degreeMode": SWITCH, "squareAxes": SWITCH,
         "restrictGridToFirstQuadrant": SWITCH, "userLockedViewport": SWITCH, "complex": SWITCH, "randomSeed": TEXT}
# only in these products
IN_GEOMETRY = {"measureAnglesInDegrees": SWITCH}
IN_SPACE = {"worldRotation3D": TURN, "axis3D": AXIS, "speed3D": "a number", "perspectiveDistortion": "a number, 0 or more", "showAxis3D": SWITCH, "showNumbers3D": SWITCH,
            "showAxisLabels3D": SWITCH, "showPlane3D": SWITCH, "showBox3D": SWITCH, "disableLighting": SWITCH, "userLockedRotation": SWITCH}
KNOWN = {"product": (GEOMETRY, SPACE), **KNOWN, **IN_GEOMETRY, **IN_SPACE}
SIDES, DEEP = ("xmin", "ymin", "xmax", "ymax"), ("zmin", "zmax")
NUMBER = re.compile(r"-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?")


def is_number(v):
    return type(v) in (int, float) and v not in (float("inf"), float("-inf")) and v == v


def fits(name, v):
    want = KNOWN[name]
    if want is VIEW:
        return isinstance(v, dict) and set(v) in (set(SIDES), {*SIDES, *DEEP}) and all(is_number(x) for x in v.values()) and v["xmin"] < v["xmax"] and v["ymin"] < v["ymax"] and ("zmin" not in v or v["zmin"] < v["zmax"])
    if want in (TURN, AXIS):
        return isinstance(v, list) and len(v) == (9 if want is TURN else 3) and all(map(is_number, v))
    if name in ("speed3D", "perspectiveDistortion"):
        return is_number(v) and (v >= 0 or name == "speed3D")
    return {SWITCH: lambda: type(v) is bool, STEP: lambda: is_number(v) and v > 0, WHOLE: lambda: type(v) is int and v >= 0,
            TEXT: lambda: isinstance(v, str)}.get(want, lambda: isinstance(v, str) and v in want)()


def number(text):
    try:
        return json.loads(text) if NUMBER.fullmatch(text) else None
    except ValueError:                                        # 007
        return None


def value(name, text):
    """what stands behind the colon; None: nothing that could be meant"""
    if name == "viewport":
        parts = [p.split() for p in text.split(",")]
        if len(parts) not in (2, 3) or any(len(p) != 4 or p[0] != axis or p[2] != "to" for p, axis in zip(parts, "xyz")):
            return None
        return {axis + end: number(p[k]) for end, k in (("min", 1), ("max", 3)) for axis, p in zip("xyz", parts)}
    if KNOWN[name] in (TURN, AXIS):
        return [number(p.strip()) for p in text.split(",")]
    if text in ("yes", "no", "true", "false"):
        return text in ("yes", "true")
    if text.startswith('"'):
        try:
            return json.loads(text)
        except ValueError:
            return None
    return number(text)


def read(text):
    """({name: value}, None), or (None, (line, what is wrong))"""
    out = {}
    for n, line in enumerate(text.replace("\r\n", "\n").split("\n"), 1):
        line = line.strip(" \t")
        if not line:
            continue
        name, colon, said = line.partition(":")
        name = name.strip(" \t")
        if not colon:
            return None, (n, "a setting is written like showGrid: no")
        if name not in KNOWN:
            near = next((k for k in KNOWN if k.lower() == name.lower()), None)
            return None, (n, f"there is no setting {name}" + (f"; did you mean {near}?" if near else ""))
        if name in out:
            return None, (n, f"{name} stands here twice")
        v = value(name, said.strip(" \t"))
        if v is None or not fits(name, v):
            want = KNOWN[name]
            return None, (n, f"{name} wants " + (want if isinstance(want, str) else " or ".join(f'"{w}"' for w in want)))
        out[name] = v
    wrong = misplaced(out)
    return (None, (next(n for n, line in enumerate(text.replace("\r\n", "\n").split("\n"), 1) if line.partition(":")[0].strip(" \t") == wrong[0]), wrong[1])) if wrong else (out, None)


def misplaced(told):
    """(a setting this product doesn't have, what to say about it), or None"""
    product = told.get("product")
    for k, v in told.items():
        for those, of in ((IN_GEOMETRY, GEOMETRY), (IN_SPACE, SPACE)):
            if k in those and product != of:
                return k, f'only a graph with `product: "{of}"` has {k}'
    if "viewport" in told and ("zmin" in told["viewport"]) != (product == SPACE):
        return "viewport", "a graph in space needs z, too: x -5 to 5, y -5 to 5, z -5 to 5" if product == SPACE else f'z -5 to 5 is only for a graph with `product: "{SPACE}"`'
    return None


def write(told):
    def dump(v):
        if isinstance(v, dict):
            return ", ".join(f"{a} {dump(v[a + 'min'])} to {dump(v[a + 'max'])}" for a in "xyz" if a + "min" in v)
        return ("no", "yes")[v] if type(v) is bool else ", ".join(map(dump, v)) if isinstance(v, list) else json.dumps(v, ensure_ascii=False)
    return "".join(f"{k}: {dump(v)}\n" for k, v in told.items())


def put(rest, told):
    """graph.json with the settings in it"""
    paper = dict(rest.get("graph") or {})
    for k, v in told.items():
        if k != "randomSeed":
            paper[k] = v
    if told.get("product") == SPACE:
        paper["threeDMode"] = True                            # Desmos says it twice
    kept = paper.get("__v12ViewportLatexStash")               # Desmos keeps the view a second time, as text
    if "viewport" in told and isinstance(kept, dict):
        def same(s):
            try:
                return float(kept.get(s)) == told["viewport"][s]
            except (TypeError, ValueError):
                return False
        paper["__v12ViewportLatexStash"] = {**kept, **{s: json.dumps(told["viewport"][s]) for s in told["viewport"] if not same(s)}}
    rest = {**rest, "graph": paper}
    if "randomSeed" in told:
        rest["randomSeed"] = told["randomSeed"]
    return rest


def elsewhere(text, there):
    """is an end of the viewport a formula, or not where its text says?"""
    v = float(text) if re.fullmatch(r"-?[0-9]*\.?[0-9]+(e-?[0-9]+)?", text) else None
    return v is None or is_number(there) and abs(v - there) > 1e-9 * max(1, abs(v))


def take(rest):
    """(the settings of a graph, what is left for graph.json)"""
    paper = rest.get("graph")
    if not isinstance(paper, dict):
        return {}, rest
    told = {k: paper[k] for k in KNOWN if k in paper and k != "randomSeed" and fits(k, paper[k])}
    if told.get("product") == SPACE and paper.get("threeDMode") is not True:
        told.pop("product")                                   # nothing Desmos writes
    ends = paper.get("__v12ViewportLatexStash")
    if isinstance(ends, dict) and any(isinstance(v, str) and elsewhere(v, (paper.get("viewport") or {}).get(k)) for k, v in ends.items()):
        told.pop("viewport", None)                            # an end is a formula, like \frac{s_{ize}}{2}, and changes with it: only Desmos's own text says that
    while wrong := misplaced(told):
        told.pop(wrong[0])
    dropped = {"threeDMode"} if told.get("product") == SPACE else set()
    if fits("randomSeed", rest.get("randomSeed")):
        told["randomSeed"] = rest["randomSeed"]
    return told, {**{k: v for k, v in rest.items() if k != "randomSeed" or k not in told}, "graph": {k: v for k, v in paper.items() if k not in told and k not in dropped}}
