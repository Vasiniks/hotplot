r"""Desmos formulas <-> syntax tree.

parse(latex, functions) gives a tree; show(tree) writes it back. show(parse(x)) is the NORMAL FORM of a formula. It
differs from x only in things that carry no meaning:
  1. white space ("\ " included);
  2. the sign of a product: none between a number and the name behind it ("2V_{A}"), \cdot everywhere else;
  3. parentheses that change nothing are dropped, missing ones never happen (the tree decides, see show());
  4. an action's bare row "a\to 1,b\to 2" gets its parentheses, and so does the one name after "\cos a_{1}";
  5. a case without a value ("\{a=1,0\}") gets the :1 Desmos means by it, an empty cell of a matrix its 0;
  6. a group of actions directly inside a group of actions, "(a\to 1,(b\to 2,c\to 3))", is one group (points can't stand
     inside a point, so nothing else looks like this).
Everything else, down to how a number is written (.5 or 0.5), is kept.

read(latex, functions) never fails: a formula this file has no words for (\sum, \int, \alpha, a regression ...), or one
whose normal form would say anything else than the formula, is kept as it is: ("latex", [text, ("name", n), text ...]).

The tree: tuples whose first entry says what they are.
  ("num", "0.5")  ("name", "J_{Owned}")  ("word", "pi" | "infinity" | "dt" | "index" | "width")
  ("call", function name or built-in, [args])  ("slope", name, [args])     V'(t)
  ("op", "+" | "-" | "*" | "/" | "^", a, b)  ("neg", a)  ("abs", a)
  ("list", [items])  ("range", a, b)  ("at", list, [items])  ("member", a, "x" | "length" | ...)
  ("group", [items])                 a point (a,b) or a group of actions
  ("when", [(condition, value), ...], otherwise or None)            a piecewise
  ("compare", [a, "<", b, "=", c ...])  ("set", name, value)
  ("for", body, [(name, value), ...])  ("with", body, [(name, value), ...])
  ("dot", a, "cdf", [args])          a.cdf(1): a function behind a point, with more values
  ("matrix", [[cells of a row], ...])  ("grid", ("for", body, [rows, columns]))      [i+j for i=[1...2];j=[1...3]]
  ("at", a, [("cell", [rows], [columns])])        A[1;2]; none: all of them
"""
import re

from .signs import LETTER, read_greek

TOKEN = re.compile(rf"""
    (?P<space>\s+|\\\ )
  | (?P<name>[{LETTER}]_\{{[A-Za-z0-9]+\}}|[{LETTER}]_[A-Za-z0-9])
  | (?P<begin>\\begin\{{bmatrix\}}) | (?P<finish>\\end\{{bmatrix\}}) | (?P<row>\\\\) | (?P<root>\\sqrt\[)
  | (?P<open>\\left(?:\(|\[|\\\{{|\|))
  | (?P<close>\\right(?:\)|\]|\\\}}|\|))
  | (?P<oper>\\operatorname\{{[a-zA-Z]+\}})
  | (?P<cmd>\\[a-zA-Z]+)
  | (?P<dots>\.\.\.)
  | (?P<num>\d+\.\d+|\d+\.(?!\.)|\d+|\.\d+)
  | (?P<letter>[{LETTER}])
  | (?P<sign>[-+=<>,:;&.^'{{}}_\]])
""", re.X)
FUNCTIONS = {"max", "min", "sin", "cos", "tan", "arctan", "arcsin", "arccos", "log", "ln", "exp", "csc", "sec",
             "cot", "sinh", "cosh", "tanh", "coth", "gcd", "det"}   # \max(...)
WORDS = {"pi": r"\pi", "tau": r"\tau", "theta": r"\theta", "infinity": r"\infty", "dt": r"\operatorname{dt}", "index": r"\operatorname{index}",
         "width": r"\operatorname{width}", "height": r"\operatorname{height}", "T": "T"}      # T: of A^T
WORD_OF = {v: k for k, v in WORDS.items()}
SUMS = {r"\sum", r"\prod", r"\int"}                         # with a loop: ("call", r"\sum", [("for", body, [(name, list of a range)])])
COMPARE = {"=": "=", "<": "<", ">": ">", r"\le": "<=", r"\ge": ">="}
COMPARE_LATEX = {"=": "=", "<": "<", ">": ">", "<=": r"\le ", ">=": r"\ge "}


