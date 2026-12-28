---
name: hotplot
description: Use when making or changing anything for the Desmos graphing calculator as a program (games, animations, interactive graphs, plots), when working with .plot files or a Hotplot project, when turning a Desmos graph or its state JSON into readable code, or when `hotplot check` or `hotplot build` reports a mistake.
---

# Hotplot

Hotplot is text that compiles to a Desmos graph. A project is a folder with a `main.plot`; `hotplot build` makes the JSON for `Calc.setState`.

This page is enough to write most programs. For more, open the one page you need:

| Page | Read it for |
|---|---|
| `manual/language.md` | names, lists, choices, longer functions, recursion, sums |
| `manual/see.md` | points, labels, curves, shapes, pictures, colors, all options, what lies on top |
| `manual/happen.md` | actions, clicks, the ticker, animations and `sequence` |
| `manual/data.md` | yes/no values, `enum`, `match`, `table`, `record`, `when` |
| `manual/parts.md` | `part`: a button or card written once and used often |
| `manual/functions.md` | every function of Desmos, the hidden ones too. Long: search it for a word instead of reading it |
| `manual/testing.md` | playing a graph without Desmos, taking pictures of it, what mistakes mean |
| `manual/projects.md` | several files, `import` of an existing graph, settings, all commands |

Complete programs, each a project: `examples/shop` (table, part, sequence, buttons), `examples/motion` (ticker, bouncing, lists), `examples/plots` (curves, data, a fitted line), `examples/catch-the-star` (several files, a picture, a test).

## Rules

1. One definition a line: `type name = value`. What belongs to it stands under it, four spaces further in.
2. **Write the type in front of every name,** or `var` if actions change it.

   | word | is |
   |---|---|
   | `number` `point` `color` `shape` | one value. A yes/no value is a `number`, too |
   | `numbers` `points` `colors` `shapes` | a list of them |
   | `list` | an empty list, or any list |
   | `fcn` | takes values in brackets |
   | `action` | makes something happen: has `->` in it |
   | `var` | instead of a type: actions change it |

3. `=` is a formula and always up to date, in any order. Only an action changes a value, with `->`.
4. All changes of one action happen at once, with the values from before. So one action sets a variable only once on each way through it.
5. Lists count from 1. A list is made with `[k^2 for k = list]`, always with `=`, and picked from with `list[list > 3]`. `in` only asks: `if 3 in bought`.
6. Write `2 * x`, not `2x`. Compare with `==` `!=` `<` `<=` `>` `>=`, combine with `and` `or` `not`. Angles are in radians.
7. Names: letters and digits, camelCase, no `_`. Not `x`, `y`, `e`, no word of the language, no Desmos function (`total`, `count`, `center`, `width` ...).
8. There are no text values, no loops that repeat and no `true`: use `yes` and `no`.

## Values

```
number coins = 4
    slider: 0 to 10
    step: 1

point middle = (0, 0)
numbers squares = [k^2 for k = [1...5]]
numbers large = squares[squares > 5]
number all = total(squares)
fcn circleArea(r) = pi * r^2

number prize =
    if coins > 5
        then 2
    else if coins > 2
        then 3
    else
        4

# a longer function: named steps, then the value as the last line
fcn star(corners, turn) =
    k = [0...2 * corners]
    angle1 = turn + k * pi / corners
    far =
        if mod(k, 2) == 0
            then 2
        else
            1
    polygon((far * cos(angle1), far * sin(angle1)))
```

Behind an option or inside a formula an `if` stays in its line. In a formula it needs brackets: `2 * (if open then 1 else 0)`.

## Things to see

A point, shape or list is only seen with `show: yes`. A curve, or a thing with a title in quotes instead of a name, is always seen.
Give everything a `color:`, else Desmos's colors take turns.

```
number size = 3

y = sin(x) * size
    color: blue

point ball = (1, size)
    show: size > 0
    color: rgb(255, 120, 0)
    pointSize: 12

# a label without `show:` is only text, no dot
point title = (0, 5)
    label: "size ${size}"
    color: black

"box": polygon((0, 0), (2, 0), (2, 1), (0, 1))
    color: "#388c46"
    fillOpacity: 0.5
```

## Things that happen

```
var money = 4
var bought = []
var clock = 0
var picked = 0
number canBuy = money >= 3

action buy =
    if canBuy
        then money -> money - 3,
        bought -> join(bought, 1)

"buy": polygon((-1, -3), (1, -3), (1, -4), (-1, -4))
    color: if canBuy then green else "#999999"
    click: buy

# one list, many things: `index` is the one that was clicked
points cards = [(k, 2) for k = [1...5]]
    show: yes
    color: black
    pointSize: 20
    click: picked -> index

ticker
    clock -> clock + dt
```

A program has one `ticker`: it runs again and again, and `dt` is the milliseconds since its last run.
`random()` in an action is new each time; in a definition it stays the same.
A `sequence` does things one after the other, with `wait 350 ms` between them: `manual/happen.md`.

## Check your work

```text
hotplot check --strict FOLDER        after every edit, until it finds no mistakes
hotplot build FOLDER                 writes FOLDER/graph.txt
hotplot-engine shot FOLDER/graph.txt out.png --size 800x800             look at the picture
hotplot-engine play FOLDER/graph.txt script.json --each --shot out.png  click and wait, see what each step changed
```

A script for `play` is a list of steps: `[{"click": [0, -3.5]}, {"tick": 16, "times": 60}]`. A click takes a place in the graph.
Compiling proves little: play each button once when it may work and once when it may not, and look at a picture. More: `manual/testing.md`.

Read a mistake literally: it names the line and says how to write it.

If `hotplot` is not found: in a checkout of https://github.com/Vasiniks/hotplot run `cargo install --locked --path compiler` and `cargo install --locked --path engine`.
Without Rust, `python -m hotplot` in that folder takes the same commands, but there is no engine.
