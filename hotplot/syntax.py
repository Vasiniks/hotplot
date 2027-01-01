"""The text of a .plot file <-> declarations. Formulas are the trees of formula.py, with the names of the source in them.

read(text, file) -> [declaration]      write([declaration]) -> text      read(write(d)) == d
A declaration is a dict: kind, name, params, body, fields, slider, shown, items (of a folder), line, file.
Kinds: "define" (with "var", "params"), "draw", "action", "image", "folder", "note", "every", "include", "raw", and those that
stand for several: "enum", "table" (with "rows"), "record", "when" (with "cond") (groups.py), "part", "use", "sequence" (parts.py).
The language itself: plugin/skills/hotplot.
"""
import json
import difflib
import re

from .fragile import FRAGILE
from .signs import ALONE, GREEK, LETTER, SIGNS, TYPED
from .tree import Held, each_formula, own_theta, thetas

BUILTINS = set("""max min sin cos tan csc sec cot arctan arcsin arccos arccsc arcsec arccot sinh cosh tanh csch sech coth
arcsinh arccosh arctanh log ln exp floor ceil round mod sign abs sqrt nCr nPr lcm gcd join sort shuffle unique random
total length count mean median quantile quartile stdev stdevp var varp cov covp mad corr spearman stats polygon rgb hsv
okhsv oklab oklch lab distance midpoint repeat normaldist tdist poissondist binomialdist uniformdist pdf cdf inversecdf
histogram dotplot boxplot segment line ray vector circle arc angle directedangle triangle center radius area perimeter
vertices segments dilate rotate translate reflect start end unit intersection coterminal tone real imag conj arg
erf""".split())
YIELDS = set("""derivative nthroot arccsch arcsech arccoth det trace rref rank rows columns transpose chisqdist geodist discretedist ztest ttest zproptest
chisqtest chisqgof tscore null pleft pright score dof stderr conf lower upper estimate
parallel perpendicular anglebisector glider angles directedangles supplement sphere""".split())      # functions of Desmos, too, but no reserved words: what a program itself calls so comes first (build.py, given_back)
WORDS = {"pi", "tau", "theta", "infinity", "dt", "index", "width", "height"}
RANGES = ("domain", "parametricDomain", "polarDomain", "parametricDomain3Du", "parametricDomain3Dv", "parametricDomain3Dr", "parametricDomain3Dphi")          # options that go from here to there
SYNTAX = set("if then else for in with and or not match when enum table record layers sequence test var fcn draw action image "
             "folder include every raw latex json yes no to".split())
RESERVED = BUILTINS | WORDS | SYNTAX | {"sum", "product", "integral"}
COLORS = {"red": "#c74440", "blue": "#2d70b3", "green": "#388c46", "purple": "#6042a6", "orange": "#fa7e19", "black": "#000000"}


def colored(text):
    """"#ff8800" in a formula is rgb(255, 136, 0); None: no color"""
    if re.fullmatch(r"#(?:[0-9a-fA-F]{3}){1,2}", text):
        digits = text[1:] if len(text) == 7 else "".join(c * 2 for c in text[1:])
        return ("call", "\\rgb", [("num", str(int(digits[k:k + 2], 16))) for k in (0, 2, 4)])
    return None


CURVE = ("x", "y", "r")                                       # y = x^2 is a curve, not a definition of y
WIDE = 116
TODAY = {"number": "num", **dict.fromkeys(("numbers", "points", "colors", "shapes"), "list")}      # types as they were called until 2026-12-28: read, and `tidy` writes the new ones
TYPES = {"num", "point", "color", "shape", "list", "matrix", "action", "part", "quote", *TODAY}      # may stand in front of a name; quote: of a text
OLD_SIGNS = {"##": 'write quote "text", not ##', '"': "write quote in front of a text of its own", "\\n": "break the line in the text itself, without \\n",
             "\\": "leave out the \\: a line goes on inside of brackets, or when the next one starts with a sign",
             "#": 'nobody sees a comment in Desmos: write quote "text" on a line of its own, or leave it out'}      # read as well, but `check --strict` asks for what is written today
MARK, EMPTY = "\ue000", "\ue001"                               # stand for a line break in a text, and an empty row of one, until its indentation is known
STEP = 4
OWN = {"clamp": (3, 3)}                                     # functions of the language that Desmos hasn't: how many values they take
LOGIC = 1.2                                                   # how tightly a condition must hold together: see level()

TOKEN = re.compile(rf"""
    (?P<space>[ \t]+) | (?P<comment>\#.*) | (?P<goes_on>\\[ \t]*(?:\#.*)?$)
  | (?P<text>"(?:[^"\\]|\\.)*")
  | (?P<num>\d+\.\d+|\d+\.(?!\.)|\d+|\.\d+)
  | (?P<name>[{LETTER}]_[A-Za-z0-9]+|[{LETTER}][A-Za-z0-9]*)
  | (?P<latex>\\[A-Za-z]+) | (?P<typed>[{"".join(TYPED)}])
  | (?P<sign>\.\.\.?|->|==|!=|<=|>=|[-+*/^=<>(),;.:\[\]'])
""", re.X)
NOT_HERE = {"&&": "write `and` instead of &&", "||": "write `or` instead of ||", "!": "write `not` instead of !",
            "{": "blocks have no { }: indent the lines under it by four spaces", "}": "blocks have no { }: indentation shows where they end",
            "_": "a name has no _ (only one after its first letter, as in U_All): write moneyLeft for money_left",
            "%": "write mod(a, b) instead of a % b"}         # how other languages say it
OPEN_TEXT = re.compile(r'"(?:[^"\\]|\\.)*')               # a text without its closing quote
SIGNS_ON = {"+", "-", "*", "/", "^", ",", "==", "!=", "<", ">", "<=", ">=", ".", "...", "->", "=", ")", "]"}
WORDS_ON = {"then", "else", "for", "with", "in", "and", "or"}
ENDS_ON = {"and", "or", "not", "+", "-", "*", "/", "^", ",", "==", "!=", "<", ">", "<=", ">=", "=", "->", "then", "else", "in", "with", "for", "if"}


def token(m):
    r"""(kind, text) of a match of TOKEN; None for what says nothing; a text: what is wrong with it"""
    k, v = m.lastgroup, m.group()
    if k in ("space", "comment") or v in (r"\left", r"\right"):
        return None
    if k == "typed":
        v = TYPED[v]
    elif k == "latex":
        w = v[1:]
        v = SIGNS.get(w) or GREEK.get(w) or (w if w in BUILTINS or w in YIELDS or w in WORDS else None)
        if v is None:
            near = difflib.get_close_matches(w, [*GREEK, *SIGNS, *BUILTINS], 1, 0.7)
            return f"there is no \\{w} here" + (f" (did you mean \\{near[0]}?)" if near else ": \\ writes a Greek letter such as \\phi, or goes on in the next line")
    if v == "..":                                             # [1..5] is [1...5], as Desmos writes it
        v = "..."
    if k == "name":
        v = v.replace("_", "")                                # U_All is UAll
    return ("name" if v[0].isalpha() else "sign" if k != "num" and k != "text" else k), ALONE.get(v, v)


class SourceError(Exception):
    def __init__(self, message, file=None, line=None):
        super().__init__(f"{file}:{line}: {message}" if file else message)
        self.message, self.file, self.line = message, file, line


# ------------------------------------------------------------------------------------------------ lines
class Line:
    def __init__(self, indent, number, tokens=None, note=None):
        self.indent, self.number, self.tokens, self.note, self.under = indent, number, tokens, note, []
        self.does = False                                     # name =  with actions under it
        self.said = None                                      # the type written in front of the name: point P = ...

    @property
    def is_quote(self):
        return self.note is not None or self.said == "quote"


OTHER_WORDS = {**dict.fromkeys(("int", "float", "double"), "write num NAME = ..."), "bool": "write var NAME = no (or yes)", "boolean": "write var NAME = no (or yes)",
               **dict.fromkeys(("mat", "Matrix"), "write matrix NAME = [1, 2; 3, 4]"),
               "string": "there are no texts as values: a text stands in a label or a title", "str": "there are no texts as values: a text stands in a label or a title",
               **dict.fromkeys(("let", "const"), "write the type in front: num NAME = ..., or var NAME = ... if actions change it"),
               **dict.fromkeys(("def", "function", "func", "fn"), "write fcn NAME(a, b) = ..."), "class": "write part NAME(a, b) with its lines under it",
               "return": "leave out return: the last line of a function is its value"}      # how other languages say it


def typed(tokens):
    """does a type stand in front of a definition? point P = ..., action go = ..."""
    return len(tokens) > 2 and tokens[0][0] == tokens[1][0] == "name" and tokens[0][1] in TYPES and looks_defined(tokens[1:])


def lines_of(text, file, groups=None):
    """the lines of a file as a tree (line.under: the lines indented below it), lines that go on joined.
    groups: gets (first row, last row, their text as one, the old signs in it, does it end with \\) of what is read in one piece, without that \\"""
    groups = [] if groups is None else groups
    opened = []                                               # [(line, "random(")] the brackets that are open
    out, depth, blank, more = [], 0, True, False              # more: the line above ended with \ (it goes on here)
    rows = list(enumerate(text.replace("\r\n", "\n").split("\n"), 1))[::-1]
    while rows:
        number, row = rows.pop()
        bare = row.strip()
        if more and (not bare or bare.startswith("#")):
            raise SourceError("the line above ends with \\, so it must go on here", file, number)
        if not bare:
            blank = True
            continue
        indent = len(row) - len(row.lstrip(" "))
        if depth == 0 and row.lstrip(" ").startswith("\t"):
            raise SourceError("a tab: indent with spaces", file, number)
        if depth == 0 and bare.startswith("##"):
            note = row.lstrip(" ")[2:]
            if out and out[-1].note is not None and not blank and out[-1].indent == indent:
                out[-1].note.append(note)
            else:
                out.append(Line(indent, number, note=[note]))
            blank = False
            groups.append((number, number, row, ["##"], False))
            continue
        tokens, at, first_row, old = [], indent, number, []
        while at < len(row):
            m = TOKEN.match(row, at)
            if not m and row[at] == '"':
                end = OPEN_TEXT.match(row, at).end()
                if row[end:].strip() == "\\" and rows:         # "a text \  goes on in the next line, without its indentation
                    number, after_it = rows.pop()
                    row = row[:end] + after_it.lstrip(" ")
                    old.append("\\")
                    continue
                step = indent + STEP * (at > indent)          # a text goes on under its first line, one step further in than the row it starts in
                if end < len(row) or not rows or rows[-1][1].strip() and len(rows[-1][1]) - len(rows[-1][1].lstrip(" ")) < step:
                    raise SourceError('this text has no closing " (it may go on in the next line, ' + ("four spaces further in" if at > indent else "under its first one") + ")", file, number)
                number, after_it = rows.pop()
                row += "\n" + after_it[step:]
                continue
            if not m:
                raise SourceError(next((say for sign, say in NOT_HERE.items() if row.startswith(sign, at)), f"cannot read {row[at:at + 20]!r}"), file, number)
            if m.lastgroup == "goes_on":
                old.append("\\")
                break
            if m.lastgroup == "comment":
                old.append("#")
            elif m.lastgroup == "text" and re.search(r"(?<!\\)(?:\\\\)*\\n", m.group()):
                old.append("\\n")
            t = token(m)
            if isinstance(t, str):
                raise SourceError(t, file, number)
            if t:
                tokens.append((*t, number))
            at = m.end()
        goes_on = at < len(row)
        groups.append((first_row, number, row[:at], old, goes_on))
        if not tokens and not goes_on:
            continue
        blank, said = False, None
        if depth == 0 and not more and [t[0] for t in tokens[-1:]] == ["text"]:
            if len(tokens) == 2 and tokens[0][:2] == ("name", "quote"):
                said = tokens.pop(0)[1]
            elif len(tokens) == 1 and not goes_on and out and [t[:2] for t in out[-1].tokens or ()] == [("name", "quote")] and indent > out[-1].indent:
                out[-1].tokens, out[-1].said = tokens, "quote"      # quote  with its text under it
                continue
        if depth == 0 and not more and typed(tokens):         # everything below reads the line as if it weren't there
            said = tokens.pop(0)[1]
        last = out[-1] if out else None
        on = depth > 0 or more
        more = goes_on
        if not on and last and last.tokens and tokens:
            if last.tokens[-1][1] == "," and tokens[0][1] in ("if", "match") and indent == last.indent and heads_block(tokens) and any(v == "->" for _, v, _ in last.tokens):
                last.tokens.pop()                             # a -> 1,  and then an `if` with lines under it: the comma says nothing
            first, end = tokens[0], last.tokens[-1]
            block, words = heads_block(last.tokens) and not (last.tokens[0][1] == "if" and (declares(out) or among_steps(out))), outside(last.tokens)
            case = "match" in words or len(tokens) > 1 and first[1] == "else" and tokens[1][1] == ":"
            on = not case and indent > last.indent and (first[0] == "sign" and first[1] in SIGNS_ON or
                                                        first[0] == "name" and first[1] in WORDS_ON and not block)
            on = on or not case and indent == last.indent and first[1] == "else" and words[:1] == ["if"] and not block
            on = on or indent == last.indent and first[:2] == ("name", "for")      # no line can start with it: the loop of the value above
            step = end[1] == "=" and [k for k, _, _ in tokens[:2]] == ["name", "sign"] and tokens[1][1] == "="
            step = step or end[1] == "=" and len(tokens) == 1 and first[1] in SUMS      # sum by itself: its parts and loops stand around it
            if end[1] == "=" and indent > last.indent and writes_below([(number, row), *rows[::-1]], last.indent):
                step = last.does = True
            on = on or end[0] in ("sign", "name") and end[1] in ENDS_ON and not (block and end[1] in ("else", ":")) and not step
        if on:
            last.tokens += tokens
        else:
            out.append(Line(indent, first_row, tokens))
            out[-1].said = said
        for n, (k, v, line) in enumerate(tokens):
            if k == "sign":
                if v == ";" and (not opened or opened[-1][1][-1] != "["):
                    raise SourceError("no ; is needed: one statement a line", file, line)
                depth += (v in "([") - (v in ")]")
                if v in "([":
                    opened.append((line, (tokens[n - 1][1] if n and tokens[n - 1][0] == "name" else "") + v))
                elif v in ")]" and opened:
                    opened.pop()
        if depth < 0:
            raise SourceError("a bracket closes that was never opened", file, number)
    if more:
        raise SourceError("the last line ends with \\, but nothing follows", file, number)
    if depth:
        line, what = opened[0]
        raise SourceError(f"{what} is never closed: there is a {')' if what[-1] == '(' else ']'} missing", file, line)
    top, stack = [], []
    for x in out:
        while stack and stack[-1].indent >= x.indent:
            stack.pop()
        level = stack[-1].under if stack else top
        if level and level[0].indent != x.indent:
            raise SourceError("this line is indented differently from the lines it belongs to", file, x.number)
        if not stack and x.indent:
            raise SourceError("this line is indented, but nothing stands above it", file, x.number)
        level.append(x)
        stack.append(x)
    return top


