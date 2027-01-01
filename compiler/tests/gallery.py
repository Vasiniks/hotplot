"""Does every graph of a gallery on desmos.com come back the same?

python tests/gallery.py LINK [--product graphing-3d] [--only HASH] [--rust] [--keep FOLDER]

Fetches the graphs behind a link like https://www.desmos.com/gallery/..., takes each one over and builds it again, with the Python
compiler or (--rust) the program in HOTPLOT_PROGRAMS or target/release. The graphs are other people's work: they go into FOLDER
or a temporary one, never into the repository. What is already in FOLDER is not fetched again."""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent


def fetched(address):
    with urllib.request.urlopen(urllib.request.Request(address, headers={"Accept": "application/json"}), timeout=60) as r:
        return json.load(r)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for name, more in (("link", {}), ("--product", {}), ("--only", {}), ("--rust", {"action": "store_true"}), ("--keep", {})):
        p.add_argument(name, **more)
    a = p.parse_args()
    found = re.search(r"desmos\.com/gallery/([0-9a-f-]+)", a.link)
    if not found:
        sys.exit("a link like https://www.desmos.com/gallery/... is wanted")
    program = [str(Path(os.environ.get("HOTPLOT_PROGRAMS") or HERE.parent / "target" / "release") / ("hotplot.exe" if os.name == "nt" else "hotplot"))] if a.rust else [sys.executable, "-X", "utf8", "-m", "hotplot"]
    graphs = [g for g in fetched(f"https://www.desmos.com/api/v1/galleries/{found[1]}")["graphs"] if a.product in (None, g.get("product")) and a.only in (None, g["hash"])]
    with tempfile.TemporaryDirectory() as passing:
        folder, bad = Path(a.keep or passing), 0
        folder.mkdir(parents=True, exist_ok=True)
        for g in graphs:
            name = re.sub(r"\W", "", g["hash"])
            file = folder / f"{name}.json"
            if not file.exists():
                file.write_text(json.dumps(fetched(g["stateUrl"])), "utf-8")
            r = subprocess.run([*program, "import", str(file), str(Path(passing) / name)], capture_output=True, text=True, encoding="utf-8", cwd=HERE.parent.parent)
            last = (r.stdout + r.stderr).strip().split("\n")[-1]
            same = "the same graph" in last
            bad += not same
            print("same     " if same else "DIFFERENT", name, "" if same else last[:300])
    print(f"{len(graphs) - bad} of {len(graphs)} come back the same")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
