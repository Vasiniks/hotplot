# The Hotplot language

In a hurry, or an LLM? [One page](for-llms.md) has what is needed to write programs.

Each part is marked **1**, **2** or **3**: the version it belongs to. Status, 2026-12-27: versions 1 and 2 are built and tested, and of version 3 parts and sequences. Layers and tests are design.

## What it must do

1. **Give back exactly the Desmos graph.** Import a graph, build it, and every formula is the same. Nothing is a black box:
   `hotplot explain canBuy` prints the Desmos formula of any name.
2. **Remove what goes wrong or repeats in real graphs.** Counted in a large one (2,800 items, 19,656 lines imported):

   | Written because Desmos has nothing better | How often |
   |---|---|
   | an `if` directly inside an `if`, for "and" | 1,199 |
   | a test `== 1` on a yes/no value | 1,218 |
   | `then 1 else 0` to make a yes/no value | 636 |
   | a comparison with a bare number above 1 (which joker is 19?) | 1,649 |
   | "only on this screen" repeated on a drawing or a click | 338 |

3. **Find mistakes before Desmos does**, with file and line. Desmos often says nothing: an action in error simply never runs.
4. **Stay small.** Everything below the core is shorthand for the core. If a shorthand doesn't fit, write the core form.

## Layout (1)

Indentation makes blocks, four spaces. One statement a line; a line goes on while a bracket is open or when the next line starts
with an operator. A `\` at the end of a line does the same anywhere, also inside a text (the spaces that start the next line don't count).
`\n` in a text, or at the end of a line of a note, starts a new line. `#` starts a comment, `##` a note that is kept in the graph. A text by itself on a line (`"like this"`) is such a note, too.

Options stand underneath, one a line, always as `word: value`:

```
p = (1, 2)
    show: yes
    color: red
    label: "start"
```

There is no second way. (Until 2026-12-27 they could also stand in brackets behind the line; the user found that confusing, because the
brackets look like a call.)

## The standard

**If you can read it aloud, it is right.** Everything else follows from that:

1. **One thing a line, one way to write it.** Options stand underneath, blocks are four spaces further in.
2. **A name says what a thing is**, in camelCase: `coinPrice`, not `cp`. A yes/no value reads like a statement: `canBuy`, `packIsOpen`.
3. **Every name says its type:** `point P = (1, 2)`, `numbers w = [1, 2]`, `fcn area2(r) = pi * r^2`, `action reset = ...`. The words are `number`,
   `point`, `color`, `shape`, the same with an s for a list of them, `list` (an empty list, or any), `fcn` and `action`. This is the one style for
   what is kept: whoever reads the text without colours, an LLM for example, sees what everything is. While sketching, `P = (1, 2)` works just as
   well: the compiler knows the types by itself, and `tidy --types` (in the playground "Tidy up") writes them in. A wrong word is always an error, a
   missing one only for `check --strict`, which is what LLMs use.
4. **Written out beats short.** `2x` and `2(a + b)` are understood, but `2 * x` and `2 * (a + b)` are the standard, and `tidy` writes them, with
   brackets only where there is something to hold together. What can be read in two ways is
   refused, never guessed: a missing bracket, `1 / 2x`.
5. **A choice is always written out,** also a short one. `tidy` does it:

   ```
   prize =
       if mod(day, 2) == 1
           then 2
       else if mod(day, 3) == 1
           then 8
       else
           4
   ```

   Inside brackets (`3 * (if odd then 2 else 4)`) and behind an option (`color: if odd then red else blue`) it stays in its line, and so does
   one with a comment in it.
6. **A long formula gets names for its parts** (steps) instead of more brackets.
7. **A mistake is said at once, with its line and the way to write it.** Nothing fails silently.

`hotplot tidy file.plot`, or "Tidy up" in the playground, does the layout: one empty line around larger blocks, one action a line, rows of at most 100
characters where there is a comma to break at. It keeps comments and never changes what a program means.

## Names (1)

