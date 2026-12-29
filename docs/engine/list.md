# List, menus, files: the same as in Desmos

Watched in the calculator of the API v1.13, most of it on a page of 1200 x 800. "Compared" means: the same clicks and keys in Desmos and in the engine, then the
graph's JSON of both side by side (`engine/tests/window.json`, 228 rows, all equal), or pictures of both side by side. What only says "there" was built from what was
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
| the icon at the left | see "What a press on the icon does" | there, compared |
| a press beside the icon, in the gutter | ends the typing; what was chosen stays chosen | there, compared |
| other zooms of the browser | lines are whole pixels of the screen and never thinner than one, lines of letters are as high as whole pixels make them: at 80% rows are a little higher | there, compared at 80, 100, 125 and 200%; letters are at most a pixel off |
| dragging rows, in and out of folders | by the gutter | there, the result compared; how the row looks on its way wasn't |
| values below formulas | up to 12 digits, a button for the fraction left of it, colours as a square, "40 element list" with its values | there, compared |
| add slider | `a`, `b`, "all" | there, compared |
| conditions for `t`, `theta`, `x`, `y` | `0 <= t <= 1` in fields below | there, compared |
| label of a point | tick, field | there, compared |
| mistakes | a triangle, its words when the mouse is on it | there, compared |
| folders | caret, line beside what is in it, press in the gutter hides all | there, compared |
| notes | words with links | there |
| pictures | a row with the picture, its name, fields for centre, angle, width, height, opacity. An empty one shows (0,0), 0, 10, 10, 1, and that can be typed on. The labels take their part, the rest of the row (450 pixels at most) is shared two to one | there, compared at three widths |
| only rows in sight are laid out | | there |
| the search | only by Ctrl+F: a formula field; finds formulas, notes, titles, labels, cells | there, compared with 20 searches |
| edit mode (gear) | copy, make a table, delete, Delete All. Values go; labels, limits of sliders, settings of plots and regressions stay. Long formulas fade below the buttons, the icons are plain colours. Escape ends it | there, compared |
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
| sliders | dragged, limits and step typed in place, 4 ways to play, speed, arrow keys on the knob | there, compared |
| the knob | its middle fills it in 0.2 s when the mouse comes. While it is held no item is chosen and there is nothing to undo; its item is chosen when it is let go | there, compared |
| marks on the line | white dots at the steps while they are at least 9 pixels apart; a grey one at 0 | there, compared |
| limits | may be formulas, also a list of one number. With a step and no limit of its own, an end is a whole number of steps away. The fields grow to 72 pixels, then their words move | there, compared |
| limits that can't be | a triangle and red lines below the fields. The number stays as it is; where the least is above the most it is the least. Names nobody knows are offered as sliders below that row | there, compared |
| "Play indefinitely" | takes the limits away; only "Step:" is left | there, compared |
| playing | at the times of Desmos, several at once | there |
| tables | typing, arrows, Tab, Enter, new rows and columns, hidden columns, dragging points | there, compared |
| pasting a table | from a spreadsheet | there, compared |
| zoom fit | | there, compared |
| a formula into a table | in edit mode, for curves of `x`, points and lists of points. Points without a name are replaced by the table with their numbers; a list with a name stays, and the table behind it has the columns `P.x` and `P.y`. Not for a point that a slider moves, one point with a name, lists of numbers, inequalities. It ends the edit mode, and the cursor goes into the table | there, compared |
| regression of a table | 9 ready-made kinds, columns, log mode, parameters, R², r, residuals, into the list with its numbers or as a formula of one's own | there, compared |
| actions | arrow button at the row | there, compared |
| metronome | swings 20 degrees to both sides, there and back in 0.5 s, slowly at the ends, whatever the ticker's step is. It stands at the left while the ticker is stopped, or in error | there; its curve was measured, its places compared |
| ticker with a mistake | a red line and a triangle in the field, the metronome pale and dead; unknown names are offered as sliders | there, compared |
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
| "?" beside "Bar heights" | leads to Desmos's help: there. The other ones and "Learn how" are left out |

## Menus

| | how Desmos does it | |
|---|---|---|
| plus | expression, note, table, inference, folder, image, ticker | there, compared |
| style, see below | colours, line, width, opacity, fill, points, outline, label with size, angle and place, drag, clickable | there, compared |
| graph settings | text size, reverse contrast, grid, polar, numbers, minor lines, arrows, axes with labels, limits, steps, logarithmic axes, lock viewport, complex, degrees | there, compared. The line "Braille Mode" is left out, so all below it is 26 pixels higher |
| zoom buttons, the house | the house only when the view was changed; none while locked | there, compared |
| shortcuts | Ctrl+Alt+X, T, F, O, P, G, D, zoom | there |
| list of the shortcuts, Ctrl+/ | on Desmos's website; the API's calculator has none | there, but its look is our own |
| style menus near the lower edge of the window | moved up so that they are seen | there |

## What a press on the icon does

All of it was tried in Desmos with each kind of item; it is there and compared.

| item | press | Shift and press, or held for 0.5 s (mouse or finger) |
|---|---|---|
| curve, point, list of points, inequality, polygon, picture, plot, distribution, column of a table | hides or shows it. An item with all its parts off counts as hidden | its menu |
| hidden item | shows it | its menu |
| number with a slider | plays or stops | "Animation Mode" with its speed; the two arrows below the icon open it as well |
| action | runs it | runs it with Shift, nothing when held |
| folder | hides all that is in it | hides with Shift, nothing when held |
| fraction | changes how the number is written | nothing |
| note, number without a slider | nothing | nothing |

In the edit mode (gear) a plain press opens the menu.

* The menu stands beside the icon, for a column of a table below it, and is moved up where the window ends.
* The colours stand below the first part that is on. `<` and `<=` can't be dashed or dotted. A tick at "Draggable" of a picture makes a point `C_1` and gives it to the picture.
* Tab and Shift+Tab go through its switches, fields and choices, Space or Enter presses them, the arrows go through choices.
* Escape closes it and chooses the item; the icon keeps a ring: Enter hides, Shift+Enter opens the menu again, Escape does nothing more.
* The same icon closes it and does nothing else. A press elsewhere closes it and does what it does there.
* Every change in it is a step of its own for undo. Undoing all of them closes the menu, and so does scrolling its icon out of sight.

Not there: Desmos can drag a point through a formula such as `(2a, 2)` or `(a+1, 2)`, and a point with a name of which one part is a plain number; here only `(a, 2)` can
be dragged. A menu higher than the window moves with the wheel but shows no scroll bar.

## The graph beside it

The mouse on the paper is in [paper.md](paper.md). The box of a grey point that was clicked has the button that puts the point into the list: there, compared.
Typing into labels that can be changed: **not there**; they are drawn.
