# The engine

`engine/` is a Rust program that loads the JSON of a Desmos graph (`Calc.getState()`, or what `hotplot build` writes) and works it
out without Desmos. It knows nothing of the Hotplot source and nothing of any one graph.

Status, 2026-12-27: values, actions, the ticker, clicks and a window in which graphs are made and changed as in Desmos are there. Values, actions, clicks and pictures were
compared with the real Desmos (v1.13); see "What is proven".

## Build and use

```
cd engine
cargo build --release -j 6
cargo test --release

target/release/hotplot-engine run graph.json                    # the window: list, graph, menus, as in Desmos
target/release/hotplot-engine shot graph.json picture.png       # the same picture into a file
target/release/hotplot-engine values graph.json                 # every definition with its value
target/release/hotplot-engine frame graph.json                  # what is on the screen, in order, as JSON
target/release/hotplot-engine play graph.json script.json       # ticks and clicks without a window
target/release/hotplot-engine bench graph.json script.json      # the same five times, with the times by scene
target/release/hotplot-engine time graph.json                   # how long loading and working out everything takes
target/release/hotplot-engine smooth graph.json                 # how long a picture takes while the paper is dragged and zoomed and sliders move
target/release/hotplot-engine film graph.json out.mp4 --ticks 300   # a film, one step for each picture
target/release/hotplot-engine draws graph.json                  # definitions that draw random numbers (tools/record.mjs asks for these)
```