def writes_below(rows, indent):
    """does a -> stand in the lines that belong to a line indented by `indent`? (a click under a drawing is its option)"""
    inside = False                                            # a text that goes on from the row above
    for _, row in rows:
        if inside:
            m = re.match(r'(?:[^"\\]|\\.)*"', row)
            if not m:
                continue
            row, inside = " " * (indent + 1) + row[m.end():], False
        bare = row.strip()
        inside = re.sub(r'"(?:[^"\\]|\\.)*"|#.*', "", bare).count('"') == 1
        if not bare or bare[0] == "#":
            continue
        if len(row) - len(row.lstrip(" ")) <= indent or re.match(r"click\s*:", bare):
            return False
        if "->" in re.sub(r'"(?:[^"\\]|\\.)*"?|#.*', "", bare):
            return True
    return False


def outside(tokens):
    """the words of a line that stand outside of brackets"""
    depth, words = 0, []
    for k, v, _ in tokens:
        depth += k == "sign" and (v in "([") - (v in ")]")
        if k == "name" and not depth:
            words.append(v)
    return words


def declares(out):
    """does the last line stand where definitions stand (so its `if` is a value, not a step of an action)?"""
    at = out[-1].indent
    for x in reversed(out):
        if x.indent < at and x.tokens:
            if x.tokens[0][1] not in ("folder", "when") and not is_title(x.tokens) and not heads_part(x.tokens):
                return False
            at = x.indent
    return True


def among_steps(out):
    """does the last line stand under `name =`, with names for parts above it? Then its `if` is the value, not a step of an action"""
    head = next((x for x in reversed(out) if x.indent < out[-1].indent and x.tokens), None)
    return head is not None and head.tokens[-1][1] == "=" and not head.does


def is_title(tokens):
    """a line of words alone, or one text: with things under it, it is a folder"""
    return bool(tokens) and (len(tokens) == 1 and tokens[0][0] == "text" or all(t[0] == "name" and t[1] not in SYNTAX | {"ticker"} for t in tokens))


def loops_with_equals(text):
    """for k in list -> for k = list, in the text itself: everything else stays as it is"""
    rows, found, now = text.split("\n"), [], []               # now: the loops around this place: [brackets that are open, is its next name one of a loop]
    spots, depth, in_text = [], 0, False
    for n, row in enumerate(rows):
        at = 0
        if in_text:                                           # a text that goes on from the line above
            m = re.match(r'(?:[^"\\]|\\.)*"', row)
            if not m:
                continue
            at, in_text = m.end(), False
        while at < len(row):
            m = TOKEN.match(row, at)
            if not m:
                in_text = row[at] == '"'
                break
            if m.lastgroup not in ("space", "comment", "goes_on"):
                spots.append((m.group(), n, at))
            at = m.end()
    for i, (v, n, at) in enumerate(spots):
        if v in "([":
            depth += 1
        elif v in ")]":
            depth -= 1
            while now and now[-1] > depth:
                now.pop()
        elif v == "for" and i + 2 < len(spots) and spots[i + 2][0] == "in":
            found.append(spots[i + 2][1:])
            now.append(depth)
        elif v in ("for", "with", "then", "else") and now and now[-1] == depth:
            now.pop()
        elif v in (",", ";") and now and now[-1] == depth and i + 2 < len(spots) and spots[i + 2][0] == "in":
            found.append(spots[i + 2][1:])
    for n, at in reversed(found):
        rows[n] = rows[n][:at] + "=" + rows[n][at + 2:]
    return "\n".join(rows)


def heads_part(tokens):
    """part button(text, place):   with what it is made of under it"""
    return len(tokens) > 2 and tokens[0][:2] == ("name", "part") and tokens[1][0] == "name" and tokens[2][1] == "("


def heads_block(tokens):
    """does this line open a block of statements?"""
    words = outside(tokens)
    k, v, _ = tokens[0]
    if heads_part(tokens) or (k, v) == ("name", "sequence") and len(tokens) > 1 and tokens[1][0] == "name":
        return True
    if "match" in words:
        return True
    if tokens[-1][1] == ":" and tokens[-1][0] == "sign" or v == "else" and len(tokens) == 1:
        return True
    if k == "name" and v in ("enum", "table", "record") and tokens[1:] and tokens[1][0] == "name":
        return len(tokens) == 2
    return k == "name" and (v == "ticker" and len(tokens) == 1 or v in ("action", "every", "with", "folder", "when") or v in ("if", "else") and "then" not in words)


SUMS = {"sum": r"\sum", "product": r"\prod", "integral": r"\int"}
SUM_OF = {v: k for k, v in SUMS.items()}


def summed(word, n, low, high, body):
    """a sum is a call of \\sum with a loop in it, so everything that knows loops knows its name. A sum of a list is the list of the sums"""
    if body[0] == "for":
        return ("for", summed(word, n, low, high, body[1]), body[2])
    return ("call", SUMS[word], [("for", body, [(n, ("list", [("range", low, high)]))])])


