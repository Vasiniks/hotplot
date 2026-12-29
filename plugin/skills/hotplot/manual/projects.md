# Projects and commands

| File | |
|---|---|
| `main.plot`, other `*.plot` | the program. `include "shop.plot"` puts a file there: their order is the order things are drawn in |
| `graph.json` | what part of the plane is seen, grid and axes. `"userLockedViewport": true` stops people from moving it |
| `project.json` | settings: `{"output": "graph.txt"}` is the file `build` writes |
| `pictures/` | pictures that go into the graph itself |
| `memory.json` | after an `import`: ids and spellings the graph had. Never edit it |

```text
hotplot check --strict [project]    mistakes, with file and line
hotplot build [project]             the graph; --out DIR writes it somewhere else
hotplot types [project]             every name with what it is and where it stands
hotplot explain NAME [project]      a definition and the Desmos formula it becomes
hotplot tidy FILE ...               standard layout; --types writes the types in, too; --types FOLDER only the types, everywhere
hotplot import graph.json FOLDER    a graph becomes a project
hotplot differ a.json b.json        what differs between two graphs
```

## A graph that exists already

1. Get its state: `copy(JSON.stringify(Calc.getState()))` in the browser's console on desmos.com, saved as a file.
2. `hotplot import state.json myGraph`, then `hotplot tidy --types myGraph`. Building it gives back the same graph.
3. Rename in the `.plot` files, and change the program there, never in `graph.txt`.

`latex "..."`, `raw "title" (names) = json "{...}"` and options with `json "..."` are what the language has no words for, or what the importer left alone. They stay as they were; rewrite one only if you have to change it. A whole row of `latex` can have options like any other. A whole row that is `raw` is often a mistake in the graph itself, like `binompdf(1)` with one value of three, which does nothing in Desmos either; then ask what was meant. The note after an import counts only the `raw` rows.

Putting a graph into Desmos: `Calc.setState(...)` in the console, or paste the program into the Hotplot extension for Chrome.
