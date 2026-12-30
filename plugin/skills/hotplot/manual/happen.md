# Things that happen

## Actions

```
var money = 4
var isOpen = yes
var board = [0, 0, 0]

action buy(price) =
    rest = money - price
    if isOpen and rest >= 0
        then money -> rest
    else
        isOpen -> no

action mark(spot) =
    board -> [if k == spot then 1 else board[k] for k = [1...3]]
```

- `money -> money - 3` and then `money -> money + 1` is a mistake: write one line with the whole new value. That counts the actions it starts, too. Two `if`s that write the same variable: make the second an `else if`.
- `rest = ...` names a part for the lines below. It changes nothing.
- Writing something without a value leaves the variable as it was, and Desmos says nothing.
- A click may hold the lines itself, `click:` with them underneath. `index` works for a list of points and of shapes.
- A whole number from 1 to 6: `floor(6 * random()) + 1`. One of several: `random([red, blue, green])`.
- The same chance each time the graph is opened: `randomSeed: "any text"` in [`graph.settings`](projects.md#settings-of-the-graph).

## The ticker

```
var place1 = (0, 0)
var speed = (0.004, 0.003)

ticker
    period: 20
    place1 -> place1 + dt * speed
    speed -> (if abs(place1.x) > 5 then -sign(place1.x) * abs(speed.x) else speed.x, speed.y)
```

It runs at every picture of the screen, or at most once in `period` milliseconds. Multiply speeds by `dt`, because computers differ. Only the ticker knows `dt`: give it to an action as a value, `move(dt)`.

**What costs time:** each change works out again everything that depends on it. Give each animation a clock of its own, and let it stand still (`if moving` around it) when nothing moves.

## One after the other

```
var lamp = 1
var hot = yes

sequence blink
    repeat: hot
    lamp -> 0
    wait 0.3 s
    lamp -> 1
    wait 0.3 s

"switch": polygon((2, -3), (3, -3), (3, -2))
    color: if lamp == 1 then red else black
    click: if blink.running then blink.stop else blink
```

- `blink` in a click or an action starts it, from the top if it is already running; `blink.stop` ends it. The first lines happen at the next run of the ticker.
- `blink.running` is a yes/no value, `blink.step` the number of the step, `blink.clock` the milliseconds in this step: for smooth movement.
- `repeat:` takes `yes` or a condition, asked at the end of each round. A `wait` at the end is the pause before the next round.
- `wait` takes `ms`, `s` or a formula, `wait 100 * lamp ms`. It can't stand inside an `if`, and a sequence takes no values: put it into a [`part`](data.md) for that.
- It needs no ticker in the program. If there is one, both may write the same variable.