class FormulaError(Exception):
    pass


def tokens(text):
    out, at, text = [], 0, read_greek(text)
    while at < len(text):
        m = TOKEN.match(text, at)
        if not m:
            raise FormulaError(f"cannot read {text[at:at + 30]!r} (after {text[max(0, at - 30):at]!r})")
        if m.lastgroup != "space":
            v = m.group()
            if m.lastgroup == "name" and "{" not in v:
                v = v[0] + "_{" + v[2:] + "}"
            out.append((m.lastgroup, v))
        at = m.end()
    out.append(("end", ""))
    return out


def group(xs):
    return ("group", [y for x in xs for y in (x[1] if x[0] == "group" else [x])])


class Parser:
    sums = False                                            # True: read \sum too. Its text comes out with brackets, so an import leaves it as it is

    def __init__(self, text, functions):
        self.t, self.i, self.functions = tokens(text), 0, functions

    def peek(self):
        return self.t[self.i][1]

    def kind(self):
        return self.t[self.i][0]

    def next(self):
        self.i += 1
        return self.t[self.i - 1][1]

    def take(self, v):
        if self.peek() == v and self.kind() != "end":
            self.i += 1
            return True
        return False

    def need(self, v):
        if not self.take(v):
            near = "".join(x for _, x in self.t[max(0, self.i - 12):self.i + 6])
            raise FormulaError(f"expected {v!r}, found {self.peek()!r} near {near!r}")

    def name(self):
        if self.kind() not in ("name", "letter"):
            raise FormulaError(f"expected a name, found {self.peek()!r}")
        return self.next()

    def whole(self):
        x = self.clause()
        if self.peek() == ",":
            xs = [x]
            while self.take(","):
                xs.append(self.clause())
            x = group(xs)
        if self.kind() != "end":
            raise FormulaError(f"left over: {''.join(v for _, v in self.t[self.i:])[:60]!r}")
        return x

    def clause(self):
        """a value or an action, with any `for` / `with` behind it"""
        x = self.compare()
        while self.peek() in (r"\operatorname{for}", r"\operatorname{with}"):
            word = self.next()[14:-1]
            binds = [self.binding()]
            while self.peek() == "," and self.t[self.i + 1][0] in ("name", "letter") and self.t[self.i + 2][1] == "=":
                self.next()
                binds.append(self.binding())
            x = (word, x, binds)
        return x

    def binding(self):
        n = self.name()
        self.need("=")
        return (n, self.sum())

    def compare(self):
        a = self.sum()
        if self.peek() == r"\to":
            if a[0] != "name":
                raise FormulaError("only a name can be assigned")
            self.next()
            return ("set", a[1], self.sum())
        if self.peek() in COMPARE:
            parts = [a]
            while self.peek() in COMPARE:
                parts += [COMPARE[self.next()], self.sum()]
            return ("compare", parts)
        return a

    def sum(self):
        if self.take("-"):
            a = ("neg", self.product())
        else:
            a = self.product()
        while self.peek() in ("+", "-"):
            op = self.next()
            a = ("op", op, a, self.signed())
        return a

    def signed(self):
        return ("neg", self.product()) if self.take("-") else self.product()

    def product(self):
        a = self.power()
        while True:
            if self.take(r"\cdot"):
                a = ("op", "*", a, ("neg", self.power()) if self.take("-") else self.power())
            elif self.kind() in ("name", "letter", "num", "open", "oper", "cmd", "begin", "root") and self.peek() not in (
                    r"\operatorname{for}", r"\operatorname{with}", r"\to", r"\le", r"\ge", r"\cdot"):
                if self.peek() == r"\left|" or self.kind() != "":
                    a = ("op", "*", a, self.power())
            else:
                return a

    def power(self):
        a = self.atom()
        while True:
            if self.take("^"):
                self.need("{")
                b = self.sum()
                self.need("}")
                a = ("op", "^", a, b)
            elif self.take(r"\left["):
                a = ("at", a, self.places())
            elif self.take("."):
                w = self.next()
                w = w[14:-1] if w.startswith(r"\operatorname") else w.lstrip("\\")
                a = ("dot", a, w, self.args()) if self.peek() == r"\left(" and w not in ("x", "y", "z") else ("member", a, w)
            else:
                return a

    def items(self, end):
        out = self.some(end)
        self.need(end)
        return out

    def some(self, *ends):
        """the values before one of these signs"""
        out = []
        while self.peek() not in ends:
            if out:
                self.need(",")
            x = self.clause()
            if self.take("..."):
                x = ("range", x, None if self.peek() in ends else self.sum())
            out.append(x)
        return out

    def places(self):
        """what stands in L[2] or A[1;2]"""
        out = self.some(";", r"\right]")
        if self.take(";"):
            out = [("cell", out, self.some(r"\right]"))]
        self.need(r"\right]")
        return out

    def square(self):
        """a list, or a matrix that is worked out: [i+j for i=[1...2];j=[1...3]]"""
        out = self.some(";", r"\right]")
        if self.take(";"):
            if len(out) != 1 or out[0][0] != "for" or len(out[0][2]) != 1:
                raise FormulaError("a ; in a list")
            out = ("grid", (*out[0][:2], [*out[0][2], self.binding()]))
        self.need(r"\right]")
        return out if isinstance(out, tuple) else ("list", out)

    def matrix(self):
        rows = [[]]
        while True:
            rows[-1].append(("num", "0") if self.kind() in ("row", "finish") or self.peek() == "&" else self.sum())
            if self.take("&"):
                continue
            if self.kind() == "finish":
                self.next()
                return ("matrix", rows)
            self.need(r"\\")
            rows.append([])

    def args(self):
        self.need(r"\left(")
        return self.items(r"\right)")

    def atom(self):
        k, v = self.t[self.i]
        self.i += 1
        if k == "num":
            return ("num", v)
        if k in ("name", "letter"):
            if self.peek() == "'":
                self.next()
                return ("slope", v, self.args())
            if v in self.functions and self.peek() == r"\left(":
                return ("call", v, self.args())
            return ("name", v)
        if v == r"\left(":
            xs = self.items(r"\right)")
            return xs[0] if len(xs) == 1 else group(xs)
        if v == r"\left[":
            return self.square()
        if k == "begin":
            return self.matrix()
        if v == r"\left|":
            a = self.sum()
            self.need(r"\right|")
            return ("abs", a)
        if v == r"\left\{":
            cases, other = [], None
            while True:
                c = self.clause()
                if self.take(":"):
                    cases.append((c, self.clause()))
                elif c[0] == "compare":
                    cases.append((c, ("num", "1")))
                else:
                    other = c
                if self.take(r"\right\}"):
                    return ("when", cases, other)
                self.need(",")
                if other is not None:
                    raise FormulaError("a piecewise goes on after its last value")
        if v == r"\frac":
            if [t[1] for t in self.t[self.i:self.i + 5]] == ["{", "d", "}", "{", "d"] and self.t[self.i + 5][1] != "}":
                raise FormulaError("a slope d/dx, and not d divided by d times x")
            self.need("{")
            a = self.sum()
            self.need("}")
            self.need("{")
            b = self.sum()
            self.need("}")
            return ("op", "/", a, b)
        if v == r"\sqrt" and self.take("{"):
            a = self.sum()
            self.need("}")
            return ("call", r"\sqrt", [a])
        if k == "root":                                       # \sqrt[3]{x}
            n = self.sum()
            self.need("]")
            self.need("{")
            a = self.sum()
            self.need("}")
            return ("call", r"\nthroot", [a, n])
        if v == r"\log" and self.take("_"):                   # \log_{2}(8)
            self.need("{")
            n = self.sum()
            self.need("}")
            xs = self.args()
            if len(xs) != 1:
                raise FormulaError("a logarithm of several values")
            return ("call", v, [*xs, n])
        if self.sums and v in (r"\sum", r"\prod") and self.take("_"):       # \sum_{k=1}^{10}body: the body goes as far as the product does
            self.need("{")
            n, low = self.binding()
            self.need("}")
            self.need("^")
            self.need("{")
            high = self.sum()
            self.need("}")
            return ("call", v, [("for", self.product(), [(n, ("list", [("range", low, high)]))])])
        if v in WORD_OF:
            return ("word", WORD_OF[v])
        if k in ("oper", "cmd"):
            f = v[14:-1] if k == "oper" else v[1:]
            if k == "cmd" and f not in FUNCTIONS and f != "arg":
                raise FormulaError(f"unknown command {v}")
            if self.peek() != r"\left(" and k == "cmd" and self.kind() in ("name", "letter"):
                return ("call", "\\" + f, [("name", self.next())])       # \cos a_{1}: one name
            if self.peek() != r"\left(":
                raise FormulaError(f"{v} without parentheses")
            return ("call", "\\" + f, self.args())
        raise FormulaError(f"did not expect {v!r}")


