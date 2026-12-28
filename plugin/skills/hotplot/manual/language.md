# The language

Everything a formula can be. Drawings: [see.md](see.md). Actions: [happen.md](happen.md).

## Layout

Indentation makes blocks, four spaces. One statement a line. A line goes on while a bracket is open, when the next line starts with an operator, or after a `\` at its end.
`#` starts a comment. `##`, or a text alone on a line (`"like this"`), is a note that people see in Desmos.
A name or text alone on a line with things indented under it is a folder. Folders can't stand in folders.

## Style

**If you can read it aloud, it is right.**

- A name says what a thing is, in camelCase: `coinPrice`, not `cp`. A yes/no value reads like a statement: `canBuy`, `packIsOpen`.
- Every name has its type in front. The compiler knows the types without them, but `check --strict` asks for them, and `tidy --types` writes them in.
- Written out beats short: `2 * x`. A choice (`if`) that is a whole value stands on lines of its own.
- A long formula gets names for its parts (steps) instead of more brackets.

`hotplot tidy FILE` does the layout, and never changes what a program means.

## Names

Letters and digits. `U_All` is another way to write `UAll`; there is no other `_`. Greek letters are letters: `φmax`. `π`, `τ`, `θ` and `∞` are what they are in Desmos.
In the graph, a name of several letters gets an index: `money` is `m_{oney}`. Names in a function, a loop or an action are only known there.
A name is defined once, and its options stand under that definition.

## Values

Numbers, points `(1, 2)`, lists `[1, 2, 3]`, ranges `[1...n]` and `[0, 0.5...10]`, colors, shapes, and every [function of Desmos](functions.md).
`p.x`, `list.length`, `list.max`. `2^3^2` is `2^(3^2)`. `f'(x)` is the slope of `f`. `clamp(a, 0, 10)` is a, but never below 0 or above 10.

## Lists

```
numbers prices = [3, 1, 2]
number second = prices[2]
numbers firstTwo = prices[1...2]
numbers high = prices[prices > 1]
numbers doubled = 2 * prices
numbers changed = [if k == 2 then 9 else prices[k] for k = [1...prices.length]]
numbers without = prices[[1...prices.length] != 2]
number where1 = total([k * (prices[k] == 1) for k = [1...3]])
number hasTwo = 2 in prices
numbers cheapestFirst = sort([1...3], prices)
points grid = [(a, b) for a = [1...3], b = [1...2]]
```

- A formula with a list in it gives a list, value by value. Two lists go in pairs, as long as the shorter one.
- **`[1...n]` counts down when n is 0:** `[1...0]` is `[1, 0]`. For "as many as there are", pick instead: `places[[1...9] <= count1]`.
- `sort(list, by)` puts a list in the order of another: `cheapestFirst[1]` above is the place of the lowest price.
- A place that doesn't exist, `max([])` and a division by zero give no value (undefined): nothing is drawn, and an action that writes it leaves the variable as it was.
- A list holds one kind of thing. There are no lists in lists.
- A yes/no *name* in brackets would be a place, 1 or 0: write `prices[isSold == 1]`.

## Choices

`if ... then ... else ...`. Without `else` there is no value, which hides what is drawn. An `if` in an `if` gets a line of its own, with its `else` under it.
To choose by the value of one thing, [`match`](data.md) is shorter.

## Longer functions

```
fcn wave(place, height1) =
    turn = place * 2 * pi
    height1 * sin(turn) + height1 / 2 * sin(2 * turn)
```

Steps are names for parts, one a line, and the value is the last line. The same goes for a value without brackets and for lines of an action.
`(a + b) with a = 1, b = 2` names values for one formula.

## Functions that call themselves

```
fcn fact(n) =
    if n <= 1
        then 1
    else
        n * fact(n - 1)
```

It needs a branch without a call, where it ends. Steps above the `if` may call the function, too, and functions may call each other.
Desmos remembers calls it has worked out, so `fib(n - 1) + fib(n - 2)` is not slow.

## Sums

```
number squares =
    sum
        lower: k = 1
        upper: 10
        of: k^2

number short1 = sum(k = 1, 10, k^2)
number area1 = integral(t = 0, 1, t^2)
```

`product` works the same way. To add up a list, write `total(list)`.

## What can't be written

`latex "..."` as a value keeps a formula the language has no words for, such as a regression: `latex "${marks}\\sim a${hours}+b"`. `${marks}` is a name of the program.
