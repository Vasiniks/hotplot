# Hotplot

Write Desmos graphs as readable files, and run them fast.

- **Language** (`.plot` files): names, folders, conditions, tables and actions instead of LaTeX inside JSON.
- **Compiler**: `hotplot build` turns a project into the JSON that desmos.com loads. `hotplot import graph.json` goes the other way, for any graph.
- **The same compiler in Rust**, for the browser and for speed: ten times as fast, the same graphs. See [docs/compiler.md](docs/compiler.md).
- **Engine** (Rust): `hotplot run` opens the same JSON in a program of its own that looks and works like Desmos, made for speed. See [docs/engine.md](docs/engine.md).
- **Chrome extension**: both inside of desmos.com. *Code* puts an editor beside the graph, and each follows the other; *Engine* runs the graph in Hotplot's engine. See [docs/extension.md](docs/extension.md).

```
folder "Round"
    var money = 4
    canBuy = money >= price

    action buy
        if canBuy
            money -> money - price
```

The language is described in [docs/language.md](docs/language.md). Versions 1 and 2 work (3 is design); the compiler needs Python 3.10 or newer and nothing else (Pillow only
to import graphs with pictures in them).

```
python -m hotplot build example            the tutorial project, a small game: read example/main.plot first
python -m hotplot import graph.json mine   a graph of your own; how to get it: copy(JSON.stringify(Calc.getState())) in the console
python -m hotplot explain moveStar example
python -m unittest discover -s tests
```
