# The engine

`engine/` is a Rust program that loads the JSON of a Desmos graph (`Calc.getState()`, or what `hotplot build` writes) and works it
out without Desmos. It knows nothing of the Hotplot source and nothing of any one graph.

Status, 2026-12-27: values, actions, the ticker, clicks and a window are there. Everything was compared with the real Desmos (v1.13); see
"What is proven".

## Build and use

```
cd engine
cargo build --release -j 6
cargo test --release

target/release/hotplot-engine run graph.json                    # a window: draws the graph, runs the ticker, takes clicks
target/release/hotplot-engine shot graph.json picture.png       # the same picture into a file
target/release/hotplot-engine values graph.json                 # every definition with its value
target/release/hotplot-engine frame graph.json                  # what is on the screen, in order, as JSON
target/release/hotplot-engine play graph.json script.json       # ticks and clicks without a window
target/release/hotplot-engine bench graph.json script.json      # the same five times, with the times by scene
target/release/hotplot-engine time graph.json                   # how long loading and working out everything takes
target/release/hotplot-engine draws graph.json                  # definitions that draw random numbers (tools/record.mjs asks for these)
```

| Option | |
|---|---|
| `--size 1000x600` | size of the graph in pixels; a window without it has the proportions the graph was saved with |
| `--pictures folder` | where downloaded pictures are kept (otherwise `hotplot-pictures` in the system's temporary folder). A picture is downloaded once for each address |
| `--json out.json` | `values`, `frame`: for programs; `play`: the values at the end, and `out.name.json` at each `save` |
| `--each` | `play`: one line for each step with what it wrote |
| `--slow 1` | `play`: which definitions took the time in ticks of 1 ms and more |
| `--state new.json` | `play`: the graph as it stands at the end, to be loaded by the engine or by Desmos |
| `--shot end.png` | `play`, `run`: the picture at the end |
| `--script s.json` | `run`: do these steps while the window is open, tell the times by scene, close |
| `--seconds 10` | `run`: close after that time and tell the times |
| `--runs 5` | `bench`: how often; `shot`: draw it so often and tell how long the graphics card took |
| `--set values.json` | give names other values first: `{"S_{core}": {"type": 1, "value": 5}}`, `type` as Desmos counts kinds (print.rs) |
| `--partly` | run although the graph uses something the engine doesn't have |

In the window the space bar stops and starts the ticker, Escape closes it. The graph keeps its width; the window decides how much of its height is
seen.

A script is a list of steps:

```
[{"scene": "a hand"},                                  times count for this scene from here on
 {"click": [1, 2]}, {"click": "P_{lace}"},             a point, or a formula for it
 {"tick": 16}, {"tick": 16, "times": 100},             the ticker, so many milliseconds after the last
 {"tick": "least", "for": 5000},                       as often as the graph's minimum step allows, for 5 s
 {"tick": "least", "until": "g=1", "most": 1000},
 {"set": {"a": "5"}},
 {"save": "name"}]
```

**What it can't do it says.** An unknown function or notation is an error at load, with the item's name. An item that has values but can't be
drawn (a table), a label with a formula in it, a slider that moves on its own and a picture that can't be had are named too. A mistake that Desmos
reports as well ("Cannot add a point and a number") is no such error: the definition is in error, as it is there.

Not there: tables, regressions, simulations, points in space, matrices, `stats`, degrees, logarithmic axes, slopes of slopes and of some
functions (`hypot`, `normalcdf`, `arctan(y,x)`, statistics), clicks on curves, dragging points, zooming, `numberToString`, `directedAngleMarker`,
`polygonInteriorDirectedAngles`, `polygonInteriorUndirectedAngles`, `distanceThreeD`.

There, and compared: names in Greek letters, `\sum`, `\prod`, `\int`, `n!`, `rgb`, `hsv`, `okhsv`, `oklab`, `oklch`, 55 of the 60 functions Desmos has but
doesn't list (`hotplot`'s hidden functions), statistics and chances (`quantile`, `corr`, `normalcdf`, `binompdf` ...).

## How it works

| File | |
|---|---|
| `parse.rs` | LaTeX to a tree, the grammar of `hotplot/formula.py` |
| `code.rs` | tree to code: names looked up, kinds known, list work as one loop over the elements |
| `run.rs` | works out values; a definition only when something reads it, and again only when something it read has changed |
| `graph.rs` | items, definitions, who reads what |
| `num.rs` | numbers |
| `slope.rs` | `f'(x)` |
| `extra.rs`, `colour.rs` | the functions Desmos doesn't list, integrals; `okhsv` and the like |
| `play.rs` | actions, ticks, clicks, scripts, and the comparison with a run recorded in Desmos |
| `frame.rs` | what is on the screen, and what a click meets |
| `curves.rs` | lines and areas given by formulas |
| `scene.rs`, `words.rs` | from there to triangles: graph paper, shapes, labels |
| `gpu.rs`, `shader.wgsl`, `window.rs`, `pictures.rs` | the graphics card (wgpu), the window (winit), downloads |