# ------------------------------------------------------------------------------------------------ reading
class Reader:
    """one line's tokens"""

    def __init__(self, tokens, file, number, loops=None):
        self.file, self.asked = file, False
        self.loops = [] if loops is None else loops           # the lines with `for k in list`, the other way to write `for k = list`
        self.t = tokens + [("end", "", tokens[-1][2] if tokens else number)]
        self.i = 0

    def fail(self, message):
        raise SourceError(message, self.file, self.t[self.i][2])

    def kind(self, ahead=0):
        return self.t[min(self.i + ahead, len(self.t) - 1)][0]

    def peek(self, ahead=0):
        k, v, _ = self.t[min(self.i + ahead, len(self.t) - 1)]
        return v if k in ("sign", "name") else None

    def here(self):
        return self.t[self.i][1] or "the end of the line"

    def take(self, v):
        if self.peek() == v:
            self.i += 1
            return True
        return False

    def need(self, v):
        if not self.take(v):
            self.fail(f"expected '{v}', found '{self.here()}'")

    def end(self):
        if self.kind() != "end":
            (_, v, _), (k, w, _) = self.t[self.i], self.t[self.i - 1]
            if v == "elif":
                self.fail("write `else if` instead of elif")
            if v in ("+", "-", "*", "/") and self.peek(1) == "=":
                self.fail(f"write `{w} -> {w} {v} ...` instead of {v}=")
            self.fail(f"did not expect '{self.here()}' here")

    def ident(self, what="a name"):
        k, v, _ = self.t[self.i]
        if k != "name":
            self.fail(f"expected {what}, found '{self.here()}'")
        if v == "if":
            self.fail("an `if` inside a formula needs brackets: (if ... then ... else ...)")
        if v in SUMS and what == "a value":
            self.fail(f"{v} runs over a loop: {v}(k = 1, 10, k^2)" + ("; to add up a list, write total(list)" if v == "sum" else ""))
        if v in RESERVED:
            self.fail(f"'{v}' is a word of the language, not {what}")
        self.i += 1
        return v

    def string(self):
        if self.kind() != "text":
            self.fail("expected a text in quotes")
        self.i += 1
        return said(self.t[self.i - 1][1])

    def properties_next(self):
        return self.peek() == "(" and self.kind(1) == "name" and self.peek(2) == ":"

    # ---- values
    def value(self):
        """a value with any `for` / `with` behind it"""
        x = self.choice()
        while self.peek() in ("for", "with"):
            word, binds = self.bindings()
            x = (word, x, binds)
        return x

    def bindings(self):
        """for a = [1, 2], b = [3, 4]   with a = 1, b = 2: (word, [(name, value)])"""
        word = self.peek()
        self.i += 1
        sign = self.peek(1) if word == "for" and self.peek(1) == "in" else "="
        binds = [self.binding(word)]
        while self.peek() == "," and self.kind(1) == "name" and self.peek(2) == sign:
            self.i += 1
            binds.append(self.binding(word))
        if word == "for" and self.peek() == "if":
            self.fail("a loop has no `if`: pick from the list, list[list > 2]")
        return word, binds

    def own(self, what="a name"):
        """a name for a loop, a sum or a parameter: theta may be one"""
        return "theta" if self.take("theta") else self.ident(what)

    def binding(self, word):
        n = self.own()
        if word == "for" and self.take("in"):                 # for k in [1, 2]: read, but Tidy up writes `=`
            self.loops.append(self.t[self.i - 1][2])
        else:
            self.need("=")
        return (n, self.choice())

    def logic(self, word="or"):
        """a or b and not c > d"""
        if word == "not":
            return ("not", self.logic("not")) if self.take("not") else self.compare()
        under = {"or": "and", "and": "not"}[word]
        xs = [self.logic(under)]
        while self.take(word):
            xs.append(self.logic(under))
        return xs[0] if len(xs) == 1 else (word, xs)

    def condition(self):
        """after `if`: a = b compares, too, and names may follow it: if a = b with a = 1 for b in [1, 2] then ..."""
        self.asked, before = True, self.asked
        c = self.logic()
        self.asked = before
        return c

    def choice(self):
        if not self.take("if"):
            return self.logic()
        cases, other, names = [], None, []
        while True:
            c = self.condition()
            while self.peek() in ("for", "with"):
                names.append(self.bindings())
            self.need("then")
            cases.append((c, self.logic()))
            if not self.take("else"):
                break
            if self.take("if"):
                continue
            other = self.logic()
            break
        x = ("when", cases, other)
        for word, binds in names:                             # they count for the whole choice
            x = (word, x, binds)
        return x

    SIGNS = {"==": "=", "<": "<", ">": ">", "<=": "<=", ">=": ">="}

    def compare(self, equation=False):
        a = self.sum()
        signs = {**self.SIGNS, "=": "="} if equation or self.asked else self.SIGNS
        if self.peek() in signs:
            parts = [a]
            while self.peek() in signs:
                parts.append(signs[self.peek()])
                self.i += 1
                parts.append(self.sum())
            return ("compare", parts)
        if self.take("!="):
            return ("differs", a, self.sum())
        if self.take("in"):                                   # 3 in owned
            return ("in", a, self.sum())
        if self.peek() == "not" and self.peek(1) == "in":
            self.i += 2
            return ("not", ("in", a, self.sum()))
        if self.peek() == "=":
            self.fail("use == to compare" + (f". If {a[1]} = ... is meant as a step, it stands on a line above the if, not inside it" if a[0] == "name" else ""))
        return a

    def signed(self):
        return ("neg", self.product()) if self.take("-") else self.product()

    def sum(self):
        a = self.signed()
        while self.peek() in ("+", "-"):
            op = self.peek()
            self.i += 1
            a = ("op", op, a, self.signed())
        return a

    def product(self):
        a = self.beside(self.power())
        while self.peek() in ("*", "/"):
            op = self.peek()
            self.i += 1
            b = ("neg", self.power()) if self.take("-") else self.power()
            if op == "/" and self.touches():
                self.fail("1 / 2x can be read in two ways: write 1 / (2 * x) or 1 / 2 * x")
            a = self.beside(("op", op, a, b))
        return a

    def touches(self):
        """2(a + b), 2x, a b, (a + b)(c + d): a product without its sign"""
        k, v, _ = self.t[self.i - 1]
        if self.kind() == "name":                             # also: Scale f(x)
            return (k in ("num", "name") or k == "sign" and v in (")", "]")) and self.peek() not in SYNTAX and self.peek() != "elif"
        return (k == "num" or k == "sign" and v in (")", "]")) and self.peek() == "(" and not self.properties_next()

    def beside(self, a):
        while self.touches():
            if self.t[self.i - 1][0] == "num" and self.i > 1 and self.t[self.i - 2][1] in ("^", "-") and a[0] == "op" and "^" in (a[1], a[3][1]):
                self.fail("a^2b can be read in two ways: write a^2 * b or a^(2 * b)")
            a = ("op", "*", a, self.power())
        return a

    def power(self):
        """2^3^2 is 2^(3^2), as people write it and as Desmos stacks it"""
        a = self.part()
        if self.take("^"):
            a = ("op", "^", a, ("neg", self.power()) if self.take("-") else self.power())
        return a

    def part(self):
        """a value with its [ ] and .x: they hold tighter than ^"""
        a = self.atom()
        while True:
            if self.take("["):
                a = ("at", a, self.places())
            elif self.take("."):
                k, v, _ = self.t[self.i]
                if k == "text" and a[0] == "name":            # jokers."Mime"
                    a = ("row", a[1], self.string())
                    continue
                if k != "name":
                    self.fail("expected x, y, length, total ... after the point")
                self.i += 1
                if self.peek() == "(" and v in BUILTINS | YIELDS and not self.properties_next():      # bell.cdf(0, 1). A part may have a function of that name, too (parts.py, Dots)
                    self.i += 1
                    a = ("dot", a, v, self.items(")"))
                    continue
                if self.peek() == "(" and a[0] in ("name", "member") and not self.properties_next():      # sell.size(2): a function of a part
                    self.i += 1
                    a = ("call", flat(a) + "." + v, self.items(")"))
                    continue
                a = ("member", a, v)
            else:
                return a

    def items(self, end):
        out = []
        if self.take(end):
            return out
        while True:
            out.append(self.item(end))
            if self.take(end):
                return out
            self.need(",")

    def item(self, *ends):
        x = self.value()
        return ("range", x, None if self.peek() in ends else self.sum()) if self.take("...") else x

    def places(self):
        """behind a [: the places in a list, or the rows ; columns of a matrix (none: all of them)"""
        found = [[]]
        while not self.take("]"):
            if self.take(";"):
                if len(found) == 2:
                    self.fail("a matrix has rows and columns, nothing more: A[row; column]")
                found.append([])
                continue
            if found[-1]:
                self.need(",")
            found[-1].append(self.item(";", "]"))
        return found[0] if len(found) == 1 else [("cell", *found)]

    def square(self):
        """behind a [: a list 1, 2], a matrix 1, 2; 3, 4] or one that is worked out: i * j for i = [1...3]; j = [1...4]]"""
        rows, flat_ = [[]], True                              # flat_: no ; yet
        if self.take("]"):
            return ("list", [])
        while True:
            at, x = self.i, self.item(";", "]")
            rows[-1].append(x)
            if self.peek() == ";" and x[0] == "for" and rows == [[x]]:
                self.i += 1
                x = ("grid", ("for", x[1], [*x[2], self.binding("for")]))
                if len(x[1][2]) != 2 or not self.take("]"):
                    self.fail("a matrix has two loops, one for its rows and one for its columns: [i * j for i = [1...3]; j = [1...4]]")
                return x
            flat_ = flat_ and self.peek() != ";"
            if not flat_ and any(y[0] in ("range", "for", "with") for y in rows[-1]):
                self.i = at
                self.fail("in a matrix every cell stands by itself: no ... and no loop")
            if self.take(";"):
                if self.take("]"):                            # [1, 2;] has one row
                    break
                rows.append([])
            elif self.take("]"):
                break
            else:
                self.need(",")
        return ("list", rows[0]) if flat_ else ("matrix", rows)

    def atom(self):
        k, v, _ = self.t[self.i]
        if k == "num":
            self.i += 1
            return ("num", v)
        if self.take("("):
            xs = self.items(")")
            return ("group", xs) if len(xs) != 1 else Held(xs[0]) if xs[0][0] == "call" or xs[0][:2] == ("op", "^") and xs[0][2][0] == "call" else xs[0]
        if self.take("["):
            return self.square()
        if k == "name":
            if v == "latex":                                  # a formula in Desmos's own writing
                self.i += 1
                return ("latex", marked(self.string()))
            if v in WORDS or v in ("yes", "no"):
                self.i += 1
                return ("word", v)
            if v in BUILTINS:
                self.i += 1
                self.need("(")
                xs = self.items(")")
                if v == "abs":
                    if len(xs) != 1:
                        self.fail("abs takes one value")
                    return ("abs", xs[0])
                return ("call", "\\" + v, xs)
            if v in SUMS and self.peek(1) == "(" and self.kind(2) == "name" and self.peek(3) == "=":      # sum(k = 1, 10, k^2)
                self.i += 2
                n, low = self.first()
                self.need(",")
                high = self.value()
                self.need(",")
                body = self.value()
                self.need(")")
                return summed(v, n, low, high, body)
            n = self.ident("a value")
            if self.take("'"):                                # the slope of a function: curve'(t)
                self.need("(")
                return ("slope", n, self.items(")"))
            if self.peek() == "(" and not self.properties_next():
                self.i += 1
                return ("call", "\\" * (n in FRAGILE or n in OWN or n in YIELDS) + n, self.items(")"))        # build.py gives it back to a definition of that name
            return ("name", n)
        if self.kind() == "text":
            color = colored(self.string())
            if color:
                return color
            self.i -= 1
            self.fail("a text can only stand in a label, a title, a picture or a color, not in a formula (Desmos has no texts as values). To choose between two texts, write two things, each with its own label and `show: condition`")
        two = (self.t[self.i - 1][1] if self.i else "") + self.here()
        if self.here() == "'":
            self.fail('a text stands in double quotes: "like this"')
        if two in ("**", "//"):
            self.fail("write ^ for a power" if two == "**" else "a comment starts with #")
        self.fail(f"expected a value, found '{self.here()}'")

    def first(self):
        """k = 1, where a sum starts"""
        n = self.own()
        self.need("=")
        return n, self.sum()

    # ---- properties
    def property(self, d, seen):
        """word: value"""
        k, name, line = self.t[self.i]
        if k != "name" or self.peek(1) != ":":
            self.fail("expected a property, like `color: red`")
        if name in seen:
            self.fail(f"{name} is written twice")
        seen.add(name)
        d.setdefault("lines", {})[name] = line
        self.i += 2
        if name == "slider":
            a = self.sum()
            self.need("to")
            d["slider"] = [a, self.sum()] + d.get("slider", [])[2:]
        elif name == "step":
            d["slider"] = d.get("slider", [("neg", ("word", "infinity")), ("word", "infinity")]) + [self.sum()]
        elif name == "click":
            if self.kind() != "end":                          # else: a block under it
                d["fields"]["click"] = self.actions()
        else:
            d["fields"][name] = self.string() if self.kind() == "text" else self.literal() or self.value()
            if name in RANGES and self.take("to"):
                d["fields"][name] = ("list", [d["fields"][name], self.sum()])

    def match(self):
        """`match x` where a value may start: x, else None"""
        return self.sum() if self.take("match") else None

    def literal(self):
        """yes, no, json "...": what isn't a formula"""
        if self.take("json"):
            try:
                return ("json", json.loads(self.string()))
            except ValueError as e:
                self.fail(f"not json: {e}")
        word = self.peek()
        return ("json", word == "yes") if word in ("yes", "no") and self.take(word) else None

    # ---- actions in one line: a -> 1, go, if c then b -> 2, c -> 3 else d
    def actions(self):
        out = [self.one_action()]
        while self.take(","):
            if self.kind() == "end" or self.peek() in ("else", ")"):
                break
            out.append(self.one_action())
        return flat_group(out)

    def one_action(self):
        if self.peek() == "(":
            self.i += 1
            x = self.actions()
            self.need(")")
            return x
        if self.peek() == "wait" and self.kind(1) in ("num", "name"):
            self.fail("wait stands on a line of its own right under a sequence: not in an action, and not inside an if")
        if not self.take("if"):
            return self.statement()
        cases, other = [], None
        while True:
            c = self.condition()
            self.need("then")
            cases.append((c, self.actions()))
            if not self.take("else"):
                break
            if not self.take("if"):
                other = self.actions()
                break
        return ("when", cases, other)

    # ---- one statement of an action that needs no block
    def statement(self):
        if self.take("latex"):
            return ("latex", marked(self.string()))
        n = self.ident("an action or `name -> value`")
        if self.take("."):
            return self.dotted(n)
        if self.take("->"):
            return ("set", n, self.value())
        if self.peek() == "(" and not self.properties_next():
            self.i += 1
            return ("call", n, self.items(")"))
        return ("name", n)

    def dotted(self, n):
        """held.price -> 5, held.add(price: 5), held.keep(held.price > 3)"""
        kind, part, _ = self.t[self.i]
        if kind != "name":
            self.fail(f"expected a name after the point, found '{self.here()}'")
        self.i += 1
        if self.take("->"):
            return ("set", f"{n}.{part}", self.value())
        if part == "keep" and self.take("("):
            c = self.value()
            self.need(")")
            return ("keep", n, c)
        if part == "add" and self.take("("):
            given = []
            while not self.take(")"):
                name = self.t[self.i][1]
                if self.kind() != "name" or self.peek(1) != ":":
                    self.fail(f"expected a list of the record and its new value, like `{n}.add(price: 5)`")
                self.i += 2
                given.append((name, self.value()))
                if self.peek() != ")":
                    self.need(",")
            return ("add", n, given)
        path = ("member", ("name", n), part)
        while self.peek() == "." and self.kind(1) == "name":      # dialog.ok.press
            path = ("member", path, self.t[self.i + 1][1])
            self.i += 2
        if self.take("->"):
            return ("set", flat(path), self.value())
        if part_of(path) and self.peek() == "(":              # sell.held.keep(...)
            self.i -= 1
            return self.dotted(flat(path[1]))
        if self.take("("):
            return ("call", flat(path), self.items(")"))
        if self.kind() == "end" or self.peek() in (",", ")", "else"):      # an action of a part or a sequence: payCards.stop
            return path
        self.fail(f"expected `{n}.{part} -> value`, `{n}.add(...)` or `{n}.keep(...)`")