A name stays as it is written: `a` is `a` in Desmos and `roundMoney` is `r_{oundMoney}`, which is how Desmos writes a longer name. That goes for
values, functions and actions alike. Only `x`, `y` and `e` can't be names, they mean something to Desmos.
`U_All` is another way to write `UAll`: both are `U_{All}`. There is no other `_` in a name, Desmos has none. Names are letters and digits,
written like `roundMoney`, and mean the same in every file. Names inside a function, a loop or an action are local; the first `slot` stays `slot` in Desmos, the next ones get a number, because
locals that share a name slow each other down there. The words of the language and the names of Desmos's own functions (`area`, `total`, `angle` ...) are
taken: a definition with such a name would make `area(p)` mean two things.

## The core (1)

```
folder "Round"                          # a folder; everything indented is in it
    var money = 4                       # can change: actions may write it
    var speed = 1
        slider: 0 to 5
        step: 0.1
    price = 5 + 2 * rerolls             # a formula: always up to date, never written
    circleArea(r) = pi * r^2            # a function

    y = x^2                             # a curve or an equation is always shown
        color: blue
    target = (3, 4)                     # anything else only with `show: yes`
        show: yes

    image "Joker"
        picture: "art/joker.png"
        center: jokerPlace
        width: 1.8
        height: 2.4
        click: buyJoker

    action buyJoker
        if money >= price
            money -> money - price
            jokers -> join(jokers, 1)

    ticker
        clock -> clock + dt
```

- **`ticker`** is what runs again and again, as in Desmos (`period: 20` under it: at most once in 20 milliseconds; `20 ms` and `0.5 s` work, too; without it at every picture of the screen). `every tick`, its older name, is still
  read; `tidy` writes `ticker`.

- **Types are for the reader** (see "The standard"): the compiler works them out, so they may be left out. If one is there, it must be true.
  **`var` stands instead of a type and says: actions change this.** What it holds may change, also from a number to a list. Write a type instead
  (`number money = 4`) for a value that must always stay one: then an action that writes something else to it is a mistake in `check`.
  `tidy` leaves a `var` alone. One case gets a remark: an action writes to
  a formula of other changing values (`half = money / 2`), which stops following them from then on. `var half = ...` says that is meant.
- **Products may leave out their sign** as in Desmos: `2x`, `2(a + b)`, `a f(b)`, `(a + b)(c + d)`. `tidy` writes the `*`. `1 / 2x` is refused, it can be read in two ways.
- **What does something is an action**, with the word `action` in front or without: `reset = money -> 0, clock -> 0`. Several actions stand on
  lines of their own or with commas between them, and `then` and `else` take as many as they need.
- **A function may have steps**: names for its parts, one a line, and the value as the last line. The same goes for any other value.

  ```
  fcn star(points, size) =
      corner = [0...2 * points]
      far = if mod(corner, 2) == 0 then size else size / 2
      polygon((far * cos(corner * pi / points), far * sin(corner * pi / points)))
  ```
- **A definition is only shown when it says `show: yes`.** Desmos plots a one-argument function by surprise; here it doesn't. Curves, equations
  and formulas without a name (`y = sin(x)`, `x^2 + y^2 = 4`, `(1, 2)`) are there to be seen: they always show, unless they say `show: no`.
- **`->` happens all at once.** Every line of an action reads the values from before it. Writing one name twice on the same path is an
  error at build time (Desmos would refuse the whole action).
- Values: numbers, points `(1, 2)`, lists `[1, 2, 3]`, ranges `[1...n]`, `list[1]` (counting from 1), `list[list > 3]`,
  `[f(a) for a = list]`, and every Desmos function by its usual name. A loop has one way to be written, with `=`, as in Desmos. `for a in list` is
  read, too, but `tidy` turns it into `=`, and `check --strict` asks for that.
