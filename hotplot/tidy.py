"""The standard layout (plugin/skills/hotplot/manual/language.md, "Style"): spacing, indentation, one branch a line. Comments and line breaks stay, and the
program means the same: it is read again and compared."""
import re

from .signs import ALONE
from .syntax import EMPTY, MARK, SYNTAX, TODAY, TOKEN, TYPES, WIDE, SourceError, heads_part, is_curve, loops_with_equals, lines_of, looks_defined, quote, quoted, read, said, settled, token, typed, unwrap

TIGHT = {"^", ".", "...", "'"}
KEYWORDS = SYNTAX
WORDS_ONLY = KEYWORDS - {"var"}                               # what no bracket belongs to: var(list) is a function, too
NARROW = 100                                                  # a longer row is broken after a comma


def signed(tokens):
    """2(a + b), 2x and (a + b)(c + d) with their *"""
    if tokens[-1:] and tokens[-1] in (("name", "ms"), ("name", "s")) and len(tokens) > 2 and tokens[0] in (("name", "wait"), ("name", "period")):
        return [*signed(tokens[:-1]), tokens[-1]]             # wait 350 ms
    out, said = [], typed(tokens) or heads_part(tokens)       # said: point P = ..., part button(...)
    for t in tokens:
        if out and not (said and len(out) == 1) and (
                t[0] == "name" and t[1] not in KEYWORDS and (out[-1][0] == "num" or out[-1][0] == "name" and out[-1][1] not in KEYWORDS or
                                                             out[-1] in (("sign", ")"), ("sign", "]"))) or
                t == ("sign", "(") and (out[-1][0] == "num" or out[-1] in (("sign", ")"), ("sign", "]")))):
            out.append(("sign", "*"))
        out.append(t)
    return plain(out)


def plain(tokens):
    """2 * (a) is 2 * a: no brackets around one name or number (those of a call stay)"""
    out = list(tokens)
    n = 0
    while n + 2 < len(out):
        before = out[n - 1] if n else ("sign", "")
        call = before[0] == "name" and before[1] not in WORDS_ONLY or before[0] == "sign" and before[1] in (")", "]", "'")
        if out[n] == ("sign", "(") and out[n + 2] == ("sign", ")") and out[n + 1][0] in ("name", "num") and not call and before[0] != "num":
            out[n:n + 3] = [out[n + 1]]
            n = max(n - 2, 0)
            continue
        n += 1
    return out


def spaced(tokens):
    """[(kind, text)] -> the text with standard spacing"""
    out, before, sign_of_number = "", None, False
    tokens = signed(tokens)
    for t in tokens:
        k, v = t
        if before is None:
            gap = ""
        else:
            a, w = before
            if a == "sign" and w in ("(", "[") or v in (")", "]", ",", ";") and k == "sign" or v == ":" and k == "sign":
                gap = ""
            elif sign_of_number or k == "sign" and v in TIGHT or a == "sign" and w in TIGHT:
                gap = ""
            elif k == "sign" and v in ("(", "[") and (a == "name" and w not in WORDS_ONLY or a == "sign" and w in (")", "]")):
                gap = ""
            else:
                gap = " "
        sign_of_number = k == "sign" and v == "-" and (before is None or before[0] == "sign" and before[1] not in (")", "]") or
                                                       before[0] == "name" and before[1] in KEYWORDS)
        out += gap + v
        before = t
    return out


def tokens_of(row):
    """([(kind, text)], comment or "", does it go on with \\ ), or None for a row that is the middle of a text"""
    out, at = [], 0
    while at < len(row):
        m = TOKEN.match(row, at)
        if not m:
            return None
        if m.lastgroup == "comment":
            return out, m.group().rstrip(), False
        if m.lastgroup == "goes_on":
            return out, m.group().rstrip(), True
        t = token(m)
        if isinstance(t, str):
            return None
        if t:
            out.append((t[0], m.group()) if m.group() in ALONE or t[0] == "name" and m.lastgroup == "name" else t)      # π and U_All stay
        at = m.end()
    return out, "", False