def part_of(path):
    return path[2] in ("add", "keep") and path[1][0] == "member"


class File:
    def __init__(self, text, file):
        self.file = file
        self.groups = []
        self.top = lines_of(text, file, self.groups)
        self.given = ()                                       # the parameters of the part that is being read
        self.building = False                                 # in a construction, where everything is seen unless it says `show: no`
        self.old_loops = []                                   # the lines with `for k in list`
        self.old_words = []                                   # [(line, "numbers")]: types as they were called before

    def reader(self, line):
        return Reader(line.tokens, self.file, line.number, self.old_loops)

    def fail(self, line, message):
        raise SourceError(message, self.file, line.number)

    def declarations(self, lines):
        return [self.declaration(x) for x in lines]

    def declaration(self, x):
        n, w = len(self.old_loops), len(self.old_words)
        d = self.declared(x)
        each_formula(d, lambda x: own_theta(thetas(x), d.get("params") or () if d["kind"] != "part" else (), "theta"))
        if len(self.old_words) > w:
            d["words"] = self.old_words[w:]
        if len(self.old_loops) > n:
            d["loops"] = sorted(set(self.old_loops[n:]))
        return d

    def declared(self, x):
        d = {"line": x.number, "file": self.file}
        if x.said:
            d["typeWord"] = TODAY.get(x.said, x.said)
            if x.said in TODAY:
                self.old_words.append((x.number, x.said))
        if x.note is not None:
            if x.under:
                self.fail(x.under[0], "nothing can stand indented under a note")
            return {**d, "kind": "note", "text": unwrap(x.note)}
        if [t[:2] for t in x.tokens] == [("name", "quote")]:
            self.fail(x, 'write the text in quotes: quote "text", or under it if it has several lines')
        if x.said == "quote" and x.under:
            self.fail(x.under[0], "nothing can stand indented under a quote")
        if [t[1] for t in x.tokens[:1]] == ["part"] and x.under and re.fullmatch(r"part [a-z]\w*", " ".join(t[1] for t in x.tokens)):
            n = x.tokens[1][1]
            self.fail(x, f'a part needs brackets, also when it takes no values: part {n}()   (a folder with this title: "part {n}")')
        if [t[:2] for t in x.tokens] == [("name", "construction")] and x.under:
            return self.construction(d, x)
        if is_title(x.tokens) and any(y.is_quote or [t[0] for t in y.tokens[:1]] != ["name"] or [t[1] for t in y.tokens[1:2]] != [":"] for y in x.under):
            said = x.tokens[0] if x.tokens[0][0] == "text" else (*token(TOKEN.match('"' + " ".join(t[1] for t in x.tokens) + '"')), x.number)
            x.tokens = [("name", "folder", x.number), said]   # a title with things under it: folder "title"
        r = self.reader(x)
        if r.kind() == "text" and r.kind(1) == "end":         # "a text by itself" is a note, as in Desmos
            if x.under:
                self.fail(x.under[0], "nothing can stand indented under a quote")
            if not x.said:
                self.old_words.append((x.number, '"'))
            d.pop("typeWord", None)
            return {**d, "kind": "note", "text": r.string()}
        word = r.peek()
        if word == "part" and not x.said and r.kind(1) == "name":
            r.i += 1
            return self.part({**d, "kind": word}, r, x)
        if word in ("enum", "table", "record", "when", "sequence") and r.peek(1) != "=":
            r.i += 1
            return getattr(self, word)({**d, "kind": word}, r, x)
        used = self.use(d, r, x)
        if used:
            return used
        if r.kind() == "name" and r.kind(1) == "name" and word in OTHER_WORDS:
            r.fail(OTHER_WORDS[word].replace("NAME", r.t[r.i + 1][1]))
        if word in ("draw", "folder", "image", "include", "raw") and r.peek(1) == "=":
            r.ident()                                         # says that it can't be a name
        d["fields"] = {}
        if word in ("folder", "image", "include", "raw"):
            r.i += 1
            d.update(kind=word, name=r.string())
            if word == "raw":
                d["defines"] = []
                if r.take("("):
                    while not r.take(")"):
                        d["defines"].append(r.ident())
                        if r.peek() != ")":
                            r.need(",")
                r.need("=")
                v = r.literal()
                if v is None or not isinstance(v[1], dict):
                    r.fail('expected json "{...}"')
                d["json"] = v[1]
        elif word == "every" or word == "ticker" and r.kind(1) == "end":
            r.i += 1
            if word == "every":                               # `every tick`: how it was written before; tidy writes it anew
                r.need("tick")
            d["kind"] = "every"
        elif word == "action":
            r.i += 1
            d["kind"] = "action"
            if r.kind() == "text":
                d["name"], d["nameless"] = r.string(), True
            else:
                d["name"] = r.ident("the name of the action")
                if r.peek() == "(" and not r.properties_next():
                    d["params"] = self.params(r)
        elif r.kind() == "text" and r.peek(1) == ":":         # "flower": ...   a drawing with a title, which no formula can read
            d.update(kind="draw", name=r.string() or None)
            r.need(":")
            d["body"] = self.drawn(r)
        elif word == "draw":                                  # how it was written before `show: yes`; tidy writes it anew
            r.i += 1
            d.update(kind="draw", name=None, old="draw")
            var, fcn = r.take("var"), r.take("fcn")
            if r.kind() == "text":
                d["name"] = r.string()
                r.need(":")
                d["body"] = self.drawn(r)
            elif r.kind() == "name" and r.peek() not in CURVE and self.defines(r):
                d.update(shown=True, var=var, fcn=fcn)
                self.definition(d, r)
            else:
                d["body"] = self.drawn(r)
            if (var or fcn) and d["kind"] != "define":
                r.fail("var and fcn need a name: draw var place = (0, 0)")
        else:
            d.update(var=r.take("var"), fcn=r.take("fcn"))    # both may be left out: they only help the reader
            if d["var"] or d["fcn"] or self.defines(r) and (x.said or not is_curve(r.t)):
                if not (x.said or d["var"] or d["fcn"]):
                    d["bare"] = True                          # no type in front
                self.definition(d, r)
            else:                                             # y = sin(x)   x^2 + y^2 = 4   (1, 2): there to be seen
                if any(t[:2] == ("sign", "->") for t in r.t):
                    r.fail("something that happens needs a name: go = money -> 1")
                if r.kind() == "name" and r.peek(1) == ":":
                    r.fail(f"{word}: ... is an option: it stands indented under what it belongs to")
                if r.kind() not in ("name", "num") and r.peek() not in ("(", "[", "-") or word in SYNTAX and word not in ("if", "yes", "no", "not", "latex"):
                    r.fail(f"expected a definition (name = value), something to show, image, action, folder ..., found '{r.here()}'")
                for k in ("var", "fcn"):
                    del d[k]
                d.update(kind="draw", name=None, body=self.drawn(r))
        if d["kind"] in ("note", "include", "raw"):
            r.end()
        elif r.properties_next():
            r.fail(f"write options on lines of their own underneath, without brackets: {r.t[r.i + 1][1]}: ...")
        seen = set()
        r.end()
        rest, under = [], x.under
        if x.does:
            if d["kind"] != "define" or d.get("shown"):
                self.fail(x, "a drawing can't do something: give it `click: name -> value` instead")
            d["kind"] = "action"
            d.pop("steps", None)
        if d.pop("steps", False):                             # name(k) = and the steps to the value under it
            d["body"], under = self.steps(under, x)
        if "sum" in d:
            d["body"], under = self.sum_under(d.pop("sum"), under, x)
        if "of" in d:                                         # name = match ...: the cases stand under it
            d["body"], under = self.cases(d.pop("of"), under, x), []
        if d["kind"] in ("include", "raw") and x.under:
            self.fail(x.under[0], "nothing can stand indented here")
        for y in under:
            if y.tokens and len(y.tokens) > 1 and y.tokens[0][0] == "name" and y.tokens[1][1] == ":" and y.tokens[1][0] == "sign" and not rest:
                r = self.reader(y)
                name = r.peek()
                if name != "click" and r.peek(2) == "match":
                    r.i += 2
                    of = r.match()
                    r.end()
                    if name in seen:
                        self.fail(y, f"{name} is written twice")
                    seen.add(name)
                    d["fields"][name] = self.cases(of, y.under, y)
                    continue
                if d["kind"] == "every" and name == "period":
                    r.t = self.period(r.t)
                r.property(d, seen)
                r.end()
                if name == "click" and "click" not in d["fields"]:
                    d["fields"]["click"] = self.block(y.under, y)
                elif y.under:
                    self.fail(y.under[0], "nothing can stand indented here")
            else:
                rest.append(y)
        if self.building:
            d["object"] = True
            if d["kind"] == "define" and d.get("params") is None:
                d["fields"].setdefault("show", ("json", True))
        show = d["fields"].get("show")
        if show and show[0] == "name" and show[1] in self.given and d["kind"] in ("define", "draw", "image"):
            d["later"] = d["shown"] = True                    # show: visible   with a parameter of the part: each use says it
        else:
            settle(d, lambda message: self.fail(next(y for y in under if y.tokens and y.tokens[0][1] == "show"), message))
        if d["kind"] == "folder":
            d["items"] = self.declarations(rest)
        elif d["kind"] == "action" and d.get("body") or d["kind"] == "define" and rest and not d.get("shown") and "slider" not in d:
            d["kind"] = "action"                              # name = go   and more actions in the lines under it
            d["body"] = flat_group([d["body"], self.block(rest, x)] if rest else [d["body"]])
        elif d["kind"] in ("action", "every"):
            d["body"] = self.block(rest, x)
        elif rest:
            self.fail(rest[0], "expected a property here, like `color: red`")
        return d

    @staticmethod
    def period(tokens):
        """`period: 20` of the ticker, in milliseconds; also `20 ms` and `0.5 s`. Desmos calls it minStep"""
        t = list(tokens)
        t[0] = (t[0][0], "minStep", *t[0][2:])
        end = len(t) - (t[-1][0] == "end")
        unit, before = t[end - 1], t[end - 2]
        if end > 3 and unit[:2] in (("name", "ms"), ("name", "s")) and (before[0] in ("num", "name") or before[1] in (")", "]")):
            t.pop(end - 1)
            if unit[1] == "s" and end == 4 and t[2][0] == "num":
                t[2] = ("num", f"{float(t[2][1]) * 1000:.10g}", *t[2][2:])
            elif unit[1] == "s":                              # pause / 2 s
                row = unit[2:]
                t[2:end - 1] = [("sign", "(", *row), *t[2:end - 1], ("sign", ")", *row), ("sign", "*", *row), ("num", "1000", *row)]
        return t

    def part(self, d, r, x):
        """part button(text, place, size = 1):   and under it what it is made of"""
        d["name"] = r.ident("the name of the part")
        if r.peek() != "(":
            r.fail(f"a part needs brackets, also when it takes no values: part {d['name']}()   (a folder with this title needs quotes)")
        r.need("(")
        d["params"] = []
        while not r.take(")"):
            n = r.ident("a parameter")
            if n in [m for m, _ in d["params"]]:
                r.fail("two parameters have the same name")
            v = self.argument(r) if r.take("=") else None
            if v is None and d["params"] and d["params"][-1][1] is not None:
                r.fail(f"{n} needs a value, too (= ...): after a parameter that may be left out, all may")
            d["params"].append((n, v))
            if r.peek() != ")":
                r.need(",")
        r.end()
        if not x.under:
            self.fail(x, "what the part is made of stands under it, indented by four spaces")
        if self.given:
            self.fail(x, "a part can't be written inside a part: write it beside it, and use it here")
        self.given = tuple(n for n, _ in d["params"]) or ("",)
        d["items"] = self.declarations(x.under)
        self.given = ()
        return d

    @staticmethod
    def argument(r):
        """a value for a part: also a text or something that happens"""
        if r.kind() == "text":
            return ("text", r.string())
        depth = 0
        for k, v, _ in r.t[r.i:]:
            depth += k == "sign" and (v in "([") - (v in ")]") if v else 0
            if depth < 0 or not depth and (k, v) == ("sign", ",") or k == "end":
                break
            if (k, v) == ("sign", "->"):
                return r.one_action()
        return r.value()

    def use(self, d, r, x):
        """button("Buy", place: (0, 1)) or part sell = button(...). None when this can be something else: parts.py knows which names are parts"""
        t = r.t[:-1]
        name = t[0][1] if len(t) > 1 and t[0][0] == "name" and t[1][1] == "=" else None
        at = 2 * bool(name)
        wanted = x.said == "part"
        depth, special, whole = 0, False, len(t) > at + 2 and t[at][0] == "name" and t[at][1] not in RESERVED and t[at + 1][1] == "("
        for n, (k, v, _) in enumerate(t[at:] if whole else (), at):
            depth += k == "sign" and (v in "([") - (v in ")]")
            if n > at and not depth and n < len(t) - 1:
                whole = False
                break
            special = special or k == "text" and t[n - 1][1] not in ("latex", ".", "json") or (k, v) == ("sign", "->") or \
                (k, v) == ("sign", ":") and depth == 1
        if not whole or not (wanted or special):
            if wanted:
                r.fail(f"a part stands here with its values in brackets, like: part {name or 'sell'} = button(...)")
            return None
        r.i = at
        out = {**d, "kind": "use", "name": None, "of": r.ident("the name of a part"), "args": []}
        if name:
            r.i = 0
            out["name"] = r.ident()
            if not wanted:
                out["bare"] = True
            r.i = at + 1
        r.need("(")
        while not r.take(")"):
            n = None
            if r.kind() == "name" and r.peek(1) == ":":
                n = r.peek()
                r.i += 2
            out["args"].append((n, self.argument(r)))
            if r.peek() != ")":
                r.need(",")
        r.end()
        if x.under:
            self.fail(x.under[0], f"nothing can stand under a use of a part: give {out['of']} a parameter for it")
        return out

    def sequence(self, d, r, x):
        """sequence payCards   with actions under it and `wait 350 ms` between them"""
        d["name"] = r.ident("the name of the sequence")
        if r.peek() == "(":
            r.fail("a sequence takes no values: write them to a variable before you start it")
        r.end()
        steps, now, wait, waits = [], [], None, 0

        def close(line):
            nonlocal now, wait
            if now or wait is not None:
                steps.append((wait, self.block(now, line) if now else None))
            now, wait = [], None

        for y in x.under:
            r = self.reader(y) if not y.is_quote else self.fail(y, "a quote can't stand inside a sequence: write it above")
            if r.peek() == "repeat" and r.peek(1) == ":":
                if "repeat" in d:
                    self.fail(y, "repeat is written twice")
                r.i += 2
                d["repeat"] = r.value()
                r.end()
            elif r.peek() == "wait" and r.kind(1) != "end" and r.peek(1) not in ("->", ".", ","):
                close(y)
                r.i += 1
                last, before, factor = r.t[-2], r.t[-3], 1
                if last[1] in ("ms", "s") and last[0] == "name" and len(r.t) > 3 and (before[0] in ("num", "name") or before[1] in (")", "]")):
                    factor = 1000 if last[1] == "s" else 1
                    r.t = r.t[:-2] + r.t[-1:]
                wait = r.value()
                r.end()
                if factor > 1:
                    wait = ("num", f"{float(wait[1]) * 1000:.10g}") if wait[0] == "num" else ("op", "*", wait, ("num", "1000"))
                waits += 1
            else:
                now.append(y)
                continue
            if y.under:
                self.fail(y.under[0], "nothing can stand indented here")
        close(x)
        if not steps:
            self.fail(x, "this needs something indented under it")
        d["steps"] = steps
        return d

    def when(self, d, r, x):
        d["cond"] = r.logic()
        r.end()
        if not x.under:
            self.fail(x, "this needs something indented under it")
        d["items"] = self.declarations(x.under)
        for y, line in zip(d["items"], x.under):
            if y["kind"] in ("every", "include", "folder", "raw", "part"):
                self.fail(line, f"{'the ticker' if y['kind'] == 'every' else y['kind']} can't stand in a when")
            if y["kind"] == "draw" and y["body"][0] == "compare":
                self.fail(line, "a drawn equation or inequality can't stand in a when")
        return d

    def enum(self, d, r, x):
        return self.listed(d, r, x, False)

    def record(self, d, r, x):
        return self.listed(d, r, x, True)

    def listed(self, d, r, x, record):
        """enum screen: start, shop = 5   record held: id, price = [3]   or one to a line under it, with notes"""
        d["name"] = r.ident(f"the name of the {d['kind']}")
        d["items"] = []

        def parts(r, line):
            while True:
                if r.kind() != "name":
                    r.fail(f"expected a name, found '{r.here()}'")
                n = r.t[r.i][1]
                if any(y.get("name") == n for y in d["items"]):
                    r.fail(f"{n} stands twice in this {d['kind']}")
                r.i += 1
                v = r.value() if r.take("=") else None
                if not record and v and (v[0] != "num" or not v[1].isdigit()):
                    r.fail("a name in an enum stands for a whole number")
                if v is None:
                    before = [y for y in d["items"] if y["kind"] == "define"]
                    v = ("list", []) if record else ("num", str(int(before[-1]["body"][1]) + 1 if before else 1))
                d["items"].append({"kind": "define", "name": n, "var": record, "body": v, "fields": {}, "line": line, "file": self.file})
                if not r.take(","):
                    return r.end()

        if r.take(":"):
            parts(r, x.number)
        r.end()
        for y in x.under:
            if y.is_quote:
                d["items"].append(self.declaration(y))
                continue
            parts(self.reader(y), y.number)
            if y.under:
                self.fail(y.under[0], "nothing can stand indented here")
        if not any(y["kind"] == "define" for y in d["items"]):
            self.fail(x, f"this {d['kind']} is empty")
        return d

    def table(self, d, r, x):
        d["name"] = r.ident("the name of the table")
        r.end()
        for y in x.under:
            if y.is_quote or y.under:
                self.fail(y, "only rows stand in a table, all indented alike")
        if len(x.under) < 2:
            self.fail(x, "a table needs a line with the names of its columns and rows under it")
        head, rows = x.under[0], []
        columns = [v for _, v, _ in head.tokens]
        if any(k != "name" for k, _, _ in head.tokens):
            self.fail(head, "the first line of a table names its columns")
        for n in columns:
            if columns.count(n) > 1:
                self.fail(head, f"two columns are called {n}")
        for y in x.under[1:]:
            r, cells = self.reader(y), []
            while r.kind() != "end":
                minus = r.take("-")
                if r.kind() == "text" and not minus:
                    cells.append(("text", r.string()))
                elif r.kind() == "num" or not minus and r.peek() in ("(", "yes", "no"):
                    cells.append(("neg", r.atom()) if minus else r.atom())
                else:
                    r.fail(f"a cell is a number, yes, no, a text or a formula in brackets, not '{r.here()}'")
            if len(cells) != len(columns):
                self.fail(y, f"this row has {len(cells)} cells, but the table has {len(columns)} columns")
            rows.append((y, cells))
        named = rows[0][1][0][0] == "text"
        for y, cells in rows:
            if any((c[0] == "text") != (named and n == 0) for n, c in enumerate(cells)):
                self.fail(y, "a text names the row: it stands in the first column, in every row or in none (Desmos has no text values)")
        if len(columns) == named:
            self.fail(head, "a table needs a column with numbers")
        if named:
            d["rows"], d["title"] = [cells[0][1] for _, cells in rows], columns[0]
            for (y, _), n in zip(rows, d["rows"]):
                if d["rows"].count(n) > 1:
                    self.fail(y, f'two rows are called "{n}"')
        d["items"] = [{"kind": "define", "name": c, "var": False, "body": ("list", [cells[n] for _, cells in rows]), "fields": {},
                       "line": head.number, "file": self.file} for n, c in enumerate(columns) if n >= named]
        return d

    def drawn(self, r):
        x = r.choice() if r.peek() == "if" else r.compare(equation=True)
        while r.peek() in ("for", "with"):                    # as in value()
            word, binds = r.bindings()
            x = (word, x, binds)
        return x

    def construction(self, d, x):
        """the objects of Desmos Geometry: a folder of its own there, which can hold nothing else"""
        self.building = True
        items = self.declarations(x.under)
        self.building = False
        for y, line in zip(items, x.under):
            if y["kind"] == "draw":
                self.fail(line, "an object of a construction needs a name: shape side = segment(P, Q)")
            if y["kind"] not in ("define", "note", "raw"):
                self.fail(line, "only objects stand in a construction, like `point P = (1, 2)` or `shape side = segment(P, Q)`")
        return {**d, "kind": "folder", "name": "geometry", "built": True, "fields": {}, "items": items}

    @staticmethod
    def defines(r):
        """does `name =` or `name(a, b) =` stand here?"""
        if r.kind() != "name":
            return False
        if r.peek(1) == "=":
            return True
        k = 2
        if r.peek(1) != "(":
            return False
        while r.kind(k) == "name" and r.peek(k + 1) == ",":
            k += 2
        return r.kind(k) == "name" and r.peek(k + 1) == ")" and r.peek(k + 2) == "="

    def params(self, r):
        out = []
        r.need("(")
        while not r.take(")"):
            out.append(r.own("a parameter"))
            if r.peek() != ")":
                r.need(",")
        return out

    def definition(self, d, r):
        d["kind"] = "define"
        if d.get("fcn") and is_curve(r.t[r.i:]):
            r.fail(f"{r.peek()}(...) = ... is a curve, which defines no function: leave out fcn")
        d["name"] = r.ident()
        if r.peek() == "(":
            d["params"] = self.params(r)
        if d.get("var") and "params" in d:
            r.fail(f"{d['name']}(...) takes values, so it is a function: write fcn, or neither")
        if d.pop("fcn", False):
            if "params" not in d:
                r.fail(f"{d['name']} takes no values in brackets, so it is not a function: write what it is (number, point ...)")
            d["fcn"] = True
        r.need("=")
        of = r.match()
        if r.peek() in SUMS and r.kind(1) == "end":           # name = sum   with lower, upper and of under it
            d["sum"] = r.peek()
            r.i += 1
        elif r.kind() == "end" and of is None:
            d["steps"] = True
        elif of is None:
            at = r.i
            if not any(k == "sign" and v == "->" or v in ("add", "keep") and r.t[at + n - 1][1] == "." and r.t[at + n + 1][1] == "("
                       for n, (k, v, _) in enumerate(r.t[at:])):
                d["body"] = r.value()
            if "body" not in d or r.peek() == ",":            # name = a -> 1, b -> 2   or  name = go, stop
                if d.get("shown"):
                    r.fail("a drawing can't do something: give it `click: name -> value` instead")
                r.i, d["kind"] = at, "action"
                d["body"] = r.actions()
        else:
            d["of"] = of

    def sum_under(self, word, lines, head):
        """lower: k = 1, upper: 10, of: k^2, each in its line under `sum`: (the sum, the other lines)"""
        said, rest = {}, []
        for x in lines:
            r = self.reader(x) if x.tokens else None
            if not r or r.peek() not in ("lower", "upper", "of") or r.peek(1) != ":":
                rest.append(x)
                continue
            part = r.peek()
            r.i += 2
            if part in said:
                self.fail(x, f"{part} is written twice")
            said[part] = r.first() if part == "lower" else r.value()
            r.end()
            if x.under:
                self.fail(x.under[0], "nothing can stand indented here")
        for part, like in (("lower", "k = 1"), ("upper", "10"), ("of", "k^2")):
            if part not in said:
                self.fail(head, f"this {word} needs a line `{part}: {like}` under it")
        return summed(word, *said["lower"], said["upper"], said["of"]), rest

    def loops(self, v, lines, k):
        """v with the lines `for ...` and `with ...` that follow lines[k]; they are taken out"""
        while k + 1 < len(lines) and lines[k + 1].tokens and lines[k + 1].tokens[0][1] in ("for", "with"):
            r = self.reader(lines.pop(k + 1))
            word, binds = r.bindings()
            r.end()
            v = (word, v, binds)
        return v

    def steps(self, lines, head):
        """names for parts, one a line, then the value: (the value, the lines after it)"""
        binds, lines = [], list(lines)
        for k, x in enumerate(lines):
            r = self.reader(x) if not x.is_quote else self.fail(x, "a quote can't stand between steps: write it above")
            if r.peek() == "return" and r.kind(1) != "end":
                r.fail(OTHER_WORDS["return"])
            if r.kind() == "name" and r.peek(1) == "=":
                n = r.own()
                r.need("=")
                of, word = r.match(), r.peek()
                if word in SUMS and r.kind(1) == "end":
                    v, more = self.sum_under(word, x.under, x)
                    if more:
                        self.fail(more[0], "nothing can stand indented here")
                    binds.append((n, self.loops(v, lines, k)))
                    continue
                v = r.value() if of is None else self.cases(of, x.under, x)
                r.end()
                if x.under and of is None:
                    self.fail(x.under[0], "nothing can stand indented here")
                binds.append((n, v))
                continue
            if r.kind() == "name" and r.peek(1) == ":":
                break
            of, word = r.match(), r.peek()
            if word in SUMS and r.kind(1) == "end":
                v, more = self.sum_under(word, x.under, x)
                if more:
                    self.fail(more[0], "nothing can stand indented here")
                v = self.loops(v, lines, k)
            else:
                v = r.value() if of is None else self.cases(of, x.under, x)
                r.end()
                if x.under and of is None:
                    self.fail(x.under[0], "nothing can stand indented here")
            for run in reversed(runs(binds)) if binds else ():
                v = ("with", v, run)
            return v, lines[k + 1:]
        self.fail(lines[-1] if lines else head, "the last line of the steps must be the value itself, without a name")

    def cases(self, of, lines, head, act=False):
        """the lines under `match x`:  1, 2: value  ...  else: value"""
        out, other, seen = [], None, []
        for x in lines:
            if x.is_quote:
                self.fail(x, "a quote can't stand inside a match: write it above")
            if other is not None:
                self.fail(x, "nothing comes after the else of a match")
            r = self.reader(x)
            last, keys = r.take("else"), []
            while not last:
                keys.append(r.sum())
                if keys[-1] in seen:
                    self.fail(x, f"{show(keys[-1])} stands twice in this match")
                seen.append(keys[-1])
                if not r.take(","):
                    break
            r.need(":")
            if act:
                if r.kind() == "end":
                    v = self.block(x.under, x)
                else:
                    v = r.statement()
            elif r.kind() == "end":
                if len(x.under) != 1 or x.under[0].is_quote:
                    self.fail(x, "one value stands under this")
                x = x.under[0]
                r = self.reader(x)
                v = r.value()
            else:
                inner = r.match()
                v = r.value() if inner is None else self.cases(inner, x.under, x)
            r.end()
            if x.under and v[0] != "match" and not (act and x.tokens[-1][1] == ":"):
                self.fail(x.under[0], "nothing can stand indented here")
            if last:
                other = v
            else:
                out.append((keys, v))
        if not out:
            self.fail(head, "a match needs its cases under it, like `1: money`")
        return ("match", of, out, other)

    # ---- actions
    def chosen(self, lines, k):
        """the if ... else if ... else that starts at lines[k], each branch in its line or under it: (tree, the lines after it)"""
        cases, other, r = [], None, self.reader(lines[k])
        while True:
            x = lines[k]
            k += 1
            self.whose_else(x)
            if r.take("if"):
                c = r.condition()
                if not r.take("then"):
                    r.end()
                    under = x.under
                    if under and under[0].tokens and under[0].tokens[0][:2] == ("name", "then"):      # then and else side by side under the if
                        n, inner = own_else(under)
                        after = lines[k] if k < len(lines) else None
                        if inner and not (after and after.tokens and after.tokens[0][:2] == ("name", "else")):
                            self.fail(under[inner], WHOSE_ELSE)
                        if n < len(under) and open_ifs(under[0]):
                            self.fail(under[n], WHOSE_ELSE)
                        under, lines = under[:n], [*lines[:k], *under[n:], *lines[k:]]
                    cases.append((c, self.block(then_on(under), x)))
                else:
                    cases.append((c, r.actions()))
                    while other is None and r.take("else"):
                        if r.take("if"):
                            c = r.condition()
                            r.need("then")
                            cases.append((c, r.actions()))
                        else:
                            other = r.actions()
                    r.end()
                    if x.under:                               # more of the last branch
                        more = self.block(x.under, x)
                        if other is None:
                            cases[-1] = (cases[-1][0], flat_group([cases[-1][1], more]))
                        else:
                            other = flat_group([other, more])
            else:
                first = [r.actions()] if r.kind() != "end" else []
                r.end()
                other = flat_group(first + ([self.block(x.under, x)] if x.under or not first else []))
            y = lines[k] if k < len(lines) else None
            if other is not None or not (y and y.tokens and y.tokens[0][:2] == ("name", "else")):
                return ("when", cases, other), lines[k:]
            r = self.reader(y)
            r.i += 1

    def whose_else(self, x):
        """`if a then if b then go` and an else in the next row: it stands under the first if and would belong to the second"""
        depth, ifs = 0, []                                    # the rows of the ifs that have no else yet
        for n, (k, v, row) in enumerate(x.tokens):
            depth += k == "sign" and (v in "([") - (v in ")]")
            if depth or k != "name":
                continue
            if v == "if":
                ifs.append(row)
            elif v == "else" and ifs:
                if len(ifs) > 1 and ifs[-1] == ifs[-2] < row:
                    self.fail(x, WHOSE_ELSE)
                ifs.pop()

    def block(self, lines, head):
        """the statements under a line: one stands for itself, several are a group"""
        if not lines:
            self.fail(head, "this needs something indented under it")
        out, k = [], 0
        while k < len(lines):
            x = lines[k]
            k += 1
            if x.is_quote:
                self.fail(x, "a quote can't stand inside an action: write it above")
            r = self.reader(x)
            if r.peek() == "if":
                y, lines = self.chosen(lines, k - 1)
                k = 0
                out.append(y)
                continue
            if r.peek() == "else":
                self.fail(x, "this else has no if")
            name = r.ident() if r.kind() == "name" and r.peek(1) == "->" and r.peek(2) == "match" else None
            if r.kind() == "name" and [r.peek(1), r.peek(3), r.peek(4)] == [".", "->", "match"]:
                name = r.ident() + "." + r.t[r.i + 1][1]
                r.i += 2
            if name:
                r.need("->")
            of = r.match()
            if of is not None:
                r.end()
                y = self.cases(of, x.under, x, act=name is None)
                out.append(("set", name, y) if name else y)
                continue
            if r.take("with"):
                binds = [r.binding("with")]
                while r.take(","):
                    binds.append(r.binding("with"))
                r.end()
                out.append(("with", self.block(x.under, x), binds))
                continue
            if r.kind() == "name" and r.peek(1) == "=":       # a name for the rest of the block
                binds = []
                k -= 1
                while k < len(lines) and lines[k].tokens and lines[k].tokens[0][0] == "name" and len(lines[k].tokens) > 1 and lines[k].tokens[1][1] == "=":
                    r = self.reader(lines[k])
                    n = r.ident()
                    r.need("=")
                    binds.append((n, r.value()))
                    r.end()
                    if lines[k].under:
                        self.fail(lines[k].under[0], "nothing can stand indented here")
                    k += 1
                if k == len(lines):
                    n = binds[-1][0]
                    self.fail(lines[-1], f"`{n} = ...` only names a part for the lines after it. To change {n}, write `{n} -> ...`")
                body = self.block(lines[k:], lines[k - 1])
                for run in reversed(runs(binds)):
                    body = ("with", body, run)
                out.append(body)
                break
            out.append(r.actions())
            r.end()
            if x.under:
                self.fail(x.under[0], "nothing can stand indented here")
        return flat_group(out)


