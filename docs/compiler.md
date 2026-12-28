# Two compilers

`hotplot/` (Python) is the one that decides what a program means. `compiler/` (Rust) gives the same answers, about ten times as fast, and also runs in a browser, where the
[Chrome extension](extension.md) uses it.

```
cd compiler
cargo build --release              target/release/hotplot: build, check, types, tidy, explain, import, differ
node web/build.mjs                 web/dist: the same for a web page; one function, call(json), that takes the requests of hotplot/service.py
```

What only the Python one does: projects with `hooks` or `extraNames`, several `builds` in one project (Rust: `--only-graph`), and `play`. The others get a message that says so.
In a browser about 330 brackets inside each other are the limit, and 5000 parts in one sum.

## Changing the language

1. Change `hotplot/`, with a test in `tests/`.
2. Say it on the page of its subject in the [manual](../plugin/skills/hotplot/SKILL.md), as short as it can be: Claude reads these pages as a skill. `tests/test_manual.py` compiles every program in them.
   The page of functions is made by `python -m hotplot.functions > plugin/skills/hotplot/manual/functions.md`.
3. Change `compiler/src` in the same way; most files have the names of the Python ones.
4. `python compiler/tests/same.py` asks both the same things (all examples, every block in the documentation, every program in the tests, random mistakes and random changes) and shows where they differ.
   With `--part 1/3`, `2/3` and `3/3` three of them share the work.
5. `python compiler/tests/same.py --record` writes down the new answers. `cargo test --release` replays them, and compares both compilers if there is a Python.

## What Desmos has

`compiler/tests/documented.txt` lists every function and notation Desmos documents, with how Hotplot writes it. `python compiler/tests/documented.py` looks at each one: does it compile to that formula, come back from an import,
have a place in the manual and a card, and do the real Desmos and the engine give the same value? `--write` puts what is missing or differs into [documented.md](documented.md). When Desmos adds something, add a line there.
`--matrices` does the same for the formulas in `compiler/tests/matrices.txt`, whose values were worked out by hand, and `--spellings` for the ways to write a formula in `compiler/tests/spellings.txt`.
