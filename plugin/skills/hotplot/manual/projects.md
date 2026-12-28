# Projects and commands

A project is a folder. Only `main.plot` is needed; `import` writes the others.

| File | |
|---|---|
| `main.plot`, other `*.plot` | the program. `include "shop.plot"` in main.plot puts a file there: the order of files is the order things are drawn in |
| `graph.json` | what part of the plane is seen, grid and axes |
| `project.json` | settings: `{"output": "graph.txt"}` is the file `build` writes |
| `pictures/` | pictures that go into the graph itself |
| `memory.json` | only after `import`: ids, places and spellings the graph had. Never edit it |
| `names.txt` | only for `import`: better names and folders. A line is `J_Owned ownedJokers`: the old name, the new one. Renaming in the `.plot` files works as well |

A `graph.json` for a game, without grid and axes. On every screen the width is as it says here; a wide screen cuts off above and below, so leave some room there:

```json
{"version": 11, "graph": {"viewport": {"xmin": -10, "ymin": -7.5, "xmax": 10, "ymax": 7.5},
 "showGrid": false, "showXAxis": false, "showYAxis": false, "userLockedViewport": true}}
```

## Commands

```text
hotplot check --strict [project]    mistakes, with file and line
hotplot build [project]             the graph; --out DIR writes it somewhere else
hotplot types [project]             every name with what it is and where it stands
hotplot explain NAME [project]      a definition and the Desmos formula it becomes
hotplot tidy FILE ...               standard layout; --types writes the types in, too; --types FOLDER only the types, everywhere
hotplot import graph.json FOLDER    a graph becomes a project
hotplot differ a.json b.json        what differs between two graphs (--normal: in what they say, not how it is spelled)
```

Without a project, the folder you are in is meant.

## A graph that exists already

Get its state: `copy(JSON.stringify(Calc.getState()))` in the browser's console on desmos.com, then save it as a file and `hotplot import state.json myGraph`.
Building that project gives back the same graph. Then change the program, never `graph.txt`. Start with `tidy --types` on the folder, and better names.

Putting a graph into Desmos: `Calc.setState(...)` in the console, or paste the program into the Hotplot extension for Chrome.

## What an import can leave

- `latex "..."`: a formula the language has no words for.
- `raw "title" (names) = json "{...}"`: a whole item, such as a table of Desmos.
- `parametricDomain: json "{\"min\": \"0\", \"max\": \"3\"}"`: settings that aren't formulas.

They stay as they were. Rewrite one only if you have to change it.
