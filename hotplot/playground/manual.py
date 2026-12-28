"""The manual (plugin/skills/hotplot) as pages of the playground: /manual is the one page with the rules, /manual/see one of the others."""
import html
import re
from pathlib import Path

TOP = Path(__file__).resolve().parents[2]
MANUAL = TOP / "plugin" / "skills" / "hotplot"
PAGES = {"start": ("On one page", MANUAL / "SKILL.md"), **{n: (t, MANUAL / "manual" / f"{n}.md") for n, t in {
    "language": "The language", "see": "Things to see", "happen": "Things that happen", "data": "Data", "parts": "Parts", "functions": "Functions",
    "testing": "Testing", "projects": "Projects and commands"}.items()}, "engine": ("The engine", TOP / "docs" / "engine.md")}
CODE = re.compile(r'(?P<c>#(?![0-9a-fA-F]{6}\b).*)|(?P<s>"[^"\n]*")|(?P<k>\b(?:number|numbers|point|points|color|colors|shape|shapes|list|fcn|action|var|part|sequence|wait|repeat|'
                  r'ticker|enum|table|record|when|match|if|then|else|for|with|in|and|or|not|folder|image|sum|product|integral|yes|no)\b)')


def coloured(code):
    out, at = [], 0
    for m in CODE.finditer(code):
        out.append(html.escape(code[at:m.start()]) + f'<i class="{m.lastgroup}">{html.escape(m.group())}</i>')
        at = m.end()
    return "".join(out) + html.escape(code[at:])


def inline(s):
    """`code`, **bold**, *slanted*, [links](to.md)"""
    kept = []

    def keep(m):
        kept.append(f"<code>{html.escape(m.group(1))}</code>")
        return f"\0{len(kept) - 1}\0"
    s = re.sub(r"`manual/([\w-]+)[.]md`", r"[\1](\1.md)", s)
    s = html.escape(re.sub(r"`([^`]+)`", keep, s), quote=False)
    s = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", lambda m: '<a href="' + re.sub(r"^([\w-]+)[.]md$", r"{under}/manual/\1", m[2]) + f'">{m[1]}</a>', s)
    s = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", s)
    s = re.sub(r"(?<![\w*])\*([^*\s][^*]*)\*(?![\w*])", r"<em>\1</em>", s)
    return re.sub("\0(\\d+)\0", lambda m: kept[int(m[1])], s)


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")


def blocks(rows, heads):
    """the part of Markdown that the manual uses: headings, lists (also in lists), tables, code, paragraphs"""
    out, k = [], 0
    while k < len(rows):
        row = rows[k]
        if not row.strip():
            k += 1
        elif row.startswith("```"):
            end = next((n for n in range(k + 1, len(rows)) if rows[n].startswith("```")), len(rows))
            code = "\n".join(rows[k + 1:end])
            out.append(f"<pre>{html.escape(code) if row.strip() != '```' else coloured(code)}</pre>")
            k = end + 1
        elif m := re.match(r"(#+) (.*)", row):
            heads.append((len(m[1]), re.sub(r"[`*]", "", m[2]), slug(m[2])))
            out.append(f'<h{len(m[1])} id="{slug(m[2])}">{inline(m[2])}</h{len(m[1])}>')
            k += 1
        elif row.startswith("|"):
            cells = []
            while k < len(rows) and rows[k].startswith("|"):
                cells.append([c.replace("\0", "|").strip() for c in rows[k].replace("\\|", "\0").strip().strip("|").split("|")])
                k += 1
            body = [c for c in cells if not all(re.fullmatch(r":?-+:?", x) for x in c)]
            head = body.pop(0) if len(body) < len(cells) else []
            line = lambda c, tag: "<tr>" + "".join(f"<{tag}>{inline(x)}</{tag}>" for x in c) + "</tr>"  # noqa: E731
            out.append('<div class="wide"><table>' + (line(head, "th") if any(head) else "") + "".join(line(c, "td") for c in body) + "</table></div>")
        elif m := re.match(r"(-|\d+\.) +", row):
            items, tag = [], "ul" if m[1] == "-" else "ol"
            while k < len(rows) and (m := re.match(r"(-|\d+\.) +", rows[k])):
                inner, deep = [rows[k][m.end():]], m.end()
                k += 1
                while k < len(rows) and (not rows[k].strip() or rows[k].startswith("  ")):
                    inner.append(rows[k][min(deep, len(rows[k]) - len(rows[k].lstrip())):])
                    k += 1
                items.append("<li>" + "".join(blocks(inner, heads)) + "</li>")
            out.append(f"<{tag}>{''.join(items)}</{tag}>")
        else:
            text = []
            while k < len(rows) and rows[k].strip() and not re.match(r"```|#+ |\||(-|\d+\.) ", rows[k]):
                text.append(rows[k].strip())
                k += 1
            text = text or [rows[k]]
            k += not text[0] or k < len(rows) and rows[k] is text[0]
            out.append(f"<p>{inline(' '.join(text))}</p>")
    return out


def page(name, under):
    """the page of this name, or None"""
    if name not in PAGES or not PAGES[name][1].exists():
        return None
    heads = []
    body = "".join(blocks(re.sub(r"\A---\n.*?\n---\n", "", PAGES[name][1].read_text("utf-8"), flags=re.S).split("\n"), heads))
    tabs = "".join(f'<a href="{under}/manual/{n}"{" aria-current=page" if n == name else ""}>{t}</a>' for n, (t, _) in PAGES.items())
    parts = "".join(f'<a href="#{s}">{html.escape(t)}</a>' for level, t, s in heads if level == 2)
    return (Path(__file__).parent / "manual.html").read_text("utf-8").replace("{title}", PAGES[name][0]).replace("{tabs}", tabs).replace("{parts}", parts).replace("{body}", body).replace("{under}", under)