- **`in` asks:** `if 3 in owned`, `if card not in hand`, `[k in owned for k = ids]`. Left of it stands one value, right of it a list.
- **`clamp(a, 0, 10)`** is a, but never below 0 or above 10. (Desmos gets `min(max(a, 0), 10)`.)
- **What lies on top.** Later drawings lie over earlier ones, and pictures lie under all drawings, wherever they stand. A picture with
  `foreground: yes` takes its place among the drawings: over those before it, under those after it. (Tried in the Desmos API, v1.13.)
- `if … then … else …` inside a formula. Without `else` the value is undefined, which is also how a picture is hidden.
- An `if` in an `if` gets a line of its own, with its `else` under it. `then if b` and an `else` in the row of that `then` could belong to either, so it is a mistake.
- One run of an action may set a variable once. `check` refuses an action that surely sets it twice, and notes two `if`s after each other that write the same,
  unless their conditions exclude each other: where both hold, Desmos does nothing at all. `else if` makes sure.
- `list[list > 3]`, `list[alive == 1]` and `list[alive[k] == 1 for k = [1...4]]` pick the values for which that is so. A yes/no *name* there would be a place,
  1 or 0: write `list[bought == 1]` (`check --strict` says so).
- `2^3^2` is `2^(3^2)`. With a value `size`, `size(a + 1)^2` is `size * (a + 1)^2`, and `(size(a + 1))^2` the square of all of it.
- A formula with `x` or `y` in it is a curve and has no value of its own: `check --strict` says so about `number a = x + 1`. `r` can be a value like any other
  (`var r = 8`); without a type or `var` in front, `r = 8` is the circle.

More of the core, each here because a real graph needs it:

- `with` names a value for one formula, `(a + b) with a = 1, b = 2`, and for some lines of an action. Usually the short form does: a line
  `half = money / 2` in an action names a value for the lines below it.
- `"title": polygon(...)` is something shown that needs no name, only a title, for `explain` and to find it again. `action "title"` is an action
  without a name.
- A `label` by itself shows only its text; with `show: yes` the point is seen, too. It puts values in with `"Score ${score}"`.
- `sum`, `product` and `integral` have their parts underneath, or in brackets: `sum(k = 1, 10, k^2)`.

  ```
  squares = sum
      lower: k = 1
      upper: 10
      of: k^2
  ```
- Names may follow a condition, and count for the whole choice: `if a = b with a = 1 for b = [2, 3, 1] then 1 else 0`. After `if`, `a = b` is the
  same as `a == b`. A `for` may stand in lines of its own under the value.
- **Greek letters** are letters like any other: `φ(n) = n / 2`, `φmax = 4`. The playground turns `\phi` into φ while you type, `\le` into `<=`; in a
  file both are read. π, τ, θ and ∞ alone are what they are in Desmos.
- `color:` takes a formula, `"#c74440"`, or red, blue, green, purple, orange, black: Desmos's own (unless a definition has that name).
  In a formula these work, too: `if hot then red else "#2d70b3"`.
- `show:` also takes a condition: `show: money > 3`. It is what a `when` around it does: the point has no value meanwhile.
- `click:` takes one action or `name -> value` behind it, or several lines underneath. Desmos lets a point written as `(a, b)` be dragged, and then
  ignores its click; so with a `click` Hotplot switches the dragging off.
- `f'(x)` is the slope of `f`.

## Functions that call themselves (1)

```
fcn f(x, y, n) =
    X = f(x, y, n - 1).x
    Y = f(x, y, n - 1).y
    if n == 1
        then (x, y)
    else
        F(X, Y)
```

It needs a branch without a call, where it ends; without one `check` says so. Steps above the `if` may call the function, too: they are only worked
out in the branch that uses them (Desmos refuses them in front of the choice, so the compiler moves them). Functions may also call each other.
Desmos remembers the calls it has already worked out, so `f(n - 1) + f(n - 2)` is not slow.

## What the design needed in addition (1)

- `include "shop.plot"` in main.plot, because the order of files is the order in which Desmos draws.
- `latex "y_{1}\\sim ${size}x_{1}"` as a value: a formula the language has no words for (regressions, names that nothing
  defines) stays exactly as it was. `${size}` is a name of the source.