def settle(d, fail):
    """`show` and `label` of a declaration: is it seen, is only its text seen?"""
    show = d["fields"].pop("show", None) if d["kind"] != "folder" else None
    if d.pop("later", False):
        d.pop("shown", None)
    if show is not None:
        if d["kind"] in ("action", "every"):
            fail("something that happens can't be shown: give what is seen `click: name -> value` instead")
        if show not in (("json", True), ("json", False)):     # show: money > 3   only then, as in a `when` (groups.py)
            if isinstance(show, str) or show[0] in ("json", "text", "num", "list", "group"):
                fail("show is yes, no or a condition, like `show: money > 3`")
            if d["kind"] == "draw" and d["body"][0] == "compare":
                fail("a curve is shown by yes or no; to show it only sometimes write `y = (if money > 3 then ...)`")
            d["fields"]["show"] = show
            if d["kind"] == "define":
                d["shown"] = True
        elif show[1] and d["kind"] == "define":
            d["shown"] = True
        elif not show[1]:
            d["fields"]["hidden"] = ("json", True)
    if d["kind"] == "define":                                 # a label by itself: the text is seen, the point isn't
        text = "label" in d["fields"] and d["fields"].get("showLabel") != ("json", False)
        if text and not d.get("shown"):
            d["shown"], d["fields"]["hidden"] = True, ("json", True)
        elif not text and d["fields"].get("hidden") == ("json", True):
            d.pop("shown", None)
            d["fields"].pop("hidden")


