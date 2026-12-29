# The graph paper, as in Desmos

What Desmos does on the graph paper, and whether the engine does the same. Measured on desmos.com's calculator API v1.13, by watching what it
tells the canvas to draw (`engine/tools/paper.mjs`) and what it does with the mouse (`engine/tools/mouse.mjs`). At the end: numbers.

## The mouse, for a window that shows the paper

`mouse.rs` decides, `scene.rs` draws, the window passes on. All places are pixels of the graph (not of the screen) from its upper left corner.

```rust
let mut hand = Hand::default();                 // one per window

// an event; each gives a Did
let did = hand.press(&mut g, at, shift);
let did = hand.moved(&mut g, at, shift);        // also when Shift goes up or down
let did = hand.release(&mut g, at, shift);
let did = hand.wheel(&g, at, out);              // one event, however far it turned; out: deltaY >= 0
hand.zoom(&g, out);                             // the buttons: twice as far or near, moving for 0.12 s
hand.go(&g, first_view);                        // the house, the same way
hand.left();                                    // the mouse left the paper
hand.choose(Some(i));                           // an item was chosen in the list; None: none
hand.clear();                                   // another graph

// once a frame, seconds of a clock: true while something moves by itself
let (moving, did) = hand.step(&g, now);

// what a Did asks for
if let Some(v) = did.view { g.see(v, g.size) }
if let Some((i, k)) = did.act { g.click_on(i, k); }
if let Some((i, to)) = did.drag { g.drag(i, to); }
if did.chosen { /* hand.chosen() is another item now: the list follows */ }
// did.cursor: Plain, Hand, Move, Across, Up, Both

// before each picture
scene.marks = hand.marks(&mut g);               // costs nothing while neither the view nor a curve changed
scene.draw(&mut g, &mut sheet);
hand.boxes = scene.noted.clone();               // where the boxes with coordinates came to lie: they take clicks
```

`mouse::Player` does exactly this for recorded steps; `shot graph.json picture.png --mouse '[["move",400,250],["down"],["wait",200]]'` makes a picture after them.
Settings of the calculator are read from `g.options` (`lockViewport`, `trace`, `pointsOfInterest`). The window (`desk.rs`) does the same with its
own `Hand`. Pinching isn't connected: winit gives it on macOS only; on Windows a trackpad sends it as wheel events with Ctrl.

## Paper

| | in Desmos | |
|---|---|---|
| steps | 1, 2, 5 times a power of ten, the first at least 80 px wide; 4 or 5 parts | there. Exactly 80 px at some odd zooms goes the other way |
| own steps, own parts | used while two fit on the paper, else 2, 5, 10 ... times as large | there |
| steps in pi, degrees | pi/24 up to multiples of pi, written as fractions | there |
| lines | 1 px, black at 0.12 and 0.318; axes 1.5 px, on whole pixels | there |
| numbers | 14 px with a white edge, up to seven digits before the point, then and where there is little room as 1×10⁷, grey and stuck to the edge when the axis is out of sight | there |
| names of axes | below the axis at the right, along the y axis; one or two letters as a formula | there |
| arrows, hidden axes, grid, numbers | | there |
| axes of different steps, `squareAxes` | | there |
| polar grid | rings, rays every 15 degrees (5 from afar), angles in pi or degrees | there |
| logarithmic axes | powers of ten, lines between them fade in from 15 to 100 px a decade, from 500 px on with numbers. A side at or below zero: the view of a new graph, -10 to 10, 10/3 units a decade | there |
| projector mode, larger letters | thicker lines, larger points and numbers | there |
| dark mode, reversed colours | colours are changed one by one, pictures reversed | there |
| `backgroundColor`, `textColor` | settings of the calculator; the same words in a saved graph do nothing | there |

## Curves and shapes