def parse(text, functions=()):
    return Parser(text, functions).whole()


# how tightly a tree holds together: what needs parentheses inside what
def level(x):
    k = x[0]
    if k in ("for", "with"):
        return 0
    if k in ("compare", "set"):
        return 1
    if k == "neg" or k == "call" and x[1] in SUMS:
        return 2
    if k == "op":
        return {"+": 2, "-": 2, "*": 3, "/": 3, "^": 5}[x[1]]
    return 6


def show(x, least=0):
    s = SHOW[x[0]](x)
    lv = level(x)
    if x[0] == "op" and x[1] == "/":
        lv = 4                                  # \frac{}{} is a unit in a product; ^ [ . need it in parentheses
    return s if lv >= least else r"\left(" + s + r"\right)"


def commas(xs):
    # a `for` / `with` may stand bare only when it is alone in its brackets: a comma would end or extend it
    return ",".join(show(x, 0 if len(xs) == 1 else 1) for x in xs)


def show_op(x):
    _, op, a, b = x
    if op == "/":
        return r"\frac{" + show(a, 2) + "}{" + show(b, 2) + "}"
    if op == "^":
        return show(a, 6) + "^{" + show(b, 2) + "}"
    if op == "*":
        right = show(b, 4)
        if a[0] == "num" and right[0].isalpha():
            return a[1] + right
        return show(a, 3) + (r"\cdot" if right[0] == "\\" else r"\cdot ") + right
    return show(a, 2) + op + show(b, 3)