def branches(tokens):
    """the rows of a choice, one for each branch; None: there is no choice outside of brackets"""
    rows, depth, found = [[]], 0, False
    for n, (k, v) in enumerate(tokens):
        depth += k == "sign" and (v in "([") - (v in ")]")
        found |= k == "name" and v == "then" and not depth
        if k == "name" and v == "else" and not depth and rows[-1]:
            rows.append([])
        rows[-1].append((k, v))
    return rows if found and len(rows) > 1 else None


def expanded(tokens, at):
    """the rows of name = if ... then ... else ..., always laid out; None: no such choice, or one too long for its lines"""
    depth, start = 0, None
    for n, (k, v) in enumerate(tokens):
        if not depth and (k, v) == ("name", "if") and (n == 0 or tokens[n - 1] in (("sign", "="), ("sign", "->"))):
            start = n
            break
        depth += k == "sign" and (v in "([") - (v in ")]")
    if start is None:
        return None
    rows, depth, inner = [], 0, at + 4 * (start > 0)
    if start:
        rows.append((at, tokens[:start]))
    row, n, waits = [], start, False                          # waits: an `if` whose `then` hasn't come yet
    while n < len(tokens):
        k, v = tokens[n]
        depth += k == "sign" and (v in "([") - (v in ")]")
        if k == "name" and not depth and v == "then":
            if not waits:
                return None
            rows.append((inner, row))
            row, waits = [], False
        elif k == "name" and not depth and v == "else":
            if waits:
                return None
            rows.append((inner + 4, row))
            row = []
            if n + 1 < len(tokens) and tokens[n + 1][1] != "if":
                rows.append((inner, [(k, v)]))
                n += 1
                continue
        elif k == "name" and not depth and v == "if":
            if waits or row and row != [("name", "else")]:
                return None
            waits = True
        row.append((k, v))
        n += 1
    if waits:
        return None
    rows.append((inner + 4, row))
    laid = [" " * a + spaced(r) for a, r in rows]
    return laid if all(len(r) <= WIDE for r in laid) else None


def one_each(tokens, at):
    """go = a -> 1, b -> 2: a row for each thing that happens"""
    depth, start, rows, arrows = 0, None, [[]], 0
    for k, v in tokens:
        depth += k == "sign" and (v in "([") - (v in ")]")
        if start is None:
            start = [(k, v)] if (k, v) == ("sign", "=") and not depth else None
            if start is None:
                rows[0].append((k, v))
                continue
            head = rows[0] + start
            rows = [[]]
            continue
        if k == "name" and v in ("if", "with", "for", "match") and not depth:
            return None
        arrows += (k, v) == ("sign", "->") and not depth
        rows[-1].append((k, v))
        if (k, v) == ("sign", ",") and not depth:
            rows.append([])
    if start is None or arrows < 2 or not all(rows):
        return None
    return [" " * at + spaced(head)] + [" " * (at + 4) + spaced(r) for r in rows]


def filled(tokens, at):
    """a row that is too long, broken after commas inside of its widest brackets; a matrix after each of its rows"""
    if at + len(spaced(tokens)) <= NARROW:
        return None
    opened, spans, commas, semis = [], [], {}, {}
    for n, (k, v) in enumerate(tokens):
        if k == "sign" and v in "([":
            opened.append(n)
        elif k == "sign" and v in ")]" and opened:
            spans.append((opened.pop(), n))
        elif (k, v) == ("sign", ",") and opened:
            commas.setdefault(opened[-1], []).append(n)
        elif (k, v) == ("sign", ";") and opened:
            semis.setdefault(opened[-1], []).append(n)
    spans = [(b - a, a, b) for a, b in spans if a in commas or a in semis]
    if not spans:
        return None
    wide, a, _ = max(spans)
    if 2 * wide < len(tokens):                                # it wouldn't get much shorter
        return None
    cuts, rows, start = [n + 1 for n in semis.get(a) or commas[a]] + [len(tokens)], [], 0
    if a in semis:
        cuts.insert(0, a + 1)
    end = cuts[0]
    for cut in cuts[1:]:
        if a in semis or at + 4 * bool(rows) + len(spaced(tokens[start:cut])) > NARROW:
            rows.append(tokens[start:end])
            start = end
        end = cut
    rows.append(tokens[start:])
    return [" " * (at + 4 * (n > 0)) + (spaced(r) if n == 0 or r[0][0] != "sign" or r[0][1] in "([" else spaced([("sign", "("), *r])[1:])
            for n, r in enumerate(rows)] if len(rows) > 1 else None