Found by asking the API (v1.13), and copied:

- **Numbers are fractions** while numerator and denominator stay below 2^53: `0.1+0.2` is `0.3`, `floor(0.7*10)` is 7, also through definitions and
  lists. Results of `max`, `min`, `median`, `sin` ... are floats, but a whole one counts as a fraction again.
- `sin`, `cos` and `tan` are exact at multiples of pi/2. A negative number to the power p/q has a real root when q is odd.
- **`with` and `for` replace a name inside the definitions the formula reads** too; a function's parameter doesn't.
- In an `if` whose branches are lists, a single value becomes as long as the *last* list written in it.
- `[1...0]` is `[1,0]`, `[1...2.5]` is `[1,2,3]`: the count is rounded.
- **Setting one name twice** in an action is an error when both are reached, also through named actions, and then nothing at all is written. It is an
  error as well when the two stand side by side in a branch that isn't taken. With `a=0`, `b=0`:

  | action | m=1 | m=2 |
  |---|---|---|
  | `{m=1:a->5},{m=2:a->6}` | a=5 | a=6 |
  | `a->5,{m=2:a->6}` | a=5 | error, nothing written |
  | `a->5,a->5` | error | error |
  | `b->1,{m=2:(a->5,a->6)}` | error | error |
- **Writing** goes through text: a number is written as JavaScript writes it and read again, from 1e21 and below 1e-6 as `m\cdot 10^{e}`. A value with
  anything undefined in it isn't written. Writing to a slider doesn't snap it to its steps.
- **The ticker**: the first tick only starts the clock. The picture nearest to the minimum step gets the tick: at 60 pictures a second a step of
  24 ms and less gives 17 ms, 26 to 40 give 33, 42 to 55 give 50. `dt` is in whole milliseconds.
- **Clicks** count when the button comes up on what it went down on, at whole pixels. A picture takes every click inside its frame and mask, seen or
  not, and keeps it from what lies below; its edges are outside. Points reach 10 pixels, the nearest wins. A polygon counts only when its action
  would do something: first the topmost whose area or line (3 pixels around it) is met, then lines within 10 pixels. A hidden point whose label is shown can be
  clicked.
- **Pictures** drawn less than half as large as they are come from a copy halved again and again, the smallest that is still large enough, with the four
  nearest colours: that is how the browser does it, and the only way to get the same pixels.
- Labels lie on top of everything. The green `#388c46` is drawn as `#348543`.
**Random numbers differ from Desmos's.** There they are fixed by the graph's `randomSeed`, the item's id, which draw of the item it is, the
seed given and, with `includeFunctionParametersInRandomSeed`, the parameters of the function around it. How the number comes from these was
not found. The engine draws from the same things but the id with a generator of its own.

## What is proven

The tools need Playwright's Chromium and one browser at a time.

| Tool | |
|---|---|
| `reference.mjs graph.json ref.json` | asks Desmos for every formula of a graph: definitions, parts of pictures, what each click and the ticker would set |
| `record.mjs graph.json script.json run.json` | plays a script in Desmos: what each click hit, what each step wrote, all values at each `save` |
| `compare.mjs graph.json ref.json`, `compare.mjs graph.json run.json --run` | the engine beside it. Numbers drawn by chance are taken from Desmos, so that all that is computed from them is checked too |
| `drawn.mjs` | the places, sizes, angles, opacities, masks and order of the pictures Desmos hands to its canvas, beside `frame` |
| `look.mjs graph.json out --raw` | a screenshot of Desmos and every call to its canvas |

**Runs** (every written value and every click, then all values at the end and in between):

| Graph | runs | steps | clicks | values written | drawn by chance | differences |
|---|---|---|---|---|---|---|
| a game of 1,810 items | 7 | 1,874 | 282 | 5,262 | 62 | 0 |
| the same, 2,928 items | 6 | 1,659 | 232 | 5,511 | 62 | 0 |
| the playground's examples and a neural network that trains | 8 | 321 | 20 | 793 | 89 | 0 |

