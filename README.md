<p align="center"><img src="extension/icons/logo.svg" width="112" height="112" alt="Hotplot logo"></p>

<h1 align="center">Hotplot</h1>

<p align="center">Write Desmos graphs as code, and run them in a faster engine.</p>

<p align="center"><img src="extension/store/1-code.png" width="860" alt="A sunflower of 500 points on desmos.com, with its program beside it"></p>

```
num turn = 137.5
    slider: 130 to 145
    step: 0.1

list seed = [1...500]
list far = 0.42 * sqrt(seed)
list turned = seed * turn * pi / 180

list flower = far * (cos(turned), sin(turned))
    show: yes
    color: hsv(20 + 3.5 * far, 0.95, 0.55 + 0.045 * far)
```

Each line becomes one line in Desmos. Any graph can be turned into a program, too.

| | |
| --- | --- |
| **Chrome extension** | Adds two buttons to desmos.com/calculator (in Geometry and 3D only the first). *Code* puts an editor beside the graph, and each follows the other. *Engine* runs the graph in Hotplot's engine, which can also save it as a video or GIF. [More](docs/extension.md) |
| **Language** | Full names, functions with several steps, conditions, tables, and parts to use many times. [Manual](plugin/skills/hotplot/SKILL.md), [why it is as it is](docs/design.md) |
| **Compiler** | From a program to a graph and back, on the command line; notebooks, too. [More](docs/compiler.md) |
| **Engine** | Loads the JSON of any Desmos graph and runs it without Desmos, in a window or in the browser. Geometry and 3D as well; no simulations. [More, with measured speed](docs/engine.md) |

## The extension

Wants [Node](https://nodejs.org) 24 and [Rust](https://rustup.rs).

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
node engine/web/build.mjs
node compiler/web/build.mjs
cd extension
npm ci --ignore-scripts
npm run build
```

Then open `chrome://extensions`, switch on *Developer mode*, press *Load unpacked* and choose `extension/dist`.

## The command line

```
cargo install --locked --path compiler
cargo install --locked --path engine
cd plugin/skills/hotplot/examples/catch-the-star
hotplot build
hotplot-engine run graph.txt
```

This builds a small game and opens it. `hotplot import graph.json` turns a graph into a program.

## With Claude Code

The manual is also a skill, so that Claude writes programs that work:

```
claude plugin marketplace add Vasiniks/hotplot
claude plugin install hotplot@hotplot
```

---

[Apache License 2.0](LICENSE). [Privacy](docs/privacy.md). Hotplot is not made by or connected with Desmos Studio PBC. Whose work is in the extension: [third-party.txt](extension/third-party.txt).
