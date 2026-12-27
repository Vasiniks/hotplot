# Hotplot on one page

For anyone, person or LLM, who writes a `.plot` file without the editor. Hotplot is text that compiles to a Desmos graph. Every block below compiles.

## Rules

1. One definition a line: `type name = value`. What belongs to it stands under it, four spaces further in.
2. **Write the type in front of every name.** Types are static: a name never changes its type. A wrong or missing word is an error in `check --strict`.

   | word | is |
   |---|---|
   | `number` `point` `color` `shape` | one value |
   | `numbers` `points` `colors` `shapes` | a list of them |
   | `list` | an empty list, or any list |
   | `fcn` | takes values in brackets |
   | `action` | makes something happen: has `->` in it |
   | `var` | instead of a type: actions change it. `var open = no` can only be `yes` or `no` |

3. The order of definitions doesn't matter. Nothing is assigned with `=`: a formula is always up to date. Only an action changes a value, with `->`,
   and all the changes of one action happen at once, with the values from before.
4. Lists count from 1. Angles are in radians. There are no loops that repeat, no texts as values, and nothing is `true`: use `yes` and `no`.
5. Write `2 * x`, not `2x`. Compare with `==` `!=` `<` `<=` `>` `>=`, combine with `and` `or` `not`.
6. Names: letters and digits, camelCase, no `_`. Not `x`, `y`, `e`, and not the name of a Desmos function (`total`, `count`, `area` ...).

## Values, functions, choices

```
number coins = 4
    slider: 0 to 10
    step: 1

point middle = (0, 0)
numbers squares = [k^2 for k in [1...5]]
number third = squares[3]
numbers large = squares[squares > 5]
fcn circleArea(r) = pi * r^2

number prize =
    if coins > 5
        then 2
    else if coins > 2
        then 3
    else
        4

# a longer function: named parts, then the value as the last line
fcn star(corners, turn) =
    k = [0...2 * corners]
    angle1 = turn + k * pi / corners
    far =
        if mod(k, 2) == 0
            then 2
        else
            1
    polygon((far * cos(angle1), far * sin(angle1)))

number sumOfSquares =
    sum
        lower: k = 1
        upper: 10
        of: k^2
```

## Things to see

A point, shape or list is only seen with `show: yes`. A curve (`y = ...`) or a thing with a title in quotes is always seen.

```
number size = 3

y = sin(x) * size
    color: blue

point ball = (1, size)
    show: yes
    color: rgb(255, 120, 0)
    pointSize: 12
    label: "size ${size}"

"box": polygon((0, 0), (2, 0), (2, 1), (0, 1))
    color: "#388c46"
    fillOpacity: 0.5
```

## Things that happen

```
Game
    number money = 4
    numbers bought = [0]
    number clock = 0

    action buy =
        if money >= 3
            then money -> money - 3,
            bought -> join(bought, 1)

    action restart =
        money -> 4,
        bought -> [0]

    point button = (0, -3)
        show: yes
        label: "Buy"
        click: buy

ticker
    period: 20
    clock -> clock + dt
```

`Game` alone on a line is a folder. Folders can't stand in folders. `ticker` runs again and again; `dt` is the milliseconds since its last run.

## Check your work

```text
python -m hotplot check --strict FOLDER    every mistake and every missing type, with file and line
python -m hotplot types  FOLDER            every name with what it is and where it stands
python -m hotplot tidy --types FILE.plot   standard layout, and the types written in (with a folder: only the types, everywhere)
python -m hotplot build  FOLDER            writes the graph for Desmos
```

Read a mistake literally: it says the line and how to write it. Then run `check --strict` again, until it finds nothing. The full manual is [language.md](language.md).