One value differed at the end of one long run, in both versions of the game: Desmos had rewritten the width of a picture (0.8472 to 0.85) when it was clicked. In the saved states 2,869
and 3,395 formulas agree with 20 to 32 thousand numbers each, 99% of them to the last bit, the others within 2e-14 of their size; in the neural
network within 4e-12 after 60 steps of training.

**Pictures**: nine states of the game, 1200 x 696, beside Chromium's screenshot: on average 0.4 to 0.8 of 255 off, 0.6 to 1.8% of the pixels by more than 8, 0.01 to 0.3% by more than 32 (edges of masks). The eight
examples: 0.6 to 1.2 on average; there the letters differ a little, and Desmos's own mark in the corner is counted.

**Small tests**, `cargo test`: 1,560 formulas, 136 graphs with clicks, 52 actions with Desmos's answers; sliders; curves.

Known to be different:

- Random numbers (above).
- Integrals have a method of their own: the last digits differ (`\int_{0}^{1}\frac{1}{\sqrt{x}}dx` is 2, in Desmos 1.9999999928).
- `okhsv` at the very edge of the colours a screen has: up to 0.5 of 255 in one channel.
- A label without a place of its own stands to the right of its point, or in the first free place; Desmos chooses by rules that were not found.
  Coordinates as labels and formulas in labels are written in plain letters.
- Lines that cross themselves with an opacity below 1 can be darker where they overlap.

## How fast

Milliseconds, on a PC with an RTX 5070, median and worst. `bench`, 5 runs, the scenes of the game's own speed test, 2,928 items: a tick with everything that
is on the screen afterwards.

| scene | ticks a run | tick, median | tick, worst | click, median | click, worst | all work of a run |
|---|---|---|---|---|---|---|
| nothing happens | 36 | 0.042 | 0.097 | | | 1.5 |
| cards picked and put back | 360 | 0.068 | 0.260 | 0.109 | 0.205 | 25.7 |
| playing a hand | 92 | 0.073 | 0.491 | 0.441 | 0.478 | 8.0 |
| shop, nothing happens | 36 | 0.055 | 0.167 | | | 2.1 |
| a hand with five jokers | 216 | 0.080 | 1.325 | 0.439 | 0.637 | 20.4 |
| looking at goods | 114 | 0.206 | 0.567 | 0.210 | 0.302 | 21.2 |
| new goods | 34 | 0.057 | 0.130 | 0.586 | 0.634 | 2.7 |
| buying | 34 | 0.090 | 0.293 | 0.428 | 0.521 | 3.8 |
| opening a pack of cards | 236 | 0.049 | 3.250 | 1.322 | 1.417 | 44.8 |
| opening a pack of jokers | 236 | 0.031 | 1.236 | 1.257 | 1.484 | 43.6 |

Loading takes 46 ms. On desmos.com an update of the game takes 90 to 100 ms while a hand is played.

In the window, one run after another, three runs; the processor's part of a frame is asking what is shown, making the triangles and handing them
over; the graphics card's part lasts until it reports that it is done.

| scene | the tick alone | frame, processor | frame, graphics card (see below) |
|---|---|---|---|
| nothing happens | 0.050 / 0.083 | 0.729 / 1.090 | 6.2 / 19.0 |
| cards picked and put back | 0.019 / 0.229 | 0.367 / 1.054 | 6.4 / 19.8 |
| playing a hand | 0.014 / 0.674 | 0.371 / 1.150 | 6.4 / 24.1 |
| shop, nothing happens | 0.045 / 0.095 | 0.827 / 1.374 | 5.6 / 16.4 |
| a hand with five jokers | 0.016 / 1.135 | 0.396 / 1.214 | 6.3 / 17.2 |
| looking at goods | 0.022 / 0.076 | 0.683 / 1.539 | 5.2 / 19.6 |
| new goods | 0.017 / 0.066 | 0.452 / 1.335 | 6.5 / 14.6 |
| buying | 0.023 / 0.076 | 0.455 / 1.435 | 7.6 / 14.6 |
| opening a pack of cards | 0.018 / 0.804 | 0.363 / 4.913 | 6.5 / 18.6 |
| opening a pack of jokers | 0.016 / 0.696 | 0.297 / 4.887 | 6.3 / 19.5 |

"median / worst": the median of the three medians, the worst of all. The card's part is an upper bound: two other programs were using the card (91%
busy when looked at right after). The 772 triangles of a round in 37 calls took it 6 to 7.7 ms then, no matter how large the picture; earlier, with
the card less busy, the median in the window was 1.5 ms. A picture is drawn only when something on it has changed: at rest that is every 300 ms, during a hand every 11 ms.