def show_when(x):
    parts = [show(c, 1) + ":" + show(v, 1) for c, v in x[1]]
    return r"\left\{" + ",".join(parts + ([] if x[2] is None else [show(x[2], 1)])) + r"\right\}"


def show_sum(x):
    """\\sum_{k=1}^{10}..., from the loop it is kept as"""
    _, body, [(n, (_, [(_, low, high)]))] = x[2][0]
    return f"{x[1]}_{{" + (n + "=" if x[1] != r"\int" else "") + show(low, 2) + "}^{" + show(high, 2) + "}" + show(body, 6) + ("d" + n if x[1] == r"\int" else "")


def show_call(x):
    f = x[1]
    if f in SUMS:
        return show_sum(x)
    if f == r"\sqrt":
        return r"\sqrt{" + show(x[2][0], 2) + "}"
    if f == r"\nthroot" and len(x[2]) == 2:
        return r"\sqrt[" + show(x[2][1], 2) + "]{" + show(x[2][0], 2) + "}"
    if f == r"\log" and len(x[2]) == 2:
        return r"\log_{" + show(x[2][1], 2) + r"}\left(" + show(x[2][0], 1) + r"\right)"
    if f[0] == "\\":
        f = f if f[1:] in FUNCTIONS else r"\operatorname{" + f[1:] + "}"
    return f + r"\left(" + commas(x[2]) + r"\right)"


def function(f):
    """as it stands behind a point: .x .\max .\operatorname{total}"""
    return f if len(f) == 1 else "\\" + f if f in FUNCTIONS else r"\operatorname{" + f + "}"


EMPTY_AFTER, EMPTY_BEFORE = {r"\begin{bmatrix}", "&", r"\\"}, {"&", r"\\", r"\end{bmatrix}"}


def show_loops(x):
    return show(x[1], 1) + r"\operatorname{" + x[0] + "}" + ",".join(n + "=" + show(v, 2) for n, v in x[2])


def show_grid(x):
    _, body, [(a, rows), (b, columns)] = x[1]
    return r"\left[" + show(body, 1) + r"\operatorname{for}" + a + "=" + show(rows, 2) + ";" + b + "=" + show(columns, 2) + r"\right]"


