r"""Desmos formulas <-> syntax tree.

parse(latex, functions) gives a tree; show(tree) writes it back. show(parse(x)) is the NORMAL FORM of a formula. It
differs from x only in things that carry no meaning:
  1. white space ("\ " included);
  2. the sign of a product: none between a number and the name behind it ("2V_{A}"), \cdot everywhere else;
  3. parentheses that change nothing are dropped, missing ones never happen (the tree decides, see show());
  4. an action's bare row "a\to 1,b\to 2" gets its parentheses, and so does the one name after "\cos a_{1}";
  5. a case without a value ("\{a=1,0\}") gets the :1 Desmos means by it, an empty cell of a matrix its 0;
  6. a group of actions directly inside a group of actions, "(a\to 1,(b\to 2,c\to 3))", is one group (points can't stand
     inside a point, so nothing else looks like this);
  7. braces around a single sign are written out, "x^2" is "x^{2}" and "x^23" is "x^{2}3", as Desmos reads them;
  8. "\sin 2b" is "\sin(2b)" (loose()), "\sin^{2}x" is "\sin(x)^{2}", "\sin^{-1}x" is "\arcsin(x)", "5!" is "factorial(5)".
Everything else, down to how a number is written (.5 or 0.5), is kept.

read(latex, functions) never fails: a formula this file has no words for (f'', a regression ...), or one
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
  ("compare", [("call", "y", [names]), "=", body])   y(t)=2t, a curve of its own t: only as a whole formula (tree.py, curve_of)
"""
import re

from .signs import IN_GRAPH, read_greek, read_objects
from .tree import own_theta

TOKEN = re.compile(rf"""
    (?P<space>\s+|\\\ )
  | (?P<name>[{IN_GRAPH}]_\{{[A-Za-z0-9]+\}}|[{IN_GRAPH}]_[A-Za-z0-9])
  | (?P<begin>\\begin\{{bmatrix\}}) | (?P<finish>\\end\{{bmatrix\}}) | (?P<row>\\\\) | (?P<root>\\sqrt\[)
  | (?P<open>\\left(?:\(|\[|\\\{{|\|))
  | (?P<close>\\right(?:\)|\]|\\\}}|\|))
  | (?P<oper>\\operatorname\{{[a-zA-Z]+\}})
  | (?P<cmd>\\[a-zA-Z]+)
  | (?P<dots>\.\.\.)
  | (?P<num>\d+\.\d+|\d+\.(?!\.)|\d+|\.\d+)
  | (?P<letter>[{IN_GRAPH}])
  | (?P<sign>[-+=<>,:;&.^'{{}}_\]!])
""", re.X)
FUNCTIONS = {"max", "min", "sin", "cos", "tan", "arctan", "arcsin", "arccos", "log", "ln", "exp", "csc", "sec",
             "cot", "sinh", "cosh", "tanh", "coth", "gcd", "det"}   # \max(...)
ARC = {**{f: "arc" + f for f in ("sin", "cos", "tan", "csc", "sec", "cot", "sinh", "cosh", "tanh", "csch", "sech", "coth")}}
ARC.update({v: k for k, v in ARC.items()})                    # \sin^{-1} is \arcsin, and \arcsin^{-1} is \sin
LOOSE = {*ARC, "ln", "log"}                                   # these stand without brackets, too: \sin x
WORDS = {"pi": r"\pi", "tau": r"\tau", "theta": r"\theta", "infinity": r"\infty", "dt": r"\operatorname{dt}", "index": r"\operatorname{index}",
         "width": r"\operatorname{width}", "height": r"\operatorname{height}", "T": "T"}      # T: of A^T
WORD_OF = {v: k for k, v in WORDS.items()}
SUMS = {r"\sum", r"\prod", r"\int"}                         # with a loop: ("call", r"\sum", [("for", body, [(name, list of a range)])])
SLOPE = r"\derivative"                                        # \frac{d}{dx}: ("call", SLOPE, [body, ("name", "x")])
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
            if v != "+" or out and out[-1][0] not in ("open", "begin", "row") and out[-1][1] not in NO_VALUE:
                out.append((m.lastgroup, v))              # the + of +3 says nothing
        at = m.end()
    out.append(("end", ""))
    return mixed(braced(out))


