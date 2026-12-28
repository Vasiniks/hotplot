# Hotplot on one page

For anyone, person or LLM, who writes a `.plot` file without the editor. Hotplot is text that compiles to a Desmos graph. Every block below compiles.

## Rules

1. One definition a line: `type name = value`. What belongs to it stands under it, four spaces further in.
2. **Write the type in front of every name,** or `var` if actions change it. A type is a promise: the value always stays that. A wrong or missing word is an error in `check --strict`.

   | word | is |
   |---|---|
   | `number` `point` `color` `shape` | one value |
   | `numbers` `points` `colors` `shapes` | a list of them |
   | `list` | an empty list, or any list |
   | `fcn` | takes values in brackets |
   | `action` | makes something happen: has `->` in it |
   | `var` | instead of a type: actions change it, and it may change from a number to a list. `var open = no` can only be `yes` or `no` |
   | `part` | a piece used several times, see below |

3. The order of definitions doesn't matter. Nothing is assigned with `=`: a formula is always up to date. Only an action changes a value, with `->`,
   and all the changes of one action happen at once, with the values from before. So one action may set a variable only once on each way through it:
   not `speed -> speed + 1` and then `speed -> -speed`, but one line with the whole new value.
4. Lists count from 1. Angles are in radians. A list is made with `[k^2 for k = list]`, always with `=`. `in` only asks: `if 3 in bought`, `3 not in bought`. There are no loops that repeat, no texts as values (so `label: if open then "a" else "b"` can't be:
   write two things, each with its own `show:`), and nothing is `true`: use `yes` and `no`.
5. Write `2 * x`, not `2x`. Compare with `==` `!=` `<` `<=` `>` `>=`, combine with `and` `or` `not`.
6. Names: letters and digits, camelCase, no `_`. Not `x`, `y`, `e`, no word of the language (`match`, `when`, `record`, `table`, `image`, `test`, `to` ...) and
   not the name of a Desmos function (`total`, `count`, `area`, `length`, `sort`, `mean`, `width` ...). `check` names each one that can't be used.
7. A name is defined once, and its options (`show:`, `color:`, `click:` ...) stand under that definition, not under a second line with the name.

## Values, functions, choices

```
number coins = 4
    slider: 0 to 10
    step: 1

point middle = (0, 0)
numbers squares = [k^2 for k = [1...5]]
number third = squares[3]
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

A point, shape or list is only seen with `show: yes`, or `show: money > 3` for only then. A curve (`y = ...`) or a thing with a title in quotes is always seen.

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
    var money = 4
    var bought = [0]
    var clock = 0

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

Changing a list means giving a new one, and an `if` in an `if` gets a line of its own:

```
var board = [0, 0, 0]
var trail = [1, 2, 3]
var spot = 2
var playing = yes

action change =
    if playing
        if board[spot] == 0
            board -> [if k == spot then 1 else board[k] for k = [1...3]]
        else
            playing -> no
    # a new first element, the last one gone
    trail -> join([spot], trail[1...trail.length - 1])
```

`Game` alone on a line is a folder. Folders can't stand in folders. `ticker` runs again and again; `dt` is the milliseconds since its last run.
A program has one `ticker`: everything that moves by itself stands in it. An `if` that is only a part of a formula stands in brackets: `2 * (if open then 1 else 0)`.

## Written once, used often; one after the other

```
var money = 9
var popup = 0

part button(text, place, does, paint = blue)
    point spot = place
        show: yes
        label: text
        color: paint
        click: does

button("Buy", (0, -3), money -> money - 3)
part sell = button("Sell", (2, -3), does: pay)

point beside = sell.spot + (1, 0)
    show: sell.spot.x > 1

sequence pay
    money -> money + 3
    popup -> 1
    wait 350 ms
    popup -> 0

# a function that calls itself needs a branch where it ends
fcn fact(n) =
    if n <= 1
        then 1
    else
        n * fact(n - 1)
```

Use a function for one value, a part for several things that belong together. A part is given values, actions, texts or names, in order or as `name: value`.
What stands in a part is reached as `sell.spot`; in the graph it is called `sellSpot` (without `part sell =` in front: `button1Spot`).
`pay` starts the sequence, `pay.stop` ends it, `if pay.running` asks. `repeat: yes` under its name runs it again and again, `repeat: money > 3` as long as that holds. `wait` stands in a sequence only, not inside an `if`.

## Check your work

```text
python -m hotplot check --strict FOLDER    every mistake and every missing type, with file and line
python -m hotplot types  FOLDER            every name with what it is and where it stands
python -m hotplot tidy --types FILE.plot   standard layout, and the types written in (with a folder: only the types, everywhere)
python -m hotplot build  FOLDER            writes the graph for Desmos
```

Rows of data that belong together are a `table`, a `record` or an `enum`: see the full manual.

Read a mistake literally: it says the line and how to write it. Then run `check --strict` again, until it finds nothing. The full manual is [language.md](language.md).
