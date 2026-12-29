# Things to see

## What lies on top

What comes later. Pictures lie under all drawings, unless they say `foreground: yes`; then they take their place among them.
A shown point or a picture keeps clicks from what is under it, even without a `click:`. A shape or label without one lets them through.

## Points and labels

```
var score = 0

point winText =
    if score > 9
        then (0, 0)
    label: "You won with ${score}"
    color: green
```

- `${...}` takes one name of a number, not `p.x` and no formula: Desmos shows those as they are written. Work it out first: `num shownTime = floor(clock / 1000)`.
- For one of two texts write two points, each with its own condition.
- A shown point written as `(2, 1)` can be dragged, unless it has `dragMode: "NONE"` or a `click:`. `"X"`, `"Y"`, `"XY"` allow it. To use where it is, give it a `var` as a coordinate, and dragging changes that:

```
var handleX = 1

point handle = (handleX, 0)
    show: yes
    dragMode: "X"
    label: "x = ${handleX}"
```

- Text keeps its size on every screen, shapes and pictures don't.

## Curves and areas

```
fcn wave(x) = sin(x) + sin(2 * x) / 2
    show: yes
    color: purple
    lineWidth: 4

quote "only between 0 and 3: brackets around the `if`"
y = (if 0 < x and x < 3 then x^2)
    color: blue

x^2 + y^2 < 4
    color: orange

quote "t goes from 0 to 1"
"half circle": (3 * cos(pi * t), 3 * sin(pi * t))
    color: green

r = 1 + cos(3 * theta)
    color: red

"path": [(1, 1), (2, 3), (4, 2)]
    lines: yes
    points: no
    color: black
```

`y(t) = t^2` is a curve, too, as Desmos writes it, but no function: `y(3)` elsewhere is `y * 3`. What formulas need is a `fcn` with a name of its own.
A curve is shown by `yes` or `no` only: a condition goes into the formula.

## Pictures

```
var size = 2

image "Cat"
    picture: "https://example.org/cat.png"
    center: if size > 0 then (0, 1)
    width: size
    height: size
    click: size -> size - 1
```

A picture in the project folder (`"pictures/cat.png"`) goes into the graph itself; one on the web must allow other sites to load it.
With opacity 0 it still takes clicks. Without a center it is gone.

## Colors

`red` `blue` `green` `purple` `orange` `black` `"#c74440"` `rgb(255, 0, 0)` `hsv(120, 1, 1)` `okhsv` `oklch`. One for each thing of a list: `color: [if k == picked then red else blue for k = [1...5]]`.

## Options

| Option | |
|---|---|
| `show` `color` `click` | `click` takes an action, `name -> value`, or lines underneath |
| `clickDescription: "buys a cake"` | what a screen reader says of a thing with a `click` |
| `slider: 0 to 10`, `step: 1` | under a number; `0 to infinity` has no upper end, `-infinity to 9` no lower one |
| `playing: yes` `reversed: yes` `loopMode` `period: 4000` | the slider moves by itself, back and forth; downwards first; `"LOOP_FORWARD"` begins again at the low end, `"PLAY_ONCE"`, `"PLAY_INDEFINITELY"` runs on past the end; milliseconds from end to end |
| `parametricDomain: 0 to 2 * pi`, `polarDomain` | how far `t` goes in `(cos(t), sin(t))`, how far `theta` goes in `r = theta` |
| `pointSize` `pointOpacity` `pointStyle` | pixels; opacity 0 hides the label, too; `"POINT"` `"OPEN"` `"CROSS"` `"SQUARE"` `"PLUS"` `"TRIANGLE"` `"DIAMOND"` `"STAR"` |
| `lines` `lineWidth` `lineOpacity` `lineStyle` | `lines: no` takes the edge from a shape; `"SOLID"` `"DASHED"` `"DOTTED"` |
| `fill` `fillOpacity` | 0 is not seen, 1 solid |
| `label` `labelSize` `labelAngle` `labelOrientation` | size 1 is normal; `"above"` `"below"` `"left"` `"right"` `"center"` `"below_left"` ... |
| `suppressTextOutline: yes` | no white edge around the text. White text needs it |
| `picture` `center` `width` `height` `angle` `opacity` `foreground` `mask` | only what lies in the polygon `mask` is seen and takes clicks |
| `open` `hidden` `hideFromStudents` | folders |
