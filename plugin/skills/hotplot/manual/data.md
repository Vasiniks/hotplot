# Data

## Yes/no values

```
var money = 5
var soldOut = no
var bought = [1, 4]

number canBuy = money >= 3 and not soldOut
number knowsFour = 4 in bought
number price = 3 + 2 * soldOut

point sign1 = (0, 0)
    show: canBuy or knowsFour
```

A yes/no value is a `number`, 1 or 0, and counts as that in a sum. It is tested by its name alone: `if canBuy`, not `if canBuy == 1`.
A name is one if it is made of comparisons and other yes/no values, or a `var` that starts as `yes` or `no`. A `var` that starts as 0 is a number, and `if money` is a mistake: write `if money > 0`.
The value a function is given isn't known to be one: in `fcn f(on) = ...` write `if on == 1`.

## Names for numbers, and choosing by value

```
enum screen: start, play, shop = 9, over

var shown = screen.start
var kind = 1

number reward = match kind
    1: 3
    2, 5: 4
    else: 5

action next =
    match shown
        screen.start: shown -> screen.play
        screen.play: shown -> screen.shop
        else: shown -> screen.start
```

Without a number, a name in an `enum` is one more than the one before; the first is 1.

## Tables

```
table fish
    name       price  weight  color
    "Herring"  2      0.5     (blue)
    "Cod"      5      3       (green)
    "Eel"      9      2       (rgb(90, 90, 90))

var held = [1, 3]
numbers heldPrices = fish.price[held]
number codPrice = fish.price[fish."Cod"]
number hasEel = fish."Eel" in held
```

One row a thing. Each column is a list: `fish.price` has the three prices, `fish.price[2]` is Cod's. `fish."Cod"` is the number of that row, 2.
A cell is a number, `yes`, `no`, or a formula or color in brackets. The names are only for you: Desmos has no texts, so a label can't show them. Write one label for each, or a [`part`](parts.md).

## Lists that belong together

```
record held: id, price, lift = [0]

action take =
    held.add(id: 5, price: 2, lift: 0)

action sellFirst =
    held.keep([1...held.id.length] != 1)

action raise =
    held.price -> held.price + 1
```

A `record` is several `var` lists of the same length, for things that come and go: `held.id`, `held.price`. They start empty unless something else is said.
`add` puts a value at the end of every one, `keep` picks from every one. Forgetting one of them is a mistake that `check` finds.

## Only when

```
enum page: menu, game
var open1 = page.menu

when open1 == page.menu
    "start": polygon((-1, 0), (1, 0), (1, 1), (-1, 1))
        color: green
        click: open1 -> page.game

    point startText = (0, 1.5)
        label: "Start"
        color: black
```

What is drawn inside is hidden and takes no clicks unless the condition holds. Definitions and actions in it aren't changed.
Curves and equations can't stand in it: put the condition into the formula.

**A name with a point** is a name written together: `fish.price` is `fishPrice`, `screen.shop` is `screenShop`. A label needs that form: `"${heldTotal}"`.
