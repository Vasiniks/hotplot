# Projects and commands

| File | |
|---|---|
| `main.plot`, other `*.plot` | the program. `include "shop.plot"` puts a file there: their order is the order things are drawn in |
| `graph.settings` | what part of the plane is seen, grid, axes, degrees: [below](#settings-of-the-graph) |
| `graph.json` | only after an `import`: the rest of what Desmos keeps with the graph. Never edit it |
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

## Settings of the graph

`graph.settings`, one setting on each line; one that isn't there is as in a new graph. `hotplot check` reads this file, too:

```text
viewport: x -10 to 10, y -7.5 to 7.5
showGrid: no
xAxisStep: 5
xAxisLabel: "seconds"
```

| Setting | |
|---|---|
| `viewport` | what is seen at the start: `x -10 to 10, y -7.5 to 7.5`, numbers only |
| `showGrid`, `showXAxis`, `showYAxis`, `xAxisNumbers`, `yAxisNumbers` | `yes` or `no` |
| `xAxisStep`, `yAxisStep` | how far apart the numbers are: `5`, `0.25`, no formulas |
| `xAxisMinorSubdivisions`, `yAxisMinorSubdivisions` | into how many parts thin lines cut a step |
| `xAxisLabel`, `yAxisLabel` | a text in quotes |
| `xAxisArrowMode`, `yAxisArrowMode` | `"NONE"`, `"POSITIVE"` or `"BOTH"` |
| `xAxisScale`, `yAxisScale` | `"linear"` or `"logarithmic"`; there is no 0 on a logarithmic axis, so its view begins above 0 |
| `polarMode` | `yes`: a round grid |
| `polarNumbers` | `no`: without the angles around it |
| `degreeMode` | `yes`: angles in degrees |
| `complex` | `yes`: calculates with complex numbers |
| `squareAxes` | `yes`: a step across is as long as a step up |
| `restrictGridToFirstQuadrant` | `yes`: grid and axes only where x and y are above 0 |
| `userLockedViewport` | `yes`: nobody can move or zoom the graph |
| `randomSeed` | a text in quotes: with it, random numbers are the same each time the graph is opened |
| `product` | `"geometry-calculator"`: a graph for [Desmos Geometry](geometry.md); `"graphing-3d"`: one for [Desmos 3D](space.md); left out: the graphing calculator |

Only in Desmos Geometry:

| Setting | |
|---|---|
| `measureAnglesInDegrees` | `yes`: measured angles are in degrees |

Only in Desmos 3D, whose `viewport` has a third part, `z -5 to 5`:

| Setting | |
|---|---|
| `worldRotation3D` | how the space is turned: nine numbers with commas, a matrix row by row |
| `axis3D`, `speed3D` | around which axis it turns by itself (three numbers), and how fast (0: not at all) |
| `perspectiveDistortion` | how much smaller things get far away: 0 not at all, 1 is usual |
| `showAxis3D`, `showNumbers3D`, `showAxisLabels3D`, `showPlane3D`, `showBox3D` | `no`: without the axes, their numbers, their letters, the plane z = 0, the box. Without the box nothing is cut off at its sides, either |
| `disableLighting` | `yes`: surfaces without light and shade |
| `userLockedRotation` | `yes`: nobody can turn it |

## A graph that exists already

1. Get its state: `copy(JSON.stringify(Calc.getState()))` in the browser's console on desmos.com, saved as a file.
2. `hotplot import state.json myGraph`, then `hotplot tidy --types myGraph`. Building it gives back the same graph.
3. Rename in the `.plot` files, and change the program there, never in `graph.txt`.

`latex "..."`, `raw "title" (names) = json "{...}"` and options with `json "..."` are what the language has no words for, or what the importer left alone. They stay as they were; rewrite one only if you have to change it. A whole row of `latex` can have options like any other. A whole row that is `raw` is often a mistake in the graph itself, like `binompdf(1)` with one value of three, which does nothing in Desmos either; then ask what was meant. The note after an import counts only the `raw` rows.

Putting a graph into Desmos: `Calc.setState(...)` in the console, or paste the program into the Hotplot extension for Chrome.
