---
name: hotplot
description: Use when making or changing anything for the Desmos graphing calculator as a program (games, animations, interactive graphs, plots), when working with .plot files or a Hotplot project, when turning a Desmos graph or its state JSON into readable code, or when `hotplot check` or `hotplot build` reports a mistake.
---

# Hotplot

Text that compiles to a Desmos graph. A project is a folder with a `main.plot`; `hotplot build` makes the JSON for `Calc.setState`.

**Write the program from this page, then check it.** Open another page only for something that isn't here:

| Page | Open it for |
|---|---|
| `manual/language.md` | list tricks, recursion, sums, names, layout |
| `manual/see.md` | curves, areas, pictures, every option, what lies on top |
| `manual/happen.md` | what `sequence` and the ticker can do, chance |
| `manual/data.md` | `match`, `record`, `when`, all of `table`, `enum` and `part` |
| `manual/matrices.md` | matrices: `[1, 2; 3, 4]`, solving equations, turning points |
| `manual/testing.md` | a longer `play` script, what a mistake means |
| `manual/projects.md` | `import`, several files, all commands |
| `manual/geometry.md`, `manual/space.md`, `manual/notebook.md` | Geometry, 3D, notebooks |
| `manual/functions.md` | Desmos's functions, the hidden ones too. Search it, don't read it |

Complete programs: `examples/shop` (table, part, sequence), `examples/motion` (ticker, lists), `examples/plots` (curves, data), `examples/catch-the-star` (several files, a picture).

## Rules

1. One definition a line, with a word in front that says what it is. What belongs to it stands under it, four spaces further in.

   | Word | For |
   |---|---|
   | `var` | what actions change. It may even become another type |
   | `num` `point` `color` `shape` | a formula or a fixed value: no action writes it (`check --strict` makes sure). Yes/no is a `num` |
   | `list` `matrix` | the same with several values |
   | `fcn` `action` | takes values in brackets; makes something happen |
   | `quote` | `quote "why"` explains what stands under it, and is seen in Desmos. Not inside of a function or an action. There are no comments |

2. `=` is a formula, always up to date, in any order. `->` changes a `var`, only in an action, a click or the ticker.
3. All changes of one action happen at once, with the values from before. It sets each `var` at most once. Commas stand between them; `open -> 1 - open` switches a yes/no.
4. Lists count from 1. Make one with `[k^2 for k = list]`, pick with `list[list > 3]`, ask with `3 in list`.
5. `2 * x`, not `2x`. `==` `!=` `<=`, `and` `or` `not`, `yes` `no`. Angles are in radians (settings: degrees).
6. Names are camelCase without `_`. Not `x`, `y`, `e`, nor a word of the language or a Desmos function. Taken, among others: `radius` `width` `height` `center` `area` `angle` `distance` `length` `start` `end` `index` `count` `total` `min` `max` `line` `circle` `image` `random`. Say whose it is: `ballRadius`, `startX`, `hitCount`.
7. There are no text values and no loops that repeat.

## Values

```
num coins = 4
    slider: 0 to 10
    step: 1

list squares = [k^2 for k = [1...5]]
num all = total(squares[squares > 5])

num prize =
    if coins > 5
        then 2
    else if coins > 2
        then 3
    else
        4

quote "a longer function: named steps, then the value as the last line"
fcn star(corners, turn) =
    k = [0...2 * corners]
    angle1 = turn + k * pi / corners
    far = 1 + mod(k + 1, 2)
    polygon((far * cos(angle1), far * sin(angle1)))
```

A point or shape that is nothing but a call of your own function makes desmos.com slow: `check` asks for `place(3) + (0, 0)`.
In an option or a formula an `if` stays in its line: `2 * (if open then 1 else 0)`. Without `else` there is no value, and nothing is drawn. With a list in it, it gives one value for each entry, also in `color:`.
`[1...n]` for n = 0 is `[1, 0]`: for "as many as there are" pick instead, `places[[1...9] <= bought.length]`.

## Things to see

Only curves and things with a title in quotes are seen by themselves; the rest needs `show: yes`. What comes later lies on top.

```
var size = 3

y = sin(x) * size
    color: blue

point ball = (1, size)
    show: size > 0
    color: rgb(255, 120, 0)
    pointSize: 12
    dragMode: "NONE"

quote "a label without `show:` is only text"
point title = (0, 5)
    label: "Size ${size}
        and a second row"
    labelSize: 1.5
    color: black

quote "a list in the corners: one shape for each value"
list left = [1...3]

"bars": polygon((left, 0), (left + 0.8, 0), (left + 0.8, left), (left, left))
    color: [red, "#388c46", blue]
    fillOpacity: 0.5
```

## Things that happen

```
table snack
    name     price  color
    "Apple"  2      (red)
    "Cake"   5      (orange)

var money = 9
var bought = []
var clock = 0
var popup = 0

action buy(kind) =
    if money >= snack.price[kind]
        then money -> money - snack.price[kind],
        bought -> join(bought, kind)

quote "one after the other"
sequence work
    popup -> 1
    money -> money + 3
    wait 350 ms
    popup -> 0

quote "a group of things, used several times"
part button(text, place, does, usable = 1)
    "box": polygon(place + (-1, 0), place + (1, 0), place + (1, 1), place + (-1, 1))
        color: if usable == 1 then blue else "#999999"
        fillOpacity: 1
        click: if usable == 1 then does

    point words = place + (0, 0.5)
        label: text
        labelOrientation: "center"
        color: "#ffffff"
        suppressTextOutline: yes

button("Cake", (-2, -3), buy(snack."Cake"), usable: money >= 5)
button("Work", (2, -3), work, usable: not work.running)

quote "one list, many things: `index` is the one that was clicked"
list apples = [(k, 3) for k = [1...5]]
    show: yes
    pointSize: 20
    click: buy(snack."Apple")

ticker
    clock -> clock + dt
```

There is one `ticker`: it runs again and again, `dt` is the milliseconds since its last run. Everything that moves hangs on a clock.
`random()`, `random(list)` and `shuffle(list)` in an action are new each time. `var deck = shuffle([1...12])` is another one at each load, unless the settings have a `randomSeed`.

`graph.settings` beside main.plot says what is seen ([all settings](manual/projects.md#settings-of-the-graph)). The width stays; wide screens cut off above and below:

```text
viewport: x -12 to 12, y -7 to 7
showGrid: no
showXAxis: no
showYAxis: no
```

## Check your work

```text
hotplot check --strict FOLDER        until it finds no mistakes: it names line and remedy
hotplot build FOLDER                 writes FOLDER/graph.txt
hotplot-engine play FOLDER/graph.txt script.json --each --shot out.png --size 800x600
```

`play` does the steps of a script, says what each changed and draws the end:

```json
[{"click": [0, -3.5]}, {"tick": 16, "times": 60}, {"set": {"m_{oney}": "50"}}, {"show": ["m_{oney}", "b_{ought}"]}]
```

Names are those of the graph: `money` is `m_{oney}`. Click each button once when it may work and once when it may not, go to the end of the game, and look at the picture.

If `hotplot` is not found: in a checkout of https://github.com/Vasiniks/hotplot run `cargo install --locked --path compiler` and the same with `engine`.
