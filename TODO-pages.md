# Desmos Geometry, Desmos 3D and notebooks in Hotplot

[x] done and tested, [~] in work, [ ] not begun

## Stages
- [x] What the real pages do: recorded with their own tools (`tests/graphs/*.json`; `engine/tools/pages.mjs` opens a page)
- [x] Geometry and 3D in the language: build, check, import, writing changes back, in Python and in Rust; manual pages `geometry.md` and `space.md`
- [x] The extension on desmos.com/geometry and desmos.com/3d: the button *Code*
- [x] The engine for Geometry: draws every object, and drags them; the list with the small signs of the objects and their count. Not there: its tool bar for making objects; a click on a sign in the list doesn't choose the object
- [x] The engine for 3D: points, curves, surfaces, implicit surfaces, solids, colours by formula, the box with axes, turning, zooming, the menu, what each line says
- [x] Notebooks: the page and its graphs as code and back, in Python and in Rust; manual page `notebook.md`
- [ ] Notebooks in the extension, and in the engine
- [x] The button *Engine* of the extension on desmos.com/geometry and desmos.com/3d (`extension/test/pages.mjs` tries it on the real pages)
- [ ] A word for the cross product (it stays `latex "P\\times Q"`)

## Decisions
- A graph says in `graph.settings` which calculator it is for: `product: "geometry-calculator"` or `product: "graphing-3d"`. These are Desmos's own names. Without the line it is a graph of the graphing calculator, as before.
- Geometry's objects stand in one block `construction`. Everything in it is drawn, `show: no` hides. The colours the tools give are left out of the code and put back when it is built.
- An object has a name of its own in the code; Desmos knows only numbers (`\token{12}`). The number is taken from `memory.json`, then from the end of the name (`point12`), then the first free one, so that adding one object doesn't number the others anew.
- In 3D `z = ...`, `r = ...` and `ρ = ...` are surfaces, as Desmos 3D reads them, so nothing can be called z, ρ or φ there. In the graphing calculator all of that is as it was.
- A viewport whose ends are formulas (3D allows that) stays in `graph.json`.
- The extension keeps one unsaved program for each calculator, and refuses a program for another one: Desmos itself would silently show an empty graph.
- New texts for the Chrome Web Store: the extension now runs on three pages of desmos.com (`extension/store/listing.md`, `docs/privacy.md`).

- A notebook is a folder: the page's expressions are one project, each graph another one inside of it. `include "../main.plot"` gives a graph the names of the page; it works like this only in a notebook (`notebook.json` beside that file), elsewhere such an include is what it was. If the page calls something else by a name than the graph does, the graph keeps a copy of the page's names.

## 3D: measured, and what isn't
- Recordings: `engine/tests/space-turn.json` (turning, zooming), `space-says.json` (what a line says and whether it is drawn). `engine/tools/space-paper.mjs` puts pictures of the page and the engine side by side.
- With the box switched off (`showBox3D: no`) nothing is cut at its sides. What is searched for inside of the box (equations, inequalities) ends there all the same, but an equation that is an ellipsoid is drawn whole. One whose axes are tilted (with `xy` in it) wasn't measured.
- Zoom Square makes y and z as long as x: around their middle, and a side that ends at 0 stays there. Center Origin puts 0 into the middle of each.
- 18 lines of the recording are left out of the test (`KNOWN` in `space.rs`): the page counts them as drawn, though nothing is seen.
- Not there: "Translucent surfaces" and "Reverse contrast" (the page doesn't write them into the graph) and Braille in the menu; zooming with two fingers isn't measured.
- The grid is worked out for every pixel like the page's: a line is equally wide on every screen, counted in its pixels, and below 24 degrees above the plane it gets fainter (table in `cube.rs`, from recordings degree by degree).

## Geometry's list: measured
- What the tools made isn't in the list. The button beside "+" counts it and shows it: one sign for each object, in rows by what it hangs on. An object that others are made of stands in the row just before the first of them, and what is in error in the first row.
- A named object of the ordinary list is counted too, with its name instead of a sign; a number, a function or a list of numbers isn't.
- The button's own sign is ours: the page has Desmos's product sign there.

## Trying it on a gallery
`python compiler/tests/gallery.py LINK...` fetches graphs into a folder outside the repository, takes them over and builds them again. The graphs are other people's work: they are not kept here.
