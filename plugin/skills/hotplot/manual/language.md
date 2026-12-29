# The language

## Layout and names

Four spaces make a block. A line goes on while a bracket is open, or when the next one starts with an operator.
Explain with a `quote`: people see it in Desmos, too. It stands above what it is about, not inside of an action or a function. There are no comments; a line that starts with `#` is switched off, for a try. A text may go on in the next line, one step further in, also in a label:

```
quote "One line."
quote
    "Several lines.
    This is the second."
point hint = (0, 0)
    label: "Tap a shell
        to collect it"
```

A name or text alone, with things under it, is a folder; folders can't stand in folders.

A name says what a thing is: `coinPrice`, not `cp`. A yes/no value reads like a statement: `canBuy`. Give parts of a long formula a name instead of more brackets. `hotplot tidy FILE` does the layout.
Greek letters are letters: `φmax`. In the graph `money` is `m_{oney}`. Names in a function, a loop or an action are only known there.

Why a type in front, when an action can turn a number into a list? It tells a reader at once who changes a thing: `var` is what the program remembers, everything else follows from it. The compiler finds out what a `var` or a `list` holds; the editor shows it.

## Values

`p.x`, `list.length`, `[0, 0.5...10]`, `f'(x)` (the slope of `f`), `derivative(x^2, x)` (the slope of a formula along `x`), `clamp(a, 0, 10)`, `log(x, 2)` (to the base 2), `nthroot(x, 3)`, `factorial(5)`, and every [function of Desmos](functions.md). `2^3^2` is `2^(3^2)`.
`(a + b) with a = 1, b = 2` names values for one formula.
A parameter or loop may be called `theta`: `fcn petal(theta) = cos(3 * theta)`. Alone, `theta` is the angle in `r = 1 + cos(theta)`.
`i` is a name like any other. Only in a graph that calculates with complex numbers (`complex: yes` in [`graph.settings`](projects.md#settings-of-the-graph)) it is the imaginary unit, and nothing else can be called so: `num z = 2 + 3 * i`.

## Lists

```
list prices = [3, 1, 2]
num second = prices[2]
list firstTwo = prices[1...2]
list doubled = 2 * prices
list changed = [if k == 2 then 9 else prices[k] for k = [1...prices.length]]
list without = prices[[1...prices.length] != 2]
num where1 = total([k * (prices[k] == 1) for k = [1...3]])
list cheapestFirst = sort([1...3], prices)
list grid = [(a, b) for a = [1...3], b = [1...2]]
```

- Two lists in a formula go in pairs, as long as the shorter one.
- `sort(list, by)` uses the order of another list: `cheapestFirst[1]` is the place of the lowest price.
- A place that doesn't exist, `max([])` and a division by zero give no value.
- A list holds one kind of thing, and no lists: for rows and columns there are [matrices](matrices.md).
- A yes/no *name* in brackets would be a place, 1 or 0: write `prices[isSold == 1]`.

## Functions that call themselves

```
fcn fact(n) =
    if n <= 1
        then 1
    else
        n * fact(n - 1)
```

One branch must end without a call. Desmos remembers calls it has worked out, so `fib(n - 1) + fib(n - 2)` is not slow.

## Sums

```
num squares =
    sum
        lower: k = 1
        upper: 10
        of: k^2

num area1 = integral(t = 0, 1, t^2)
```

`product` works the same way. To add up a list: `total(list)`.

## What the language has no words for

`latex "${marks}\\sim a${hours}+b"` as a value keeps a formula of Desmos, such as a regression. `${marks}` is a name of the program.