def mixed(ts):
    r"""2\frac{1}{2} is two and a half, if whole numbers stand there. Between other factors Desmos doesn't take it"""
    n = 0
    while n < len(ts) - 8:
        k, v = ts[n]
        if k == "num" and "." not in v and ts[n + 1][1] == r"\frac" and [ts[m][1] for m in (n + 2, n + 4, n + 5, n + 7)] == ["{", "}"] * 2 and \
                all(ts[m][0] == "num" and "." not in ts[m][1] for m in (n + 3, n + 6)):
            before = ts[n - 1] if n else ("", "")
            if before[0] in ("name", "letter", "num", "close", "cmd", "oper") and before[1] not in (r"\cdot", r"\to", r"\le", r"\ge", r"\operatorname{for}", r"\operatorname{with}") or before[1] == "}" or \
                    ts[n + 8][0] == "num" or ts[n + 8][1] == r"\frac":
                raise FormulaError(f"{v} and a fraction")
            ts[n:n + 8] = [("open", r"\left("), (k, v), ("sign", "+"), *ts[n + 1:n + 8], ("close", r"\right)")]
            n += 9
        n += 1
    return ts


NO_VALUE = {"{", "...", ",", ":", ";", "&", "=", "<", ">", "+", "-", r"\cdot", r"\to", r"\le", r"\ge"}


def braced(ts):
    r"""x^2 is x^{2} and \frac12 is \frac{1}{2}, as Desmos reads it: of a number the first digit alone counts"""
    out, ts = [], ts[::-1]                                    # ts: the next one stands at the end

    def one():
        k, v = ts.pop()
        out.append((k, v))
        if v == "{":
            while ts[-1][1] != "}" and ts[-1][0] != "end":
                one()
            if ts[-1][0] != "end":
                out.append(ts.pop())
        elif k == "root":
            while ts[-1][1] != "]" and ts[-1][0] != "end":
                one()
            if ts[-1][0] != "end":
                out.append(ts.pop())
                wanted()
        else:
            for _ in range({"^": 1, "_": 1, r"\sqrt": 1, r"\frac": 2}.get(v, 0)):
                wanted()

    def wanted():
        k, v = ts[-1]
        if k == "num" and v[0] == ".":
            return
        if k in ("num", "letter") or v in SIGNS_ALONE or v == r"\frac":
            out.append(("sign", "{"))
            if k == "num" and len(v) > 1:
                ts[-1] = (k, v[1:])
                ts.append((k, v[0]))
            one()
            out.append(("sign", "}"))
        elif v == "{":
            one()
    while ts:
        one()
    return out


def group(xs):
    return ("group", [y for x in xs for y in (x[1] if x[0] == "group" else [x])])


