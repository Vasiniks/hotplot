"""What differs between two graphs."""
from .graphs import load, normal_state


def differences(a, b):
    """what differs between two graphs, exactly: [text]"""
    out = [f"{k}: {str(a.get(k))[:100]} | {str(b.get(k))[:100]}" for k in {**a, **b} if k != "expressions" and a.get(k) != b.get(k)]
    xa, xb = a["expressions"], b["expressions"]
    out += [f"{k}: {str(xa.get(k))[:200]} | {str(xb.get(k))[:200]}" for k in {**xa, **xb} if k != "list" and xa.get(k) != xb.get(k)]
    la, lb = {e["id"]: e for e in xa["list"]}, {e["id"]: e for e in xb["list"]}
    for i in {**lb, **la}:
        x, y = la.get(i), lb.get(i)
        if x is None or y is None:
            out.append(f"item {i}: only in the {'second' if x is None else 'first'}")
        elif x != y:
            out += [f"item {i} {k}: {str(x.get(k))[:120]} | {str(y.get(k))[:120]}" for k in {**x, **y} if x.get(k) != y.get(k)]
    if not out and [e["id"] for e in xa["list"]] != [e["id"] for e in xb["list"]]:
        out.append("the items stand in another order")
    return out


def compare(a, b, normal=False):
    a, b = load(a), load(b)
    if normal:
        a, b = normal_state(a), normal_state(b)
    found = differences(a, b)
    print("\n".join(found[:40] + [f"{len(found)} differences"]))
    raise SystemExit(bool(found))