- The word `folder` may be left out: a name or a text alone on a line, with things indented under it, is a folder (`Setup`, `My trace`,
  `"Weights & Neurons"`). A title with signs in it needs the quotes. With nothing under it, a text is a note.
- A folder's options are `open`, `hidden`, `showInFront` (in front of everything) and `hideFromStudents`; each is `no` unless said.
- `raw "title" (name, ...) = json "{...}"`: an item the language has no words for (tables of Desmos until version 2).
- `json "..."` as a property: settings of Desmos that aren't formulas and more than a text or yes/no, such as a domain.

## Hidden functions of Desmos

Desmos can calculate with functions its editor doesn't know, called *fragile* by its community: they can't be typed, and a line with one
breaks when it is edited in Desmos. From Hotplot they are written like any other function, `hypot(3, 4)`, and are safe, because the source
is edited and not the graph. `build` says which ones a graph uses. A definition of your own with the same name wins, so none of these names
is taken. The full list with the number of values: [hidden-functions.md](hidden-functions.md).

## A project (1)

A folder with these files. Only main.plot is needed to begin; `import` writes all of them.

| | |
|---|---|
| `main.plot` and the files it includes | the source |
| `project.json` | the settings: where the graph goes, other versions to build from it, hooks (hotplot/project.py lists them) |
| `graph.json` | the rest of the graph: what part of the plane it shows, grid, axes |
| `pictures/` | pictures that go into the graph itself; `picture: "https://..."` stays on the web |
| `memory.json` | only after `import`: the ids, places, names and spelling the graph had. This is what gives back every byte. A formula that is changed in the source simply loses its old spelling |
| `names.txt` | only for `import`: better names and folders for a graph's own (hotplot/names.py) |

## What check finds (1)

A name that nothing defines (with the nearest one that exists), a name defined twice, a word of the language as a name, writing to a name
without `var`, one name written twice on the same path of an action (also through the actions it runs), definitions that need each other
in a circle, a wrong number of values for a function, a value where an action must stand and the other way round, a condition that compares
nothing, a missing picture, an option that doesn't exist (with the nearest one that does), an option Desmos has no formula for, a second `every tick`, wrong indentation and open brackets.

## Yes/no values (2)

```
canBuy = money >= price and not soldOut
shown  = canBuy or debugging
if canBuy ...
```

`and`, `or`, `not`, `!=` and the values `yes` and `no` exist. A yes/no value is 1 or 0 in Desmos, and counts as that in a sum
(`3 + (deck == 1)`). It is tested by its name alone; `if money` with a number is an error.

Which names are yes/no values:

- a `var` that starts as `yes` or `no` (or as a list of them): `var soldOut = no`. Writing a number to it is an error. One that starts as 0
  is a number. (Changed from the design, which said nothing of variables: from `var page = 0` nobody can tell.)
- a formula or function made of comparisons, yes/no values and `yes` / `no`; also `1 - soldOut`, products, lists of them, `soldOut[3]`.
- `sign(...)` of what is never below 0: a count, a sum or product of counts and yes/no values, `total(owned == 5)`.
- not a parameter: write `if on == 1` for it.

What they become (`explain` shows it for any name):

| | as a value | as a condition |
|---|---|---|
| `a > b` | `{a>b:1,0}` | `a>b` |
| `a != b` | `{a=b:0,1}` | `{a=b:0,1}=1` |
| `soldOut`, `not soldOut` | itself, `{soldOut=1:0,1}` | `soldOut=1`, `soldOut=0` |
| `a and b` | `{a:b,0}` | `{a:b,0}=1` |
| `a or b` | `{a:1,b}` | `{a:1,b}=1` |

`if a and b then v else w` is `{a:{b:v,w},w}` when `w` is absent, a number or a name, as people write it in Desmos; with a longer `w`, or with
`else if`, the condition from the table is used, so that nothing long is written twice. `if a or b` always uses the table.
In brackets a condition picks: `prices[prices > 3 and prices != 5]`, `prices[not soldOut]`. A bare name there is a place, so write
`prices[soldOut == 1]`.

