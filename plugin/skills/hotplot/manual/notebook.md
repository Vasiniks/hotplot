# Desmos notebooks

A notebook (https://www.desmos.com/notebook) is a page with text, expressions and graphs. Hotplot keeps it as a folder:

```text
notebook.json    the page: its text, and where each expression and each graph stands
main.plot        the expressions that stand on the page
graph-1/         a graph of the page: a project of its own
graph-2/         the next one
```

`check` and `build` with this folder take all of it; `build` writes `notebook.txt`. Get the page of an existing notebook with `copy(JSON.stringify(Notebook.getState()))` in the browser's console, save it as a file and `hotplot import state.json myNotebook`. On an empty page, `Notebook.setState(...)` with what `notebook.txt` holds shows it.

`main.plot` holds expressions only, no folders, notes or ticker:

```page
var a = 3
    slider: 0 to 9

fcn wave(x) = a * sin(x)
```

A graph reads the names of the page through its first line. What the graph itself defines, the page and the other graphs don't know:

```graph
include "../main.plot"

y = wave(x) + a
    color: red
```

- A graph may define a name of the page once more. In its own lines that one counts; a function of the page goes on with the page's.
- A graph for Geometry or 3D says so in its own `graph.settings`, as [everywhere](projects.md#settings-of-the-graph).
- A new line in `main.plot` comes to the end of the page. To put it elsewhere, or to change the text, edit `"doc"` in `notebook.json`.
- A new graph: a folder with a `main.plot`; `"9": {"id": "9", "type": "graph-cell", "graph": "graph-9"}` under `"cells"`; and its place in `"doc"`.
