# Formulas, typing, keypad: the same as in Desmos

Watched in the calculator of the API v1.13. The answers are stored in `engine/tests/looks.json`, `keys.json`, `presses.json`, `keypad.json`.

## How the window uses it

### The keypad (`keypad.rs`)

The window keeps one `Keypad` (`open`, `page`, `functions`, `scroll`; `Keypad::default()` is closed). All places are in our
units, from the window's upper left corner; `wide` and `high` are the whole window's.

- **Shown**: `let shown = pad.open && a formula is typed into`. In Desmos it goes away when the paper is clicked or Escape is pressed, and comes back with the next
  formula that is clicked. While it is shown, list and paper end `keypad::HIGH` (169) above the window's lower edge.
- **Draw**, last of all: `pad.draw(glyphs, wide, high, shown, mouse).put(glyphs, s, 0.0, 0.0, &mut vertices)`. `mouse`: `Some((x, y, held down))`. It draws the tab with the
  keyboard at the lower left too, so it is called when the keypad isn't shown as well.
- **Press**, before anything else: `pad.press(x, y, wide, high, shown)`. `None`: not on it, the press is for what lies there.
  `Some(Hit::Types(t))`: `let said = t.into(&mut field)`, and `said` is treated as after a key.
  `Some(Hit::Turned)`: draw again; if `pad.open` is now true and nothing is typed into, the cursor goes into the first formula (seen with one empty formula in the list).
  `Some(Hit::Kept)`: nothing, but the field stays in use.
- **Wheel**, before anything else: `pad.wheel(x, y, by, wide, high, shown)`: true if it was over the list of functions.
- `pad.has(..)`: is a place on the keypad (the cursor there is an arrow). `pad.name(..)`: what a button is called, as Desmos tells a screen reader.
- For its picture alone: `KEYPAD=folder cargo test --release keypads_picture -- --ignored`.

### The field (`field.rs`)

- `Field::lay` with the **real** width instead of `f32::MAX` does what Desmos does with a long formula: nothing is broken into lines or made smaller, the cursor stays 20 from both
  ends, the ends fade over 7. `press` then knows how far it was moved.
- `Said::Changed` comes from moves too: leaving an index beside a power joins the two.
- `Said::Right` after Tab, `Said::Left` after Shift-Tab: the next or last thing that can be typed into.
- `"` typed into an empty formula makes a note of it. That is the list's part.
- `maths::SIZE` (20.24) is the size of a formula in the list.

### Icons (`icons.rs`)

`Ink::Sign { icon: Icon::Wrench, size }`, its middle at the place. `size` is the `font-size` Desmos gives the sign. Each name is listed beside Desmos's own (`dcg-icon-...`).
`f(x)` for "expression" is no icon: slanted bold letters.

## How formulas look

408 formulas beside the boxes of Desmos's page: every letter, bar and bracket within 0.05 pixels.

| | how Desmos does it | |
|---|---|---|
| letters | names slanted Times, functions upright Times, digits and signs Symbola | there; Symbola is stored here (free for any use), Times comes from the system |
| powers, indices | 0.9 of the size, smaller again inside; both at once stand above each other | there |
| fractions | 0.9 of the size, the bar as wide as the wider half | there |
| roots, n-th roots | the sign grows with what is in it | there |
| brackets `( [ { \|` | grow with what is in them | there |
| a bracket not closed yet | pale | there |
| pieces `{x>0: 1, 2}`, conditions | in one line, `:` and `,` between | there |
| sums, products, integrals | limits below and above, at an integral beside it | there |
| matrices | square walls, cells in the middle of their columns | there |
| names with an index | `m_{oney}` with a small *oney* | there; `--names joined` shows *money* where nothing is typed |
| functions, `for`, `with`, `and`, `or` | upright, a gap at both sides or behind | there |
| lists, ranges, points, `->`, comparisons, `% of`, factorial, prime | | there |
| accents (`\hat`, `\vec`, `\overline`, arcs, arrows), binomials | | there |
| empty places | a pale box | there |
| long formulas | not cut or broken: they scroll with the cursor, the ends fade | there |
| how dark letters are | the browser draws their edges darker than what they cover | there, on average |
| flat strokes (minus, equals) | set on whole pixels by the browser, sharp | not there: a little softer |
| LaTeX that Desmos can't read | | is shown as far as it can be read; not compared |

## Typing

After every key LaTeX, cursor and choice are compared: 1,277 rows of keys (10,202 keys), partly typed by chance, are a test; 4,100 more rows by chance (about 52,000 keys) were
compared once. No difference.

| | how Desmos does it | |
|---|---|---|
| arrows, Home, End | through every part; up and down go into powers, limits, halves of fractions, cells | there |
| up, down with nothing above or below | leave for the next formula | there (`Said`) |
| Shift with these | chooses, whole fractions and powers from outside | there |
| Backspace, Delete | go into a power, fraction or root first, take the frame away when they are at its start | there |
| Backspace in an empty formula | takes the item away | there (`Said::Gone`) |
| `/` | takes what stands before it as the upper half | there |
| `^`, `_`, digits behind a letter | open a power or index; `x1` is `x_{1}` | there |
| brackets | close themselves pale until typed; around what is chosen | there |
| `\|` | bars, opened or closed by what lies around | there |
| names that turn (`sqrt`, `pi`, `theta`, `sum`, `int`, `infty`, `nthroot`, `cbrt`, `cross`, `matrix` ...) | as soon as the last letter is typed | there |
| functions | upright as soon as they are spelled | there, also names of the graph |
| in an index | names don't turn, but for `log` | there |
| `<=`, `>=`, `->`, `...`, `*`, `%`, space | sign by sign | there |
| sums | come with `n=` and the cursor behind it | there |
| matrices | 2 by 2; arrows and Tab from cell to cell, a cell entered is chosen; emptied cells take the matrix away | there |
| the handle at a matrix that adds rows and columns by pulling | | there, in the window (`rows.rs`) |
| choose all, copy, cut, paste | LaTeX, also plain text such as `y = x^2` | there |
| mouse: press, drag, double click | the nearest place between two signs; a double click does no more than one | there: 4,903 of 4,912 within a pixel, 9 are 2 to 4 off (a matrix's lower right cell, between the halves of a tall fraction) |
| undo, redo | each sign typed is one step | there, in the window |
| `"` in an empty formula | makes a note | there, in the window |
| the menu that proposes names, a system keyboard on a touch screen, writing with accents pending | | not looked at |

## The keypad

220 buttons that type, each at `ab|c` and with `b` chosen, give the same formula; places, sizes and widths of the words are compared too.

| | how Desmos does it | |
|---|---|---|
| the tab with the keyboard | at the lower left; none in windows below 450 | there |
| the main page | 37 buttons, at most 835 wide, narrower in narrow windows | there |
| letters, capitals | Shift stays until it is pressed again; pairs `! '`, `[ ]`, `{ }`, `~ %`, `: ;` | there |
| functions | 14 groups, three in a row; the group's title stays at the top; closes after a press anywhere | there |
| descriptions | none are seen; names for screen readers | there (`name`) |
| the mouse on a button, held down | other greys, another blue | there |
| the button for sound | pale without a curve that can be heard | there, always pale: there is no sound |
| how it slides in and out | in less than 0.7 s | there, in the window |
| other keypads (four functions, scientific) | | not there |