## Choosing by value (2)

```
reward = match blind
    1: 3
    2, 5: 4
    else: 5
```

It is `if blind == 1 then 3 else if blind == 2 then 4 else if blind == 5 then 4 else 5`. A match is the whole value of a definition, of a
property or of a `->`, or a statement in an action (then statements stand under each case). A value may be another match, and a long one
goes on the next line. The same case twice is an error, also when it is written with a name and that name twice; two names for one
number are not noticed. An import writes a match for three or more cases.

## Names for numbers (2)

```
enum screen: start, blindSelect, round, shop = 9, pack

if shown == screen.shop
```

Without a number a name is one more than the name before it; the first is 1. A long enum stands one name to a line, with notes between.

**A name with a point is a name written together.** `screen.shop` is the definition `screenShop`, and both can be written (in a label or a
note only `screenShop`). This holds for enum, table and record. (Decided against putting bare numbers into the formulas: the graph would
lose the names, and an import could not find them again.) Where a parameter or a `for` has the name of the group, the point means what
it means in Desmos: with `f(screen) = ...` inside it `screen.x` is the x of a point.

## Tables (2)

```
table joker
    name        rarity  cost  copies
    "Joker"     1       2     yes
    "Mime"      2       5     yes
    "Egg"       1       4     no

cost = joker.cost[owned]
if owned == joker."Mime"
```

A row a record. Desmos gets one list per column: `jokerRarity`, `jokerCost`, `jokerCopies`. A cell is a number, `yes`, `no`, or a formula in
brackets. A first column of texts names the rows, so nobody writes 19 for Mime. Text exists only at build time, because Desmos has none.
An import can't know the names of rows: it keeps those the source already had, and `hooks` can give them (`rows`).

## Lists that belong together (2)

```
record held: id, edition, price, lift = [0]

held.add(id: 5, edition: 0, price: 2, lift: 0)
held.keep(held.id != sold)
held.price -> held.price + 1
```

A `record` is a group of `var` lists of the same length, empty at the start if nothing else is said. `add` joins a value (or a list) to every
one, `keep` picks from every one. Forgetting one of eight parallel lists is among the commonest real mistakes, and no error reports it in
Desmos. Here `add` without a value for one of them is an error, and so is an action that makes one longer or shorter by hand
(`held.id -> held.id[...]`) and never writes another.

## Only when (2)

```
when shown == screen.shop
    image "Sign"
        ...
    when canReroll
        image "Reroll button"
            ...
```

Everything drawn inside is hidden, and takes no clicks, unless the condition holds: it becomes `if shown == screen.shop then ...` around the
center of a picture and around what is shown. So a point defined there with `show: yes` has no value meanwhile. Other
definitions and actions may stand inside and are not changed. A drawn equation or inequality can't (Desmos has no such formula).

## Layers (3)

```
layers: table, cards, jokers, usedCard, windows

image "Planet just used"
    layer: usedCard
```

Desmos draws in list order. With layers a picture can stand beside the code it belongs to and still be drawn at the right height.

## Parts: written once, used often (3)

```
part button(text, place, does, paint = blue, seen = yes)
    point spot = place
        show: seen
        label: text
        color: paint
        click: does

button("Buy", (0, -3), buyCard)
part sell = button("Sell", place: (2, -3), does: sellCard)
point beside = sell.spot + (1, 0)
```

A part is a piece of source with names that are filled in. Every use puts its lines there, as if they had been written by hand.

- **What can be given:** any value, an action (`money -> money - 3`, or its name), a text for a label or title, a color, and the name of a variable
  that the part writes to, of a function, a table or a record.
- **How:** in order, or by name with a colon (`place: (2, -3)`), first those in order. A parameter with `= ...` may be left out; what stands there may use the
  parameters before it (`far = gap * 2`).
