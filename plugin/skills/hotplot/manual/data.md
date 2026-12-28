# Data and parts

## Yes/no values

A name is one if it is made of comparisons, or a `var` that starts as `yes` or `no`. Test it by its name alone: `if canBuy`. In a sum it counts as 1 or 0.
Everything else needs a comparison: `if money > 0`, and in `fcn f(on) = ...` also `if on == 1`.

## Names for numbers, and choosing by value

```
enum screen: start, play, shop = 9, over

var shown = screen.start
var kind = 1

num reward = match kind
    1: 3
    2, 5: 4
    else: 5

action next =
    match shown
        screen.start: shown -> screen.play
        else: shown -> screen.start
```

The first name of an `enum` is 1, each one after it one more.

## Tables

```
table fish
    name       price  wild  color
    "Herring"  2      yes   (blue)
    "Cod"      5      no    (rgb(90, 90, 90))

var held = [1, 2]
list heldPrices = fish.price[held]
num hasCod = fish."Cod" in held
```

Each column is a list, `fish."Cod"` the number of its row. A cell is a number, `yes`, `no`, or a formula or color in brackets. A label can't show the names: Desmos has no text values.

## Lists that belong together

```
record held: id, price, lift = [0]

action take =
    held.add(id: 5, price: 2, lift: 0)

action sellFirst =
    held.keep([1...held.id.length] != 1)
```

Several `var` lists of one length, for things that come and go. They start empty unless something else is said. `add` puts a value at the end of every one, `keep` picks from every one.

## Only when

```
enum page: menu, game
var open1 = page.menu

when open1 == page.menu
    "start": polygon((-1, 0), (1, 0), (1, 1), (-1, 1))
        color: green
        click: open1 -> page.game
```

What is drawn inside is hidden and takes no clicks unless the condition holds. Curves can't stand in it.

`fish.price` is written `fishPrice` in a label, `"${heldTotal}"`, and `screen.shop` is `screenShop`.

## Parts

The main page has a `part button(...)`. Every use puts its lines there with the names filled in.

- **It takes** values, actions, texts for labels, colors, and names of variables it writes to, of functions, tables and records. In order, or by name with a colon. One with `= ...` may be left out.
- **With a name,** `part sell = button(...)`, what is in it can be reached: `sell.words` (in the graph `sellWords`).
- **It can hold** variables, a folder, a `when`, a `sequence` and other parts, but no `ticker` and no `include`.

For many equal things, one definition with a list is faster than many uses of a part.