WHOSE_ELSE = "this else could belong to either if: give the inner `if` a line of its own, further in than `then`, and put the else under the `if` it belongs to"


def own_else(under):
    """of the lines under `if c`, the first one a `then`: (the place of the else that belongs to c, the place of the first one that
    stands right under another `if` and could belong to that)"""
    inner, last = None, False                                 # last: an `if` is open in this column
    for n, y in enumerate(under):
        words = [t[1] for t in y.tokens[:2] if t[0] == "name"] if y.tokens else []
        if words[:1] != ["else"]:
            last = words[:1] == ["if"]
        elif last:
            inner, last = inner or n, words[1:] == ["if"]
        else:
            return n, inner
    return len(under), inner


def open_ifs(line):
    """`then if b` ...: has the if behind this `then` no else of its own, in its line or under it?"""
    words = outside(line.tokens)
    if words[:2] != ["then", "if"]:
        return False
    chain = [y.tokens for y in line.under if y.tokens and y.tokens[0][1] == "else"]
    if chain:                                                 # else if ... is no end: one more else could follow
        return len(chain[-1]) > 1 and chain[-1][1][1] == "if" and "else" not in outside(chain[-1])[2:]
    return words.count("if") > words.count("else")


def then_on(lines):
    """the lines under `if c`, where the first one may say `then`"""
    x = lines[0] if lines else None
    if x and x.tokens and x.tokens[0][:2] == ("name", "then") and len(x.tokens) > 1:
        x.tokens = x.tokens[1:]
        if x.tokens[0][1] != "if":                            # what stands under it is more of the same branch
            under, x.under = x.under, []
            return [x, *under, *lines[1:]]
    return lines


def flat_group(xs):
    """actions one after another; a group inside a group is the same as its actions (formula.py, rule 6)"""
    out = [y for x in xs for y in (x[1] if x[0] == "group" else [x])]
    return out[0] if len(out) == 1 else ("group", out)


def runs(binds):
    """names given one after the other, as the `with`s they become: one for all that don't read each other"""
    from .tree import names_in
    out = [[]]
    for n, v in binds:
        if {m for m, _ in out[-1]} & ({n} | set(names_in(v))):
            out.append([])
        out[-1].append((n, v))
    return out


def read(text, file="source"):
    f = File(text, file)
    out = f.declarations(f.top)
    signs = [(n, sign) for n, _, _, old, _ in f.groups for sign in old]
    if out and signs:
        out[0]["words"] = [*out[0].get("words", ()), *signs]
    return out