def with_types(text, file, types, on):
    """types: {line: "point"}. on: writes that in front of the name defined there; not on: takes such words away"""
    rows = text.split("\n")

    def walk(lines):
        for x in lines:
            ts = [t[1] for t in x.tokens or ()]
            if ts[:1] == ["sequence"]:
                continue
            if ts[:1] == ["folder"] or ts[:1] == ["when"] or heads_part(x.tokens or ()) or x.under and x.tokens and not looks_defined(x.tokens) and ts[0] != "action" and \
                    all(t[0] in ("name", "text") for t in x.tokens) and ts[0] not in KEYWORDS | {"ticker"}:
                walk(x.under)
                continue
            words = {"var", "fcn", "action"} | TYPES
            m = re.match(r"( *)((?:(?:%s) +)*)(?=[^\s\d\W]|[^\x00-\x7f])" % "|".join(sorted(words, key=len, reverse=True)), rows[x.number - 1])
            rest = rows[x.number - 1][m.end():] if m else ""
            bare = ts[:1] == ["action"] and re.fullmatch(r"(\w+(?: *\([^()]*\))?)( *#.*)?", rest)      # action go   with its steps under it
            if not m or not (looks_defined(x.tokens) or looks_defined([t for t in x.tokens if t[1] not in words] or [("", "")]) or bare):
                continue
            if bare:
                rest = bare[1] + " =" + (bare[2] or "")
            if re.search(r"\bvar\b", m[2]):                     # that isn't a type: it says that actions change this
                continue
            word = types.get(x.number) if on else ""
            if word is not None:
                rows[x.number - 1] = m[1] + (word + " " if word else "") + rest
    walk(lines_of(text, file))
    return "\n".join(rows)


def tell_types(text, on, file="main.plot"):
    """the tidy text with the type in front of every name, or without; the graph stays the same"""
    from .playground import compile_text
    before = compile_text(text)
    if "mistakes" in before:
        m = before["mistakes"][0]
        raise SourceError(m["text"], file, m["line"] or 1)
    new = tidy(with_types(text, file, before["said"], on), file)
    after = compile_text(new)
    if after.get("graph") != before["graph"]:
        raise SourceError("the types would change what this program means, so it was left alone (please report this)", file, 1)
    return new


def types_into(folder):
    """writes the missing types into all files of a project (and the words of today, and `for k = list` for `for k in list`), and nothing else: [(file, how many lines)]. The graph stays the same"""
    from pathlib import Path

    from .build import compile_project
    from .project import Project
    _, finish, _, b = compile_project(Project(folder))
    before, missing, old = finish(), {f: [] for f, *_ in b.loops + b.old_words}, {}
    for d, w in b.untyped() + [(d, "var") for d in b.changed()]:
        missing.setdefault(d["file"], []).append((d["line"], w, bool(d.get("typeWord"))))
    try:
        for f, those in missing.items():
            path = Path(folder, f)
            old[path] = path.read_bytes()
            rows = old[path].decode("utf-8").split("\n")
            for line, w, instead in those:
                rows[line - 1] = re.sub(r"^( *)" + r"(?:\w+ +)" * instead, lambda m: m[1] + w + " ", rows[line - 1], count=1)
            path.write_bytes(words_of_today(texts_of_today(loops_with_equals("\n".join(rows)), f), f).encode("utf-8"))
        _, finish, _, b = compile_project(Project(folder))
        if finish() != before or b.untyped() or b.changed() or b.loops or any(w != "#" for *_, w in b.old_words):
            raise SourceError("the types would change the graph, so the files were left alone (please report this)", str(folder), 1)
    except BaseException:
        for path, was in old.items():
            path.write_bytes(was)
        raise
    return [(f, sum(x != y for x, y in zip(old[Path(folder, f)].decode("utf-8").split("\n"), Path(folder, f).read_text("utf-8").split("\n")))) for f in missing]