| | in Desmos | |
|---|---|---|
| y=, x=, implicit, polar, parametric, lists of them | | there |
| restrictions, holes, jumps, poles, very steep ones | | there |
| polar without limits | until it closes, at most 12 half turns; a condition on the angle is found | there |
| areas | filled 0.4 (polar 0.2), dashed border for < and > whatever the style | there |
| 1<y<2 | y or x alone in the middle; anything else is an error | there |
| dashes | 4.4 widths on, 2.8 off, round ends; dots 2 widths thick, 3.2 apart | there |
| width, opacity, colour as formulas and lists | | there |
| a see-through line crossing itself | isn't darker there | there |
| polygons, segments, vectors | not on logarithmic axes (an error) | polygons there. `segment`, `vector`, `triangle` don't exist in this calculator either |
| order | areas, lines and points as in the list; pictures behind unless `foreground`; movable points and labels on top | there |
| hidden, secret, readonly, closed and hidden folders | only `hidden` hides, on the item or its folder | there |
| pictures | size, angle, opacity, mirrored by negative sizes | there |

## Points and labels

| | in Desmos | |
|---|---|---|
| eight styles, sizes, opacities, lists | | there |
| movable points | a halo three times as large | there |
| labels | text, `${a}`, formulas in back quotes, coordinates without a text | there |
| places | eight, the centre, and three automatic kinds | there |
| the automatic place | the emptiest of right, left, above, below, then the corners; kept while it stays on the paper | there. Where two are about equally empty the engine may choose the other: in two pictures full of such cases 15 of 22 labels stand as in Desmos |
| size, angle, edge | | there |
| labels that can be changed | in a white field with a grey border | drawn. Typing into them: not there |
| drawing labels by hand | | not there |

## Tables, statistics

| | in Desmos | |
|---|---|---|
| columns as points and lines | | there |
| histograms, dot plots, box plots | bars filled 0.4; `alignedAxis: "y"` turns only box plots | there |
| distributions | curve and filled range; single values as dots, with a range on stems | there |
| regressions | a line, y over the list on the right, if the left side is one named list and the right side reads exactly one, whatever their names | there |

## Mouse

"There": in `mouse.rs`, to be used as above.

