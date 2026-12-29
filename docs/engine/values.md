# Values: the same as in Desmos

## What a drawing gets: `plots.rs`

`Graph::plots(i) -> Vec<Plot>` tells what item `i` puts on the paper besides curves, points, shapes and pictures. Everything is worked out
and in the units of the graph; no formula is left to look at. Several entries: a table has one per drawn column, a distribution or a test
over a list one per element. It is empty for a hidden item and for one in error.

| `Plot` | from | what Desmos draws |
|---|---|---|
| `Column { column, points }` | a table, column 2 and further | a dot per row (`columns[column].json["points"]`, on by default) and/or a line through the rows (`"lines"`), a gap where a cell is empty or undefined |
| `Bars(corners)` | `histogram(L, w)` | outlined, filled bars standing on the x axis; empty bins have none. Fill like a polygon's |
| `Dots(middles)` | `dotplot(L, w)` | stacked dots, 14 pixels wide by default |
| `Box { marks, outliers, offset, breadth, upright }` | `boxplot(L)` | box from quartile to quartile, a line at the median, whiskers with a small bar at the end; outliers as dots |
| `Density { line, shaded }` | `normaldist()` ..., or `"plotType": "cdf"` | a curve; the chosen range below it filled |
| `Chances { dots, chosen }` | `binomialdist(5)` ... | small dots; with a range: filled ones on a stem inside it, hollow ones outside |