class Parser:
    def __init__(self, text, functions):
        self.t, self.i, self.functions = tokens(text), 0, functions
        self.ends = -1                                        # where the dx of the integral stands that is being read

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
        if self.take(r"\theta"):                              # as a name of its own: own_theta()
            return "θ"
        if self.kind() not in ("name", "letter"):
            raise FormulaError(f"expected a name, found {self.peek()!r}")
        return self.next()

    def curve(self):
        """y(t)=2t, a whole formula: Desmos draws it as a curve of its own t, but y(3) is y times 3 everywhere"""
        if self.peek() not in ("x", "y") or self.t[self.i + 1][1] != r"\left(":
            return None
        start, y, own = self.i, self.next(), []
        while self.take("," if own else r"\left("):
            if self.kind() not in ("name", "letter") and self.peek() != r"\theta":
                break
            own.append(self.name())
        if not own or not self.take(r"\right)") or not self.take("="):
            self.i = start
            return None
        if y in own:
            raise FormulaError("x(x)=2 is a mistake in Desmos")
        body = self.sum()
        if self.peek() in COMPARE:
            self.i = start
            return None
        return ("compare", [("call", y, [("name", n) for n in own]), "=", own_theta(body, own)])

    def whole(self):
        x = self.clause(self.curve())
        if self.peek() == ",":
            xs = [x]
            while self.take(","):
                xs.append(self.clause())
            if any(y[0] in ("num", "word", "op", "neg", "abs", "list", "compare") or y[0] == "call" and y[1][0] == "\\" for y in xs):
                raise FormulaError("only actions stand beside each other without brackets")
            x = group(xs)
        if self.kind() != "end":
            raise FormulaError(f"left over: {''.join(v for _, v in self.t[self.i:])[:60]!r}")
        return x

    def clause(self, x=None):
        """a value or an action, with any `for` / `with` behind it"""
        x = x or self.compare()
        while self.peek() in (r"\operatorname{for}", r"\operatorname{with}"):
            word = self.next()[14:-1]
            binds = [self.binding()]
            while self.peek() == "," and (self.t[self.i + 1][0] in ("name", "letter") or self.t[self.i + 1][1] == r"\theta") and self.t[self.i + 2][1] == "=":
                self.next()
                binds.append(self.binding())
            x = (word, own_theta(x, [n for n, _ in binds]), binds)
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
        while self.i != self.ends:
            if self.kind() == "num" == self.t[self.i - 1][0]:
                raise FormulaError("Desmos reads 2 3 as 23")
            if self.take(r"\cdot"):
                a = ("op", "*", a, ("neg", self.power()) if self.take("-") else self.power())
            elif self.factor_follows():
                a = ("op", "*", a, self.power())
            else:
                break
        return a

    def factor_follows(self):
        return self.kind() in ("name", "letter", "num", "open", "oper", "cmd", "begin", "root") and self.peek() not in (
            r"\operatorname{for}", r"\operatorname{with}", r"\to", r"\le", r"\ge", r"\cdot")

    def loose(self, f):
        r"""what \sin without brackets is taken of: all factors that follow, \sin 2bc is \sin(2bc). With anything but numbers, names and
        sums and fractions of them in it Desmos wants brackets: \sin b\cos b is a mistake there"""
        first, a = self.i, None
        while self.i != self.ends:
            if a and self.take(r"\cdot"):
                a = ("op", "*", a, self.power())
            elif self.factor_follows():
                a = ("op", "*", a, self.power()) if a else self.power()
            else:
                break
        clear, before = a and self.peek() != r"\left(", ("cmd", f)
        for n in range(first, self.i):
            k, v = self.t[n]
            plain = k in ("num", "name", "letter", "close") or k == "sign" and v not in ("!", ".", "'", ",") or v in WORD_OF or v in (r"\frac", r"\cdot", r"\left(")
            minus = v == "-" and before[1] in ("{", r"\left(") and not (self.t[n - 2][1] == "^" and self.t[n + 2][1] == "}")
            clear = clear and plain and not minus and not (v == r"\left(" and (n == first or before[0] in ("name", "letter")) or k == "num" == before[0])
            before = k, v
        if not clear:
            raise FormulaError(f"{f} without brackets")
        return a

    def power(self):
        a = self.atom()
        while True:
            if self.take("^"):
                a = ("op", "^", a, self.in_braces())
                if self.peek() == "^":
                    raise FormulaError("two powers on top of each other")
            elif self.take("!"):
                a = ("call", r"\factorial", [a])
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

    def in_braces(self):
        self.need("{")
        a = self.sum()
        self.need("}")
        return a

    def integral(self):
        r"""the body behind \int_{0}^{1}, up to its own dx, which is the first one that doesn't belong to an integral inside"""
        at, deep, inside, before = self.i, 0, 0, self.ends
        while deep or inside or self.t[at][1] != "d" or self.t[at + 1][0] not in ("name", "letter") and self.t[at + 1][1] != r"\theta":
            k, v = self.t[at]
            if k == "end" or deep < 0:
                raise FormulaError("an integral without its dx")
            deep += (k in ("open", "begin", "root") or v == "{") - (k in ("close", "finish") or v in ("}", "]"))
            if not deep:
                inside += (v == r"\int") - (v == "d" and self.t[at + 1][0] in ("name", "letter"))
            at += 1
        self.ends = at
        body = self.signed()
        if self.i != at:
            raise FormulaError("an integral is of a product")
        self.i, self.ends = at + 1, before
        n = self.name()
        return own_theta(body, [n]), n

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
                self.i += 5                                   # \frac{d}{dx}x^{2}, whether or not something is called d
                n = ("word", "theta") if self.take(r"\theta") else ("name", self.name())
                self.need("}")
                return ("call", SLOPE, [self.signed(), n])
            return ("op", "/", self.in_braces(), self.in_braces())
        if v == r"\sqrt" and self.peek() == "{":
            return ("call", r"\sqrt", [self.in_braces()])
        if k == "root":                                       # \sqrt[3]{x}
            n = self.sum()
            self.need("]")
            return ("call", r"\nthroot", [self.in_braces(), n])
        if v in SUMS and self.take("_"):                      # \sum_{k=1}^{10}body: the body goes as far as the product does
            if v == r"\int":
                low = self.in_braces()
                self.need("^")
                high = self.in_braces()
                body, n = self.integral()
            else:
                self.need("{")
                n, low = self.binding()
                self.need("}")
                self.need("^")
                high = self.in_braces()
                body = own_theta(self.signed(), [n])
            return ("call", v, [("for", body, [(n, ("list", [("range", low, high)]))])])
        if v in WORD_OF:
            return ("word", WORD_OF[v])
        if k in ("oper", "cmd"):
            f = v[14:-1] if k == "oper" else v[1:]
            if k == "cmd" and f not in FUNCTIONS and f != "arg":
                raise FormulaError(f"unknown command {v}")
            f, base, power = {"sgn": "sign"}.get(f, f), [], None
            if v == r"\log" and self.take("_"):               # \log_{2}(8)
                base = [self.in_braces()]
            if f in LOOSE and self.take("^"):                 # \sin^{2}x is \sin(x)^{2}, but \sin^{-1}x is \arcsin(x)
                power = self.in_braces()
                if power == ("neg", ("num", "1")) and f in ARC:
                    f, power = ARC[f], None
                elif power != ("num", "2"):
                    raise FormulaError(f"{v} to another power than 2")
            if self.peek() != r"\left(" and f not in LOOSE:
                raise FormulaError(f"{v} without parentheses")
            xs = self.args() if self.peek() == r"\left(" else [self.loose(v)]
            if base and len(xs) != 1:
                raise FormulaError("a logarithm of several values")
            x = ("call", "\\" + f, [*xs, *base])
            return ("op", "^", x, power) if power else x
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
    if k == "neg" or k == "call" and (x[1] in SUMS or x[1] == SLOPE):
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
    if f == SLOPE and len(x[2]) == 2:
        return r"\frac{d}{d" + show(x[2][1]).strip() + "}" + show(x[2][0], 6)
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


