# Testing without Desmos

`hotplot-engine` works a built graph out as Desmos does, without a browser or a window.

```text
hotplot-engine values graph.txt                                          every definition with its value now
hotplot-engine shot graph.txt out.png --size 800x600                     a picture
hotplot-engine play graph.txt script.json --each --shot end.png          does the steps of a script
```

```json
[{"click": [0, -3.5]},
 {"click": "s_{hells}[2]"},
 {"tick": 16, "until": "p_{opup}=0", "most": 500},
 {"set": {"m_{oney}": "50", "s_{hells}": "[(-6, 0), (2, 0)]"}},
 {"show": ["m_{oney}", "s_{hells}.x"]}]
```

- `click` takes a place, or a formula for a point. Nothing moves without `tick`. `set` puts random things in known places. `show` prints any formula.
- `--each` prints a line a step: `{"hit": {"id": "src-buy", "index": 1}, "writes": {"m_{oney}": "1"}}`, after many ticks the last value of all they wrote.
- No `hit`: the click met nothing that does something now. A button that can't be used looks the same as an empty place.

## What to try

1. The start, in two sizes, also `--size 400x300`: text keeps its size, so labels run into each other on a phone.
2. Each button when it may work, when it may not, and twice quickly while its animation runs.
3. The ends: empty lists, 0 money, the last level, restart in the middle of something.

The engine draws the same random numbers in every run. Before a game is given to others, play it once on desmos.com.

## What mistakes mean

| It says | |
|---|---|
| `x is a word of the language, not a name` | also Desmos's own functions. Take another name: `cardCount` |
| `sets a twice in one go` | one line for the whole new value, or `if` and `else` |
| `these need each other` | formulas in a circle: one has to be a `var` that an action changes |
| `is not a yes/no value` | write the comparison: `if money > 0` |
| `is called a num, but it is a list` | something in the formula is a list: `total(list)`, `list[k]`, or say `list` |
| `is nothing but a call of` | slower on desmos.com: write `+ (0, 0)` behind it |
| `uses hidden functions` | fine, as long as nobody edits that line in Desmos |

`check` can't see a place in a list that doesn't exist, or a button under a picture or a point.