| | in Desmos | |
|---|---|---|
| wheel | 17/16 for each event, around the mouse; around the origin within 40 px of it | there |
| buttons, home | twice, in seven frames, faster and faster | there |
| dragging the paper | from the first pixel | there |
| Shift and dragging | stretches one axis within 40 px of it, else both; arrows as cursor | there |
| choosing a curve | within 10 px, the topmost whose line is there, else the nearest; not polar, not parametric, not shapes, not the inside of an area. Its line is 1.4 times as wide | there |
| grey points | zeros, crossings with the other axis and with other curves, highest and lowest places, corners; not holes | there |
| coordinates | beside a grey point under the mouse; a click keeps them, with a black point | there |
| tracing | with the button held: x to the pixel's digits, y worked out from that | there. Far from the curve Desmos isn't quite at the nearest place |
| plain points | a click shows and hides coordinates | there |
| movable points | grow to their halo in the hand. A coordinate that is a multiple of a plain number with something added (2a-1) moves that number; a typed one moves if the point has a name or a `dragMode` | there |
| pictures | chosen, moved and stretched: [below](#pictures-in-the-hand) | there |
| things to click | a halo, a wider line under the line, darker label, other pictures; the click counts on release | there |
| `lockViewport`, `trace`, `pointsOfInterest` | | there |
| audio trace, Braille | | not there (left out on purpose) |

## Pictures in the hand

Recorded in 254 cases (`tools/pictures.mjs`, `tests/pictures.json`; API v1.13, the main rules also on the real site) and done by `grips.rs` and `mouse.rs`: 4,426 of 4,428 checks agree. Three pictures of chosen ones beside Desmos's: 0.13% (as below).

**Choosing.** A press on the topmost picture at that place, inside its frame and mask, chooses the item, also with the list closed. Transparent, secret, read-only ones and all values of
`draggable` and `dragMode` make no difference; hidden ones and those that couldn't be loaded aren't there. One whose click action can act is clicked instead. A press on empty paper, Escape
and Shift with a press let go of it; Delete and Backspace remove the item. The body is no handle: dragging it moves the paper, from the third event on.

**Marks.** A frame (#6993c7, 3 px, turned with the picture) and up to nine dots: corners, middles of the sides, the middle. #2d70b3, radius 4.6, around it 13.8 at 0.35; under the mouse both
become 12, while it is moved 13.8. They lie in the picture's own layer. The pictures of a list are framed one by one and have no dots. Nothing turns a picture.

**Reach.** 14 px (a finger about 22); of several dots the last drawn. Before them come movable points, clickable shapes and curves within 10 px, even if another picture lies over these.

**What a dot does.**

| | |
|---|---|
| the middle | moves; each coordinate gets the fewest digits within half a pixel |
| a side | the middle stays, the size is twice the distance; past the middle it becomes negative. Digits: within a pixel |
| a corner | the middle stays, width and height keep their proportion: the mouse is put on the diagonal. Digits: within 0.14 of a pixel along it. In the middle nothing is written |

**What it writes.** A typed number is written anew, a missing field is added (it was (0,0), 10 and 10). A formula writes the last plain number in it that it is a multiple of, with something
added: `b` in a+b, also through other definitions; its slider keeps it to its steps and hard ends. Nothing can move a², 2/a, |a|, f(a), 1+0. One name moves one thing: x before y, the
middle before the width, that before the height; what is left has no dot. If the middle is a point's name there is no dot either: the point itself is there. One drag is one step back.
A locked view changes nothing of this.

Different: a drag of a corner is worked out once for each event. Desmos does it again in every frame, so its last digits go on changing while the button is held. After a drag Desmos also
writes the picture's other numbers anew (.5 becomes 0.5); the engine leaves them.

**Loading.** The browser reads them in an `<img crossorigin="anonymous">`, as Desmos does, so the same kinds work, whatever the server calls them: png, jpeg, gif (the first picture), webp, svg,
from the web or as `data:` with or without base64. Blanks around an address don't count; `//host` and `http:` become `https:`. The server has to allow other sites (`Access-Control-Allow-Origin`).
The extension's frame has another origin than desmos.com; what is allowed to desmos.com alone the page fetches for it. Each is tried twice, then the row says "Failed to load image." with
"Retry.". Larger ones than the graphics card takes are halved. The desktop program can't read svg.

## Numbers

Same graph, same size, both pictures compared pixel by pixel: the share of pixels that differ by more than 48 of 255 in a channel. "Powered by desmos" in the corner,
which the engine doesn't draw, is 0.13% of a picture of 800x500; letters are drawn by another program than the browser's and differ at their edges.

| set | pictures | median | worst |
|---|---|---|---|
| paper: from 1e-12 to 1e100 wide, windows, own steps, names, pi | 197 | 0.13% | 2.25% (below) |
| logarithmic and polar paper, projector, colours, degrees, sizes of windows | 336 | 0.13% | 0.38% |
| curves, areas, dashes, points, shapes | 23 | 0.13% | 0.44% |
| labels | 10 | 0.61% | 1.61% |
| tables, plots, distributions, logarithmic axes | 14 | 0.11% | 0.59% |
| regressions | 34 | 0.13% | 0.13% |
| pictures, also hovered and pressed | 8 | 0.14% | 0.45% |
| after steps of the mouse | 33 | 0.13% | 0.60% |
| order, folders, fields, logarithmic axes below zero, large and small numbers | 15 | 0.28% | 1.18% |
| **all** | **670** | **0.13%** | 2.25% |

606 are at most 0.25%, 651 at most 0.5%. Above 1%: three where a step of the grid is exactly 80 px or a line exactly between two pixels (`steplarge`, `small8`, `sizesmall1`) and one with
lines of a logarithmic axis in the same position; three with a label in another, equally empty place; and one that Desmos drew with what was left of the graph before it (`lgneg`).
Enlarged screens: 7 pictures at 125% (median 0.38%, worst 0.97%), 5 at 150% (0.18%, 1.18%), 3 at 200% (0.12%, 0.14%); level edges that fall between two pixels are half a pixel off.

Mouse: 96 recorded courses, 384 looks at the boxes, dots, cursors, views and choices (`tests/mouse.json`), 1,920 single questions, 1,899 answered
as Desmos does. The other 21, which the test leaves out: four looks at tracing (far from the curve, or beside its end), and where a box stands in three courses with
two about equally empty places. Grey points: 57 graphs (`tests/grey.json`), all the same.
Regressions: 30 (`tests/fitted.json`), all the same.

## Again

```
cd engine/tools
node paper.mjs ask cases.json folder            Desmos's pictures, and what it drew (name.txt)
ENGINE=.../hotplot-engine.exe node paper.mjs compare cases.json folder      the engine's, side by side (name.both.png), and the numbers
node mouse.mjs cases.json out.json              what Desmos does with steps of the mouse
```
