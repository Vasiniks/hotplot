# Things that happen

## Actions

```
var money = 4
var bought = []
var isOpen = yes

action buy(price) =
    rest = money - price
    if isOpen and rest >= 0
        then money -> rest,
        bought -> join(bought, price)
    else
        isOpen -> no

action restart =
    money -> 4,
    bought -> [],
    isOpen -> yes
```

- Every line reads the values from before the action. So the order of lines doesn't matter, and `money -> money - 3` then `money -> money + 1` is a mistake: write one line with the whole new value.
- A variable is set once on each way through the action, also counting the actions it starts. Two `if`s after each other that write the same variable: make the second an `else if`.
- An action may take values, and starts another by its name: `buy(3)`, `restart`.
- `rest = ...` names a part for the lines below. It changes nothing.
- To change one element, give a new list: `board -> [if k == spot then 1 else board[k] for k = [1...9]]`.
- Writing something that has no value (undefined) leaves the variable as it was, and Desmos says nothing.

**Chance:** `random()` in an action is a new number each time it runs. In a definition it stays the same number. Two of them in one action are two numbers.
A new load of a built graph draws new ones. So `var deck = shuffle([1...12])` is a new game each time, and `deck -> shuffle([1...12])` in an action deals again.
A whole number from 1 to 6: `floor(6 * random()) + 1`. One of a list: `random(list)`.

## Clicks

```
var picked = 0
var clicks = 0

points cards = [(k, 0) for k = [1...5]]
    show: yes
    color: if picked > 0 then red else blue
    pointSize: 20
    click:
        picked -> index
        clicks -> clicks + 1
```

`index` is which one of a list was clicked, of points as well as of shapes, counting from 1. An action can be given it: `click: take(index)`.
A button that can't be used now needs both: a grey `color:` and an `if` in its action.
Points are easy to miss with a finger: a polygon or a large `pointSize` is a better button. What lies on top takes the click: see "What lies on top" in [see](see.md).

## The ticker

```
var clock = 0
var place1 = (0, 0)
var speed = (0.004, 0.003)

ticker
    period: 20
    clock -> clock + dt
    place1 -> place1 + dt * speed
    speed -> (if abs(place1.x) > 5 then -sign(place1.x) * abs(speed.x) else speed.x, speed.y)
```

A program has one `ticker`, and everything that moves by itself stands in it. It runs again and again: at every picture of the screen, or at most once in `period` milliseconds.
`dt` is the milliseconds since its last run. Multiply speeds by it, because computers differ in how often it runs. Only the ticker knows it: give it to an action as a value, `move(dt)`.

**What costs time:** each change works out again everything that depends on it. Give each animation a clock of its own, and let it stand still (`if moving` around it) when nothing moves.

## One after the other

```
var money = 4
var popup = 0
var lamp = 1

sequence pay
    popup -> 1
    money -> money + 3
    wait 350 ms
    popup -> 0

sequence blink
    repeat: money > 3
    lamp -> 0
    wait 0.3 s
    lamp -> 1
    wait 0.3 s

point button1 = (0, -3)
    show: yes
    label: "Pay me"
    color: if pay.running then "#999999" else green
    click: if not pay.running then pay

"stop": polygon((2, -3), (3, -3), (3, -2))
    color: red
    click: if blink.running then blink.stop else blink
```

The lines happen from top to bottom; those between two waits at once, like in an action.

- `pay` in a click or an action starts it, from the top if it is already running. `pay.stop` ends it.
- `pay.running` is a yes/no value, `pay.step` the number of the step (0: not running), `pay.clock` the milliseconds in this step: for smooth movement.
- `repeat: yes` starts it again when it is done, until `pay.stop`; `repeat: money > 3` as long as that holds. A `wait` at the end is the pause before the next round.
- `wait` takes `ms`, `s` or a formula, `wait 100 * speed ms`. It can't stand inside an `if`, and a sequence takes no values: put it into a [`part`](parts.md) for that.
- The first lines happen at the next run of the ticker after the start. A sequence needs no ticker in the program, but shares it if there is one: both may write the same variable.
