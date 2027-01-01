# The Chrome extension

Adds two buttons to the header of desmos.com/calculator, desmos.com/geometry and desmos.com/3d.

- **Code** puts an editor on the left. The graph is shown as a Hotplot program, and both follow each other: what you type changes the graph, and what you change
  in Desmos (a formula, a slider, a colour) changes the line that makes it. A graph without a program is turned into one.
- **Engine** takes Desmos's place with Hotplot's own engine, for speed. Pressed again, the graph as it is then goes back to Desmos.
  In Geometry it moves the objects that are there; the tools that make new ones are Desmos's only.

## What it does with your graph

- A change made in Desmos is only written into the code if the changed program gives exactly the graph you see. If not (the item comes out of a part, a sequence or a loop, or is still used elsewhere),
  the code stays as it is and *Problems* says why. *Use the code* puts the graph back.
- Values that a ticker, an action or the engine changed are not written into the code: the code says how the graph begins. *Restart* (Ctrl+Enter) begins again.
- The order of items and their folders are the code's; moving items in Desmos's list is not written back.
- Programs are kept in the browser, one for each graph. *Save* saves the graph in your Desmos account as always; the program itself stays on this computer (menu, *Download the code*).
- The tab `graph.settings` has the graph's own settings: what is seen, grid, axes, degrees, the random seed. Moving the graph or changing its settings menu writes them there; writing them there changes the graph.
  In Geometry and 3D its first line is `product`, and has to stay: each page takes only its own graphs. What the tools of Geometry make stands in the block `construction`, and turning a graph in space is the line `worldRotation3D`.

## Video and performance

Two buttons at the right side of the engine, below the zoom.

**Video** takes frames of the running graph, of a slider that goes from one value to another, of an action done again and again, or one by one by hand, and writes them as MP4, WebM, GIF, animated PNG, animated WebP, a ZIP of PNGs, or one PNG.

- It doesn't film the screen. For each frame the engine makes one step of 1/(frames a second) and draws it, so none is lost however slow the graph is. The first frame is the graph as it is. It works on a copy: the graph itself stays where it was.
- A graph with a minimum step between its ticks runs slower by itself than one step for each frame; *Frames a second* begins with the graph's own speed, and a line says so when yours is another.
- The size may be larger than the window; all frames of one film have the same. Lines and letters grow with the width, so the picture is the same, only sharper.
- In the strip: arrow keys, Home and End choose, Space plays, Delete deletes. Frames are kept as PNGs until they are deleted or the engine is closed.
- MP4 is H.264, written by the browser itself (WebCodecs). Where it can't, or not in that size, the panel says so and offers WebM. A GIF has at most 50 frames a second and 255 colours a frame.

**Performance** shows the last five seconds: ticks and frames a second, the time of a tick, of working out and of drawing (median, worst, a line), what was worked out anew, vertices, pictures and their memory, and the definitions that cost the most. Working out happens when a value is asked for, so most of it is asked for by drawing. Closed, nothing is measured.

## Beside DesModder

- One text mode at a time, since both write the same graph: opening the code closes DesModder's text mode, and the other way round. The program is kept.
- What DesModder keeps in a graph for itself (pinned items, its settings) stays there when the code changes the graph, and is not shown in the code.
- What DesModder changes in the graph is followed like any other change made in Desmos.

## Keys

Those of VS Code. Of its own: Ctrl+Enter restart, Ctrl+E engine, Alt+Enter show the line in Desmos's list, Ctrl+B files, Ctrl+Shift+M problems, F1 all commands.
`\phi` becomes φ; Enter after `= sum` lays out the lines of a sum; a formula copied from Desmos is pasted as Hotplot.

## Installing without the store

Download `hotplot-extension-….zip` from the repository's releases and unzip it. In Chrome open `chrome://extensions`, switch on *Developer mode*, press *Load unpacked* and choose the folder.

## The store page

`extension/store/listing.md` has every text the Chrome Web Store asks for, [privacy.md](privacy.md) is the privacy policy, and the pictures lie beside the texts (`node store/pictures.mjs` takes them again).
`third-party.txt` names whose work is in the extension: run `node licences.mjs` after a dependency changed.

## Building

Wants Node 24, Rust with `wasm32-unknown-unknown`, and `cargo install wasm-bindgen-cli --version 0.2.131 --locked`.

```
node engine/web/build.mjs          the engine
node compiler/web/build.mjs        the compiler
cd extension
npm ci --ignore-scripts
npm run build                      -> dist/, for "Load unpacked"
npm run check && npm test          types; outline, comparing graphs, two-way changes (these ask the Python compiler)
npm run e2e -- pictures            a Chromium with the extension on the real desmos.com (npx playwright-core install chromium)
node test/pages.mjs pictures       the same on desmos.com/geometry and desmos.com/3d
```

`npm run dev` builds it into `dist-dev/` with the Python compiler instead of the WebAssembly one (`DIST=dist-dev npm run e2e` tests that): start `python extension/dev/compiler.py` first.

| Folder | |
| --- | --- |
| `src/page` | on desmos.com: the buttons, the panels, everything that touches Desmos (`desmos.ts`) |
| `src/editor` | the window of the editor. `sync.ts` keeps program and graph the same, `intellisense.ts` knows the words, `outline.ts` reads a text without the compiler |
| `src/engine` | the frame around `engine/web`; `film.ts` and `numbers.ts`, its two panels; `frames.worker.ts` packs frames, `files.worker.ts` and `formats.ts` write the files (with mediabunny and gifenc) |
| `src/compiler` | the compiler in a worker; what it can be asked: `hotplot/service.py` |
| `src/shared` | graphs, and the messages between page and frames |

## Releasing

Set the version in `extension/package.json`, commit, then `git tag v0.2.0 && git push origin v0.2.0`. The workflow *Release* builds, tests on desmos.com and puts the zip on the releases page.

It also sends it to the Chrome Web Store if these secrets are in the repository's settings: `STORE_CLIENT_ID`, `STORE_CLIENT_SECRET`, `STORE_REFRESH_TOKEN`, `STORE_PUBLISHER`, `STORE_ITEM`. The first version has to be
uploaded by hand from a developer account: https://developer.chrome.com/docs/webstore/using-api says how to get each of them.
