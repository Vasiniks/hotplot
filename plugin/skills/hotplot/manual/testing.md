# Testing without Desmos

`hotplot-engine` works a built graph out as Desmos does, without a browser and without a window.

```text
hotplot-engine values graph.txt                                    every definition with its value now
hotplot-engine shot graph.txt out.png --size 800x800               a picture
hotplot-engine play graph.txt script.json --each --shot end.png    does the steps, says what each changed, and draws the end; --size, too
hotplot-engine run graph.txt                                       a window to play in, for a person
```

## A script

```json
[{"click": [0, -3.5]},
 {"tick": 16, "times": 60},
 {"show": ["m_{oney}", "s_{hells}[2]"]},
 {"click": "s_{hells}[2]"},
 {"set": {"m_{oney}": "50", "s_{hells}": "[(-6, 0), (2, 0)]"}},
 {"tick": 16, "until": "p_{opup}=0", "most": 500}]
```

- `click` takes a place, or a formula for a point. It hits what a mouse would hit: what lies on top.
- `tick` runs the ticker, so many milliseconds after its last run. Nothing moves without ticks.
- `show` prints values, `{"show": {"m_{oney}": "4"}}`: any formula, also of what no action writes.
- `set` changes variables, to come to a rare case quickly, or to put random things in known places.
- Names are those of the graph: `money` is `m_{oney}`, `a` is `a`. `hotplot explain money` prints it.

`--each` prints a line for each step: `{"hit": {"id": "src-buy", "index": 1}, "writes": {"m_{oney}": "1"}}`. After many ticks it has the last value of all they wrote. Nothing in `writes`: nothing changed.
No `hit`: the click met nothing that does something now. A button whose `click: if usable then buy` isn't usable looks the same as an empty place: click it once while it works, too.

## What to try

1. The start: does the picture look as it should? Is all text in its place, and in a color you chose?
   Look at a small one as well, `--size 400x300`: text keeps its size, so labels that fit on a large screen run into each other on a phone. Without `--size` it is 1000x600.
2. Each button when it may work and when it may not.
3. The same button twice, quickly, while its animation runs.
4. The ends: empty lists, 0 money, the last level, restart in the middle of something.
5. A few hundred ticks: does everything that should stop, stop?

The engine draws the same random numbers in every run, and other ones than Desmos. Before a game is given to others, play it once on desmos.com.

## What mistakes mean

`check` says the line and how to write it. Some need a word more:

| It says | |
|---|---|
| `x is a word of the language, not a name` | also Desmos's own functions. Take another name: `drawCard`, `cardCount` |
| `sets a twice in one go` | two lines of one action, or an action it starts, write the same variable: one line, or `if` and `else` |
| `these need each other` | formulas that go in a circle. One of them has to be a `var` that an action changes |
| `is not a yes/no value` | write the comparison: `if money > 0` |
| `is called a number, but it is a list` | something in the formula is a list. `total(list)`, `list[k]`, or say `numbers` |
| `is nothing but a call of` | only slower on desmos.com: write `+ (0, 0)` behind it, as it says |
| `uses hidden functions` | fine, as long as nobody edits that line in Desmos |
| `nothing is called x` | a typing mistake, or a name from inside a function or another part |

Desmos stays silent about these, and `check` can't see them: a place in a list that doesn't exist, a button under a picture or a point, a color that is always the same.