SIGNS_ALONE = {r"\pi", r"\tau", r"\theta", r"\infty"}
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

DEFINE = re.compile(r"(?:\\ |\s)*(NAME)(?:\\left\((OWN(?:,OWN)*)\\right\))?=(?!=)(.*)$".replace("OWN", r"(?:NAME|\\theta\s*)").replace("NAME", rf"[{IN_GRAPH}](?:_\{{[A-Za-z0-9]+\}})?"), re.S)
THETA = re.compile(r"\\theta(?![A-Za-z])\s*")


def split_define(latex):
    """(name, [parameters] or None, body) of a definition, else (None, None, latex)"""
    latex = read_greek(latex)
    m = DEFINE.match(latex)
    if not m or m.group(1) in ("x", "y", "e") or m.group(1) == "r" and m.group(2) is None:          # y=2x is a line to draw, not a definition
        return None, None, latex
    own = None if m.group(2) is None else THETA.sub("θ", m.group(2)).split(",")
    return m.group(1), own, THETA.sub("θ", m.group(3)) if own and "θ" in own else m.group(3)


BONE = {r"\arg": r"\operatorname{arg}", r"\operatorname{sgn}": r"\operatorname{sign}", r"\theta": "θ", "!": r"\operatorname{factorial}"}


def operator(v):
    r"""sin of \sin and of \operatorname{sin}"""
    return v[14:-1] if v.startswith(r"\operatorname{") else v[1:]


