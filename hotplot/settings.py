"""graph.settings: the graph's own settings, one on each line under the name Desmos has for it. They count more than what graph.json says.

    viewport: x -10 to 10, y -7.5 to 7.5
    showGrid: no
    xAxisLabel: "seconds"
    randomSeed: "4fb60753e26dda14ebb332e2fbf33115"
"""
import json
import re

FILE = "graph.settings"
SWITCH, STEP, WHOLE, TEXT = "yes or no", "a number above 0", "a whole number", 'a text in quotes: "abc"'
ARROWS, SCALES = ("NONE", "POSITIVE", "BOTH"), ("linear", "logarithmic")
VIEW = "what is seen: x -10 to 10, y -10 to 10"
KNOWN = {"viewport": VIEW, "showGrid": SWITCH, "showXAxis": SWITCH, "showYAxis": SWITCH, "xAxisNumbers": SWITCH, "yAxisNumbers": SWITCH, "polarNumbers": SWITCH,
         "xAxisStep": STEP, "yAxisStep": STEP, "xAxisMinorSubdivisions": WHOLE, "yAxisMinorSubdivisions": WHOLE, "xAxisArrowMode": ARROWS, "yAxisArrowMode": ARROWS,
         "xAxisLabel": TEXT, "yAxisLabel": TEXT, "xAxisScale": SCALES, "yAxisScale": SCALES, "polarMode": SWITCH, "degreeMode": SWITCH, "squareAxes": SWITCH,
         "restrictGridToFirstQuadrant": SWITCH, "userLockedViewport": SWITCH, "complex": SWITCH, "randomSeed": TEXT}
SIDES = ("xmin", "ymin", "xmax", "ymax")
NUMBER = re.compile(r"-?[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?")


def is_number(v):
    return type(v) in (int, float) and v not in (float("inf"), float("-inf")) and v == v


def fits(name, v):
    want = KNOWN[name]
    if want is VIEW:
        return isinstance(v, dict) and set(v) == set(SIDES) and all(is_number(x) for x in v.values()) and v["xmin"] < v["xmax"] and v["ymin"] < v["ymax"]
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
        if len(parts) != 2 or any(len(p) != 4 or p[0] != axis or p[2] != "to" for p, axis in zip(parts, "xy")):
            return None
        (_, a, _, b), (_, c, _, d) = parts
        return dict(zip(SIDES, map(number, (a, c, b, d))))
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
    return out, None


def write(told):
    dump = lambda v: ("no", "yes")[v] if type(v) is bool else json.dumps(v, ensure_ascii=False)  # noqa: E731
    return "".join(f"{k}: " + ("x {xmin} to {xmax}, y {ymin} to {ymax}".format(**{s: dump(v[s]) for s in SIDES}) if k == "viewport" else dump(v)) + "\n"
                   for k, v in told.items())


def put(rest, told):
    """graph.json with the settings in it"""
    paper = dict(rest.get("graph") or {})
    for k, v in told.items():
        if k != "randomSeed":
            paper[k] = v
    kept = paper.get("__v12ViewportLatexStash")               # Desmos keeps the view a second time, as text
    if "viewport" in told and isinstance(kept, dict):
        def same(s):
            try:
                return float(kept.get(s)) == told["viewport"][s]
            except (TypeError, ValueError):
                return False
        paper["__v12ViewportLatexStash"] = {**kept, **{s: json.dumps(told["viewport"][s]) for s in SIDES if not same(s)}}
    rest = {**rest, "graph": paper}
    if "randomSeed" in told:
        rest["randomSeed"] = told["randomSeed"]
    return rest


def take(rest):
    """(the settings of a graph, what is left for graph.json)"""
    paper = rest.get("graph")
    if not isinstance(paper, dict):
        return {}, rest
    told = {k: paper[k] for k in KNOWN if k in paper and k != "randomSeed" and fits(k, paper[k])}
    if fits("randomSeed", rest.get("randomSeed")):
        told["randomSeed"] = rest["randomSeed"]
    return told, {**{k: v for k, v in rest.items() if k != "randomSeed" or k not in told}, "graph": {k: v for k, v in paper.items() if k not in told}}