| Option | |
|---|---|
| `--size 1000x600` | size of the graph in pixels; a window without it has the proportions the graph was saved with |
| `--pictures folder` | where downloaded pictures are kept (otherwise `hotplot-pictures` in the system's temporary folder). A picture is downloaded once for each address; the window opens at once and shows each when it has come |
| `--json out.json` | `values`, `frame`: for programs; `play`: the values at the end, and `out.name.json` at each `save` |
| `--each` | `play`: one line for each step with what it wrote. A step `{"show": ["m_{oney}"]}` prints values |
| `--slow 1` | `play`: which definitions took the time in ticks of 1 ms and more |
| `--state new.json` | `play`: the graph as it stands at the end, to be loaded by the engine or by Desmos |
| `--shot end.png` | `play`, `run`: the picture at the end |
| `--script s.json` | `run`: do these steps while the window is open, tell the times by scene, close. `shot --panel`: do them before the picture is taken |
| `--panel yes`, `--panel no` | `run`: with the list of the items (as it is without the option) or without it. `--panel` with `shot`: a picture of the whole window, list and all; with `bench`: the times of the list as well |
| `--names joined` | names in the list as words, *money* for `m_{oney}`, where nothing is typed. Without it (or `index`) with an index, as Desmos shows them |
| `--window 1200x800` | `shot --panel yes`: the size of the whole window |
| `--scale 1.25` | `shot`: as on a screen that Windows enlarges to 125% |
| `--seconds 10` | `run`: close after that time and tell the times; `smooth`: each movement takes that long, with as many pictures as there can be instead of 60 a second |
| `--runs 5` | `bench`: how often; `smooth`: how many pictures of each movement; `shot`: draw it so often and tell how long the graphics card took |
| `--areas card`, `--areas processor` | who works out areas and equations in x and y: the graphics card where it can (as it is without the option) or always the processor. With `shot`: the picture as a window shows it once everything is worked out, and how many areas the card drew; without it `shot` leaves them to the processor |
| `--set values.json` | give names other values first: `{"S_{core}": {"type": 1, "value": 5}}`, `type` as Desmos counts kinds (print.rs) |
| `--mouse '[["move",400,250],["down"]]'` | `shot`: do this with the mouse first ([paper.md](engine/paper.md)) |
| `--partly` | run although the graph uses something the engine doesn't have |

### Films

`film graph.json out.mp4` with one of these; the first picture is the graph as it was saved:

| Option | |
|---|---|
| `--ticks 300` | so many pictures of the running graph, each 1/fps seconds after the one before |
| `--slider a 0 10 0.1` | one for each value: from, to, step |
| `--action go 20` | so many pictures, the action done once before each but the first |
| `--fps 30`, `--size 1920x1080` | 30 without it; the size of the film, even numbers for a video |
| `--range -10 10 -5 5` | left, right, bottom, top, otherwise as saved |

`.gif` and `.png` (`out-0001.png`, ...) it writes itself. For `.mp4`, `.mov`, `.mkv` and `.webm` it hands the pictures to the `ffmpeg` on the PATH; if there is none, it says so. `--scale` and `--pictures` are the ones above.

### In a web page

`node engine/web/build.mjs` makes `engine/web/dist/` (WebAssembly; draws with WebGPU, or WebGL2 where that is missing). It wants the target `wasm32-unknown-unknown` and `wasm-bindgen-cli` in the version of `Cargo.lock`.
The [Chrome extension](extension.md) uses it like this:

```js
import init, { start } from './dist/engine.js';
await init();
const engine = await start(canvas, stateJson, '{"list": true}');   // or "list": false: only the paper with its buttons; "buttons": false: only the paper
engine.state()               // the graph as it is now, for Calc.setState
engine.load(json); engine.update(items); engine.on_change(f); engine.on_error(f); engine.show_list(on); engine.value(latex); engine.stats(); engine.stop();
```

For films and numbers (the arguments are JSON; `film.rs` and `numbers.rs` say what is in them):

```js
engine.film_things()         // what a film can be made of: { ticker, plays, own, sliders, actions, range, size, most, waits }
engine.film_begin('{"width": 1920, "height": 1080, "scale": 2, "range": null}');     // the canvas has this size now, and a copy of the graph
engine.film_step('{}'); engine.film_step('{"tick": 16.7}'); engine.film_step('{"set": {"a": "1.5"}}'); engine.film_step('{"act": "4"}');
                             // one step, one picture: read it from the canvas at once, before the page gives way to the browser. Gives back what is wrong with an action
engine.film_end();           // the graph as it was
engine.measure(true); engine.numbers(); engine.measure(false);     // what the last five seconds cost
```

`node engine/web/test.mjs` compares it with the desktop program and tries the mouse, touch, typing and the clipboard in a Chromium.

### The window

The window is Desmos's calculator: on the left the list, on the right the graph, with the same menus, fields, sliders, tables, keypad, undo and
settings. What is there and what isn't, feature by feature, is in [list.md](engine/list.md) (list, menus, files), [formulas.md](engine/formulas.md)
(formulas, typing, keypad) and [paper.md](engine/paper.md) (graph and mouse). What Desmos's page leaves to its website works on files:

| | |
|---|---|
| Ctrl + S, Ctrl + Shift + S | saves the graph as JSON, as `Calc.getState()` gives it. The first time it asks where: the file the program was started with is never overwritten unasked |
| Ctrl + O | opens a graph. Changes that aren't saved are asked about first, and when the window is closed, too |
| Ctrl + Alt + N | an empty graph |
| Ctrl + / | the list of all these keys |

With `--panel no` there is only the graph, as games are opened: Space stops and starts the ticker, Escape closes the window.

Names are shown as Desmos shows them, `m_{oney}` with an index; with `--names joined` as *money* where nothing is typed.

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

With the list there (`run`, `shot --panel`, `bench --panel`) also these. Places are pixels of the window.

```
[{"panel": false}, {"width": 300},                      fold it away or bring it back; its width
 {"scroll": 500}, {"search": "money"},
 {"fold": "Shop"}, {"fold": "all"}, {"unfold": "all"},  a folder by title or id
 {"show": "m_{oney}"},                                  the item at the top of the list: by name or id
 {"whole": "m_{oney}"}, {"hide": "m_{oney}"},           all elements of its long list; its dot clicked
 {"slide": "m_{oney}", "to": 0.5},                      the knob, from 0 to 1
 {"press": [500, 300]}, {"press": "Graph Settings"},    a click, at a place or on a button by its name (that of Desmos for screen readers)
 {"press": [18, 76], "shift": true},                    with Shift held: the menu of an item
 {"press": "key 7"},                                    a key of the keypad
 {"hold": [18, 76], "for": 1300}, {"move": [9, 9]},     held down so many milliseconds; the mouse moved there
 {"mouse": [[500, 300], [540, 300]]},                   pressed at the first place, let go at the last; with "held": true not let go
 {"key": "ctrl+z", "times": 2}, {"type": "y=x"},        keys; text sign by sign
 {"paste": "1\t2"}, {"wait": 400},                      text from outside; so many milliseconds pass
 {"picture": "a"}, {"state": "a"},                      `shot`: writes a.png and a.json (the graph as it would be saved) beside the picture
 {"wheel": [500, 300, 2]}, {"home": true}]              two steps of the wheel there; the first view
```

**Functions that call themselves** work as in Desmos: the branch that ends says what kind the function gives, 10,000 calls may be open at once
(more is undefined), a `with` around the call counts inside, too, and what the function gave for the same numbers is remembered. A list that
decides whether it ends is worked out element by element. In curves and areas they are written out where it is known how deep they go; then
the graphics card can take them too.
A function that begins at given numbers and goes on from the ones before (`f(n)={n=0:1,n f(n-1)}`, `f(0)=0`, `f(1)=1`, `f(n)=f(n-1)+f(n-2)`) is a sequence and has no such end: from 10,000 on it is counted up
from where it begins (`climb.rs`; Desmos does the same, with the same conditions: `n=` a number, as many beginnings as the longest step, a call of itself in every other branch, not only as the last thing it does).
Here it ends at 10 million.

**Areas and equations in x and y** (also in r and θ, lists of them, with conditions and the graph's own functions) are worked out by the graphics card in a
window and in a page: the formula becomes a program of the card, and values that change go in as numbers, so a moving slider makes no new program.
The first look at a new formula, until its program is made, comes from the processor, and so does what the card can't have:

- chains (`1<xy<2`), lists of more than 32, lines wider than 8 pixels, `n!`, `\gcd`, `\operatorname{lcm}`, distributions and the like, integrals, statistics, sorting, recursion of unknown depth,
  formulas of more than 4,000 steps; areas beside `y<f(x)`, `x<f(y)`, which are quick there
- where 24 binary digits are too few. For every view 192 places are worked out with 53 digits and with 24; where the border would be off by more than
  0.15 pixels, or a value is undefined only in one of them, the place counts as wrong. With more than 2 % of them wrong the processor draws the area: far zooms do that
- an area under the mouse that can be clicked, and everything with `--areas processor`; `shot` without `--areas` too

While the paper moves, the processor's curves and areas are drawn from the last ones, moved, until the new ones are there; at rest they are as exact as `shot`.

Milliseconds for a picture at 2560 x 1440 on an RTX 5070, as many pictures as there can be, the median and the worst twentieth. The engine's own (`smooth --seconds 2`)
wait for the card, those of Desmos (`smooth.mjs`) and of the engine's page don't:

| dragged / zoomed | Desmos | Engine, `--areas processor` | Desmos with GLesmos | Engine | Engine in a page, WebGPU |
|---|---|---|---|---|---|
| `af(x,y)<\sin(x)`, f of four sines and cosines | 1.4 2.4 / 1.2 3.0 | 0.2 0.8 / 0.3 1.1 | 1.5 2.4 / 1.4 1.8 | 0.3 1.0 / 2.1 3.0 | 0.6 0.9 / 0.5 2.3 |
| `\sin(20x)\sin(20y)>0` | 9.7 59 / 6.1 66 | 0.6 1.6 / 0.6 1.8 | 1.4 2.7 / 1.4 1.7 | 0.3 1.0 / 4.5 7.5 | - / 3.5 8.8 |
| Mandelbrot by recursion | 1.3 2.2 / 1.1 3.2 | 0.2 0.9 / 0.3 1.2 | 1.3 1.9 / 1.3 1.6 | 0.6 1.2 / 1.3 2.1 | 0.9 1.2 / 0.6 1.3 |
| `y=\{\mod(\floor(50x),2)=0:\sin(x)\}` and `\tan(x^2+y^2)=1` | 6.7 16 / 1.5 17 | 0.2 1.1 / 0.5 3.1 | 2.5 3.6 / 2.0 5.3 | 0.3 1.2 / 3.1 7.4 | 0.6 1.0 / 1.8 9.2 |

With the slider a of the first moving: GLesmos 31 and 374 (16 pictures in 2 seconds), the engine 2.0 and 2.9, in a page 1.4 and 2.9.

**What it can't do it says.** An unknown function or notation is an error at load, with the item's name. An item that can't be
drawn and a picture that can't be had are named too. A mistake that Desmos
reports as well ("Cannot add a point and a number") is no such error: the definition is in error, as it is there.

Graphs of Desmos Geometry and Desmos 3D (`"product"` in the file) are worked out and drawn, too: the objects of Geometry's tools can be dragged, not made,
and a graph in space is turned, moved and zoomed with the mouse. What isn't measured or isn't there: [TODO-pages.md](../TODO-pages.md).

Not there: simulations, `numberToString`, `directedAngleMarker`, `polygonInteriorDirectedAngles`,
`polygonInteriorUndirectedAngles`, `distanceThreeD`. What is known to come out differently is in [values.md](engine/values.md).

What the window doesn't have is named in the four lists above; tracing a curve by ear, Braille and the website's own parts (accounts, sharing) are left out on purpose.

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
| `slope.rs`, `longer.rs` | slopes; `longer.rs` first writes statistics and distributions out in simpler functions |
| `fold.rs` | what falls away before names are asked for: `{2>7:q,-1}` |
| `check.rs`, `complain.rs` | what an item says about itself: mistakes in Desmos's words, names to define |
| `table.rs`, `fit.rs` | tables; regressions |
| `things.rs`, `complex.rs` | distributions, tests, matrices; complex numbers |
| `plots.rs`, `shown.rs` | histograms and the like as data for the paper; what stands below a formula |
| `versions.rs` | files read and written; t-tests as older files write them |
| `doc.rs` | the graph's JSON, which is the truth in the window: every change goes through it, the engine loads what comes out; undo and redo |
| `pool.rs` | memory for small things, many at a time: loading takes a quarter less |
| `extra.rs`, `colour.rs` | the functions Desmos doesn't list, integrals; `okhsv` and the like |
| `play.rs` | actions, ticks, clicks, scripts, and the comparison with a run recorded in Desmos |
| `frame.rs` | what is on the screen, and what a click meets |
| `climb.rs` | sequences: functions that call themselves with `n-1`, counted up from their beginning |
| `curves.rs` | lines and areas given by formulas |
| `flat.rs`, `crew.rs` | their formulas as one list of small steps, worked out for many places at once; the threads that do it |
| `tiles.rs` | areas and equations in x and y in tiles of 64 pixels, which stay when the paper moves |
| `live.rs` | curves in a window: worked out beside the pictures, the last one drawn moved until the new one is there |
| `areas.rs`, `shade.rs`, `area.wgsl`, `formula.wgsl` | areas and equations that the graphics card works out itself; their formulas as its programs |
| `scene.rs`, `words.rs` | from there to triangles: graph paper, shapes, labels |
| `gpu.rs`, `shader.wgsl`, `window.rs`, `pictures.rs` | the graphics card (wgpu), the window (winit), downloads |
| `film.rs`, `reel.rs`, `numbers.rs` | one step for one picture, on a copy of the graph; the files of the command `film`; what the running graph costs |
| `desk.rs` | what the mouse and the keys do in the window; knows nothing of winit, so the tests can use it |
| `mouse.rs`, `interest.rs`, `labels.rs` | the mouse on the graph; points of interest; labels and boxes with coordinates |
| `grips.rs` | the handles of a chosen picture, and which numbers a drag writes ([paper.md](engine/paper.md#pictures-in-the-hand)) |
| `panel.rs` | the list: which rows are seen, the bar above them, what a click meets |
| `rows.rs`, `below.rs`, `models.rs` | one row; what stands below a formula, and a table's regression; the ready-made kinds of regressions |
| `menus.rs` | the menus, the settings, the ticker's row, the search |
| `pen.rs`, `boxes.rs`, `edit.rs` | what they are drawn with; boxes and shadows; plain text that is typed |
| `formula.rs` | LaTeX as a tree, and back |
| `maths.rs` | the tree set as Desmos sets it |
| `field.rs` | a formula that is typed: the cursor in the tree, every key, the mouse |
| `keypad.rs` | the keypad on the screen |
| `icons.rs` | the small signs of the buttons |
| `shapes.rs`, `objects.rs` | the objects of Desmos Geometry: worked out, and drawn |
| `space.rs`, `verdict.rs` | Desmos 3D: surfaces, curves, points and solids as triangles; what the page makes of each line |
| `tokens.rs` | Geometry's list: the small signs of its objects, their count and their rows |
| `spin.rs`, `cube.rs`, `menus3.rs` | how it is turned and zoomed; the box, the axes and the plane; its menu |
| `solid.rs`, `solid.wgsl` | these on the graphics card, with their light |
| `tint.rs`, `tint.wgsl`, `spell.rs` | colours that hang on x, y, z, u or v, as a program of the card |
| `glyphs.rs` | letters and signs in one picture on the graphics card, so that the whole list is one draw |

Found by asking the API (v1.13), and copied:

- **Numbers are fractions** while numerator and denominator stay below 2^53: `0.1+0.2` is `0.3`, `floor(0.7*10)` is 7, also through definitions and
  lists. Results of `max`, `min`, `median`, `sin` ... are floats, but a whole one counts as a fraction again.
  Two places know floats only: what hangs on the index of a sum or a product, and a function that calls itself. There `0.1+0.2` is
  `0.30000000000000004`. A sum whose body doesn't hang on the index is that value times the count, and exact. `distance` takes floats, too.
- **The last digit** of `sin`, `ln`, `^` ... is the browser's: Desmos asks the browser's own functions, and so does the engine in a page (`src/js.rs`), so
  both say the same. On the desktop there is no browser, and the last digit can be another. Factorials of broken numbers, `nCr`, `nPr`, `erf` and the
  distributions can be off in the last one to three digits: in the cases measured the difference was below 1e-13 of the value.
- **Integrals** use Desmos's rule, so `\int_{0}^{1}\frac{1}{\sqrt{x}}dx` is 1.9999999928 here as well. What has no area is undefined: more than
  2^-26 of the way without a value, or growth faster than about x^-0.963 at an end. Desmos halves the way 30 times at most, the engine goes on:
  `sin` from 0 to 1000 is -26.99 in Desmos and 0.4376 here, which is right. Between infinite ends the last digits differ, and a hill far from 0
  (`e^{-\left(x-50\right)^{2}}`) is missed by both, not always the same ones.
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
- **Dragging points** (`dragMode` AUTO or none): `(a,b)` writes both, `(a,2)` and `(a,f(a))` only a. `(1,2)` can't be dragged, but `P=(1,2)` can, and
  `(1,2)` with XY too: the numbers are rewritten. Hidden points and those with a condition stay. A clickable point that is moved isn't clicked. What is written
  has the fewest digits that are right to half a pixel, and keeps to the slider's limits and steps.
- **Sliders**: every definition that is just a number has one. `min` and `max` count only with `hardMin` and `hardMax`; otherwise it goes from -10 to 10, or as far as
  the value lies. Without a step the value is rounded to the power of ten nearest to a pixel's worth.
- **The wheel**: a step makes the view 16/17 as wide, or 17/16, around the mouse. With `userLockedViewport` neither zoom nor moving; points can still be dragged.
- Labels lie on top of everything. The green `#388c46` is drawn as `#348543`.
**Random numbers differ from Desmos's.** There they are fixed by the graph's `randomSeed`, the item's id, which draw of the item it is, the
seed given and, with `includeFunctionParametersInRandomSeed`, the parameters of the function around it. The text it starts from begins with the
graph's seed, `::id` and the item's id. What follows, and the generator, were not found: 10,000 draws in a row show that it is none that only shifts and xors
(xorshift, Mersenne Twister, xor4096), and none of the common 32-bit ones. The engine draws from the same things but the id with a generator of its own.

## What is proven

The tools need Playwright's Chromium and one browser at a time.

| Tool | |
|---|---|
| `reference.mjs graph.json ref.json` | asks Desmos for every formula of a graph: definitions, parts of pictures, what each click and the ticker would set |
| `record.mjs graph.json script.json run.json` | plays a script in Desmos: what each click hit, what each step wrote, all values at each `save` |
| `compare.mjs graph.json ref.json`, `compare.mjs graph.json run.json --run` | the engine beside it. Numbers drawn by chance are taken from Desmos, so that all that is computed from them is checked too |
| `pictures.mjs` | what Desmos writes when pictures are chosen, moved and stretched, its frames and handles: `pictures.json` |
| `drawn.mjs` | the places, sizes, angles, opacities, masks and order of the pictures Desmos hands to its canvas, beside `frame` |
| `looks.mjs`, `keys.mjs`, `presses.mjs`, `keypad.mjs` | where Desmos puts the letters of formulas; formula and cursor after every key and mouse press; the keypad's buttons: the tests `looks.json`, `keys.json`, `presses.json`, `keypad.json` |
| `smooth.mjs graph.json` | how long Desmos's pictures take in the movements of `smooth`; with `--desmodder folder` areas by its GLesmos |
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

**Small tests**, `cargo test`: 16,296 formulas with everything Desmos says of them ([values.md](engine/values.md)), 1,560 older ones, 136 graphs with clicks, 52 actions with Desmos's answers; sliders; curves; the list and the window's mouse and
keys (the 136 graphs with clicks again with the list closed, open and at several widths, at 100, 125 and 150%); 228 rows of clicks and keys in the window, after which
the graph's JSON is that of Desmos (`window.json`, asked by `tools/window-cases.mjs`; between the steps `"report"` asks for the JSON, what is chosen and what can be
undone, `"menu"` for what stands in an open menu and where, `"ticker"` for what the ticker's row says). `tools/desmos.mjs` can open its page at a real zoom of the
browser (`real`), where Desmos rounds lines and letters as it does for its users.

Known to be different:

- Random numbers (above).
- Integrals over more than about 60 waves, or up to infinity (above).
- `okhsv` at the very edge of the colours a screen has: up to 0.5 of 255 in one channel.
- What is left on the graph paper is in [paper.md](engine/paper.md): a label may take another of two equally empty places.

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

Loading takes 31 ms (median of 15; 41 before `pool.rs`). In the window every change of a formula loads the graph anew, so that is what a sign typed into a graph this large costs. On desmos.com an update of the game takes 90 to 100 ms while a hand is played.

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

**With the list** (`bench --panel`): bringing it up to date takes less than 0.001 ms in the middle; the first time after opening 11 to 14 ms; folded away it costs nothing that can be measured. Only rows in sight are set, and again only when their value is a new one. In the window, one run each of
three scenes (two of the list folded away), the processor's part of a frame, median in ms (measured with the older, simpler list; not repeated since):

| scene | list folded away | list open | list open on rows that change |
|---|---|---|---|
| nothing happens | 0.61, 0.72 | 0.72 | 1.04 |
| cards picked and put back | 0.38, 0.38 | 0.47 | 0.83 |
| playing a hand | 0.35, 0.38 | 0.39 | 0.70 |

With rows that change the worst frame of these scenes was 14.8 ms, without them 1.4 ms.
