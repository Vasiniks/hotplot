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
2. Change `compiler/src` in the same way; most files have the names of the Python ones.
3. `python compiler/tests/same.py` asks both the same things (all examples, every block in the documentation, every program in the tests, random mistakes and random changes) and shows where they differ.
4. `python compiler/tests/same.py --record` writes down the new answers. `cargo test --release` replays them, and compares both compilers if there is a Python.