def marked(text):
    """the inside of latex "...": ${name} is a name of the source"""
    parts = re.split(rf"\$\{{([{LETTER}]_[A-Za-z0-9]+|[{LETTER}][A-Za-z0-9]*)\}}", text)
    return [("name", p.replace("_", "")) if n % 2 else p for n, p in enumerate(parts) if p]


# ------------------------------------------------------------------------------------------------ writing
def level(x):
    k = x[0]
    if k in ("for", "with"):
        return 0
    if k == "when":
        return 1
    if k in ("or", "and", "not"):
        return {"or": 1.2, "and": 1.4, "not": 1.6}[k]
    if k in ("compare", "differs", "in"):
        return 2
    if k == "neg":
        return 3
    if k == "op":
        return {"+": 3, "-": 3, "*": 4, "/": 4, "^": 6}[x[1]]
    return 7


def head_items(x):
    """what stands before the brackets, the brackets, and the items in them"""
    k = x[0]
    if k == "call":
        return x[1].lstrip("\\"), "(", x[2], ")"
    if k == "slope":
        return x[1] + "'", "(", x[2], ")"
    if k == "abs":
        return "abs", "(", [x[1]], ")"
    if k == "list":
        return "", "[", x[1], "]"
    if k == "group":
        return "", "(", x[1], ")"
    return None


def show(x, least=0, base=None, col=None):
    """the text of a value that starts in column `col` of a line indented by `base`; one that is too long for the line is
    laid out over several (base None: never)"""
    paren = level(x) < least
    s = flat(x)
    if base is not None:
        col = base if col is None else col
        if col + len(s) + 2 * paren > WIDE:
            s = tall(x, base, col + paren)
    return "(" + s + ")" if paren else s


def items(xs):
    return [show(x, 0 if len(xs) == 1 else 1) if x[0] != "range" else flat(x) for x in xs]


def equation(x):
    """a drawn equation or inequality: with = in place of =="""
    if x[0] in ("for", "with") and (s := equation(x[1])):
        s += f" {x[0]} " + ", ".join(f"{n} = {show(v, 1)}" for n, v in x[2])
        return s if len(s) <= WIDE else None
    return " ".join(p if isinstance(p, str) else show(p, 3) for p in x[1]) if x[0] == "compare" else None


def flat(x):
    k = x[0]
    if k in ("num", "name", "word"):
        return x[1]
    if k == "row":
        return x[1] + "." + quote(x[2])
    if k == "latex":
        return "latex " + quote("".join(p if isinstance(p, str) else "${" + p[1] + "}" for p in x[1]))
    if k == "json":
        return literal(x[1])
    if k == "call" and x[1] in SUM_OF:
        _, body, [(n, (_, [(_, low, high)]))] = x[2][0]
        return f"{SUM_OF[x[1]]}({n} = {show(low, 3)}, {show(high, 1)}, {show(body, 1)})"
    b = head_items(x)
    if b:
        return b[0] + b[1] + ", ".join(items(b[2])) + b[3]
    if k == "op":
        _, op, a, b = x
        if op == "^":
            return show(a, 7) + "^" + show(b, 7)
        gap = " " if op in "+-" or level(a) >= 3 else ""
        return show(a, level(x)) + gap + op + gap + show(b, level(x) + 1)
    if k == "neg":
        return "-" + show(x[1], 4)
    if k == "at":
        return show(x[1], 7) + "[" + ", ".join(items(x[2])) + "]"
    if k == "member":
        return show(x[1], 8 if x[1][0] == "num" else 7) + "." + x[2]          # (10).x, for 10. is a number
    if k == "dot":
        return show(x[1], 8 if x[1][0] == "num" else 7) + "." + x[2] + "(" + ", ".join(items(x[3])) + ")"
    if k == "matrix":
        return "[" + "; ".join(", ".join(show(y, 1) for y in row) for row in x[1]) + ";" * (len(x[1]) == 1) + "]"
    if k == "grid":
        _, body, [(a, rows), (b, columns)] = x[1]
        return f"[{show(unmatched(body), LOGIC)} for {a} = {show(rows, 1)}; {b} = {show(columns, 1)}]"
    if k == "cell":
        return ", ".join(items(x[1])) + ";" + " " * bool(x[2]) + ", ".join(items(x[2]))
    if k == "range":
        return show(x[1], 3) + "..." + ("" if x[2] is None else show(x[2], 3))
    if k == "compare":
        return " ".join({"=": "=="}.get(p, p) if isinstance(p, str) else show(p, 3) for p in x[1])
    if k in ("and", "or"):
        return f" {k} ".join(show(y, level(x) + 0.2) for y in x[1])
    if k == "not":
        return "not " + show(x[1], 1.6)
    if k == "text":
        return quote(x[1])
    if k == "in":
        return show(x[1], 3) + " in " + show(x[2], 3)
    if k == "differs":
        return show(x[1], 3) + " != " + show(x[2], 3)
    if k == "when":
        s = " else ".join(f"if {show(c, LOGIC)} then {show(v, LOGIC)}" for c, v in x[1])
        return s if x[2] is None else s + " else " + show(x[2], LOGIC)
    if k in ("for", "with"):
        return show(unmatched(x[1]), LOGIC) + f" {k} " + ", ".join(f"{n} = {show(v, 1)}" for n, v in x[2])
    raise ValueError(f"not a value: {x!r}"[:200])


def end(s, col):
    """the column behind s, which started in column `col`"""
    return col + len(s) if "\n" not in s else len(s) - s.rindex("\n") - 1


def tall(x, base, col):
    inner = base + STEP
    pad = "\n" + " " * inner
    k = x[0]
    if k in ("latex", "json", "range"):
        return flat(x)
    if k == "matrix":                                         # a line for each row
        rows = [[show(y, 1, inner) for y in row] for row in x[1]]
        return "[" + pad + (";" + pad).join(fill(r, inner) if all("\n" not in s and len(s) < 40 for s in r) else ("," + pad).join(r) for r in rows) + ";" * (len(rows) == 1) + "]"
    b = head_items(x)
    if b or k == "at":
        name, o, xs, c = b or (show(x[1], 7, base, col), "[", x[2], "]")
        if k == "call" and x[1] in SUM_OF:
            _, body, [(n, (_, [(_, low, high)]))] = xs[0]
            name, parts = SUM_OF[x[1]], [f"{n} = {show(low, 3)}", show(high, 1, inner), show(body, 1, inner)]
        elif len(xs) == 1:                                    # one long value in brackets goes on in the line
            return name + o + (flat(xs[0]) if xs[0][0] == "range" else show(xs[0], 0, base, end(name + o, col))) + c
        else:
            parts = [flat(v) if v[0] == "range" else show(v, 1, inner) for v in xs]
        short = all("\n" not in p and len(p) < 40 for p in parts)
        return name + o + pad + (fill(parts, inner) if short else ("," + pad).join(parts)) + c
    if k == "op" and x[1] != "^":
        lv, chain, a = level(x), [], x
        while a[0] == "op" and a[1] != "^" and level(a) == lv:
            chain.append((a[1], a[3]))
            a = a[2]
        return show(a, lv, base, col) + "".join(f"{pad}{op} " + show(v, lv + 1, inner, inner + 2) for op, v in reversed(chain))
    if k in ("and", "or"):
        return show(x[1][0], level(x) + 0.2, base, col) + "".join(
            f"{pad}{k} " + show(y, level(x) + 0.2, inner, inner + len(k) + 1) for y in x[1][1:])
    if k == "neg":
        return "-" + show(x[1], 4, base, col + 1)
    if k == "member":
        return show(x[1], 8 if x[1][0] == "num" else 7, base, col) + "." + x[2]
    if k == "when":
        here = base if col == base else inner                 # where its other lines start
        gap, out = "\n" + " " * here, []
        for n, (c, v) in enumerate(x[1] + ([(None, x[2])] if x[2] else [])):
            s = "else " * (n > 0) + ("" if c is None else "if " + show(c, LOGIC, here + STEP, (here if n else col) + 8) + " then ")
            one = show(v, LOGIC)
            if end(s, here if n else col) + len(one) <= WIDE:
                out.append(s + one)
            else:
                out.append(s.rstrip() + gap + "    " + show(v, LOGIC, here + STEP))
        return gap.join(out)
    if k in ("for", "with"):
        far = inner + len(k) + 1
        return show(unmatched(x[1]), LOGIC, base, col) + pad + k + " " + (",\n" + " " * far).join(
            f"{n} = " + show(v, 1, far, far + len(n) + 3) for n, v in x[2])
    return flat(x)


def matched(x, at):
    """the lines of a match behind its first one, in column `at`: values"""
    out, pad = [], " " * at
    for keys, v in x[2] + ([(None, x[3])] if x[3] else []):
        s = pad + ("else" if keys is None else ", ".join(show(y, 3) for y in keys)) + ":"
        if v[0] == "match":
            out += [f"{s} match {show(v[1], 3)}"] + matched(v, at + STEP)
            continue
        one = show(v)
        out += [f"{s} {one}"] if len(s) + 1 + len(one) <= WIDE else [s, pad + " " * STEP + show(v, 0, at + STEP)]
    return out


def fill(parts, at):
    rows, row = [], ""
    for n, p in enumerate(parts):
        p += "," if n < len(parts) - 1 else ""
        if row and at + len(row) + 1 + len(p) > WIDE:
            rows.append(row)
            row = ""
        row += (" " if row else "") + p
    return ("\n" + " " * at).join(rows + [row])


def after(head, x, at, sign):
    """head = value, the value on lines of its own when it's too long for this one"""
    s = f"{head} {sign} "
    if x[0] == "match":
        return "\n".join([f"{s}match {show(x[1], 3)}"] + matched(x, at + STEP))
    one = show(x)
    return s + one if at + len(s) + len(one) <= WIDE else s.rstrip() + "\n" + " " * (at + STEP) + show(x, 0, at + STEP)


def statements(x, at):
    """the lines of an action, each starting in column `at`"""
    rows, out = x[1] if x[0] == "group" else [x], []
    pad = " " * at
    for n, s in enumerate(rows):
        k = s[0]
        if k == "set":
            out.append(pad + after(s[1], s[2], at, "->"))
        elif k in ("name", "call", "latex", "member"):
            out.append(pad + show(s, 0, at))
        elif k == "keep":
            head = f"{pad}{s[1]}.keep("
            out.append(head + show(s[2], 0, at, len(head)) + ")")
        elif k == "add":
            one = pad + show_statement(s)
            if len(one) > WIDE:                               # one list to a line
                inside = " " * (at + STEP)
                one = f"{pad}{s[1]}.add(\n" + ",\n".join(
                    f"{inside}{n}: " + show(y, 1, at + STEP, at + STEP + len(n) + 2) for n, y in s[2]) + ")"
            out.append(one)
        elif k == "when":
            for m, (c, v) in enumerate(s[1]):
                c = show(c, LOGIC, at + STEP, at + 8)
                out.append(pad + ("else if " if m else "if ") + (f"({c})" if "\n" in c else c))
                out += statements(v, at + STEP)
            if s[2] is not None:
                out.append(pad + "else")
                out += statements(s[2], at + STEP)
        elif k == "match":
            out.append(f"{pad}match {show(s[1], 3)}")
            for keys, v in s[2] + ([(None, s[3])] if s[3] else []):
                a = pad + " " * STEP + ("else" if keys is None else ", ".join(show(y, 3) for y in keys)) + ":"
                one = show_statement(v) if v[0] in ("name", "call", "latex", "add", "keep") or v[0] == "set" and v[2][0] != "match" else None
                out += [f"{a} {one}"] if one and len(a) + 1 + len(one) <= WIDE else [a] + statements(v, at + 2 * STEP)
        elif k == "with":
            chain, body = [s[2]], s[1]
            while body[0] == "with" and runs([b for r in chain for b in r] + body[2]) == chain + [body[2]]:
                chain.append(body[2])
                body = body[1]
            short = n == len(rows) - 1 and runs([b for r in chain for b in r]) == chain and \
                (body[1][0] if body[0] == "group" else body)[0] != "with"
            if short:
                out += [pad + after(a, v, at, "=") for r in chain for a, v in r]
                out += statements(body, at)
            else:
                binds = ", ".join(f"{a} = {show(v, 1)}" for a, v in s[2])
                if at + len(binds) > WIDE:
                    binds = (",\n" + pad + "     ").join(f"{a} = " + bracketed(show(v, 1, at + STEP, at + 8 + len(a))) for a, v in s[2])
                out.append(pad + "with " + binds)
                out += statements(s[1], at + STEP)
        else:
            raise ValueError(f"not an action: {s!r}"[:200])
    return out


