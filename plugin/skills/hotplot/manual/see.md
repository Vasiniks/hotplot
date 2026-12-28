# Things to see

```
point ball = (1, 2)
    show: yes
    color: red

"field": polygon((-4, -3), (4, -3), (4, 3), (-4, 3))
    color: green
    fillOpacity: 0.2
    lines: no

y = 0.5 * x^2
    color: blue
```

**What is seen:** a definition only with `show: yes`. A curve, an equation, and a thing with a title in quotes always, unless it says `show: no`.
`show:` takes a condition, too, and a [`when`](data.md) block gives one to everything in it.

**What lies on top:** what comes later. Pictures lie under all drawings, wherever they stand, unless they say `foreground: yes`; then they take their place among the drawings.
A shown point or a picture on top also keeps clicks from what is under it, even without a `click:`. A shape or a label without one lets them through.

**Many at once:** a list draws all its things with one definition. `color:` and `pointSize:` may be lists, too: `color: [red, blue, green]`.

## Points and labels

```
var score = 0

point handle = (2, 1)
    show: yes
    color: orange
    pointSize: 14
    dragMode: "NONE"

# only text: no `show:`
point scoreText = (-4, 4)
    label: "Score ${score}"
    labelSize: 1.5
    labelOrientation: "right"
    color: black

# text that is there only sometimes
point winText =
    if score > 9
        then (0, 0)
    label: "You won"
    color: green
```

- A shown point written as `(2, 1)` can be dragged by whoever opens the graph. `dragMode: "NONE"` stops that; a `click:` does, too. `"X"`, `"Y"` and `"XY"` allow it.
- A `label` alone shows only its text. With `show:`, also as a condition, the dot is there, too.
- `${...}` takes one name. Round first: `number shownTime = floor(clock / 1000)`.
- There are no text values. For one of two texts, write two points, each with its own condition.
- Text keeps its size on the screen when someone zooms; shapes and pictures don't.

## Curves and areas

```
fcn wave(x) = sin(x) + sin(2 * x) / 2
    show: yes
    color: purple
    lineWidth: 4

# only between 0 and 3: brackets around the `if`
y = (if 0 < x and x < 3 then x^2)
    color: blue

x^2 + y^2 < 4
    color: orange

# t goes from 0 to 1
"half circle": (3 * cos(pi * t), 3 * sin(pi * t))
    color: green

r = 1 + cos(3 * theta)
    color: red

"path": [(1, 1), (2, 3), (4, 2)]
    lines: yes
    points: no
    color: black
```

A list in the corners of a shape draws one for each value:

```
numbers sales = [3, 5, 2]
numbers left = [1...3]

"bars": polygon((left, 0), (left + 0.8, 0), (left + 0.8, sales), (left, sales))
    color: [red, blue, green]
    fillOpacity: 0.7
```

A curve is shown by `yes` or `no`, not by a condition: put the condition into the formula, as above.

## Pictures

```
var size = 2

image "Cat"
    picture: "https://example.org/cat.png"
    center: (0, 1)
    width: size
    height: size
    angle: 0
    opacity: if size > 0 then 1 else 0
    click: size -> size + 1
```

A picture in the project folder (`"pictures/cat.png"`) goes into the graph itself; one on the web must allow other sites to load it.
A picture with opacity 0 still takes clicks. To take it away, give it no center: `center: if open then (0, 1)`.

## Colors

`red`, `blue`, `green`, `purple`, `orange`, `black`, `"#c74440"`, `rgb(255, 0, 0)` (0 to 255), `hsv(120, 1, 1)`, `okhsv`, `oklch`. A `color` can have a name, stand in a list and be chosen:

```
var hot = yes
color warm = rgb(230, 90, 40)

"lamp": polygon((0, 0), (1, 0), (1, 1))
    color: if hot then warm else "#2d70b3"

# a color for each thing of a list
"lamps": polygon((lefts, 2), (lefts + 0.8, 2), (lefts + 0.8, 3))
    color: [if k == 2 then warm else blue for k = lefts]

numbers lefts = [1...4]
```

## Options

| Option | |
|---|---|
| `show` `color` `click` | see above. `click` takes an action or `name -> value`, or lines underneath |
| `slider: 0 to 10`, `step: 1` | under a number |
| `pointSize` `pointOpacity` `pointStyle` | size in pixels; styles `"POINT"` `"OPEN"` `"CROSS"` `"SQUARE"` `"PLUS"` `"TRIANGLE"` `"DIAMOND"` `"STAR"` |
| `lines` `lineWidth` `lineOpacity` `lineStyle` | `lines: no` takes the edge from a shape; width in pixels; `"SOLID"` `"DASHED"` `"DOTTED"` |
| `fill` `fillOpacity` | 0 is not seen, 1 solid |
| `label` `labelSize` `labelAngle` `labelOrientation` | size 1 is normal; `"above"` `"below"` `"left"` `"right"` `"center"` `"below_left"` ... |
| `suppressTextOutline: yes` | no white edge around the text. White text on a shape needs it |
| `picture` `center` `width` `height` `angle` `opacity` `foreground` `mask` | pictures. Only what lies in the polygon `mask` is seen and takes clicks |
| `open` `hidden` `hideFromStudents` | folders |

The part of the plane that is seen, grid and axes are in `graph.json`: [projects.md](projects.md).
