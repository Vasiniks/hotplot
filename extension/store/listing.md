# Chrome Web Store: what goes where

The zip is the one GitHub built and tested: `gh run download -n hotplot-extension`, or from the page of a run of the workflow *Extension*. One built at home works the same, but Rust writes the folders of that computer into it. Name and short description come from the manifest.

## Store listing

**Description**

> Hotplot adds a code editor to the Desmos graphing calculator.
>
> Your graph is shown as text, beside the graph. Type in the text and the graph changes. Drag a slider or edit a formula in Desmos and the text changes.
>
> - Full names for everything, functions with several steps, tables, and parts you write once and use many times
> - Mistakes are underlined, and say what to write instead
> - Autocomplete, search, rename and the shortcuts of VS Code
> - A light look that fits Desmos, and a dark one
> - Eight example programs and a manual
>
> For games and other large graphs there is a second button, Engine. It runs the same graph in a separate engine, and hands it back to Desmos when you press it again. There you can also save the graph as a video or GIF, and see what makes it slow. It is for the graphing calculator only, and doesn't do simulations.
>
> The editor also works in Desmos Geometry and Desmos 3D.
>
> Works beside DesModder.
>
> Open desmos.com/calculator and press Code at the top.
>
> Your programs stay on your computer. There is no account and no tracking.
>
> Hotplot is not made by or connected with Desmos Studio PBC.

**Category**: Developer Tools (Education fits, too)
**Language**: English
**Homepage**: https://github.com/Vasiniks/hotplot
**Support**: https://github.com/Vasiniks/hotplot/issues

**Pictures**
- Icon: `extension/icons/128.png`
- Screenshots, in this order: `1-code.png`, `2-both.png`, `3-writing.png`, `4-engine.png`, `5-dark.png` (1280 x 800)
- Small promo tile: `tile.png` (440 x 280)

`node store/pictures.mjs` takes them all again.

## Privacy

**Single purpose**
> Lets people write and run Desmos graphs as code.

**storage**
> Keeps the user's programs and the settings of the editor in the browser.

**unlimitedStorage**
> A program can contain pictures, and with those it can be larger than the usual limit.

**Access to www.desmos.com/calculator, /geometry and /3d** (content scripts)
> The editor is shown on these pages, and reads and changes the graph that is open there. It runs on no other page.

**Remote code**: No. The compiler and the engine are WebAssembly files inside the package.

**Data usage**: tick *Website content* (the graph and the program, kept in the browser and sent nowhere), nothing else. Tick the three statements below it: nothing is sold, used for anything else, or used for credit.

**Privacy policy**: https://github.com/Vasiniks/hotplot/blob/main/docs/privacy.md

## Distribution

Free, all regions. *Unlisted* first (only who has the link can install it), *Public* when a few people have tried it.

## Notes for the reviewer

> Open https://www.desmos.com/calculator. No login is needed. Press "Code" at the top left, then "..." and "Bouncing ball" to open an example. Press "Engine" to run it in the extension's own engine.
