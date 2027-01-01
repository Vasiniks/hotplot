r"""Greek letters and the signs of LaTeX: \phi is φ, \le is <=, \sin is sin.

A Greek letter can start a name or be one, like any other letter (all were tried in Desmos). Desmos itself only reads \phi, so the graph
has that. π, τ, θ and ∞ alone are what they are in Desmos: pi, tau, theta, infinity."""
import re

GREEK = {"alpha": "α", "beta": "β", "gamma": "γ", "delta": "δ", "epsilon": "ε", "varepsilon": "ϵ", "zeta": "ζ", "eta": "η", "theta": "θ",
         "vartheta": "ϑ", "iota": "ι", "kappa": "κ", "lambda": "λ", "mu": "μ", "nu": "ν", "xi": "ξ", "pi": "π", "varpi": "ϖ", "rho": "ρ",
         "varrho": "ϱ", "sigma": "σ", "varsigma": "ς", "tau": "τ", "upsilon": "υ", "phi": "φ", "varphi": "ϕ", "chi": "χ", "psi": "ψ",
         "omega": "ω", "Gamma": "Γ", "Delta": "Δ", "Theta": "Θ", "Lambda": "Λ", "Xi": "Ξ", "Pi": "Π", "Sigma": "Σ", "Upsilon": "Υ",
         "Phi": "Φ", "Psi": "Ψ", "Omega": "Ω"}
LETTER = "A-Za-z" + "".join(GREEK.values())                   # what a name can start with, for [ ] of an expression
OBJECT = "ȶ"                                                  # \token{12}, an object of a construction (Desmos Geometry), is ȶ_{12} between reading and writing
IN_GRAPH = LETTER + OBJECT                                   # what a name of a graph can start with
ALONE = {"π": "pi", "τ": "tau", "θ": "theta", "∞": "infinity"}
SIGNS = {"cdot": "*", "times": "*", "div": "/", "le": "<=", "leq": "<=", "ge": ">=", "geq": ">=", "ne": "!=", "neq": "!=", "to": "->",
         "rightarrow": "->", "infty": "infinity"}
TYPED = {"≤": "<=", "≥": ">=", "≠": "!=", "→": "->", "·": "*", "×": "*", "÷": "/", "−": "-", "∞": "infinity"}
_READ = re.compile(r"\\(" + "|".join(sorted(GREEK, key=len, reverse=True)) + r")(?![A-Za-z])(\s*)(?=(_)?)")
_WRITE = re.compile("([" + "".join(GREEK.values()) + "])(?=([A-Za-z])?)")
_OBJECT, _WRITTEN = re.compile(r"\\token\{([0-9]+)\}"), re.compile(OBJECT + r"_\{([0-9]+)\}")
_NAME = {v: k for k, v in GREEK.items()}
WORDS_OF_DESMOS = {"pi", "tau", "theta"}
NOT_FORMULA = {"text", "title", "name", "label", "id", "folderId", "color", "image_url", "type"}


def read_greek(latex):
    r"""\phi_{max} -> φ_{max}, in a formula of Desmos"""
    return _READ.sub(lambda m: m.group() if m.group(1) in WORDS_OF_DESMOS and not m.group(3) else GREEK[m.group(1)], read_objects(latex)) if "\\" in latex else latex


def read_objects(latex):
    r"""\token{12} -> ȶ_{12}"""
    return _OBJECT.sub(OBJECT + r"_{\1}", latex) if "\\token" in latex else latex


def write_objects(latex):
    r"""ȶ_{12} -> \token{12}"""
    return _WRITTEN.sub(r"\\token{\1}", latex) if OBJECT in latex else latex


def write_greek(latex):
    r"""φ_{max} -> \phi_{max}"""
    return latex if latex.isascii() else _WRITE.sub(lambda m: "\\" + _NAME[m.group(1)] + " " * bool(m.group(2)), write_objects(latex))


def for_desmos(x, key=None):
    """a graph with every formula in Desmos's own letters; texts stay"""
    if isinstance(x, dict):
        return {k: for_desmos(v, k) for k, v in x.items()}
    if isinstance(x, list):
        return [for_desmos(v, key) for v in x]
    return write_greek(x) if isinstance(x, str) and key not in NOT_FORMULA else x
