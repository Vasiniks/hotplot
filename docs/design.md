# Why the language is as it is

How to write it: the [manual](../plugin/skills/hotplot/SKILL.md). Here is what its rules come from, for whoever changes the language.

## What it must do

1. **Give back exactly the Desmos graph.** Import a graph, build it, and every formula is the same. Nothing is a black box: `hotplot explain canBuy` prints the Desmos formula of any name.
2. **Remove what goes wrong or repeats in real graphs.** Counted in a large one (2,800 items, 19,656 lines imported):

   | Written because Desmos has nothing better | How often |
   |---|---|
   | an `if` directly inside an `if`, for "and" | 1,199 |
   | a test `== 1` on a yes/no value | 1,218 |
   | `then 1 else 0` to make a yes/no value | 636 |
   | a comparison with a bare number above 1 (which joker is 19?) | 1,649 |
   | "only on this screen" repeated on a drawing or a click | 338 |

3. **Find mistakes before Desmos does**, with file and line. Desmos often says nothing: an action in error simply never runs.
4. **Stay small.** Everything above the core is shorthand for it. A shorthand that can't be printed as plain Desmos by `explain` doesn't go in.

## Decisions

- **One way to write each thing**, and `tidy` turns the others into it. Read, but not the standard: `2x`, `for k in list`, `every tick`, `draw`, names without a type. What can be read in two ways is refused, never guessed: `1 / 2x`.
- **Types in front of names** are for the reader, also one without colors, such as an LLM. The compiler works them out, so a sketch runs without; a wrong word is always a mistake, a missing one only for `check --strict`.
- **`var` says who changes a thing, not what it holds.** An action can turn a number into a list, and Desmos lets it, so a `var` has no type. Everything else is a formula that no action can write; `check --strict` refuses an action that writes to it (`write var wall, not num`), and `tidy --types` puts the `var` there. Without `--strict` it runs.
- **`num` and `list`, and no word for what a list holds** (2026-12-28; before: `number`, `numbers`, `points`, `colors`, `shapes`, which are still read). A list is one thing in Desmos, too. The compiler knows what is in it, and the editor shows it.
- **A matrix is `[1, 2; 3, 4]`**, and `;` means rows and columns everywhere: `A[2; 1]`, `A[; 1]`, `[i * j for i = [1...3]; j = [1...4]]`, as Desmos itself writes the last two. One row is `[1, 2;]`, so that `[1, 2]` stays a list; its type word is `matrix`, in full like `point` and `shape`.
  Not taken: rows under the name without signs, like a `table` (it can't stand inside a formula or be what a function gives, and `a b` is a product), and `[[1, 2], [3, 4]]` (Desmos has no lists in lists, and it promises an `A[2][1]`). Before, a `;` was always a mistake, so no program changes its meaning.
- **Rare functions of Desmos are no reserved words** (`rank`, `score`, `rows` ...: `YIELDS`). What a program itself calls so comes first, or old programs would break with each function Desmos adds.
- **An import takes any graph.** The row that can't be told in the source stays as Desmos has it (`latex "..."`, `raw ... = json "..."`), and only that one; names in it are still known to the others. The import builds what it wrote, compares, and tries again with the rows that differ kept.
- **An import reads a formula as Desmos does, or not at all.** `\cos bc` is `cos(b * c)`, `x^23` is `x^2 * 3`, `2\frac{1}{2}` is two and a half. `compiler/tests/spellings.txt` has some hundred such spellings with what each becomes, every one asked in the real Desmos; what Desmos itself refuses stays `latex "..."`. How it was spelled is kept in `memory.json`, so the graph that is built has the old formula.
- **Words for signs.** `derivative(x^2, x)` for d/dx and `factorial(5)` for `5!`, like `sum(...)`: a sign behind a value can't be looked up, and a `d` in a fraction looks like a name. `sin(x)^2` and `arcsin(x)` are the one way for `\sin^{2}x` and `\sin^{-1}x`.
- **`y(t) = 2 * t` is a drawn row without `fcn`**, because in Desmos it defines nothing: `y(3)` is y times 3 beside it. `check` says so where a program calls it.
- **`i` is the imaginary unit only where the graph says `complex`**, since Desmos takes it for nothing else there. A loop over `i` gets another name in such a graph.
- **`quote` instead of notes and comments** (2026-12-28; before: `##`, a text alone, `\n` and a `\` at the end of a line, which are still read; Tidy up rewrites them). There was one thing to explain with and three ways to write it. A text breaks where it is broken in the file, so nothing has to be escaped; it goes on only while the lines stand far enough in, so a forgotten `"` is found where it is and doesn't swallow the program. `#` stays for one use: to switch a line off for a try. `check --strict` refuses it, because what is only in the file gets lost as soon as somebody works in the graph.
- **Options stand underneath.** They could also stand in brackets behind the line until 2026-12-27; that looked like a call.
- **A definition is hidden unless it says `show: yes`.** Desmos plots a one-argument function by surprise.
- **Names stay as written.** `roundMoney` is `r_{oundMoney}`, which is how Desmos writes a longer name. Names inside functions get a number when they meet again (`slot`, `slot2`), because locals that share a name slow each other down in Desmos.
- **`enum`, `table` and `record` make names, not bare numbers:** `screen.shop` is `screenShop`. The graph keeps the names, and an import finds them again.
- **A `var` is a yes/no value only if it starts as `yes` or `no`.** From `var page = 0` nobody can tell.

## What yes/no values become

| | as a value | as a condition |
|---|---|---|
| `a > b` | `{a>b:1,0}` | `a>b` |
| `a != b` | `{a=b:0,1}` | `{a=b:0,1}=1` |
| `soldOut`, `not soldOut` | itself, `{soldOut=1:0,1}` | `soldOut=1`, `soldOut=0` |
| `a and b` | `{a:b,0}` | `{a:b,0}=1` |
| `a or b` | `{a:1,b}` | `{a:1,b}=1` |

`if a and b then v else w` is `{a:{b:v,w},w}` when `w` is absent, a number or a name, as people write it in Desmos; with a longer `w`, or with `else if`, the condition from the table is used, so that nothing long is written twice.

A `match` is `if ... else if ...`. A `when` puts its condition around the center of a picture and around what is shown. A function that calls itself in a step above its `if` gets that step moved into the branch that uses it, because Desmos refuses it in front of the choice.

## Decided against

- **Braces.** Indentation shows the same thing with less.
- **`=` for writing a variable, and `+=`.** `=` is always true, `->` happens once, with the values from before.
- **Text values, classes, modules with their own names.** Desmos has nothing to build them from; they would leak.
- **Loops that repeat.** A list with `for` does it for values, `repeat` in a sequence for things that happen.

## Not built

- **Layers:** `layers: table, cards, windows`, and `layer: cards` under a picture, so that it can stand beside the code it belongs to and still be drawn at the right height.
- **Tests in the language:** `given money = 4`, `run payHeldCards`, `expect money == 7`. Until then: scripts for `hotplot-engine play`.

## A slow thing `check` warns about

A point or shape that is nothing but a call of an own function, `place = cellAt(7)`: after every update desmos.com describes each item that has such a value, and to do that for a call it goes through every item of the graph.
`cellAt(7) + (0, 0)` is the same value without that. Measured in a graph of 2,400 items: 15 of them were about 6 % of an idle tick.

## Hidden functions

How the list was made (2026-12-27, API v1.13): Desmos's code has a table of its built-in functions. Each was called with fitting values in the real calculator, and each name was typed into a line to see whether the editor knows it.
In the list is what gave a value and was not known. The idea and a longer list of names without tests: [desmos_black_magic](https://github.com/the-can-of-soup/desmos_black_magic).