def bones(text):
    """the tokens of a formula without what the normal form may change"""
    out = []
    for _, v in tokens(text):
        if v in (r"\left(", r"\right)", r"\cdot"):
            continue
        if out and out[-1] in EMPTY_AFTER and v in EMPTY_BEFORE:      # an empty cell of a matrix
            out.append("0")
        out.append("\\" + operator(v) if operator(v) in FUNCTIONS else BONE.get(v, v))
        if out[-5:] == ["^", "{", "-", "1", "}"] and operator(out[-6:][0]) in ARC:
            out[-6:] = [function(ARC[operator(out[-6])])]
    return re.sub(r" : 1(?= (,|\\right\\\}))", "", " ".join(out))


def moves(text):
    r"""does the normal form put a sign elsewhere: the ! of 5!, the power of \sin^{2}x?"""
    ts = [v for _, v in tokens(text)]

    def powered(n):
        if ts[n] == "}":                                      # \log_{2}^{2}
            while n > 0 and ts[n] != "{":
                n -= 1
            n -= 2
        return n >= 0 and ts[n][0] == "\\" and operator(ts[n]) in LOOSE
    return "!" in ts or any(v == "^" and n and powered(n - 1) for n, v in enumerate(ts))


def same_bones(new, old):
    a, b = bones(new), bones(old)
    return a == b or moves(old) and sorted(a.split()) == sorted(b.split())


def raw(text):
    """a formula kept as it is, with the names in it marked"""
    text = read_objects(text)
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
        if parse(s, functions) == x and same_bones(s, text):
            return x
    except (FormulaError, IndexError):
        pass
    return raw(text)


BARE = re.compile(r"(\\(?:left|right)(?![A-Za-z]))\s*(?:\\[{}|]|\S)|(\\sqrt\s*\[)|\\[{}]|\\[A-Za-z]+|\\.|[()\[\]*]|_([A-Za-z0-9])|[<>]=", re.S)
PAIRS = {"(": ")", "[": "]", "\\{": "\\}"}


def proper(text):
    """(1,2), a_1 and 2*3 as Desmos itself writes them, which takes both; what it can't read stays"""
    waits, bad = [], []

    def f(m):
        v = m.group()
        if m.group(1) == "\\left" or m.group(2):
            waits.append("sqrt" if m.group(2) else "left")
        elif m.group(1):
            if not waits or waits.pop() != "left":
                bad.append(v)
        elif m.group(3):
            return "_{" + m.group(3) + "}"
        elif v in PAIRS:
            waits.append(PAIRS[v])
            return "\\left" + v
        elif v in (")", "]", "\\}"):
            top = waits.pop() if waits else ""
            if top == "sqrt" and v == "]":
                return v
            if top != v:
                bad.append(v)
            return "\\right" + v
        return {"*": "\\cdot ", "<=": "\\le ", ">=": "\\ge "}.get(v, v)
    new = BARE.sub(f, text)
    if new == text or bad or waits:
        return text
    name, _, body = split_define(new)
    return text if read(body)[0] in ("latex", "compare" if name else "") else new    # f(x)=x=2 is half typed


def normal(latex, functions):
    name, params, body = split_define(latex)
    head = "" if name is None else name + ("" if params is None else r"\left(" + ",".join(params) + r"\right)") + "="
    return head + show(read(body, functions))
