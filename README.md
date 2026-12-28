<img src="extension/icons/logo.svg" width="96" height="96" alt="">

# Hotplot

Write Desmos graphs as readable files, and run them fast.

- **Language** (`.plot` files): names, folders, conditions, tables and actions instead of LaTeX inside JSON.
- **Compiler**: `hotplot build` turns a project into the JSON that desmos.com loads. `hotplot import graph.json` goes the other way, for any graph.
- **The same compiler in Rust**, for the browser and for speed: ten times as fast, the same graphs. See [docs/compiler.md](docs/compiler.md).
- **Engine** (Rust): `hotplot-engine run` opens the same JSON in a program of its own that looks and works like Desmos, made for speed. See [docs/engine.md](docs/engine.md).
- **Chrome extension**: both inside of desmos.com. *Code* puts an editor beside the graph, and each follows the other; *Engine* runs the graph in Hotplot's engine. See [docs/extension.md](docs/extension.md).

```
folder "Round"
    var money = 4
    canBuy = money >= price

    action buy
        if canBuy
            money -> money - price
```

## Start

```
cargo install --locked --path compiler                   hotplot: check, build, tidy, import ...
cargo install --locked --path engine                     hotplot-engine: runs a graph, and draws it into a file
cd plugin/skills/hotplot/examples/catch-the-star         the tutorial project, a small game: read main.plot first
hotplot build
hotplot-engine run graph.txt
```

`python -m hotplot` takes the same commands and needs only Python 3.10 (Pillow to import graphs with pictures in them); `python -m hotplot play` opens the playground.

## Manual

[One page](plugin/skills/hotplot/SKILL.md) has the rules and the way to check a program. It names seven more, one for each subject, to be opened when needed, and complete examples. [docs/design.md](docs/design.md) says why the language is as it is.

The manual is also a skill for Claude Code, so that Claude writes `.plot` files that work:

```
claude plugin marketplace add Vasiniks/hotplot            or the path of a checkout
claude plugin install hotplot@hotplot
```