def bracketed(s):
    return f"({s})" if "\n" in s else s


def is_block(x):
    """can this tree be told as the statements of an action?"""
    try:
        statements(x, 0)
        return True
    except ValueError:
        return False


def literal(v):
    return ("yes" if v else "no") if isinstance(v, bool) else "json " + quote(json.dumps(v, ensure_ascii=False))


def quote(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", MARK) + '"'


def said(text):
    """what stands in the quotes"""
    return re.sub(r"\\(.)", lambda m: "\n" if m.group(1) == "n" else m.group(1), text[1:-1])


def unwrap(rows):
    """note lines -> text: lines run on; a \\n at the end of one breaks the line"""
    out = ""
    for n, r in enumerate(rows):
        r = r[1:] if r.startswith(" ") else r
        if n == 0:
            out = r
        elif rows[n - 1].endswith("\\n"):
            out = out[:-2] + "\n" + r
        else:
            out += " " + r
    return out


def settled(text):
    """the text of a declaration, with the line breaks of its texts: they go on one step further in than the row they start in, or right under their beginning"""
    if MARK not in text:
        return text
    rows = []
    for row in text.split("\n"):
        at = len(row) - len(row.lstrip(" "))
        first = OPEN_TEXT.match(row, at)
        n = first.end() if first else at
        far = lambda s, step: re.sub(MARK + r"( *)(?=(" + MARK + ")?)", lambda m: "\n" + ("" if m[2] and not m[1] else " " * step) + m[1], s)  # noqa: E731
        rows.append(far(row[:n], at) + far(row[n:], at + STEP))
    return "\n".join(rows)


def quoted(text, at):
    if any("\r" in r for r in text):
        raise ValueError(f"a text the source can't hold: {text[:80]!r}")
    pad = " " * at
    return f"{pad}quote {quote(text)}" if "\n" not in text else f"{pad}quote\n{pad}    {quote(text)}"


def written(d):
    """[(word, text or None for a block, tree)] the properties of a declaration"""
    out = []
    if "slider" in d:
        a = [show(x) for x in d["slider"]]
        if a[:2] != ["-infinity", "infinity"] or len(a) == 2:
            out.append(("slider", f"{a[0]} to {a[1]}", None))
        if len(a) > 2:
            out.append(("step", a[2], None))
    for k, v in d.get("fields", {}).items():
        if k == "click":
            one = v[0] in ("name", "call", "latex", "set", "add", "keep")
            out.append((k, None, v) if not one or len(show_statement(v)) > 60 else (k, show_statement(v), None))
        else:
            k = "period" if k == "minStep" and d["kind"] == "every" else k
            if k in RANGES and v[0] == "list" and len(v[1]) == 2:
                out.append((k, " to ".join(show(x) for x in v[1]), None))
                continue
            out.append((k, quote(v) if isinstance(v, str) else "" if v[0] == "match" else show(v), v))
    return out


def unmatched(x):
    """a match as the if ... else if ... it stands for"""
    if x[0] != "match":
        return x
    return ("when", [(("compare", [x[1], "=", y]), unmatched(v)) for ks, v in x[2] for y in ks], x[3] and unmatched(x[3]))


def show_statement(v):
    if v[0] == "keep":
        return f"{v[1]}.keep({show(v[2])})"
    if v[0] == "add":
        return f"{v[1]}.add(" + ", ".join(f"{n}: {show(y, 1)}" for n, y in v[2]) + ")"
    return f"{v[1]} -> {show(v[2])}" if v[0] == "set" else show(v)


def write_group(d, at):
    k, pad, more = d["kind"], " " * at, " " * (at + STEP)
    if k == "when":
        return f"{pad}when " + show(d["cond"], LOGIC, at, at + 5) + "\n" + write(d["items"], at + STEP).rstrip("\n")
    if k == "table":
        def cell(v):
            return flat(v) if v[0] in ("num", "word") or v[0] == "neg" and v[1][0] == "num" else "(" + flat(v) + ")"
        columns = [[y["name"]] + [cell(v) for v in y["body"][1]] for y in d["items"]]
        if d.get("rows"):
            columns.insert(0, [d.get("title", "name")] + [quote(n) for n in d["rows"]])
        wide = [max(map(len, c)) + 2 for c in columns]
        return "\n".join([f"{pad}table {d['name']}"] + [
            (more + "".join(c.ljust(w) for c, w in zip(row, wide))).rstrip() for row in zip(*columns)])
    rows, last = [], 0
    for y in d["items"]:
        if y["kind"] == "note":
            rows.append(None)
        elif k == "record":
            rows.append(y["name"] if y["body"] == ("list", []) else after(y["name"], y["body"], at + STEP, "="))
        else:
            v = int(y["body"][1])
            rows.append(y["name"] if v == last + 1 else f"{y['name']} = {v}")
            last = v
    one = f"{pad}{k} {d['name']}: " + ", ".join(r or "" for r in rows)
    if None not in rows and "\n" not in one and len(one) <= WIDE:
        return one
    out = f"{pad}{k} {d['name']}"
    for n, (y, r) in enumerate(zip(d["items"], rows)):
        out += "\n" + ("\n" * (n > 0) + quoted(y["text"], at + STEP) if r is None else more + r)
    return out


def write_part(d, at):
    k, pad = d["kind"], " " * at

    def given(v):
        return ("(" + ", ".join(map(show_statement, v[1])) + ")" if v[0] == "group" else show_statement(v)) if v[0] in ("set", "add", "keep") or \
            v[0] == "group" and any(y[0] == "set" for y in v[1]) else show(v, 1)
    if k == "part":
        return f"{pad}part {d['name']}(" + ", ".join(n if v is None else f"{n} = {given(v)}" for n, v in d["params"]) + ")\n" + \
            write(d["items"], at + STEP).rstrip("\n")
    if k == "use":
        return pad + (f"part {d['name']} = " if d.get("name") else "") + d["of"] + "(" + ", ".join((f"{n}: " if n else "") + given(v) for n, v in d["args"]) + ")"
    rows, inner = [f"{pad}sequence {d['name']}"], pad + " " * STEP
    if d.get("repeat"):
        rows.append(f"{inner}repeat: {show(d['repeat'])}")
    for wait, body in d["steps"]:
        rows += ([f"{inner}wait {show(wait, 7)} ms"] if wait is not None else []) + (statements(body, at + STEP) if body else [])
    return "\n".join(rows)


def is_curve(tokens):
    """y = ..., x = ..., y(t) = ...: Desmos draws it; r = ... with theta in it, too"""
    first, second = [*[t[1] for t in tokens[:2]], "", ""][:2]
    if second == "(" and first in ("x", "y") and looks_defined(tokens):
        return True
    return second == "=" and (first in ("x", "y") or first == "r" and any(t[1] == "theta" for t in tokens))


def surfaces(decls, letters):
    """z = x * y: in a graph in space that is a surface, and no definition of z. Changes decls"""
    for d in decls:
        if d["kind"] == "define" and d["name"] in letters and d.get("bare") and d.get("params") is None and not d.get("enum"):
            d.update(kind="draw", name=None, surface=True, body=("compare", [("name", d["name"]), "=", d["body"]]))
            for k in ("bare", "var"):
                d.pop(k, None)


def stands_alone(text):
    """can a drawing without a title stand as it is, or would it be read as something else?"""
    ts = lines_of(text.strip(), "")[0].tokens
    return ts[0][1] not in SIGNS_ON and ts[0][1] not in SYNTAX - {"if", "latex"} and (is_curve([*ts, ("", "", 0)]) or not looks_defined(ts))


def looks_defined(ts):
    """name = ... or name(a, b) = ..."""
    if ts[0][0] != "name" or len(ts) < 2:
        return False
    k = 1
    if ts[1][1] == "(":
        while k < len(ts) and ts[k][1] != ")":
            k += 1
        k += 1
    return k < len(ts) and ts[k][1] == "="


def write_one(d, at):
    """the text of a declaration that starts in column `at`"""
    return settled(written_one(d, at))


def written_one(d, at):
    k, pad = d["kind"], " " * at
    if k == "note":
        return quoted(d["text"], at)
    hidden = k in ("define", "draw", "image") and d.get("fields", {}).get("hidden") == ("json", True)
    if hidden or k == "define" and d.get("shown"):
        said = {} if hidden and k == "define" and d.get("shown") else {"show": ("json", not hidden)}
        d = {**d, "fields": {**said, **{a: v for a, v in d.get("fields", {}).items() if a != "hidden"}}}
    if d.get("object") and k == "define" and d.get("params") is None:  # seen goes without saying there
        if d["fields"].get("show") == ("json", True):
            d = {**d, "fields": {a: v for a, v in d["fields"].items() if a != "show"}}
        elif not d.get("shown") or hidden:
            d = {**d, "fields": {"show": ("json", False), **{a: v for a, v in d["fields"].items() if a != "show"}}}
    if d.get("built"):
        return f"{pad}construction" + ("\n" + write(d["items"], at + STEP).rstrip("\n") if d["items"] else "")
    if k in ("enum", "record", "table", "when"):
        return write_group(d, at)
    if k in ("part", "use", "sequence"):
        return write_part(d, at)
    if k == "include":
        return f"{pad}include {quote(d['name'])}"
    if k == "raw":
        names = "(" + ", ".join(d["defines"]) + ")" if d.get("defines") else ""
        return f"{pad}raw {quote(d['name'])}{names} = {literal(d['json'])}"
    params = "(" + ", ".join(d["params"]) + ")" if d.get("params") is not None else ""
    if k in ("folder", "image"):
        s = f"{k} {quote(d['name'])}"
    elif k == "every":
        s = "ticker"
    elif k == "action":
        s = "action " + (quote(d["name"]) if d.get("nameless") else d["name"]) + params
    elif k == "draw":
        head = quote(d["name"] or "") + ": " if d["name"] is not None or not d.get("surface") and not stands_alone(equation(d["body"]) or flat(d["body"])) else ""
        s = head + (equation(d["body"]) or show(d["body"], 0, at, at + len(head)))
    else:
        if d["body"][0] == "match" and written(d):
            d = {**d, "body": unmatched(d["body"])}           # its cases stand where the properties would
        s = after("var " * bool(d.get("var")) + "fcn " * bool(d.get("fcn")) + d["name"] + params, d["body"], at, "=")
    props = written(d)
    rows = [pad + s]
    if props:
        for a, b, v in props:
            if b is None:
                rows += [f"{pad}    {a}:"] + statements(v, at + 2 * STEP)
            elif isinstance(v, tuple) and v[0] == "match":
                rows += [f"{pad}    {a}: match {show(v[1], 3)}"] + matched(v, at + 2 * STEP)
            else:
                rows.append(f"{pad}    {a}: " + (b if v is None or isinstance(v, str) else show(v, 0, at + STEP, at + STEP + len(a) + 2)))
    if k in ("action", "every"):
        rows += statements(d["body"], at + STEP)
    if k == "folder" and d["items"]:
        rows.append(write(d["items"], at + STEP).rstrip("\n"))
    return "\n".join(rows)


def write(ds, at=0):
    out, before = "", None
    for d in ds:
        s = write_one(d, at)
        if before is not None:
            tight = before["kind"] == d["kind"] and d["kind"] in ("define", "include") and "\n" not in s and "\n" not in before["_text"]
            out += "\n" if tight or before["kind"] == "note" and d["kind"] != "note" else "\n\n"
        out += s
        before = {**d, "_text": s}
    return out + "\n"