A table is `Kind::Table`. Its columns are `Item::columns: Vec<Column>`; each is like a small item of its own:
`json` (as in the state: `latex`, `color`, `hidden`, `points`, `lines`, `pointStyle`, `lineStyle`, `dragMode`, ...), `parts` (the same
names as an item's: `colorLatex`, `pointSize`, `pointOpacity`, `lineWidth`, `lineOpacity`) and `def`, the definition with its values.
`Kind::Plot` is a histogram, dot plot or box plot. A distribution is an ordinary `Kind::Formula`, with or without a name; as in Desmos only
`normaldist(...)` itself draws, not `[normaldist()]` or `D[1]`, and `normaldist([1,2])` draws all of its own, without sums and ranges.

Checked with 348 plots against what Desmos's own sketches hold: `tests/plots.json`.

## What the list shows

All of it is text in LaTeX, rounded as Desmos rounds it.

| | |
|---|---|
| `Graph::says(i) -> Says` | the mistake of an item in Desmos's words, the names it offers to add with a slider, the start it offers for a function that never ends (`G(1)=`) |
| `Graph::value_shown(i)` | kind and value if Desmos shows one: of a formula, a definition, `y=2`, `2=2` (true or false), a function that never changes. None otherwise |
| `Graph::below(i, most) -> Below` (`shown.rs`) | everything else that stands below a formula: words, the first `most` of a list, matrix, interval, test, chi-square table, `stats`, distribution, regression |
| `Graph::inputs(i)` | the labels under the arguments of a distribution or test, with the usual value where nothing is written |
| `brief`, `statistic`, `parameter` | numbers with few digits, those of a regression, its parameters |
| `Graph::table_says(i)`, `table_plots(i)`, `plot_error(i)` | per column: mistake, mistakes of cells, what the cells show, whether it is computed; what it draws; what is wrong with a histogram ... |
| `write_cell(i, column, row, latex)`, `move_cell(.., number)` | typed into a cell; a table's point dragged |
| `column_json(i, column)` | a column for the saved state |
| `versions::opened(&mut state)`, `versions::saved(&mut state)` | called for every file that is opened and saved. States of version 11 and before say `ttest(L,1)` for what is typed as `ttest(L).null(1)`, and `ittest(K,L)` for `ttest(K,L)` |

Numbers below a formula: 12 digits, written plainly from 1e-6 to 1e9, else 10 decimals and a power of ten; coordinates 8 decimals (plain from
1e-4 to 1e6); in lists 4 digits; matrices 4 digits, at most 3 decimals; complex numbers 8 decimals. A list that is written out in
numbers only says how long it is. Nothing stands below a plain number, a colour, a polygon.

## What there is, and what the engine does

| Feature | How Desmos does it | Here |
|---|---|---|
| Numbers, `+ - * / ^`, roots, `!`, `nCr`, `nPr`, `gcd`, `lcm`, `mod`, `sign`, rounding, `% of`, mixed numbers | fractions stay exact below 2^53; `nCr` goes on above Pascal's triangle: `nCr(-1,-1)` is 1 | there |
| Trigonometry, inverse, hyperbolic, `ln`, `log`, `exp` | | there |
| Degree mode | functions take and give degrees; slopes and `arctan(y,x)` too | there. How far a polar curve goes in degrees by itself wasn't compared |
| Complex mode | `i`, `real`, `imag`, `conj`, `arg`; all functions that take complex numbers; a point and a complex number are two things | there; not `i%`, not `(1,2)=z_1` |
| Lists, ranges, filters, `for`, `with`, `sort`, `shuffle`, `unique`, `join`, `repeat`, statistics | | there |
| Piecewise, `and`, `or`, recursion | a branch or an element that can't matter is dropped before Desmos asks for names: `{2>7:q,-1}` is -1 without `q` | there |
| Points, polygons, `distance`, `midpoint`, hidden functions | | there, but points in space |
| Colours, also `okhsv`, `oklab`, `oklch` | | there; last digits of `okhsv` can differ |
| Slopes: `d/dx`, `f'`, of slopes, through definitions, lists, points | also of statistics, distributions, `mod`, `nCr`; none along the count of a discrete distribution, none for `gcd` and `lcm` | there, but see below |
| Sums, products, integrals | | there; last digits of integrals differ |
| Tables | columns typed or computed, `x_1` as header is a list, a header without a name counts for itself | there: values, mistakes, writing by action, typing and dragging |
| Regressions `~` | linear ones exactly, others by search; parameters can be used elsewhere; `e_1` residuals; log mode; R^2, r, RMSE | there; the search can end elsewhere, see below |
| Distributions: `normaldist`, `tdist`, `chisqdist`, `uniformdist`, `binomialdist`, `poissondist`, `geodist`, `discretedist` with `pdf`, `cdf`, `inversecdf`, `random` | | there |
| Tests: `ztest`, `ttest`, `zproptest`, `chisqtest`, `chisqgof` with `null`, `p`, `pleft`, `pright`, `score`, `dof`, `stderr`, `conf`, `lower`, `upper`, `estimate` | | there |
| `stats`, `histogram`, `dotplot`, `boxplot` | | there |
| Matrices: `det`, `trace`, `rref`, `rank`, `rows`, `columns`, transpose, inverse, products, `M[r;c]` | | there |
| Mistakes in definitions nobody uses, "Try defining ..." with its buttons | at once, when it is typed | there |
| Random numbers | from the graph's seed by a rule that wasn't found | there, but other numbers |
| Simulations (an old kind of item) | | not there |
| `tone` | makes a sound, once the button at the top of the list is pressed | the same in a page, with the same strengths (`src/sound.rs`); the desktop program is silent |

### Known to be different

- **Regressions**: `a b^{cx}` and others with more parameters than the data can tell apart end at other parameters; so do a sinusoid through 5
  points, one with `{a>0}` in degrees, a logistic curve through zeros and ones, step functions. Random numbers in a regression.
  A table with `e_1`, `m x_1+b` and `m` as headers beside its own regression. `L_2~1000000a_2L_1+.00001b_2`: Desmos shows r as well.
- **Slopes**: of `binompdf(0.5,1.5,x)`; the second one of `sort(a,b)` and of `L[condition]`, where Desmos gives up; of a `for` whose lists move;
  of `discretedist` whose weights move, through `inversecdf`; of a distribution taken from a list; of `sort([1,0/0])+x`; `d/dx(x ln(-1))` and
  `d/dx(x,max([]))` say too many variables or nothing instead of undefined.
- `uniformpdf` with its ends in the wrong order. `elementsAt` outside of the list. `min(mad([]),2)` counts as undefined here.
- `7 with a=3.x`. `width` and `height` of points in space.
- Offers for `digamma` and `common_logbase`. A name that falls away only because of the value of a `with`, or because a filter over other lists leaves nothing.
- Desmos knows `numberToString`, `directedAngleMarker`, `polygonInteriorDirectedAngles`, `polygonInteriorUndirectedAngles` and
  `distanceThreeD`, and shows nothing for them; here they are unknown.
- A definition in error tells its mistake to those who use it without "'x' is in error:", as Desmos does now.

## How it was checked

The recorded answers of the real calculator (v1.13), each with value, kind, mistake and offered names:

| Test | |
|---|---|
| `tests/answers/*.json` | 16,296 single formulas; the differences listed above were taken out |
| `tests/together.json` | 298 graphs with tables and regressions |
| `tests/plots.json` | 348 plots |
| `tests/rows.json` | what stands below 470 items; one more differs and was taken out |

Formulas put together by chance, 1 to 3 levels deep, one in eight with a mistake in it: of the two batches made last, 949 of 958 and 949 of 955 were right before
anything was mended for them. Eleven of these fifteen were then mended, four belong to the list above.