def texts_of_today(text, file):
    """## a note -> quote "a note"; a text goes on in the next line as it stands, without \\n and without a \\ at the end"""
    groups, rows, notes, bare = [], text.split("\n"), {}, set()
    open_ = lines_of(text, file, groups)
    while open_:
        x = open_.pop()
        open_ += x.under
        if x.note is not None:
            notes[x.number] = x
        elif x.said is None and [t[0] for t in x.tokens] == ["text"] and not x.under:
            bare.add(x.number)
    new, k = {}, 0                                            # row number -> what stands there now
    while k < len(groups):
        first, last, row, old, goes_on = groups[k]
        k += 1
        if old == ["##"]:
            new[first] = settled(quoted(unwrap(notes[first].note), notes[first].indent)) if first in notes else None      # the others have run on in the first one
            continue
        if not {"\\", "\\n"} & {*old} and first not in bare:
            continue
        while goes_on:                                        # a line that went on is one line: `filled` breaks it where it is too long
            _, last, more, _, goes_on = groups[k]
            row = row.rstrip() + " " + more.lstrip(" ")
            k += 1
        at, now, comment = len(row) - len(row.lstrip(" ")), "", ""
        while len(row) > 0:
            m = TOKEN.match(row)
            if m.lastgroup == "text":
                now += quote(said(m.group()))
            elif m.lastgroup == "comment" and first in bare:
                comment = " " * at + m.group() + "\n"
            else:
                now += m.group()
            row = row[m.end():]
        new[first] = comment + settled(quoted(said(now.strip().replace(MARK, "\n")), at) if first in bare else now)
        new.update(dict.fromkeys(range(first + 1, last + 1)))
    return "\n".join(now for n, r in enumerate(rows, 1) if (now := new.get(n, r)) is not None)


def words_of_today(text, file):
    """number a = 1 -> num a = 1, points p = [...] -> list p = [...]"""
    rows, open_ = text.split("\n"), lines_of(text, file)
    while open_:
        x = open_.pop()
        open_ += x.under
        if x.said in TODAY:
            rows[x.number - 1] = re.sub(r"^( *)%s\b" % x.said, lambda m: m[1] + TODAY[m[0].strip()], rows[x.number - 1])
    return "\n".join(rows)


def shown(text, file):
    """draw p = (1, 2) -> p = (1, 2) with `show: yes` under it; what can only be drawn just loses its `draw`"""
    rows, flat = text.split("\n"), []

    def walk(lines):
        for x in lines:
            flat.append(x)
            if not x.tokens or x.tokens[0][1] not in ("enum", "record", "table"):      # there `draw` is a name like any other
                walk(x.under)
    walk(lines_of(text, file))
    more, gone = {}, set()
    for n, x in enumerate(flat):
        if x.tokens and x.tokens[0][1] == "every":
            rows[x.number - 1] = re.sub(r"\bevery +tick\b", "ticker", rows[x.number - 1], count=1)
            for y in x.under:
                if [t[1] for t in y.tokens[:2]] == ["minStep", ":"]:
                    rows[y.number - 1] = rows[y.number - 1].replace("minStep", "period", 1)
        for y in x.under if x.tokens and x.tokens[0][1] != "folder" else []:
            if [t[1] for t in y.tokens or ()] == ["hidden", ":", "yes"]:
                rows[y.number - 1] = rows[y.number - 1].replace("hidden", "show").replace("yes", "no", 1)
        if not x.tokens or x.tokens[0][1] != "draw" or x.tokens[1:2] and x.tokens[1][0] == "sign" and x.tokens[1][1] not in ("(", "[", "-"):
            continue
        ts = [t for t in x.tokens[1:] if t[1] not in ("var", "fcn")]
        rows[x.number - 1] = re.sub(r"^( *)draw +", r"\1", rows[x.number - 1])
        if ts[0][0] == "name" and not is_curve(ts) and looks_defined(ts):
            said = {t[1] for y in x.under for t in (y.tokens or ())[:1]}
            if "label" in said and any("show: no" == rows[y.number - 1].strip() for y in x.under):      # only its text is seen
                gone.update(y.number for y in x.under if rows[y.number - 1].strip() == "show: no")
                continue
            option = next((y for y in x.under if [t[1] for t in y.tokens[1:2]] == [":"]), None)
            end = (option or next((y for y in flat[n + 1:] if y.indent <= x.indent), None))
            end = end.number - 1 if end else len(rows)
            while not option and (not rows[end - 1].strip() or rows[end - 1].strip().startswith("#")):
                end -= 1
            more[end] = " " * (option.indent if option else x.indent + 4) + "show: yes"
    return "\n".join(y for n, r in enumerate(rows, 1) for y in ([r] * (n not in gone) + ([more[n]] if n in more else [])))


