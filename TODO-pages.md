# Desmos Geometry, Desmos 3D and notebooks in Hotplot

[x] done and tested, [~] in work, [ ] not begun

## Stages
- [x] What the real pages do: recorded with their own tools (`tests/graphs/*.json`; `engine/tools/pages.mjs` opens a page)
- [x] Geometry and 3D in the language: build, check, import, writing changes back, in Python and in Rust; manual pages `geometry.md` and `space.md`
- [x] The extension on desmos.com/geometry and desmos.com/3d: the button *Code*
- [~] The engine for Geometry
- [ ] The engine for 3D
- [ ] Notebooks: their graphs as code and back; the extension there; the engine
- [ ] A word for the cross product (it stays `latex "P\\times Q"`)

## Decisions
- A graph says in `graph.settings` which calculator it is for: `product: "geometry-calculator"` or `product: "graphing-3d"`. These are Desmos's own names. Without the line it is a graph of the graphing calculator, as before.
- Geometry's objects stand in one block `construction`. Everything in it is drawn, `show: no` hides. The colours the tools give are left out of the code and put back when it is built.
- An object has a name of its own in the code; Desmos knows only numbers (`\token{12}`). The number is taken from `memory.json`, then from the end of the name (`point12`), then the first free one, so that adding one object doesn't number the others anew.
- In 3D `z = ...`, `r = ...` and `ρ = ...` are surfaces, as Desmos 3D reads them, so nothing can be called z, ρ or φ there. In the graphing calculator all of that is as it was.
- A viewport whose ends are formulas (3D allows that) stays in `graph.json`.
- The extension keeps one unsaved program for each calculator, and refuses a program for another one: Desmos itself would silently show an empty graph.
- New texts for the Chrome Web Store: the extension now runs on three pages of desmos.com (`extension/store/listing.md`, `docs/privacy.md`).

## Trying it on a gallery
`python compiler/tests/gallery.py LINK...` fetches graphs into a folder outside the repository, takes them over and builds them again. The graphs are other people's work: they are not kept here.
