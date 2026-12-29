# List, menus, files: the same as in Desmos

Watched in the calculator of the API v1.13, most of it on a page of 1200 x 800. "Compared" means: the same clicks and keys in Desmos and in the engine, then the
graph's JSON of both side by side (`engine/tests/window.json`, 138 rows, all equal), or pictures of both side by side. What only says "there" was built from what was
seen and looked at, without such a test.

## The document

| | how Desmos does it | |
|---|---|---|
| the graph's JSON | is the truth; every change goes through it | there (`doc.rs`); the engine loads the graph anew after each change, 31 ms for the largest one (2,928 items) |
| undo, redo | each sign typed, each zoom, drag, hiding, folding, action, deletion is a step of its own | there, compared |
| values changed by sliders, drags, actions, the ticker | are in the saved graph | there |
| new names and colours | ids count up; colours go round in a row of their own; what is loaded without a colour gets the next one | there, compared |
| Delete All | leaves one empty formula | there, compared |

## Files

| | |
|---|---|
| Ctrl+S, Ctrl+Shift+S, Ctrl+O | JSON as `Calc.getState()` gives it. In place of Desmos's account |
| saved files in the real Desmos | tried with a graph of nine kinds of items and with the largest graph: both load, `getState()` gives the same items, no new mistakes |
| older files | t-tests written the old way are turned into the new one, as Desmos does |
| closing with changes | asks: Save, Don't save, Cancel. The box is our own: the API's calculator has none |
| the file it was started with | is never overwritten without being asked for |
| `regressionParameters`, `residualVariable` of a `~` formula | Desmos writes them when a file is loaded. **Not there**: a `~` formula that has no `residualVariable` yet shows no "Residuals `e_1` plot" below it, and the saved file lacks both until Desmos has loaded it |

## The list

| | how Desmos does it | |
|---|---|---|
| width | 0.2 x window + 160, from 320 to 500; its edge can be dragged | there, compared |
| windows below 450 | the graph on top (0.42 of the height), the list below; a button for the keypad in the bar, arrows that point down and up | there, compared |
| rows, gutter, numbers, icons, cross, the chosen row in blue | | there, compared at 100, 125, 150 and 200%: places within 1 to 2 pixels. Letters look a little softer; the browser colours their edges |
| hiding | the icon; hidden ones as a pale ring | there, compared |
| dragging rows, in and out of folders | by the gutter | there, the result compared; how the row looks on its way wasn't |
| values below formulas | up to 12 digits, a button for the fraction left of it, colours as a square, "40 element list" with its values | there, compared |
| add slider | `a`, `b`, "all" | there, compared |
| conditions for `t`, `theta`, `x`, `y` | `0 <= t <= 1` in fields below | there, compared |
| label of a point | tick, field | there, compared |
| mistakes | a triangle, its words when the mouse is on it | there, compared |
| folders | caret, line beside what is in it, press in the gutter hides all | there, compared |
| notes | words with links | there |
| pictures | a row with the picture, its name, fields for place, size, angle, opacity; "Failed to load image. Retry." when it can't be had | there |
| only rows in sight are laid out | | there |
| the search | only by Ctrl+F: a formula field; finds formulas, notes, titles, labels, cells | there, compared with 20 searches |
| edit mode (gear) | copy, make a table, delete, Delete All | there, compared |
| new items sliding in, deleted ones sliding out | | not looked at; here they are there or gone at once |
| "powered by" | at the foot of the list | left out |

## Typing in the list

| | how Desmos does it | |
|---|---|---|
| Enter, up and down, Tab, Backspace and Delete in an empty item | new item, next item, next button, item goes | there, compared |
| `"`, `note`, `table`, `folder` | make another item of it | there, compared |
| notes, titles | cursor, choosing, copy and paste, broken into lines | there, compared |
| copy, cut, paste | | there, with the system's clipboard |
| the keypad | slides in; list and graph end above it | there |

What happens inside a formula is in [formulas.md](formulas.md).

## Sliders, tables, actions

| | how Desmos does it | |
|---|---|---|
| sliders | dragged, limits and step typed in place, 4 ways to play, speed, dots at the steps, arrow keys on the knob | there, compared |
| playing | at the times of Desmos, several at once | there |
| tables | typing, arrows, Tab, Enter, new rows and columns, hidden columns, dragging points | there, compared |
| pasting a table | from a spreadsheet | there, compared |
| zoom fit | | there, compared |
| a formula into a table | in edit mode | there, compared |
| regression of a table | 9 ready-made kinds, columns, log mode, parameters, R², r, residuals, into the list with its numbers or as a formula of one's own | there, compared |
| actions | arrow button at the row | there, compared |
| ticker | in the plus menu; metronome, action, least step; its row grows with the formula, "every ... ms" goes below when it has no room | there, compared in 20 cases |
| other random numbers | a button in the bar as soon as something is random | there; the numbers are not those of Desmos |

## Below formulas

| | |
|---|---|
| regressions: parameters, R², r, RMSE, residuals, log mode | there, compared with pictures |
| `stats`, tests with their drawings, "Export Diagram" | there, compared with pictures |
| distributions: pdf or cdf, min and max | there, compared with pictures |
| `histogram`, `dotplot`, `boxplot`: their fields | there, compared with pictures |
| the row of a table's regression in error | is about 3 pixels too high |
| "?" and "Learn how" | lead to Desmos's help; left out |

## Menus

| | how Desmos does it | |
|---|---|---|
| plus | expression, note, table, inference, folder, image, ticker | there, compared |
| style, by a long press on the icon | colours, line, width, opacity, fill, points, outline, label with size, angle and place, drag, clickable | there, compared |
| graph settings | text size, reverse contrast, grid, polar, numbers, minor lines, arrows, axes with labels, limits, steps, logarithmic axes, lock viewport, complex, degrees | there, compared. The line "Braille Mode" is left out, so all below it is 26 pixels higher |
| zoom buttons, the house | the house only when the view was changed; none while locked | there, compared |
| shortcuts | Ctrl+Alt+X, T, F, O, P, G, D, zoom | there |
| list of the shortcuts, Ctrl+/ | on Desmos's website; the API's calculator has none | there, but its look is our own |
| style menus near the lower edge of the window | | placed so that they are seen; not compared |

## The graph beside it

The mouse on the paper is in [paper.md](paper.md). The box of a grey point that was clicked has the button that puts the point into the list: there, compared.
Typing into labels that can be changed: **not there**; they are drawn.