def meaning(x):
    """declarations without their places in the file"""
    if isinstance(x, dict):
        return {k: meaning(v) for k, v in x.items() if k not in ("line", "lines", "old", "typeWord", "bare", "loops", "words")}
    if isinstance(x, (list, tuple)):
        return [meaning(y) for y in x]
    return x


def tidy(text, file="main.plot"):
    """the text in the standard layout; raises SourceError when it can't be read"""
    for choices, breaks in ((True, True), (True, False), (False, False)):      # what can't be told in this layout stays as it is
        try:
            return laid_out(text, file, choices, breaks)
        except SourceError:
            if not breaks and not choices:
                raise


def aired(out, stands, placed, end):
    """an empty line around what takes several rows, and never two of them"""
    order, large = sorted(placed), {}
    for n, k in enumerate(order):
        inside = [m for m in order[n + 1:] if stands[m][0] is not None and stands[m][0] == k]
        next_ = placed[inside[0]][0] if inside else None
        if next_ is None:                                     # the last of its folder: up to whatever comes after, less indented or not
            at, depth = placed[k][1], None
            depth = len(out[at]) - len(out[at].lstrip()) if at < len(out) else 0
            next_ = at + 1
            while next_ < end and (not out[next_].strip() or len(out[next_]) - len(out[next_].lstrip()) > depth):
                next_ += 1
        rows = [r for r in out[placed[k][1]:next_] if r.strip()]
        large[k] = len(rows) > 1
    air = set()
    for n, k in enumerate(order):
        before_, note, folder = stands[k]
        if before_ is None or stands[before_][1] and not folder:      # the first one; what stands under its note
            continue
        after = next((m for m in order[n + 1:] if stands[m][0] == k), None)
        if large[before_] and not stands[before_][1] or large[k] and not note or folder or note and after and large[after]:
            a, b = placed[k][:2]
            if not any(not r for r in out[a:b]):
                air.add(a)
    done = []
    for n, r in enumerate(out):
        if n in air and done and done[-1]:
            done.append("")
        if r or done and done[-1]:
            done.append(r)
    return done