SHOW = {
    "latex": lambda x: "".join(p if isinstance(p, str) else p[1] for p in x[1]),
    "num": lambda x: x[1],
    "name": lambda x: x[1],
    "word": lambda x: WORDS[x[1]] + (" " if WORDS[x[1]][-1] not in "}T" else ""),
    "call": show_call,
    "slope": lambda x: x[1] + r"'\left(" + commas(x[2]) + r"\right)",
    "op": show_op,
    "neg": lambda x: "-" + show(x[1], 3),
    "abs": lambda x: r"\left|" + show(x[1], 2) + r"\right|",
    "list": lambda x: r"\left[" + commas(x[1]) + r"\right]",
    "range": lambda x: show(x[1], 2) + "..." + ("" if x[2] is None else show(x[2], 2)),
    "at": lambda x: show(x[1], 6) + r"\left[" + commas(x[2]) + r"\right]",
    "member": lambda x: show(x[1], 7 if x[1][0] == "num" else 6) + "." + function(x[2]),
    "dot": lambda x: show(x[1], 7 if x[1][0] == "num" else 6) + "." + function(x[2]) + r"\left(" + commas(x[3]) + r"\right)",
    "matrix": lambda x: r"\begin{bmatrix}" + r"\\".join("&".join(show(y, 2) for y in row) for row in x[1]) + r"\end{bmatrix}",
    "grid": show_grid,
    "cell": lambda x: commas(x[1]) + ";" + commas(x[2]),
    "group": lambda x: r"\left(" + commas(x[1]) + r"\right)",
    "when": show_when,
    "compare": lambda x: "".join(COMPARE_LATEX[p] if isinstance(p, str) else show(p, 2) for p in x[1]),
    "set": lambda x: x[1] + r"\to " + show(x[2], 2),
    "for": show_loops,
    "with": show_loops,
}

DEFINE = re.compile(r"(?:\\ |\s)*(NAME)(?:\\left\((NAME(?:,NAME)*)\\right\))?=(?!=)(.*)$".replace("NAME", rf"[{LETTER}](?:_\{{[A-Za-z0-9]+\}})?"), re.S)


def split_define(latex):
    """(name, [parameters] or None, body) of a definition, else (None, None, latex)"""
    latex = read_greek(latex)
    m = DEFINE.match(latex)
    if not m or m.group(1) in ("x", "y", "r", "e"):          # y=2x is a line to draw, not a definition
        return None, None, latex
    return m.group(1), None if m.group(2) is None else m.group(2).split(","), m.group(3)


def bones(text):
    """the tokens of a formula without what the normal form may change"""
    out = []
    for _, v in tokens(text):
        if v in (r"\left(", r"\right)", r"\cdot"):
            continue
        if out and out[-1] in EMPTY_AFTER and v in EMPTY_BEFORE:      # an empty cell of a matrix
            out.append("0")
        out.append({r"\arg": r"\operatorname{arg}", r"\operatorname{det}": r"\det"}.get(v, v))
    return re.sub(r" : 1(?= (,|\\right\\\}))", "", " ".join(out))


def raw(text):
    """a formula kept as it is, with the names in it marked"""
    parts, at, plain = [], 0, ""
    while at < len(text):
        m = TOKEN.match(text, at)
        v = m.group() if m else text[at]
        if m and (m.lastgroup == "name" or m.lastgroup == "letter" and (at == 0 or text[at - 1] not in "_\\" or text[at - 2:at] == r"\\")):
            parts += [plain, ("name", v if len(v) == 1 or "{" in v else v[0] + "_{" + v[2:] + "}")]
            plain = ""
        else:
            plain += v
        at += len(v)
    x = ("latex", [p for p in parts + [plain] if p])
    return x if show(x) == text else ("latex", [text])


def read(text, functions=()):
    try:
        x = parse(text, functions)
        s = show(x)
        if parse(s, functions) == x and bones(s) == bones(text):
            return x
    except (FormulaError, IndexError):
        pass
    return raw(text)


def normal(latex, functions):
    name, params, body = split_define(latex)
    head = "" if name is None else name + ("" if params is None else r"\left(" + ",".join(params) + r"\right)") + "="
    return head + show(read(body, functions))