- **With a name** (`part sell = ...`) what stands in it can be reached: `sell.spot`, `sell.press`. In Desmos that is `sellSpot`.
  Without a name nothing outside can reach it, and saying so is a mistake that names the way out.
- **What can stand in it:** everything but `ticker`, `include` and `raw`; also a folder, a `when`, a sequence, its own variables, and uses of
  other parts (`pair.left.spot`). A part can't use itself.
- **Names never mix.** A `k` in the part and a `k` in a given value stay two things.
- A mistake inside a part is told once, with the line in the part and the line of the use.
- Use a function where one value is wanted, and a part where several things belong together: something seen, its click, its variables.

## Things that take time (3)

```
sequence pay
    money -> money + 3
    popup -> 1
    wait 350 ms
    popup -> 0

point button = (0, -3)
    show: yes
    click: pay
```

The lines happen from top to bottom, and `wait` makes a pause, in `ms` or `s` (a formula works, too: `wait 100 * speed ms`). The lines between two waits happen
at once, like in an action. The compiler makes the step counter and the clock that are otherwise written by hand for each animation.

- `pay` in a click or an action starts it, from the top if it is already running.
- `pay.running` is a yes/no value, `pay.stop` ends it, `pay.step` is the number of the step (0: not running), `pay.clock` the milliseconds in it.
- `repeat: yes` under its name: again and again until `pay.stop`. `repeat: money > 3`: again if that holds when the last step is done, with what
  that step wrote.
- `wait` can't stand inside an `if`, and a sequence takes no values. Put it into a part for that.
- It runs by the ticker; without one in the program it gets its own. Several may run at once, and the ticker may start one again that still runs. When a step is due, the
  ticker's own lines wait for the next run, which then gets the time of both: so a sequence and the ticker may write the same variable.

## Tests (3)

```
test "a gold card pays"
    given money = 4, goldCards = [3]
    run payHeldCards
    expect money == 7
```

`hotplot test` runs them in the engine in no time, or in real Desmos with `--desmos`.

## What `check` warns about

A warning doesn't stop a build, and the compiler changes nothing by itself: the graph stays what the source says.

- **A point or shape that is nothing but a call of an own function**, `place = cellAt(7)`. After every update desmos.com describes each
  item that has such a value, and to do that for a call it goes through every item of the graph. `cellAt(7) + (0, 0)` or
  `if 1 > 0 then boxAt(7)` is the same value without that. (Measured in a graph of 2,400 items: 15 of them were about 6 % of an idle tick.)

## Commands

| | |
|---|---|
| `hotplot import graph.json project/` | a graph becomes source files |
| `hotplot check` | mistakes, with file and line |
| `hotplot build` | the Desmos JSON (`--fast`: helpers folded, same behaviour) |
| `hotplot explain name` | the Desmos formula of a name |
| `hotplot run` | opens it in the engine |
| `hotplot test` | runs the tests |

## Decided against

- **Braces.** Indentation shows the same thing with less.
- **Types that must always be there.** They are the standard, and `check --strict` asks for them, but a sketch runs without.
- **`=` for writing a variable.** `=` is always true, `->` happens once. Mixing them hides that all writes happen at the same moment.
- **Text values, classes, modules with their own names.** Desmos has nothing to build them from; they would leak. A part covers what a class would be
  used for here: several things of one kind, each with its own values.
- **`+=`.** `money -> money + 3` is one way, and it shows that the value from before is read.
- **Loops that repeat.** A list with `for` does it for values, `repeat` in a sequence for things that happen.
- **Hidden cleverness.** A shorthand that can't be printed as plain Desmos by `explain` doesn't go in.

## The engine

It reads the built JSON, not the source, so it runs any Desmos graph and the language can change without it. It is right when it gives
the same numbers as Desmos: the same graphs are played in both and compared. Known limit: Desmos doesn't publish how it draws random
numbers, so random results will differ. First goal: the parts games use (lists, conditions, actions, ticker, pictures with
masks, polygons, points, clicks). Curves such as `y = x^2` come after.