def laid_out(text, file, choices, breaks):
    before = read(text, file)
    text = shown(words_of_today(texts_of_today(loops_with_equals(text.replace("\r\n", "\n")), file), file), file)
    groups = []
    lines_of(text, file, groups)
    inside = {n for a, b, *_ in groups for n in range(a + 1, b + 1)}      # rows that start in a text: nothing in them may change
    rows = [r if n in inside or n + 1 in inside else r.rstrip() for n, r in enumerate(text.split("\n"), 1)]
    heads = {}                                                # row number -> (new indentation, old one, is it a row of a table)
    stands = {}                                               # row number of a definition -> (the one before it in its folder, is it a note, a folder)

    def walk(lines, depth, table, folder):
        before_ = None
        for x in lines:
            heads[x.number] = (4 * depth, x.indent, table)
            word = x.tokens[0][1] if x.tokens else ""
            is_folder = word in ("folder", "when") or heads_part(x.tokens or ()) or bool(x.under) and bool(x.tokens) and all(t[0] in ("name", "text") for t in x.tokens) and \
                word not in KEYWORDS | {"ticker"}
            option = folder and depth and len(x.tokens or ()) > 1 and x.tokens[1][1] == ":" and x.tokens[0][0] == "name"
            if folder and not option:
                stands[x.number] = (before_, x.is_quote, is_folder and not heads_part(x.tokens or ()))
                before_ = x.number
            walk(x.under, depth + 1, word == "table" and len(x.tokens) == 2, is_folder)
    walk(lines_of(text, file), 0, False, True)
    out, comments, n, number = [], [], 0, 0
    placed = {}                                               # row number of a definition -> [where its rows start in out, with its comments]

    def flush(indent):
        out.extend(" " * indent + c if c else "" for c in comments)
        comments.clear()

    starts = sorted(heads)
    while number < len(rows):
        number += 1
        row = rows[number - 1]
        if number not in heads:                               # an empty line or a comment by itself: it belongs to what follows
            comments.append(row.strip())
            continue
        new, old, table = heads[number]
        if number in stands:
            placed[number] = [len(out), 0]
        flush(new)
        if number in stands:
            placed[number][1] = len(out)
        this = number
        after = next((h for h in starts if h > number), len(rows) + 1)
        end = after - 1
        while end > number and end not in inside and (not rows[end - 1].strip() or rows[end - 1].strip()[0] == "#"):
            end -= 1
        block = rows[number - 1:end]
        number = end
        if table:
            out += [" " * new + r.strip() if r.strip() else "" for r in block]
            continue
        parts = [tokens_of(r) for r in block]
        if any(p is None for p in parts):                     # a text over several rows
            far = lambda r: " " * max(len(r) - len(r.lstrip(" ")) + new - old, 0) + r.lstrip(" ") if r.strip() else EMPTY + r  # noqa: E731
            out += [" " * new + block[0].lstrip(" ")] + [far(r) for r in block[1:]]
            continue
        whole = [t for p in parts for t in p[0]]
        clean = not any(p[1] for p in parts)
        laid = expanded(whole, new) if choices and clean else None
        if not laid and breaks and clean:
            laid = (one_each(whole, new) if this in stands else None) or (filled(whole, new) if len(parts) == 1 or any(len(r) > NARROW for r in block) else None)
        if laid:
            out += laid
            continue
        if len(parts) > 1 and not any(p[1] for p in parts) and parts[0][0][-1][1] != "=":
            split = branches(whole)
            if split:
                laid = [" " * (new + 4 * (k > 0)) + spaced(r) for k, r in enumerate(split)]
                if all(len(r) <= WIDE for r in laid):
                    out += laid
                    continue
        for k, (r, (ts, comment, _)) in enumerate(zip(block, parts)):
            at = new if k == 0 else max(new + (len(r) - len(r.lstrip(" "))) - old, 0)
            if k and ts:                                      # a sign that starts a row: is it the minus of a number, or does it take from the row above?
                last = next((p[0][-1] for p in reversed(parts[:k]) if p[0]), ("sign", "("))
                front = ("sign", "(") if last[0] == "sign" and last[1] not in ")]" or last[0] == "name" and last[1] in KEYWORDS else ("name", "a")
                out.append(" " * at + (spaced([front, *ts])[1:].lstrip() if ts[0][0] == "sign" else spaced(ts)) + "  " * bool(comment and ts) + comment)
            else:
                out.append(" " * at + spaced(ts) + (("  " if comment[0] == "#" else " ") if comment and ts else "") + comment)
    end = len(out)
    flush(0)
    if breaks:
        out = aired(out, stands, placed, end)
    while out and not out[-1]:
        out.pop()
    done = "\n".join(out).replace(EMPTY, "") + "\n"
    if meaning(read(done, file)) != meaning(before):
        raise SourceError("Tidy up would change what this program means, so it left it alone (please report this)", file, 1)
    return done
